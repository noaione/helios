use axum::{
    Json, Router, extract::State, http::HeaderValue, response::{Html, IntoResponse}
};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;

use crate::sysgetter::{SystemInfo, get_system_info_by_lines_unlocked};

mod sysgetter;

const HELIOS_IMAGE: &[u8; 57693] = include_bytes!("../assets/helios.png");
const HELIOS_BANNER: &[u8; 38773] = include_bytes!("../assets/helios-img.png");
const HELIOS_BANNER_WEBP: &[u8; 35086] = include_bytes!("../assets/helios-img.webp");
const HELIOS_JS: &str = include_str!("../assets/scriptlet.js");
const HELIOS_CSS: &str = include_str!("../assets/style.css");
const HELIOS_HTML: &str = include_str!("../assets/index.html");

// Date is outdated if older than an hour
const OUTDATED_DIFF: std::time::Duration = std::time::Duration::from_secs(60 * 60);
const TICK_DIFF: std::time::Duration = std::time::Duration::from_secs(30); // Every 30 seconds we should update the data

#[tokio::main]
async fn main() {
    let port_at = std::env::var("PORT").unwrap_or_else(|_| "7889".to_string());

    let first_time_data = get_system_info_by_lines_unlocked();
    let time_now = std::time::Instant::now();
    let preload_state = StateRuntime {
        first_time_data: Arc::new(Mutex::new(first_time_data.clone())),
        last_tick: time_now,

        api_cached: Arc::new(Mutex::new(first_time_data)),
        api_last_tick: time_now,
    };

    let app: Router = Router::new()
        .route("/", axum::routing::get(root))
        .route("/assets/helios.png", axum::routing::get(helios_image))
        .route(
            "/assets/helios-img.png",
            axum::routing::get(helios_image_banner),
        )
        .route(
            "/assets/helios-img.webp",
            axum::routing::get(helios_image_banner_webp),
        )
        .route("/assets/scriptlet.js", axum::routing::get(helios_js))
        .route("/assets/style.css", axum::routing::get(helios_css))
        .route("/__heartbeat__", axum::routing::get(status))
        .route("/s", axum::routing::get(update_status))
        .with_state(preload_state);

    // run it
    let listener = TcpListener::bind(format!("127.0.0.1:{port_at}"))
        .await
        .unwrap();
    println!("Listening on http://127.0.0.1:{port_at}");
    axum::serve(listener, app).await.unwrap()
}

#[derive(Clone)]
struct StateRuntime {
    first_time_data: Arc<Mutex<SystemInfo>>,
    last_tick: std::time::Instant,

    // For API calls
    api_cached: Arc<Mutex<SystemInfo>>,
    api_last_tick: std::time::Instant,
}

async fn root(State(mut state): State<StateRuntime>) -> impl IntoResponse {
    // Check if we need to refresh the first time data
    {
        let mut first_time_data = state.first_time_data.lock().unwrap();
        if state.last_tick.elapsed() > OUTDATED_DIFF {
            eprintln!("Refreshing system info data for first time HTML...");
            first_time_data.refresh();
            state.last_tick = std::time::Instant::now();
        }
    }

    let first_time_data = state.first_time_data.lock().unwrap().clone();
    Html(HELIOS_HTML.replace("{{first_time_html}}", &first_time_data.as_html_info()))
}

async fn helios_image() -> impl IntoResponse {
    // server the helios image with content type
    (
        [(
            axum::http::header::CONTENT_TYPE,
            HeaderValue::from_static("image/png"),
        )],
        HELIOS_IMAGE.to_vec(),
    )
        .into_response()
}

async fn helios_image_banner() -> impl IntoResponse {
    // server the helios image with content type
    (
        [(
            axum::http::header::CONTENT_TYPE,
            HeaderValue::from_static("image/png"),
        )],
        HELIOS_BANNER.to_vec(),
    )
        .into_response()
}

async fn helios_image_banner_webp() -> impl IntoResponse {
    // server the helios image with content type
    (
        [(
            axum::http::header::CONTENT_TYPE,
            HeaderValue::from_static("image/webp"),
        )],
        HELIOS_BANNER_WEBP.to_vec(),
    )
        .into_response()
}

async fn helios_js() -> impl IntoResponse {
    // server the helios js with content type
    (
        [(
            axum::http::header::CONTENT_TYPE,
            HeaderValue::from_static("text/javascript"),
        )],
        HELIOS_JS.to_string(),
    )
        .into_response()
}

async fn helios_css() -> impl IntoResponse {
    // server the helios css with content type
    (
        [(
            axum::http::header::CONTENT_TYPE,
            HeaderValue::from_static("text/css"),
        )],
        HELIOS_CSS.to_string(),
    )
        .into_response()
}

async fn status() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "ok",
        "message": "Helios is running"
    }))
}

async fn update_status(State(mut state): State<StateRuntime>) -> impl IntoResponse {
    // Check if we need to refresh the API data
    let result = {
        let mut api_cached = state.api_cached.lock().unwrap();
        if state.api_last_tick.elapsed() > TICK_DIFF {
            eprintln!("Refreshing system info data for API...");
            api_cached.refresh();
            state.api_last_tick = std::time::Instant::now();
        }

        api_cached.clone()
    };

    Json(result)
}

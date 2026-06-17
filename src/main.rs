mod error;
mod routes;
mod state;
mod types;

use tower_http::trace::TraceLayer;
use tracing::info;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

#[tokio::main]
async fn main() {
    // RUST_LOG 환경변수로 로그 레벨 제어 (기본: info)
    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| "azos=info".parse().unwrap()))
        .with(tracing_subscriber::fmt::layer())
        .init();

    let rt = state::new_runtime();
    state::spawn_sweeper(rt.clone());

    let app = routes::router(rt).layer(TraceLayer::new_for_http());

    let addr = std::env::var("AZOS_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".to_string());
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    info!("AZOS runtime listening on {addr}");
    axum::serve(listener, app).await.unwrap();
}

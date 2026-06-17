use axum::response::Html;

const HTML: &str = include_str!("../../static/dashboard.html");

pub async fn dashboard() -> Html<&'static str> {
    Html(HTML)
}

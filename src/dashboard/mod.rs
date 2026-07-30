use axum::response::Html;

/// HTML content for embedded SurgeShield Telemetry Dashboard loaded from index.html
pub const DASHBOARD_HTML: &str = include_str!("index.html");

/// Axum route handler serving the embedded visual dashboard
pub async fn render_dashboard() -> Html<&'static str> {
    Html(DASHBOARD_HTML)
}

use crate::http::Server;
use axum::extract::Extension;
use cache::Cache;
use hyper::http::StatusCode;
use std::sync::atomic::Ordering;
use std::sync::Arc;

pub async fn prometheus_handler<T: Cache>(
    server: Extension<Arc<Server<T>>>,
) -> (StatusCode, String) {
    let count = server.0.count.load(Ordering::Relaxed);
    if count == 0 {
        return (StatusCode::SERVICE_UNAVAILABLE, String::new());
    }

    (StatusCode::OK, format!("tickets_servercount {}", count))
}

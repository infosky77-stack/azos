use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AzosError {
    #[error("node not found: {0}")]
    NodeNotFound(uuid::Uuid),

    #[error("task not found: {0}")]
    TaskNotFound(uuid::Uuid),

    #[error("no idle node available")]
    NoNodeAvailable,

    #[error("task is not assigned: {0}")]
    TaskNotAssigned(uuid::Uuid),
}

impl IntoResponse for AzosError {
    fn into_response(self) -> Response {
        let (status, code) = match &self {
            AzosError::NodeNotFound(_) | AzosError::TaskNotFound(_) => {
                (StatusCode::NOT_FOUND, "not_found")
            }
            AzosError::NoNodeAvailable => (StatusCode::SERVICE_UNAVAILABLE, "no_node_available"),
            AzosError::TaskNotAssigned(_) => {
                (StatusCode::CONFLICT, "conflict")
            }
        };
        let body = Json(json!({ "error": code, "message": self.to_string() }));
        (status, body).into_response()
    }
}

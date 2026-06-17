pub mod dashboard;
pub mod nodes;
pub mod tasks;

use axum::{routing::get, Router};

use crate::state::Runtime;
use dashboard::dashboard;
use nodes::*;
use tasks::*;

pub fn router(rt: Runtime) -> Router {
    Router::new()
        // ── Dashboard ───────────────────────────
        .route("/", get(dashboard))
        // ── Status ─────────────────────────────
        .route("/status", get(runtime_status))
        // ── Nodes ──────────────────────────────
        .route(
            "/nodes",
            get(list_nodes).post(register_node),
        )
        .route(
            "/nodes/{id}",
            get(get_node).delete(remove_node),
        )
        .route("/nodes/{id}/heartbeat", axum::routing::post(heartbeat))
        // ── Tasks ──────────────────────────────
        .route(
            "/tasks",
            get(list_tasks).post(submit_task),
        )
        .route("/tasks/{id}", get(get_task))
        .route("/tasks/assign", axum::routing::post(assign_next))
        .route("/tasks/{id}/assign", axum::routing::post(assign_task_to))
        .route("/tasks/{id}/complete", axum::routing::post(complete_task))
        .route("/tasks/{id}/fail", axum::routing::post(fail_task))
        .with_state(rt)
}

async fn runtime_status(
    axum::extract::State(rt): axum::extract::State<Runtime>,
) -> axum::Json<serde_json::Value> {
    let summary = rt.read().await.summary();
    axum::Json(serde_json::to_value(summary).unwrap())
}

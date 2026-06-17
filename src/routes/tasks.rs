use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{error::AzosError, state::Runtime};

/* ─── POST /tasks ───────────────────────────────────────── */

#[derive(Deserialize)]
pub struct SubmitTaskBody {
    pub kind: String,
    #[serde(default)]
    pub payload: serde_json::Value,
    /// 0~255, 높을수록 먼저 처리
    #[serde(default)]
    pub priority: u8,
}

pub async fn submit_task(
    State(rt): State<Runtime>,
    Json(body): Json<SubmitTaskBody>,
) -> (StatusCode, Json<serde_json::Value>) {
    let task = rt
        .write()
        .await
        .submit_task(body.kind, body.payload, body.priority);
    (StatusCode::CREATED, Json(serde_json::to_value(task).unwrap()))
}

/* ─── GET /tasks ────────────────────────────────────────── */

pub async fn list_tasks(State(rt): State<Runtime>) -> Json<serde_json::Value> {
    let inner = rt.read().await;
    let mut tasks: Vec<_> = inner.tasks.values().cloned().collect();
    tasks.sort_by_key(|t| t.created_at);
    Json(serde_json::json!({ "tasks": tasks, "count": tasks.len() }))
}

/* ─── GET /tasks/:id ────────────────────────────────────── */

pub async fn get_task(
    State(rt): State<Runtime>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AzosError> {
    let inner = rt.read().await;
    let task = inner.tasks.get(&id).ok_or(AzosError::TaskNotFound(id))?;
    Ok(Json(serde_json::to_value(task).unwrap()))
}

/* ─── POST /tasks/assign ────────────────────────────────── */
/// 스케줄러가 자동으로 최적 노드에 다음 Pending 태스크를 할당

pub async fn assign_next(
    State(rt): State<Runtime>,
) -> Result<Json<serde_json::Value>, AzosError> {
    let (task, node) = rt.write().await.assign_next()?;
    Ok(Json(serde_json::json!({ "task": task, "node": node })))
}

/* ─── POST /tasks/:id/assign ────────────────────────────── */
/// 특정 태스크를 특정 노드에 강제 할당

#[derive(Deserialize)]
pub struct AssignToBody {
    pub node_id: Uuid,
}

pub async fn assign_task_to(
    State(rt): State<Runtime>,
    Path(id): Path<Uuid>,
    Json(body): Json<AssignToBody>,
) -> Result<Json<serde_json::Value>, AzosError> {
    let (task, node) = rt.write().await.assign_to(id, body.node_id)?;
    Ok(Json(serde_json::json!({ "task": task, "node": node })))
}

/* ─── POST /tasks/:id/complete ──────────────────────────── */

#[derive(Deserialize)]
pub struct CompleteTaskBody {
    pub result: Option<serde_json::Value>,
}

pub async fn complete_task(
    State(rt): State<Runtime>,
    Path(id): Path<Uuid>,
    Json(body): Json<CompleteTaskBody>,
) -> Result<Json<serde_json::Value>, AzosError> {
    let task = rt.write().await.complete_task(id, body.result)?;
    Ok(Json(serde_json::to_value(task).unwrap()))
}

/* ─── POST /tasks/:id/fail ──────────────────────────────── */

#[derive(Deserialize)]
pub struct FailTaskBody {
    pub error: Option<String>,
}

pub async fn fail_task(
    State(rt): State<Runtime>,
    Path(id): Path<Uuid>,
    Json(body): Json<FailTaskBody>,
) -> Result<Json<serde_json::Value>, AzosError> {
    let task = rt.write().await.fail_task(id, body.error)?;
    Ok(Json(serde_json::to_value(task).unwrap()))
}

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{error::AzosError, state::Runtime};

/* ─── POST /nodes ───────────────────────────────────────── */

#[derive(Deserialize)]
pub struct RegisterNodeBody {
    pub address: String,
    pub label: Option<String>,
}

pub async fn register_node(
    State(rt): State<Runtime>,
    Json(body): Json<RegisterNodeBody>,
) -> (StatusCode, Json<serde_json::Value>) {
    let node = rt.write().await.register_node(body.address, body.label);
    (StatusCode::CREATED, Json(serde_json::to_value(node).unwrap()))
}

/* ─── GET /nodes ────────────────────────────────────────── */

pub async fn list_nodes(State(rt): State<Runtime>) -> Json<serde_json::Value> {
    let inner = rt.read().await;
    let mut nodes: Vec<_> = inner.nodes.values().cloned().collect();
    nodes.sort_by_key(|n| n.registered_at);
    Json(serde_json::json!({ "nodes": nodes, "count": nodes.len() }))
}

/* ─── GET /nodes/:id ────────────────────────────────────── */

pub async fn get_node(
    State(rt): State<Runtime>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AzosError> {
    let inner = rt.read().await;
    let node = inner.nodes.get(&id).ok_or(AzosError::NodeNotFound(id))?;
    Ok(Json(serde_json::to_value(node).unwrap()))
}

/* ─── DELETE /nodes/:id ─────────────────────────────────── */

pub async fn remove_node(
    State(rt): State<Runtime>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AzosError> {
    let node = rt.write().await.remove_node(id)?;
    Ok(Json(serde_json::json!({ "removed": node.id })))
}

/* ─── POST /nodes/:id/heartbeat ─────────────────────────── */

pub async fn heartbeat(
    State(rt): State<Runtime>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AzosError> {
    rt.write().await.heartbeat(id)?;
    Ok(Json(serde_json::json!({ "ok": true })))
}

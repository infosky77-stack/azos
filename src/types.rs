use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub type NodeId = Uuid;
pub type TaskId = Uuid;

/* ─── Node ──────────────────────────────────────────────── */

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum NodeStatus {
    /// 연결됨, 작업 수락 가능
    Idle,
    /// 작업 처리 중
    Busy,
    /// 헬스체크 응답 없음 (마지막 heartbeat 초과)
    Unreachable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub address: String,
    pub label: Option<String>,
    pub status: NodeStatus,
    pub registered_at: DateTime<Utc>,
    pub last_heartbeat: DateTime<Utc>,
    /// 현재 실행 중인 작업 ID
    pub current_task: Option<TaskId>,
    /// 완료한 작업 수
    pub completed_tasks: u64,
}

impl Node {
    pub fn new(address: String, label: Option<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            address,
            label,
            status: NodeStatus::Idle,
            registered_at: now,
            last_heartbeat: now,
            current_task: None,
            completed_tasks: 0,
        }
    }
}

/* ─── Task ──────────────────────────────────────────────── */

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    /// 큐에 대기 중
    Pending,
    /// 노드에 할당됨
    Assigned,
    /// 실행 완료
    Completed,
    /// 실패
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: TaskId,
    pub kind: String,
    pub payload: serde_json::Value,
    pub priority: u8,
    pub status: TaskStatus,
    pub assigned_node: Option<NodeId>,
    pub created_at: DateTime<Utc>,
    pub assigned_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub result: Option<serde_json::Value>,
    pub error: Option<String>,
}

impl Task {
    pub fn new(kind: String, payload: serde_json::Value, priority: u8) -> Self {
        Self {
            id: Uuid::new_v4(),
            kind,
            payload,
            priority,
            status: TaskStatus::Pending,
            assigned_node: None,
            created_at: Utc::now(),
            assigned_at: None,
            finished_at: None,
            result: None,
            error: None,
        }
    }
}

use std::{
    collections::HashMap,
    sync::Arc,
    time::Duration,
};

use chrono::Utc;
use tokio::sync::RwLock;
use tracing::{info, warn};
use crate::{
    error::AzosError,
    types::{Node, NodeId, NodeStatus, Task, TaskId, TaskStatus},
};

/// 노드가 이 시간 동안 heartbeat를 보내지 않으면 Unreachable 처리
const HEARTBEAT_TIMEOUT_SECS: i64 = 30;

/* ─── Runtime ───────────────────────────────────────────── */

#[derive(Default)]
pub struct RuntimeInner {
    pub nodes: HashMap<NodeId, Node>,
    pub tasks: HashMap<TaskId, Task>,
    /// Pending 태스크를 우선순위(높을수록 먼저) 순으로 유지하는 ID 목록
    pub pending_queue: Vec<TaskId>,
}

pub type Runtime = Arc<RwLock<RuntimeInner>>;

pub fn new_runtime() -> Runtime {
    Arc::new(RwLock::new(RuntimeInner::default()))
}

/* ─── Node ops ──────────────────────────────────────────── */

impl RuntimeInner {
    pub fn register_node(&mut self, address: String, label: Option<String>) -> Node {
        let node = Node::new(address, label);
        info!(id = %node.id, addr = %node.address, "node registered");
        self.nodes.insert(node.id, node.clone());
        node
    }

    pub fn heartbeat(&mut self, id: NodeId) -> Result<(), AzosError> {
        let node = self.nodes.get_mut(&id).ok_or(AzosError::NodeNotFound(id))?;
        node.last_heartbeat = Utc::now();
        // Unreachable → Idle (작업 없을 때만 복구)
        if node.status == NodeStatus::Unreachable && node.current_task.is_none() {
            node.status = NodeStatus::Idle;
            info!(id = %id, "node recovered");
        }
        Ok(())
    }

    pub fn remove_node(&mut self, id: NodeId) -> Result<Node, AzosError> {
        let node = self.nodes.remove(&id).ok_or(AzosError::NodeNotFound(id))?;
        // 해당 노드의 진행 중 태스크를 Pending으로 되돌림
        if let Some(task_id) = node.current_task {
            if let Some(task) = self.tasks.get_mut(&task_id) {
                task.status = TaskStatus::Pending;
                task.assigned_node = None;
                task.assigned_at = None;
                self.pending_queue.push(task_id);
                self.sort_queue();
                warn!(task = %task_id, "task re-queued after node removal");
            }
        }
        info!(id = %id, "node removed");
        Ok(node)
    }

    /// 죽은 노드 감지 → Unreachable 표시, 담당 태스크 재큐잉
    pub fn sweep_unreachable(&mut self) {
        let cutoff = Utc::now() - chrono::Duration::seconds(HEARTBEAT_TIMEOUT_SECS);
        let mut requeue: Vec<TaskId> = Vec::new();

        for node in self.nodes.values_mut() {
            if node.last_heartbeat < cutoff && node.status != NodeStatus::Unreachable {
                warn!(id = %node.id, "node marked unreachable");
                node.status = NodeStatus::Unreachable;
                if let Some(tid) = node.current_task.take() {
                    requeue.push(tid);
                }
            }
        }

        for tid in requeue {
            if let Some(task) = self.tasks.get_mut(&tid) {
                task.status = TaskStatus::Pending;
                task.assigned_node = None;
                task.assigned_at = None;
                self.pending_queue.push(tid);
                warn!(task = %tid, "task re-queued after node timeout");
            }
        }
        if !self.pending_queue.is_empty() {
            self.sort_queue();
        }
    }
}

/* ─── Task ops ──────────────────────────────────────────── */

impl RuntimeInner {
    pub fn submit_task(
        &mut self,
        kind: String,
        payload: serde_json::Value,
        priority: u8,
    ) -> Task {
        let task = Task::new(kind, payload, priority);
        self.pending_queue.push(task.id);
        self.tasks.insert(task.id, task.clone());
        self.sort_queue();
        info!(id = %task.id, kind = %task.kind, "task submitted");
        task
    }

    /// 가장 우선순위 높은 Pending 태스크를 idle 노드에 할당
    pub fn assign_next(&mut self) -> Result<(Task, Node), AzosError> {
        // idle 노드 선택 (완료 태스크 수 적은 것 우선 → 부하 분산)
        let node_id = self
            .nodes
            .values()
            .filter(|n| n.status == NodeStatus::Idle)
            .min_by_key(|n| n.completed_tasks)
            .map(|n| n.id)
            .ok_or(AzosError::NoNodeAvailable)?;

        let task_id = self.pending_queue.first().copied().ok_or(AzosError::NoNodeAvailable)?;
        self.pending_queue.remove(0);

        let now = Utc::now();

        let task = self.tasks.get_mut(&task_id).unwrap();
        task.status = TaskStatus::Assigned;
        task.assigned_node = Some(node_id);
        task.assigned_at = Some(now);
        let task_snap = task.clone();

        let node = self.nodes.get_mut(&node_id).unwrap();
        node.status = NodeStatus::Busy;
        node.current_task = Some(task_id);
        let node_snap = node.clone();

        info!(task = %task_id, node = %node_id, "task assigned");
        Ok((task_snap, node_snap))
    }

    /// 특정 태스크를 특정 노드에 강제 할당
    pub fn assign_to(
        &mut self,
        task_id: TaskId,
        node_id: NodeId,
    ) -> Result<(Task, Node), AzosError> {
        self.nodes
            .get(&node_id)
            .ok_or(AzosError::NodeNotFound(node_id))?;
        {
            let task = self.tasks.get(&task_id).ok_or(AzosError::TaskNotFound(task_id))?;
            if task.status != TaskStatus::Pending {
                return Err(AzosError::TaskNotAssigned(task_id));
            }
        }

        self.pending_queue.retain(|&id| id != task_id);
        let now = Utc::now();

        let task = self.tasks.get_mut(&task_id).unwrap();
        task.status = TaskStatus::Assigned;
        task.assigned_node = Some(node_id);
        task.assigned_at = Some(now);
        let task_snap = task.clone();

        let node = self.nodes.get_mut(&node_id).unwrap();
        node.status = NodeStatus::Busy;
        node.current_task = Some(task_id);
        let node_snap = node.clone();

        info!(task = %task_id, node = %node_id, "task force-assigned");
        Ok((task_snap, node_snap))
    }

    pub fn complete_task(
        &mut self,
        task_id: TaskId,
        result: Option<serde_json::Value>,
    ) -> Result<Task, AzosError> {
        let node_id = {
            let task = self.tasks.get(&task_id).ok_or(AzosError::TaskNotFound(task_id))?;
            if task.status != TaskStatus::Assigned {
                return Err(AzosError::TaskNotAssigned(task_id));
            }
            task.assigned_node
        };

        let task = self.tasks.get_mut(&task_id).unwrap();
        task.status = TaskStatus::Completed;
        task.finished_at = Some(Utc::now());
        task.result = result;
        let task_snap = task.clone();

        if let Some(nid) = node_id {
            if let Some(node) = self.nodes.get_mut(&nid) {
                node.status = NodeStatus::Idle;
                node.current_task = None;
                node.completed_tasks += 1;
            }
        }

        info!(task = %task_id, "task completed");
        Ok(task_snap)
    }

    pub fn fail_task(
        &mut self,
        task_id: TaskId,
        error: Option<String>,
    ) -> Result<Task, AzosError> {
        let node_id = {
            let task = self.tasks.get(&task_id).ok_or(AzosError::TaskNotFound(task_id))?;
            if task.status != TaskStatus::Assigned {
                return Err(AzosError::TaskNotAssigned(task_id));
            }
            task.assigned_node
        };

        let task = self.tasks.get_mut(&task_id).unwrap();
        task.status = TaskStatus::Failed;
        task.finished_at = Some(Utc::now());
        task.error = error;
        let task_snap = task.clone();

        if let Some(nid) = node_id {
            if let Some(node) = self.nodes.get_mut(&nid) {
                node.status = NodeStatus::Idle;
                node.current_task = None;
            }
        }

        warn!(task = %task_id, "task failed");
        Ok(task_snap)
    }

    fn sort_queue(&mut self) {
        // priority 높을수록 앞, 같으면 created_at 빠른 것 앞
        self.pending_queue.sort_by(|a, b| {
            let ta = &self.tasks[a];
            let tb = &self.tasks[b];
            tb.priority.cmp(&ta.priority).then(ta.created_at.cmp(&tb.created_at))
        });
    }
}

/* ─── Summary ───────────────────────────────────────────── */

#[derive(serde::Serialize)]
pub struct RuntimeSummary {
    pub total_nodes: usize,
    pub idle_nodes: usize,
    pub busy_nodes: usize,
    pub unreachable_nodes: usize,
    pub pending_tasks: usize,
    pub assigned_tasks: usize,
    pub completed_tasks: usize,
    pub failed_tasks: usize,
}

impl RuntimeInner {
    pub fn summary(&self) -> RuntimeSummary {
        let mut s = RuntimeSummary {
            total_nodes: self.nodes.len(),
            idle_nodes: 0,
            busy_nodes: 0,
            unreachable_nodes: 0,
            pending_tasks: 0,
            assigned_tasks: 0,
            completed_tasks: 0,
            failed_tasks: 0,
        };
        for n in self.nodes.values() {
            match n.status {
                NodeStatus::Idle => s.idle_nodes += 1,
                NodeStatus::Busy => s.busy_nodes += 1,
                NodeStatus::Unreachable => s.unreachable_nodes += 1,
            }
        }
        for t in self.tasks.values() {
            match t.status {
                TaskStatus::Pending => s.pending_tasks += 1,
                TaskStatus::Assigned => s.assigned_tasks += 1,
                TaskStatus::Completed => s.completed_tasks += 1,
                TaskStatus::Failed => s.failed_tasks += 1,
            }
        }
        s
    }
}

/* ─── Background sweeper ────────────────────────────────── */

pub fn spawn_sweeper(rt: Runtime) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(10));
        loop {
            interval.tick().await;
            rt.write().await.sweep_unreachable();
        }
    });
}

/**
 * AZOS 데모 데몬
 * - 시작 시 노드/태스크 seed (0개일 때만)
 * - 이후 20초마다 heartbeat 전송으로 IDLE/BUSY 상태 유지
 * - Tokyo-A는 heartbeat 제외 → 30초 후 자동 DOWN
 */

const BASE = 'http://localhost:8080';

const api = async (method, path, body) => {
  const res = await fetch(`${BASE}${path}`, {
    method,
    headers: body ? { 'Content-Type': 'application/json' } : {},
    body: body ? JSON.stringify(body) : undefined,
  });
  return res.json();
};

// ── AZOS 준비 대기 ────────────────────────────────────────
async function waitForAzos(maxSecs = 60) {
  for (let i = 0; i < maxSecs; i += 2) {
    try {
      await fetch(`${BASE}/status`);
      console.log('[azos-demo] AZOS ready');
      return;
    } catch {
      console.log(`[azos-demo] waiting for AZOS... (${i}s)`);
      await new Promise(r => setTimeout(r, 2000));
    }
  }
  throw new Error('AZOS did not start in time');
}

// ── Seed ─────────────────────────────────────────────────
async function seed() {
  const { count } = await api('GET', '/nodes');
  if (count > 0) {
    console.log(`[azos-demo] ${count} nodes already exist, skipping seed`);
    // 기존 노드 ID 복원
    const { nodes } = await api('GET', '/nodes');
    return buildNodeMap(nodes);
  }

  console.log('[azos-demo] seeding demo nodes & tasks...');

  // ── 노드 5개 등록 ────────────────────────────────────
  const defs = [
    { label: 'Seoul-A',  address: '10.0.1.10:9000' },
    { label: 'Seoul-B',  address: '10.0.1.11:9000' },
    { label: 'Busan-A',  address: '10.0.2.10:9000' },
    { label: 'Jeju-A',   address: '10.0.3.10:9000' },
    { label: 'Tokyo-A',  address: '10.1.1.10:9000' }, // DOWN 예정
  ];
  const nodes = {};
  for (const def of defs) {
    const n = await api('POST', '/nodes', def);
    nodes[def.label] = n.id;
    console.log(`[azos-demo]   node ${def.label} → ${n.id}`);
  }

  // ── Completed 태스크 3개 (완료 기록) ─────────────────
  const completedDefs = [
    { kind: 'image-resize',   priority: 180, node: 'Seoul-A' },
    { kind: 'pdf-render',     priority: 200, node: 'Busan-A' },
    { kind: 'data-sync',      priority: 150, node: 'Jeju-A'  },
  ];
  for (const def of completedDefs) {
    const t = await api('POST', '/tasks', { kind: def.kind, priority: def.priority, payload: {} });
    await api('POST', `/tasks/${t.id}/assign`, { node_id: nodes[def.node] });
    await api('POST', `/tasks/${t.id}/complete`, { result: { ok: true } });
    console.log(`[azos-demo]   task ${def.kind} completed on ${def.node}`);
  }

  // ── Assigned 태스크 2개 → Seoul-B, Busan-A BUSY ──────
  const assignedDefs = [
    { kind: 'video-transcode', priority: 220, node: 'Seoul-B' },
    { kind: 'ml-inference',    priority: 240, node: 'Busan-A' },
  ];
  for (const def of assignedDefs) {
    const t = await api('POST', '/tasks', { kind: def.kind, priority: def.priority, payload: {} });
    await api('POST', `/tasks/${t.id}/assign`, { node_id: nodes[def.node] });
    console.log(`[azos-demo]   task ${def.kind} assigned to ${def.node}`);
  }

  // ── Pending 태스크 3개 ────────────────────────────────
  const pendingDefs = [
    { kind: 'log-archive',   priority: 100 },
    { kind: 'report-gen',    priority: 170 },
    { kind: 'cache-warmup',  priority: 130 },
  ];
  for (const def of pendingDefs) {
    await api('POST', '/tasks', { kind: def.kind, priority: def.priority, payload: {} });
    console.log(`[azos-demo]   task ${def.kind} pending (priority ${def.priority})`);
  }

  console.log('[azos-demo] seed complete');
  return nodes;
}

// 기존 노드 배열로 label→id 맵 복원
function buildNodeMap(nodes) {
  const map = {};
  for (const n of nodes) {
    if (n.label) map[n.label] = n.id;
  }
  return map;
}

// ── Heartbeat 루프 ────────────────────────────────────────
// Tokyo-A는 제외 → sweeper가 30초 후 Unreachable로 전환
const HEARTBEAT_TARGETS = ['Seoul-A', 'Seoul-B', 'Busan-A', 'Jeju-A'];

async function heartbeatLoop(nodes) {
  console.log('[azos-demo] starting heartbeat loop (20s interval, excl. Tokyo-A)');
  while (true) {
    await new Promise(r => setTimeout(r, 20_000));
    for (const label of HEARTBEAT_TARGETS) {
      const id = nodes[label];
      if (!id) continue;
      try {
        await api('POST', `/nodes/${id}/heartbeat`);
      } catch {
        // 일시적 오류 무시
      }
    }
  }
}

// ── Main ─────────────────────────────────────────────────
await waitForAzos();
const nodes = await seed();
await heartbeatLoop(nodes);

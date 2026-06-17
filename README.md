# AZOS

경량 분산 런타임 프로토타입. Rust + Axum으로 구현한 HTTP 기반 노드 관리 및 태스크 분배 서버.

## 기능

- **노드 등록 / 제거** — 워커 노드를 런타임에 동적으로 추가·삭제
- **Heartbeat 기반 상태 감시** — 30초 무응답 시 노드를 자동으로 `unreachable` 처리
- **우선순위 큐 스케줄러** — `priority` 높은 태스크부터, 동순위는 제출 시각 순으로 처리
- **부하 분산** — 완료 태스크 수가 가장 적은 idle 노드에 우선 할당
- **장애 복구** — 노드 타임아웃·삭제 시 실행 중이던 태스크를 자동으로 큐에 재등록
- **강제 할당** — 특정 태스크를 특정 노드에 직접 배정 가능

## 빠른 시작

```bash
git clone https://github.com/infosky77-stack/azos.git
cd azos
cargo run
# → 0.0.0.0:8080 에서 수신 대기
```

포트 변경:

```bash
AZOS_ADDR=0.0.0.0:9090 cargo run
```

로그 레벨 변경:

```bash
RUST_LOG=debug cargo run
```

## API

### 런타임 상태

```
GET /status
```

```json
{
  "total_nodes": 3,
  "idle_nodes": 2,
  "busy_nodes": 1,
  "unreachable_nodes": 0,
  "pending_tasks": 4,
  "assigned_tasks": 1,
  "completed_tasks": 12,
  "failed_tasks": 0
}
```

---

### 노드

| 메서드 | 경로 | 설명 |
|--------|------|------|
| `POST` | `/nodes` | 노드 등록 |
| `GET` | `/nodes` | 전체 노드 목록 |
| `GET` | `/nodes/:id` | 단일 노드 조회 |
| `DELETE` | `/nodes/:id` | 노드 제거 |
| `POST` | `/nodes/:id/heartbeat` | 생존 신호 갱신 |

**노드 등록**

```bash
curl -X POST http://localhost:8080/nodes \
  -H "Content-Type: application/json" \
  -d '{"address": "10.0.0.1:9000", "label": "worker-01"}'
```

```json
{
  "id": "3fa85f64-5717-4562-b3fc-2c963f66afa6",
  "address": "10.0.0.1:9000",
  "label": "worker-01",
  "status": "idle",
  "registered_at": "2026-06-17T04:33:51Z",
  "last_heartbeat": "2026-06-17T04:33:51Z",
  "current_task": null,
  "completed_tasks": 0
}
```

**Heartbeat** (노드가 주기적으로 호출)

```bash
curl -X POST http://localhost:8080/nodes/{id}/heartbeat
```

---

### 태스크

| 메서드 | 경로 | 설명 |
|--------|------|------|
| `POST` | `/tasks` | 태스크 제출 |
| `GET` | `/tasks` | 전체 태스크 목록 |
| `GET` | `/tasks/:id` | 단일 태스크 조회 |
| `POST` | `/tasks/assign` | 최적 노드에 자동 할당 |
| `POST` | `/tasks/:id/assign` | 특정 노드에 강제 할당 |
| `POST` | `/tasks/:id/complete` | 완료 보고 |
| `POST` | `/tasks/:id/fail` | 실패 보고 |

**태스크 제출**

```bash
curl -X POST http://localhost:8080/tasks \
  -H "Content-Type: application/json" \
  -d '{
    "kind": "ml_train",
    "payload": {"model": "resnet50", "epochs": 100},
    "priority": 10
  }'
```

- `priority`: 0~255, 높을수록 먼저 처리 (기본값 0)
- `payload`: 임의의 JSON 객체

**자동 할당** — 런타임이 최적 노드를 선택

```bash
curl -X POST http://localhost:8080/tasks/assign
```

**강제 할당** — 특정 노드 지정

```bash
curl -X POST http://localhost:8080/tasks/{task_id}/assign \
  -H "Content-Type: application/json" \
  -d '{"node_id": "3fa85f64-..."}'
```

**완료 보고**

```bash
curl -X POST http://localhost:8080/tasks/{id}/complete \
  -H "Content-Type: application/json" \
  -d '{"result": {"accuracy": 0.973}}'
```

**실패 보고**

```bash
curl -X POST http://localhost:8080/tasks/{id}/fail \
  -H "Content-Type: application/json" \
  -d '{"error": "OOM: out of memory"}'
```

---

## 시나리오 예시

```bash
BASE=http://localhost:8080

# 1. 노드 등록
N=$(curl -s -X POST $BASE/nodes -H "Content-Type: application/json" \
  -d '{"address":"10.0.0.1:9000","label":"worker-01"}')
NID=$(echo $N | python3 -c "import sys,json;print(json.load(sys.stdin)['id'])")

# 2. 태스크 제출
T=$(curl -s -X POST $BASE/tasks -H "Content-Type: application/json" \
  -d '{"kind":"render","payload":{"scene":"01.blend"},"priority":5}')
TID=$(echo $T | python3 -c "import sys,json;print(json.load(sys.stdin)['id'])")

# 3. 자동 할당
curl -s -X POST $BASE/tasks/assign | python3 -m json.tool

# 4. 완료 보고
curl -s -X POST $BASE/tasks/$TID/complete \
  -H "Content-Type: application/json" \
  -d '{"result":{"frames":240}}'
```

---

## 구조

```
src/
├── main.rs          # 진입점, 서버 초기화
├── types.rs         # Node / Task 도메인 타입
├── error.rs         # AzosError → HTTP 응답 변환
├── state.rs         # 런타임 상태 (RwLock), 스케줄러, 백그라운드 sweeper
└── routes/
    ├── mod.rs       # 라우터 조립
    ├── nodes.rs     # 노드 API 핸들러
    └── tasks.rs     # 태스크 API 핸들러
```

## 상태 머신

**노드**

```
idle ──(할당)──▶ busy ──(완료/실패)──▶ idle
 ▲                                        │
 │         (heartbeat 복구)               │
 └──── unreachable ◀──(30초 무응답)───────┘
```

**태스크**

```
pending ──(assign)──▶ assigned ──(complete)──▶ completed
   ▲                      │
   │   (노드 장애 시)      └──(fail)──▶ failed
   └───────────────────────────────────────────
```

## 스케줄링 로직

1. **태스크 우선순위** — `priority` 내림차순 → 동순위면 `created_at` 오름차순
2. **노드 선택** — `idle` 상태 노드 중 `completed_tasks` 가장 적은 노드 (부하 분산)
3. **Sweeper** — 10초마다 실행, heartbeat 30초 초과 노드를 `unreachable` 처리하고 담당 태스크를 `pending` 으로 재큐

## 빌드

```bash
# 개발
cargo build

# 릴리즈 (3.4 MB 단일 바이너리)
cargo build --release
./target/release/azos
```

## 환경변수

| 변수 | 기본값 | 설명 |
|------|--------|------|
| `AZOS_ADDR` | `0.0.0.0:8080` | 수신 대기 주소 |
| `RUST_LOG` | `azos=info` | 로그 레벨 (`error`/`warn`/`info`/`debug`/`trace`) |

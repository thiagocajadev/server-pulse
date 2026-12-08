# Tasks

> The team's queue and its record. Versioned: a backlog entry carries the
> reasoning behind a decision not yet taken, and no other file holds it.
> Session state, the current objective and the task in flight, lives in
> `session.md`, per developer.
> Recovery: if lost, ask the agent to read recent git commits and reconstruct.

## Backlog

### Epic 1: Foundation

- [TODO] feat: scaffold Cargo workspace
- [TODO] feat: configure Axum 0.8.9
- [TODO] feat: configure Leptos 0.8.23 + wasm32-unknown-unknown
- [TODO] feat: add Dockerfile arm64 (non-root user, reads /proc)

### Epic 2: Data/Domain

- [TODO] feat: implement /proc/stat reader → cpu_percent
- [TODO] feat: implement /proc/meminfo reader → memory_percent
- [TODO] feat: domain types for HealthResponse { cpu_percent, memory_percent }

### Epic 3: Integration

- [TODO] feat: Axum GET /api/health → JSON HealthResponse
- [TODO] feat: generic error response (no internal details leaked)

### Epic 4: Application

- [TODO] feat: Leptos polling loop (2s) → /api/health
- [TODO] feat: loading state while first fetch in flight
- [TODO] feat: error state on fetch failure (retry button)

### Epic 5: Delivery

- [TODO] feat: Axum serves built wasm + index.html at /
- [TODO] feat: single-page layout with two metric cards (CPU, Memory)

### Epic 6: Hardening

- [TODO] feat: integration test /api/health returns both fields only
- [TODO] feat: container runs as non-root, reads /proc successfully

## Done

<!-- - [DONE] description -->
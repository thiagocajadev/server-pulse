use axum::{
    Json, Router,
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::types::ServerState;

/// Shared state for the API
#[derive(Clone)]
pub struct ApiState {
    pub server_state: Arc<RwLock<ServerState>>,
}

pub fn router(state: ApiState) -> Router {
    Router::new()
        .route("/api/health", get(health_handler))
        .with_state(state)
}

async fn health_handler(State(state): State<ApiState>) -> Response {
    let guard = state.server_state.read().await;
    match &*guard {
        ServerState::Waiting => (
            StatusCode::SERVICE_UNAVAILABLE,
            [(header::CACHE_CONTROL, "no-store")],
            "Ainda não há medição disponível".to_string(),
        )
            .into_response(),
        ServerState::Ready(health) => (
            StatusCode::OK,
            [(header::CACHE_CONTROL, "public, max-age=0, s-maxage=5")],
            Json(health.rounded()),
        )
            .into_response(),
        ServerState::Failed => (
            StatusCode::INTERNAL_SERVER_ERROR,
            [(header::CACHE_CONTROL, "no-store")],
            "Falha ao ler métricas do sistema".to_string(),
        )
            .into_response(),
    }
}

#[cfg(test)]
#[allow(clippy::needless_update)] // a resposta ganha campos novos nas próximas microtarefas
mod tests {
    use super::*;
    use crate::types::{HealthResponse, LoadPercent};
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;

    fn make_router(state: ServerState) -> Router {
        let api_state = ApiState {
            server_state: Arc::new(RwLock::new(state)),
        };
        router(api_state)
    }

    #[tokio::test]
    async fn test_health_ok() {
        let health = HealthResponse {
            cpu_percent: 12.5,
            memory_percent: 45.2,
            memory_cache_percent: 30.0,
            cpu_cores_percent: vec![10.0, 15.0],
            cpu_steal_percent: 0.5,
            disk_percent: 46.0,
            load_percent: LoadPercent {
                m1: 10.0,
                m5: 20.0,
                m15: 30.0,
            },
            uptime_days: 3,
            cpu_minutes: vec![10.0, 20.0],
        };
        let app = make_router(ServerState::Ready(health));

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);

        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();

        // Exactly nine fields: cpu_percent, memory_percent, memory_cache_percent, cpu_cores_percent, cpu_steal_percent, disk_percent, load_percent, uptime_days, cpu_minutes
        assert_eq!(json.get("cpu_percent").unwrap().as_f64().unwrap(), 12.5);
        assert_eq!(json.get("memory_percent").unwrap().as_f64().unwrap(), 45.2);
        assert_eq!(
            json.get("memory_cache_percent").unwrap().as_f64().unwrap(),
            30.0
        );
        assert_eq!(
            json.get("cpu_cores_percent")
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            json.get("cpu_steal_percent").unwrap().as_f64().unwrap(),
            0.5
        );
        assert_eq!(json.get("disk_percent").unwrap().as_f64().unwrap(), 46.0);
        assert_eq!(
            json.get("load_percent")
                .unwrap()
                .get("m5")
                .unwrap()
                .as_f64()
                .unwrap(),
            20.0
        );
        assert_eq!(json.get("uptime_days").unwrap().as_u64().unwrap(), 3);
        assert_eq!(json.as_object().unwrap().len(), 9);
    }

    #[tokio::test]
    async fn test_health_before_first() {
        let app = make_router(ServerState::Waiting);

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);

        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert_eq!(text, "Ainda não há medição disponível");
    }

    #[tokio::test]
    async fn test_health_failed() {
        let app = make_router(ServerState::Failed);

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);

        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert_eq!(text, "Falha ao ler métricas do sistema");
    }

    #[tokio::test]
    async fn test_cache_control_by_state() {
        let health = HealthResponse {
            cpu_percent: 12.5,
            memory_percent: 45.2,
            ..Default::default()
        };

        // Ready: shared caches such as Cloudflare may keep it for 5 s; browsers revalidate every time
        let app = make_router(ServerState::Ready(health));
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(
            response
                .headers()
                .get(axum::http::header::CACHE_CONTROL)
                .unwrap(),
            "public, max-age=0, s-maxage=5"
        );

        // Waiting and Failed: no-store (errors should not be cached)
        for state in [ServerState::Waiting, ServerState::Failed] {
            let app = make_router(state);

            let response = app
                .oneshot(
                    Request::builder()
                        .uri("/api/health")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();

            assert_eq!(
                response
                    .headers()
                    .get(axum::http::header::CACHE_CONTROL)
                    .unwrap(),
                "no-store"
            );
        }
    }

    #[tokio::test]
    async fn test_failure_transition_never_503() {
        // Start with Ready (200)
        let health = HealthResponse {
            cpu_percent: 10.0,
            memory_percent: 20.0,
            ..Default::default()
        };
        let state = Arc::new(RwLock::new(ServerState::Ready(health)));
        let api_state = ApiState {
            server_state: state.clone(),
        };
        let app = router(api_state);

        // First request: 200
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);

        // Transition to Failed (500)
        *state.write().await = ServerState::Failed;

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);

        // Transition back to Ready (200) — NEVER 503
        let health2 = HealthResponse {
            cpu_percent: 15.0,
            memory_percent: 25.0,
            ..Default::default()
        };
        *state.write().await = ServerState::Ready(health2);

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_error_no_leak() {
        let app = make_router(ServerState::Failed);

        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);

        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();

        // Must not contain internal details
        let forbidden = [
            "proc", "stat", "meminfo", "open", "read", "parse", "error", "Error", "errno", "stack",
            "failed", "Failed",
        ];
        for word in forbidden {
            assert!(
                !text.to_lowercase().contains(&word.to_lowercase()),
                "Leaked word: {word}"
            );
        }
    }
}

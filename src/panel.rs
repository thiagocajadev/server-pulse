//! Frontend UI state and pure state transition logic.
//! No network, no browser APIs.

use crate::types::HealthResponse;

/// UI state enum — four exclusive cases
#[derive(Debug, Clone, PartialEq)]
pub enum PanelState {
    /// First request in flight, no previous value
    Loading,
    /// Got a 200 response
    Ready(HealthView),
    /// Had a value, got 500 or network error
    Stale(HealthView),
    /// No value, got 500 or network error
    Unavailable,
}

/// View model for the UI — includes timestamp
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HealthView {
    pub cpu_percent: f32,
    pub memory_percent: f32,
    pub fetched_at: i64, // unix timestamp seconds
}

/// API response outcomes for the UI layer
#[derive(Debug, Clone, PartialEq)]
pub enum ApiOutcome {
    Ok(HealthResponse),
    ServiceUnavailable, // 503
    ServerError,        // 500 or network error
}

/// Pure function: given current panel state and API outcome, compute next panel state.
/// No side effects, no async, no locks.
pub fn next_panel_state(current: PanelState, outcome: ApiOutcome, now_seconds: i64) -> PanelState {
    match outcome {
        ApiOutcome::Ok(health) => PanelState::Ready(HealthView {
            cpu_percent: health.cpu_percent,
            memory_percent: health.memory_percent,
            fetched_at: now_seconds,
        }),
        ApiOutcome::ServiceUnavailable => PanelState::Loading,
        ApiOutcome::ServerError => match current {
            PanelState::Ready(v) | PanelState::Stale(v) => PanelState::Stale(v),
            _ => PanelState::Unavailable,
        },
    }
}

/// Format a percentage value as "3,5%"
pub fn format_percent(value: f32) -> String {
    format!("{}%", format!("{:.1}", value).replace('.', ","))
}

/// Pure function: convert an HTTP response (status + optional body) to ApiOutcome.
pub fn outcome_from_response(status: u16, body: Option<HealthResponse>) -> ApiOutcome {
    match status {
        200 => match body {
            Some(health) => ApiOutcome::Ok(health),
            None => ApiOutcome::ServerError,
        },
        503 => ApiOutcome::ServiceUnavailable,
        _ => ApiOutcome::ServerError,
    }
}

/// Returns elapsed seconds between fetched_at and now, never negative
pub fn elapsed_seconds(fetched_at: i64, now_seconds: i64) -> i64 {
    (now_seconds - fetched_at).max(0)
}

#[cfg(test)]
#[allow(clippy::needless_update)] // a resposta ganha campos novos nas próximas microtarefas
mod tests {
    use super::*;

    fn health(cpu: f32, mem: f32) -> HealthResponse {
        HealthResponse {
            cpu_percent: cpu,
            memory_percent: mem,
            ..Default::default()
        }
    }

    fn view(cpu: f32, mem: f32, ts: i64) -> HealthView {
        HealthView {
            cpu_percent: cpu,
            memory_percent: mem,
            fetched_at: ts,
        }
    }

    #[test]
    fn test_200_becomes_ready() {
        let next = next_panel_state(
            PanelState::Loading,
            ApiOutcome::Ok(health(12.5, 45.2)),
            1000,
        );
        match next {
            PanelState::Ready(v) => {
                assert!((v.cpu_percent - 12.5).abs() < f32::EPSILON);
                assert!((v.memory_percent - 45.2).abs() < f32::EPSILON);
                assert_eq!(v.fetched_at, 1000);
            }
            _ => panic!("expected Ready"),
        }
    }

    #[test]
    fn test_503_becomes_loading() {
        let next = next_panel_state(
            PanelState::Ready(view(10.0, 20.0, 500)),
            ApiOutcome::ServiceUnavailable,
            2000,
        );
        assert!(matches!(next, PanelState::Loading));
    }

    #[test]
    fn test_500_with_value_becomes_stale() {
        let next = next_panel_state(
            PanelState::Ready(view(10.0, 20.0, 500)),
            ApiOutcome::ServerError,
            2000,
        );
        match next {
            PanelState::Stale(v) => {
                assert!((v.cpu_percent - 10.0).abs() < f32::EPSILON);
                assert!((v.memory_percent - 20.0).abs() < f32::EPSILON);
                assert_eq!(v.fetched_at, 500);
            }
            _ => panic!("expected Stale"),
        }
    }

    #[test]
    fn test_500_without_value_becomes_unavailable() {
        let next = next_panel_state(PanelState::Loading, ApiOutcome::ServerError, 2000);
        assert!(matches!(next, PanelState::Unavailable));
    }

    #[test]
    fn test_500_from_stale_stays_stale() {
        let next = next_panel_state(
            PanelState::Stale(view(10.0, 20.0, 500)),
            ApiOutcome::ServerError,
            2000,
        );
        match next {
            PanelState::Stale(v) => {
                assert!((v.cpu_percent - 10.0).abs() < f32::EPSILON);
                assert!((v.memory_percent - 20.0).abs() < f32::EPSILON);
                assert_eq!(v.fetched_at, 500);
            }
            _ => panic!("expected Stale"),
        }
    }

    #[test]
    fn test_outcome_200_with_body_is_ok() {
        let outcome = outcome_from_response(200, Some(health(12.5, 45.2)));
        assert_eq!(outcome, ApiOutcome::Ok(health(12.5, 45.2)));
    }

    #[test]
    fn test_outcome_200_without_body_is_server_error() {
        let outcome = outcome_from_response(200, None);
        assert_eq!(outcome, ApiOutcome::ServerError);
    }

    #[test]
    fn test_outcome_503_is_service_unavailable() {
        let outcome = outcome_from_response(503, None);
        assert_eq!(outcome, ApiOutcome::ServiceUnavailable);
    }

    #[test]
    fn test_outcome_other_status_is_server_error() {
        let outcome = outcome_from_response(500, Some(health(1.0, 2.0)));
        assert_eq!(outcome, ApiOutcome::ServerError);
    }

    #[test]
    fn test_format_percent() {
        assert_eq!(format_percent(3.46), "3,5%");
        assert_eq!(format_percent(0.0), "0,0%");
        assert_eq!(format_percent(100.0), "100,0%");
    }

    #[test]
    fn test_elapsed_seconds_never_negative() {
        // Normal case
        assert_eq!(elapsed_seconds(1000, 2000), 1000);
        // Time going backwards - should never be negative
        assert_eq!(elapsed_seconds(2000, 1000), 0);
        // Same time
        assert_eq!(elapsed_seconds(1000, 1000), 0);
    }
}

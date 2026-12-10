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

/// What the top bar says about the connection.
#[derive(Debug, Clone, PartialEq)]
pub struct StatusLine {
    /// "Ao vivo", "Pausado", "Conectando…" or "Sem conexão"
    pub text: &'static str,
    /// "status", "status is-paused" or "status is-stale": the CSS colors the dot by it
    pub class: &'static str,
    /// Seconds since the last reading, shown as "· há N s"; None when there is no reading
    pub since: Option<i64>,
}

pub fn status_line(state: &PanelState, paused: bool, now_seconds: i64) -> StatusLine {
    // paused wins over any state
    if paused {
        match state {
            PanelState::Ready(v) | PanelState::Stale(v) => StatusLine {
                text: "Pausado",
                class: "status is-paused",
                since: Some(elapsed_seconds(v.fetched_at, now_seconds)),
            },
            _ => StatusLine {
                text: "Pausado",
                class: "status is-paused",
                since: None,
            },
        }
    } else {
        match state {
            PanelState::Loading => StatusLine {
                text: "Conectando…",
                class: "status",
                since: None,
            },
            PanelState::Ready(v) => StatusLine {
                text: "Ao vivo",
                class: "status",
                since: Some(elapsed_seconds(v.fetched_at, now_seconds)),
            },
            PanelState::Stale(v) => StatusLine {
                text: "Sem conexão",
                class: "status is-stale",
                since: Some(elapsed_seconds(v.fetched_at, now_seconds)),
            },
            PanelState::Unavailable => StatusLine {
                text: "Sem conexão",
                class: "status is-stale",
                since: None,
            },
        }
    }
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

    #[test]
    fn test_status_line_follows_state() {
        // fetched_at = 1000, now = 1030 => elapsed = 30
        let ready = PanelState::Ready(HealthView {
            cpu_percent: 10.0,
            memory_percent: 20.0,
            fetched_at: 1000,
        });
        let stale = PanelState::Stale(HealthView {
            cpu_percent: 10.0,
            memory_percent: 20.0,
            fetched_at: 1000,
        });
        let loading = PanelState::Loading;
        let unavailable = PanelState::Unavailable;

        // Ready, not paused
        let s = status_line(&ready, false, 1030);
        assert_eq!(s.text, "Ao vivo");
        assert_eq!(s.class, "status");
        assert_eq!(s.since, Some(30));

        // Stale, not paused
        let s = status_line(&stale, false, 1030);
        assert_eq!(s.text, "Sem conexão");
        assert_eq!(s.class, "status is-stale");
        assert_eq!(s.since, Some(30));

        // Loading, not paused
        let s = status_line(&loading, false, 1030);
        assert_eq!(s.text, "Conectando…");
        assert_eq!(s.class, "status");
        assert_eq!(s.since, None);

        // Unavailable, not paused
        let s = status_line(&unavailable, false, 1030);
        assert_eq!(s.text, "Sem conexão");
        assert_eq!(s.class, "status is-stale");
        assert_eq!(s.since, None);
    }

    #[test]
    fn test_status_line_pause_wins() {
        // fetched_at = 1000, now = 1030 => elapsed = 30
        let ready = PanelState::Ready(HealthView {
            cpu_percent: 10.0,
            memory_percent: 20.0,
            fetched_at: 1000,
        });
        let loading = PanelState::Loading;

        // Ready, paused
        let s = status_line(&ready, true, 1030);
        assert_eq!(s.text, "Pausado");
        assert_eq!(s.class, "status is-paused");
        assert_eq!(s.since, Some(30));

        // Loading, paused
        let s = status_line(&loading, true, 1030);
        assert_eq!(s.text, "Pausado");
        assert_eq!(s.class, "status is-paused");
        assert_eq!(s.since, None);
    }
}

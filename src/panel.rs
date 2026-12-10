//! Frontend UI state and pure state transition logic.
//! No network, no browser APIs.

use std::collections::VecDeque;

use crate::types::HealthResponse;

/// Samples kept for the CPU chart: 5 minutes at one every 5 seconds.
pub const HISTORY_LEN: usize = 60;
/// Samples in the last minute, for the "CPU alta" rule.
const LAST_MINUTE: usize = 12;
/// Seconds between two samples.
const SAMPLE_SECONDS: u32 = 5;
/// CPU above this, in half of the last minute, is "CPU alta".
pub const HIGH_CPU: f32 = 80.0;
/// Memory above this is "Memória alta".
pub const HIGH_MEMORY: f32 = 85.0;
/// A change smaller than this, in points, reads as "estável".
const STEADY_POINTS: f32 = 3.0;
/// The CPU chart is drawn in a 600 by 200 box, stretched by the CSS.
pub const CHART_WIDTH: f32 = 600.0;
pub const CHART_HEIGHT: f32 = 200.0;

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

/// The last good reading and when it arrived, in seconds since the Unix epoch.
#[derive(Debug, Clone, PartialEq)]
pub struct HealthView {
    pub health: HealthResponse,
    pub fetched_at: i64,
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
            health,
            fetched_at: now_seconds,
        }),
        ApiOutcome::ServiceUnavailable => PanelState::Loading,
        ApiOutcome::ServerError => match current {
            PanelState::Ready(v) | PanelState::Stale(v) => PanelState::Stale(v),
            _ => PanelState::Unavailable,
        },
    }
}

/// Format a number with one decimal and a comma, as "3,5"
pub fn format_number(value: f32) -> String {
    format!("{value:.1}").replace('.', ",")
}

/// Format a percentage value as "3,5%"
pub fn format_percent(value: f32) -> String {
    format!("{}%", format_number(value))
}

/// "Ligado há" text from whole days up: the panel never shows the exact uptime.
pub fn uptime_text(days: u32) -> String {
    match days {
        0 => "menos de 1 dia".to_string(),
        1 => "mais de 1 dia".to_string(),
        n => format!("mais de {n} dias"),
    }
}

/// Memory neither used nor kept as cache, never negative.
pub fn memory_free_percent(health: &HealthResponse) -> f32 {
    (100.0 - health.memory_percent - health.memory_cache_percent).max(0.0)
}

/// Heat map shade from 0 to 10: the CSS has one class per shade, so no inline style is needed.
pub fn heat_level(percent: f32) -> u8 {
    (percent.clamp(0.0, 100.0) / 10.0).round() as u8
}

/// Where the CPU went over the 5 minutes on the chart.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Trend {
    Steady,
    Up(f32),
    Down(f32),
}

impl Trend {
    /// Sprite icon for the trend chip.
    pub fn icon(self) -> &'static str {
        match self {
            Trend::Steady => "minus",
            Trend::Up(_) => "trending-up",
            Trend::Down(_) => "trending-down",
        }
    }

    /// Text for the trend chip: "estável", "subiu 4,2 pontos" or "caiu 4,2 pontos".
    pub fn text(self) -> String {
        match self {
            Trend::Steady => "estável".to_string(),
            Trend::Up(points) => format!("subiu {} pontos", format_number(points)),
            Trend::Down(points) => format!("caiu {} pontos", format_number(points)),
        }
    }
}

/// The CPU readings seen since the page opened, oldest first, at most HISTORY_LEN.
/// It lives only in the browser: reloading the page starts it again.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CpuHistory {
    samples: VecDeque<f32>,
}

impl CpuHistory {
    /// Adds the newest reading and drops the oldest one past HISTORY_LEN.
    pub fn push(&mut self, cpu_percent: f32) {
        if self.samples.len() == HISTORY_LEN {
            self.samples.pop_front();
        }
        self.samples.push_back(cpu_percent);
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn peak(&self) -> Option<f32> {
        self.samples.iter().copied().reduce(f32::max)
    }

    pub fn low(&self) -> Option<f32> {
        self.samples.iter().copied().reduce(f32::min)
    }

    pub fn average(&self) -> Option<f32> {
        (!self.is_empty()).then(|| self.samples.iter().sum::<f32>() / self.samples.len() as f32)
    }

    /// Change from the oldest to the newest sample.
    pub fn trend(&self) -> Trend {
        let (Some(first), Some(last)) = (self.samples.front(), self.samples.back()) else {
            return Trend::Steady;
        };
        let delta = last - first;
        if delta.abs() < STEADY_POINTS {
            Trend::Steady
        } else if delta > 0.0 {
            Trend::Up(delta)
        } else {
            Trend::Down(-delta)
        }
    }

    /// Seconds above HIGH_CPU in the last minute.
    pub fn high_seconds(&self) -> u32 {
        let high = self
            .samples
            .iter()
            .rev()
            .take(LAST_MINUTE)
            .filter(|cpu| **cpu > HIGH_CPU);
        high.count() as u32 * SAMPLE_SECONDS
    }

    /// SVG paths for the chart box: the line and the area under it.
    /// The newest sample sits on the right edge, so the line grows from the right as samples arrive.
    pub fn chart_paths(&self) -> (String, String) {
        if self.samples.is_empty() {
            return (String::new(), String::new());
        }
        let step = CHART_WIDTH / (HISTORY_LEN - 1) as f32;
        let offset = HISTORY_LEN - self.samples.len();
        let points: Vec<(f32, f32)> = self
            .samples
            .iter()
            .enumerate()
            .map(|(i, cpu)| {
                let x = (offset + i) as f32 * step;
                let y = CHART_HEIGHT - cpu.clamp(0.0, 100.0) / 100.0 * CHART_HEIGHT;
                (x, y)
            })
            .collect();
        let line = points
            .iter()
            .enumerate()
            .map(|(i, (x, y))| format!("{}{x:.1} {y:.1}", if i == 0 { "M" } else { "L" }))
            .collect::<Vec<_>>()
            .join(" ");
        let first_x = points[0].0;
        let last_x = points[points.len() - 1].0;
        let area =
            format!("{line} L {last_x:.1} {CHART_HEIGHT:.1} L {first_x:.1} {CHART_HEIGHT:.1} Z");
        (line, area)
    }
}

/// The one sentence on top of the cards, in this order of priority.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Summary {
    Connecting,
    /// No answer from the server; `since` is the age of the values on screen, if any
    Offline {
        since: Option<i64>,
    },
    CpuHigh {
        seconds: u32,
    },
    MemoryHigh,
    Calm,
}

impl Summary {
    /// CSS class next to "summary": "ok", "warn" or "bad".
    pub fn kind(self) -> &'static str {
        match self {
            Summary::Connecting | Summary::Calm => "ok",
            Summary::CpuHigh { .. } | Summary::MemoryHigh => "warn",
            Summary::Offline { .. } => "bad",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Summary::Connecting => "activity",
            Summary::Offline { .. } => "wifi-off",
            Summary::CpuHigh { .. } | Summary::MemoryHigh => "triangle-alert",
            Summary::Calm => "circle-check",
        }
    }

    /// The bold start of the sentence.
    pub fn title(self) -> &'static str {
        match self {
            Summary::Connecting => "Conectando ao servidor.",
            Summary::Offline { .. } => "Sem conexão com o servidor.",
            Summary::CpuHigh { .. } => "CPU alta.",
            Summary::MemoryHigh => "Memória alta.",
            Summary::Calm => "Tudo tranquilo.",
        }
    }

    /// The rest of the sentence.
    pub fn detail(self) -> String {
        match self {
            Summary::Connecting => String::new(),
            Summary::Offline {
                since: Some(seconds),
            } => {
                format!("Mostrando os últimos valores, de {seconds} s atrás. Tentando de novo.")
            }
            Summary::Offline { since: None } => "Tentando de novo.".to_string(),
            Summary::CpuHigh { seconds } => {
                format!("Acima de 80% em {seconds} dos últimos 60 segundos.")
            }
            Summary::MemoryHigh => "Acima de 85%.".to_string(),
            Summary::Calm => "CPU e memória dentro do normal.".to_string(),
        }
    }
}

/// Picks the summary: no connection first, then high CPU in half of the last minute, then high memory.
pub fn summary(state: &PanelState, history: &CpuHistory, now_seconds: i64) -> Summary {
    match state {
        PanelState::Loading => Summary::Connecting,
        PanelState::Unavailable => Summary::Offline { since: None },
        PanelState::Stale(view) => Summary::Offline {
            since: Some(elapsed_seconds(view.fetched_at, now_seconds)),
        },
        PanelState::Ready(view) => {
            let seconds = history.high_seconds();
            if seconds >= LAST_MINUTE as u32 * SAMPLE_SECONDS / 2 {
                Summary::CpuHigh { seconds }
            } else if view.health.memory_percent > HIGH_MEMORY {
                Summary::MemoryHigh
            } else {
                Summary::Calm
            }
        }
    }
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
            health: health(cpu, mem),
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
                assert!((v.health.cpu_percent - 12.5).abs() < f32::EPSILON);
                assert!((v.health.memory_percent - 45.2).abs() < f32::EPSILON);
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
                assert!((v.health.cpu_percent - 10.0).abs() < f32::EPSILON);
                assert!((v.health.memory_percent - 20.0).abs() < f32::EPSILON);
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
                assert!((v.health.cpu_percent - 10.0).abs() < f32::EPSILON);
                assert!((v.health.memory_percent - 20.0).abs() < f32::EPSILON);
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
        let ready = PanelState::Ready(view(10.0, 20.0, 1000));
        let stale = PanelState::Stale(view(10.0, 20.0, 1000));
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
        let ready = PanelState::Ready(view(10.0, 20.0, 1000));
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

    fn history(samples: &[f32]) -> CpuHistory {
        let mut history = CpuHistory::default();
        for cpu in samples {
            history.push(*cpu);
        }
        history
    }

    #[test]
    fn test_history_keeps_the_last_five_minutes() {
        let history = history(&(0..70).map(|i| i as f32).collect::<Vec<_>>());
        assert_eq!(history.len(), HISTORY_LEN);
        assert_eq!(history.low(), Some(10.0));
        assert_eq!(history.peak(), Some(69.0));
        assert_eq!(history.average(), Some(39.5));
    }

    #[test]
    fn test_empty_history_has_no_numbers() {
        let history = CpuHistory::default();
        assert_eq!(history.peak(), None);
        assert_eq!(history.average(), None);
        assert_eq!(history.trend(), Trend::Steady);
        assert_eq!(history.chart_paths(), (String::new(), String::new()));
    }

    #[test]
    fn test_trend_ignores_small_changes() {
        assert_eq!(history(&[20.0, 22.9]).trend(), Trend::Steady);
        assert_eq!(history(&[20.0, 24.5]).trend(), Trend::Up(4.5));
        assert_eq!(history(&[20.0, 15.0]).trend(), Trend::Down(5.0));
        assert_eq!(Trend::Up(4.5).text(), "subiu 4,5 pontos");
        assert_eq!(Trend::Down(5.0).icon(), "trending-down");
    }

    #[test]
    fn test_high_seconds_counts_only_the_last_minute() {
        let mut samples = vec![95.0; 20];
        samples.extend([
            81.0, 79.0, 80.0, 90.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 10.0,
        ]);
        // Last 12 samples: only 81 and 90 are above 80.
        assert_eq!(history(&samples).high_seconds(), 10);
    }

    #[test]
    fn test_chart_grows_from_the_right() {
        let (line, area) = history(&[0.0, 50.0, 100.0]).chart_paths();
        // 60 slots across 600 units: the 3 samples sit in the last 3 slots.
        assert_eq!(line, "M579.7 200.0 L589.8 100.0 L600.0 0.0");
        assert_eq!(area, format!("{line} L 600.0 200.0 L 579.7 200.0 Z"));
    }

    #[test]
    fn test_summary_priority() {
        let calm = history(&[30.0; 12]);
        let busy = history(&[85.0; 6]);
        assert_eq!(
            summary(&PanelState::Loading, &calm, 1030),
            Summary::Connecting
        );
        assert_eq!(
            summary(&PanelState::Unavailable, &busy, 1030),
            Summary::Offline { since: None }
        );
        assert_eq!(
            summary(&PanelState::Stale(view(90.0, 90.0, 1000)), &busy, 1030),
            Summary::Offline { since: Some(30) }
        );
        assert_eq!(
            summary(&PanelState::Ready(view(85.0, 90.0, 1000)), &busy, 1030),
            Summary::CpuHigh { seconds: 30 }
        );
        assert_eq!(
            summary(&PanelState::Ready(view(30.0, 85.1, 1000)), &calm, 1030),
            Summary::MemoryHigh
        );
        assert_eq!(
            summary(&PanelState::Ready(view(30.0, 85.0, 1000)), &calm, 1030),
            Summary::Calm
        );
    }

    #[test]
    fn test_summary_texts() {
        assert_eq!(
            Summary::Offline { since: Some(35) }.detail(),
            "Mostrando os últimos valores, de 35 s atrás. Tentando de novo."
        );
        assert_eq!(
            Summary::CpuHigh { seconds: 45 }.detail(),
            "Acima de 80% em 45 dos últimos 60 segundos."
        );
        assert_eq!(Summary::MemoryHigh.kind(), "warn");
        assert_eq!(Summary::Offline { since: None }.icon(), "wifi-off");
    }

    #[test]
    fn test_small_formatters() {
        assert_eq!(uptime_text(0), "menos de 1 dia");
        assert_eq!(uptime_text(1), "mais de 1 dia");
        assert_eq!(uptime_text(12), "mais de 12 dias");
        assert_eq!(heat_level(-3.0), 0);
        assert_eq!(heat_level(44.9), 4);
        assert_eq!(heat_level(45.0), 5);
        assert_eq!(heat_level(140.0), 10);
        let health = HealthResponse {
            memory_percent: 40.0,
            memory_cache_percent: 70.0,
            ..Default::default()
        };
        assert_eq!(memory_free_percent(&health), 0.0);
    }
}

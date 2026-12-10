//! Polling logic for the hydrate build.
//! Only compiled with the `hydrate` feature.

use std::time::Duration;

use gloo_net::http::Request;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::panel::{ApiOutcome, CpuHistory, PanelState, next_panel_state, outcome_from_response};
use crate::types::HealthResponse;

/// Current time in seconds since Unix epoch.
fn current_seconds() -> i64 {
    (js_sys::Date::now() / 1000.0) as i64
}

/// Fetch health from the API and convert to ApiOutcome.
async fn fetch_outcome() -> ApiOutcome {
    let response = match Request::get("/api/health").send().await {
        Ok(resp) => resp,
        Err(_) => return ApiOutcome::ServerError,
    };

    let status = response.status();
    let body = if status == 200 {
        response.json::<HealthResponse>().await.ok()
    } else {
        None
    };

    outcome_from_response(status, body)
}

/// Start polling the API every 5 seconds and update the panel state.
/// Also updates `now_seconds` every 1 second for the elapsed display.
/// Skips requests while the panel is paused or the tab is hidden.
/// Each good reading also goes into `history`, for the CPU chart.
pub fn start_polling(
    state: RwSignal<PanelState>,
    now_seconds: RwSignal<i64>,
    paused: RwSignal<bool>,
    history: RwSignal<CpuHistory>,
) {
    // Number of the last request sent and of the last response applied.
    let sent_counter = StoredValue::new(0u32);
    let applied_counter = StoredValue::new(0u32);

    let poll_once = move || {
        let this_sent = sent_counter.get_value() + 1;
        sent_counter.set_value(this_sent);

        spawn_local(async move {
            let outcome = fetch_outcome().await;

            // Ignore responses that arrived out of order.
            if this_sent < applied_counter.get_value() {
                return;
            }
            applied_counter.set_value(this_sent);

            let now = current_seconds();
            now_seconds.set(now);

            // Only good readings go into the 5-minute chart.
            if let ApiOutcome::Ok(health) = &outcome {
                history.update(|h| h.push(health.cpu_percent));
            }

            let current = state.get_untracked();
            let next = next_panel_state(current, outcome, now);
            state.set(next);
        });
    };

    // Skip the request while paused or while nobody is looking at the tab.
    let poll_if_watched = move || {
        if paused.get_untracked() || document().hidden() {
            return;
        }
        poll_once();
    };

    // Ask right away, and again each time the person resumes.
    Effect::new(move |_| {
        if !paused.get() {
            poll_if_watched();
        }
    });
    set_interval(poll_if_watched, Duration::from_secs(5));

    // Ask as soon as the tab is visible again.
    let _ = window_event_listener_untyped("visibilitychange", move |_| poll_if_watched());

    // Keep "atualizado há X s" ticking once per second, but freeze when paused.
    let tick = move || {
        if paused.get_untracked() {
            return;
        }
        now_seconds.set(current_seconds());
    };
    set_interval(tick, Duration::from_secs(1));
}

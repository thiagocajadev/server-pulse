//! Frontend components — pure view layer.
//! Receives ready state and renders. No network, no timer, no browser APIs.
//! Compiles with both `ssr` and `hydrate` features.

use crate::panel::{PanelState, format_percent, status_line};
use crate::theme::Theme;
#[cfg(feature = "ssr")]
use leptos::config::LeptosOptions;
#[cfg(feature = "ssr")]
use leptos::hydration::HydrationScripts;
use leptos::prelude::*;

const ICON_SPRITE: &str = include_str!("icons.svg");

/// Root component — holds page state and renders PanelView.
#[component]
pub fn App() -> impl IntoView {
    let state = RwSignal::new(PanelState::Loading);
    let now_seconds = RwSignal::new(0i64);
    let paused = RwSignal::new(false);
    #[cfg(feature = "hydrate")]
    let history = RwSignal::new(crate::panel::CpuHistory::default());

    #[cfg(feature = "hydrate")]
    Effect::new(move |_| crate::poll::start_polling(state, now_seconds, paused, history));

    view! {
        <svg width="0" height="0" style="position:absolute" aria-hidden="true" inner_html=ICON_SPRITE></svg>
        <PanelView state=state now_seconds=now_seconds paused=paused />
    }
}

/// Full HTML document shell for SSR.
#[cfg(feature = "ssr")]
pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="pt-BR">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <title>"Server Pulse"</title>
                <script inner_html=crate::theme::EARLY_SCRIPT></script>
                <link rel="stylesheet" href="/pkg/server-pulse.css"/>
                <HydrationScripts options/>
            </head>
            <body>
                <App/>
            </body>
        </html>
    }
}

/// A reading for a single metric (CPU or Memory).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reading {
    /// Initial load, no value yet
    Loading,
    /// Got a value
    Value(f32),
    /// Had a value, now it's gone (error)
    Missing,
}

/// One icon from the sprite, drawn in the current text color.
#[component]
pub fn Icon(name: &'static str) -> impl IntoView {
    view! { <svg class="icon" aria-hidden="true"><use href=format!("#i-{name}") /></svg> }
}

/// The theme button and its menu with the four themes.
#[component]
pub fn ThemeMenu() -> impl IntoView {
    let theme = RwSignal::new(Theme::Auto);
    let open = RwSignal::new(false);
    let button_ref = NodeRef::<leptos::html::Button>::new();
    // Closes the menu and gives the focus back to the theme button.
    let close = move || {
        open.set(false);
        if let Some(button) = button_ref.get() {
            let _ = button.focus();
        }
    };

    // why: the server can't know the saved theme; after hydration, show the one the early script applied
    #[cfg(feature = "hydrate")]
    Effect::new(move |_| theme.set(crate::theme::current()));

    // why: a click anywhere outside the menu closes it, as in any menu
    #[cfg(feature = "hydrate")]
    {
        use leptos::wasm_bindgen::JsCast;
        let _ = window_event_listener(leptos::ev::click, move |e| {
            let inside = e
                .target()
                .and_then(|target| target.dyn_into::<leptos::web_sys::Element>().ok())
                .and_then(|element| element.closest(".theme").ok().flatten())
                .is_some();
            if !inside {
                open.set(false);
            }
        });
    }

    view! {
        <div class="theme" on:keydown=move |e| {
            if e.key() == "Escape" && open.get_untracked() {
                e.prevent_default();
                close();
            }
        }>
            <button class="iconbtn" id="theme-btn" type="button"
                aria-haspopup="menu" aria-controls="theme-menu"
                aria-expanded=move || open.get().to_string()
                aria-label="Tema" title="Tema"
                node_ref=button_ref
                on:click=move |_| {
                    let opening = !open.get_untracked();
                    open.set(opening);
                    if opening {
                        // why: the menu shows on the next frame; focus the checked theme once it is visible
                        request_animation_frame(crate::theme::focus_checked_item);
                    }
                }>
                <svg class="icon" aria-hidden="true"><use href=move || format!("#i-{}", theme.get().icon()) /></svg>
            </button>
            <div class="menu" id="theme-menu" role="menu" aria-label="Tema" hidden=move || !open.get()
                on:keydown=move |e| match e.key().as_str() {
                    "ArrowDown" => {
                        e.prevent_default();
                        crate::theme::move_focus(true);
                    }
                    "ArrowUp" => {
                        e.prevent_default();
                        crate::theme::move_focus(false);
                    }
                    _ => {}
                }>
                {Theme::ALL.into_iter().map(|t| view! {
                    <button type="button" role="menuitemradio"
                        aria-checked=move || (theme.get() == t).to_string()
                        on:click=move |_| {
                            theme.set(t);
                            #[cfg(feature = "hydrate")]
                            crate::theme::apply(t);
                            close();
                        }>
                        <Icon name=t.icon() />
                        {t.label()}
                        <svg class="check" aria-hidden="true"><use href="#i-check" /></svg>
                    </button>
                }).collect_view()}
            </div>
        </div>
    }
}

/// A single metric card — CPU or Memory.
#[component]
pub fn MetricCard(
    /// Card title, e.g. "CPU"
    #[prop(into)]
    label: &'static str,
    /// Card subtitle, e.g. "uso do processador"
    #[prop(into)]
    sublabel: &'static str,
    /// Current reading for this metric
    reading: Reading,
) -> impl IntoView {
    view! {
        <article class="card" aria-label=format!("{} {}", label, sublabel)>
            <header class="card-header">
                <h2 class="card-label">{label}</h2>
                <p class="card-sublabel">{sublabel}</p>
            </header>
            <div class="card-body">
                <div class="metric-value">
                    {match reading {
                        Reading::Loading => view! { <div class="skeleton" aria-hidden="true"></div> }.into_any(),
                        Reading::Value(v) => view! { <span>{format_percent(v)}</span> }.into_any(),
                        Reading::Missing => view! { <span>"—"</span> }.into_any(),
                    }}
                </div>
                {match reading {
                    Reading::Value(v) => view! {
                        <div
                            class="progress-bar"
                            role="progressbar"
                            aria-valuenow=v
                            aria-valuemin="0"
                            aria-valuemax="100"
                            aria-label=format!("{} uso", label.to_lowercase())
                        >
                            <div class="progress-fill" style=format!("width: {}%;", v.clamp(0.0, 100.0))></div>
                        </div>
                    }.into_any(),
                    _ => ().into_any(),
                }}
            </div>
        </article>
    }
}

/// The complete panel view — the whole page.
#[component]
pub fn PanelView(
    /// Current panel state
    #[prop(into)]
    state: Signal<PanelState>,
    /// Current time in seconds for elapsed calculation
    #[prop(into)]
    now_seconds: Signal<i64>,
    /// True while the person paused the updates
    #[prop(optional)]
    paused: RwSignal<bool>,
) -> impl IntoView {
    // Extract readings for both metrics
    let readings = move || match state.get() {
        PanelState::Loading => (Reading::Loading, Reading::Loading),
        PanelState::Ready(v) | PanelState::Stale(v) => (
            Reading::Value(v.health.cpu_percent),
            Reading::Value(v.health.memory_percent),
        ),
        PanelState::Unavailable => (Reading::Missing, Reading::Missing),
    };

    // Single error banner for the whole page (not per card)
    let has_error =
        Memo::new(move |_| matches!(state.get(), PanelState::Stale(_) | PanelState::Unavailable));

    let status = move || status_line(&state.get(), paused.get(), now_seconds.get());

    view! {
        <main class="page">
            <header class="top">
                <h1 class="brand"><Icon name="activity" />"Server Pulse"</h1>
                <div class=move || status().class id="status">
                    <span class="dot" aria-hidden="true"></span>
                    <span id="status-text">{move || status().text}</span>
                    <span class="when">{move || status().since.map(|s| format!("· há {s} s")).unwrap_or_default()}</span>
                </div>
                <button class="iconbtn" id="pause" type="button"
                  aria-pressed=move || paused.get().to_string()
                  aria-label="Pausar atualização" title="Pausar atualização"
                  on:click=move |_| paused.update(|p| *p = !*p)>
                    <svg class="icon" aria-hidden="true"><use href=move || if paused.get() { "#i-play" } else { "#i-pause" } /></svg>
                </button>
                <ThemeMenu />
            </header>
            <section class="metric-grid" aria-label="Métricas do sistema">
                {move || {
                    let (cpu, memory) = readings();
                    view! {
                        <MetricCard label="CPU" sublabel="uso do processador" reading=cpu />
                        <MetricCard label="Memória" sublabel="uso da RAM" reading=memory />
                    }
                }}
            </section>
            {move || {
                has_error.get().then(|| {
                    view! {
                        <div class="error-banner" role="alert">
                            "Não foi possível atualizar as métricas"
                        </div>
                    }
                })
            }}
            <footer class="footer">
                <p>"Atualizado a cada 5 s"</p>
            </footer>
        </main>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::{HealthView, PanelState};
    use crate::types::HealthResponse;
    use leptos::prelude::{IntoView, Owner};

    fn render_component<F, T>(f: F) -> String
    where
        F: FnOnce() -> T,
        T: IntoView,
    {
        let owner = Owner::new();
        owner.with(|| {
            let view = f();
            view.into_view().to_html()
        })
    }

    #[test]
    fn test_loading_state() {
        let html = render_component(|| {
            view! {
                <PanelView
                    state=PanelState::Loading
                    now_seconds=1000
                />
            }
        });

        // Both cards show skeleton (count = 2)
        assert_eq!(
            html.matches("class=\"skeleton\"").count(),
            2,
            "should contain 2 skeletons"
        );

        // No progress bar fill (no value)
        assert!(
            !html.contains("progress-fill"),
            "should not contain progress-fill when loading"
        );

        // No alert banner
        assert!(
            !html.contains("role=\"alert\""),
            "should not contain alert when loading"
        );

        // No "· há"
        assert!(
            !html.contains("· há"),
            "should not contain elapsed when loading"
        );

        // Footer present
        assert!(
            html.contains("Atualizado a cada 5 s"),
            "should contain footer"
        );
    }

    #[test]
    fn test_ready_state() {
        let html = render_component(|| {
            let health = HealthView {
                health: HealthResponse {
                    cpu_percent: 3.46,
                    memory_percent: 45.2,
                    ..Default::default()
                },
                fetched_at: 1000,
            };
            view! {
                <PanelView
                    state=PanelState::Ready(health)
                    now_seconds=1004
                />
            }
        });

        // Formatted percentages with comma
        assert!(html.contains("3,5%"), "should contain 3,5% for CPU");
        assert!(html.contains("45,2%"), "should contain 45,2% for Memory");

        // Top bar
        assert!(html.contains("Ao vivo"), "should contain Ao vivo");
        assert!(
            html.contains("aria-pressed=\"false\""),
            "should contain aria-pressed=false"
        );
        assert!(html.contains("#i-pause"), "should contain pause icon");

        // Progress bar with width
        assert!(
            html.contains("width: 3.46%"),
            "should contain progress width for CPU"
        );
        assert!(
            html.contains("width: 45.2%"),
            "should contain progress width for Memory"
        );

        // ARIA attributes on progressbar
        assert!(
            html.contains("role=\"progressbar\""),
            "should contain progressbar role"
        );
        assert!(
            html.contains("aria-valuenow=\"3.46\""),
            "should contain aria-valuenow for CPU"
        );
        assert!(
            html.contains("aria-valuenow=\"45.2\""),
            "should contain aria-valuenow for Memory"
        );
        assert!(
            html.contains("aria-valuemin=\"0\""),
            "should contain aria-valuemin"
        );
        assert!(
            html.contains("aria-valuemax=\"100\""),
            "should contain aria-valuemax"
        );
        assert!(
            html.contains("aria-label=\"cpu uso\""),
            "should contain aria-label for CPU"
        );
        assert!(
            html.contains("aria-label=\"memória uso\""),
            "should contain aria-label for Memory"
        );

        // No alert banner (single one for the page)
        assert_eq!(
            html.matches("role=\"alert\"").count(),
            0,
            "should not contain alert when ready"
        );

        // No skeleton
        assert!(
            !html.contains("skeleton"),
            "should not contain skeleton when ready"
        );

        // Footer present
        assert!(
            html.contains("Atualizado a cada 5 s"),
            "should contain footer"
        );
    }

    #[test]
    fn test_stale_state() {
        let html = render_component(|| {
            let health = HealthView {
                health: HealthResponse {
                    cpu_percent: 10.0,
                    memory_percent: 20.0,
                    ..Default::default()
                },
                fetched_at: 500,
            };
            view! {
                <PanelView
                    state=PanelState::Stale(health)
                    now_seconds=1500
                />
            }
        });

        // Shows values (same as ready)
        assert!(html.contains("10,0%"), "should contain 10,0% for CPU");
        assert!(html.contains("20,0%"), "should contain 20,0% for Memory");

        // Top bar
        assert!(html.contains("Sem conexão"), "should contain Sem conexão");
        assert!(
            html.matches("· há 1000 s").count() == 1,
            "should contain elapsed 1000s once"
        );

        // Alert banner present (single one for the page)
        assert_eq!(
            html.matches("role=\"alert\"").count(),
            1,
            "should contain exactly 1 alert when stale"
        );
        assert!(
            html.contains("Não foi possível atualizar as métricas"),
            "should contain error message"
        );

        // Progress bars present
        assert!(
            html.contains("width: 10%"),
            "should contain progress width for CPU"
        );
        assert!(
            html.contains("width: 20%"),
            "should contain progress width for Memory"
        );

        // Footer present
        assert!(
            html.contains("Atualizado a cada 5 s"),
            "should contain footer"
        );
    }

    #[test]
    fn test_unavailable_state() {
        let html = render_component(|| {
            view! {
                <PanelView
                    state=PanelState::Unavailable
                    now_seconds=1000
                />
            }
        });

        // Shows "—" instead of numbers (count = 2, one per card)
        assert_eq!(html.matches(">—<").count(), 2, "should contain 2 em dashes");

        // No progress bar fill
        assert!(
            !html.contains("width: "),
            "should not contain progress width when unavailable"
        );

        // Alert banner present (single one for the page)
        assert_eq!(
            html.matches("role=\"alert\"").count(),
            1,
            "should contain exactly 1 alert when unavailable"
        );
        assert!(
            html.contains("Não foi possível atualizar as métricas"),
            "should contain error message"
        );

        // No "· há"
        assert!(
            !html.contains("· há"),
            "should not contain elapsed when unavailable"
        );

        // Footer present
        assert!(
            html.contains("Atualizado a cada 5 s"),
            "should contain footer"
        );
    }

    #[test]
    fn test_sprite_has_all_icons() {
        assert_eq!(ICON_SPRITE.matches("<symbol").count(), 30);
        assert!(ICON_SPRITE.contains("id=\"i-check\""));
    }

    #[test]
    fn test_theme_menu_starts_closed() {
        let html = render_component(|| {
            view! { <ThemeMenu /> }
        });

        // Button
        assert!(
            html.contains("id=\"theme-btn\""),
            "should contain theme-btn"
        );
        assert!(
            html.contains("aria-expanded=\"false\""),
            "should have aria-expanded=false"
        );

        // Menu
        assert!(html.contains("role=\"menu\""), "should contain role=menu");
        assert!(
            html.contains("Alto contraste"),
            "should contain Alto contraste"
        );
        assert!(html.contains("#i-monitor"), "should contain monitor icon");

        // 4 menuitemradio, 1 checked
        assert_eq!(
            html.matches("role=\"menuitemradio\"").count(),
            4,
            "should have 4 menuitemradio"
        );
        assert_eq!(
            html.matches("aria-checked=\"true\"").count(),
            1,
            "should have 1 checked"
        );
    }
}

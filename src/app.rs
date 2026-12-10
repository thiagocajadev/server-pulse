//! Frontend components — pure view layer.
//! Receives ready state and renders. No network, no timer, no browser APIs.
//! Compiles with both `ssr` and `hydrate` features.
//! No inline `style` attributes: sizes go in SVG attributes and shades in classes, so the CSP can forbid inline styles.

use crate::panel::{
    CpuHistory, PanelState, format_number, format_percent, heat_level, memory_free_percent,
    status_line, summary, uptime_text,
};
use crate::theme::Theme;
use crate::types::HealthResponse;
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
    let history = RwSignal::new(CpuHistory::default());

    #[cfg(feature = "hydrate")]
    Effect::new(move |_| crate::poll::start_polling(state, now_seconds, paused, history));

    view! {
        <svg class="sprite" width="0" height="0" aria-hidden="true" inner_html=ICON_SPRITE></svg>
        <PanelView state=state now_seconds=now_seconds paused=paused history=history />
    }
}

/// Full HTML document shell for SSR.
#[cfg(feature = "ssr")]
pub fn shell(options: LeptosOptions) -> impl IntoView {
    // why: the policy names this response's nonce, so it goes out per page, from here
    let nonce = leptos::nonce::use_nonce();
    if let (Some(nonce), Some(response)) = (&nonce, use_context::<leptos_axum::ResponseOptions>()) {
        let policy = crate::security::content_security_policy(&nonce.to_string());
        if let Ok(policy) = axum::http::HeaderValue::from_str(&policy) {
            // Report-Only first: the browser reports what it would block, and blocks nothing.
            response.insert_header(
                axum::http::header::CONTENT_SECURITY_POLICY_REPORT_ONLY,
                policy,
            );
        }
    }

    view! {
        <!DOCTYPE html>
        <html lang="pt-BR">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <title>"Server Pulse"</title>
                <script nonce=nonce inner_html=crate::theme::EARLY_SCRIPT></script>
                <link rel="stylesheet" href="/pkg/server-pulse.css"/>
                <HydrationScripts options/>
            </head>
            <body>
                <App/>
            </body>
        </html>
    }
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

/// The "Sobre" button and the dialog it opens: what the panel shows, what it never shows, and who made it.
#[component]
fn About() -> impl IntoView {
    let dialog = NodeRef::<leptos::html::Dialog>::new();

    view! {
        <button class="iconbtn" id="about-btn" type="button" aria-haspopup="dialog"
            aria-label="Sobre o painel" title="Sobre"
            on:click=move |_| {
                if let Some(dialog) = dialog.get() {
                    let _ = dialog.show_modal();
                }
            }>
            <Icon name="info" />
        </button>
        <dialog class="dialog" id="about" aria-labelledby="about-title" node_ref=dialog>
            <header>
                <h2 id="about-title"><Icon name="activity" />"Sobre o Server Pulse"</h2>
                <button class="iconbtn" type="button" aria-label="Fechar"
                    on:click=move |_| {
                        if let Some(dialog) = dialog.get() {
                            dialog.close();
                        }
                    }>
                    <Icon name="x" />
                </button>
            </header>
            <div class="body">
                <p class="lead">"Oi! Este é o pulso de um servidor de verdade, ao vivo. Fiz para mostrar como ele está, sem expor nada que identifique a máquina."</p>
                <ul class="facts">
                    <li><Icon name="refresh-cw" /><p><b>"Atualiza a cada 5 segundos."</b>" Quer olhar com calma? Aperte o pause lá em cima."</p></li>
                    <li><Icon name="chart-line" /><p><b>"Os gráficos começam quando você abre a página."</b>" Picos e médias ficam só no seu navegador, então recarregou, começa de novo. O mapa da última hora vem do servidor."</p></li>
                    <li><Icon name="shield-check" /><p><b>"Só números de uso."</b>" Nada de endereço, nome da máquina, processo, versão ou porta."</p></li>
                    <li><Icon name="palette" /><p><b>"Segue o tema do seu sistema."</b>" Prefere outro? Troque no botão de tema: claro, escuro ou alto contraste."</p></li>
                    <li><Icon name="bot" /><p><b>"Quem escreve o código são IAs."</b>" A Hermes fez o servidor e o começo da tela, em tarefas pequenas, e o Claude terminou e revisou. Eu aprovo cada mudança antes de ir ao ar."</p></li>
                </ul>
                <footer class="about-foot">
                    <a href="https://github.com/thiagocajadev/server-pulse" target="_blank" rel="noopener noreferrer">
                        <Icon name="code-xml" />"Ver o código no GitHub"<Icon name="external-link" />
                    </a>
                    <span>"Feito com Rust, Axum e Leptos "<svg class="icon heart" aria-hidden="true"><use href="#i-heart" /></svg></span>
                </footer>
            </div>
        </dialog>
    }
}

/// Minutes in the heat map: one square per minute of the last hour.
const HEAT_MINUTES: usize = 60;

/// A horizontal bar drawn as SVG, so its width needs no inline style.
#[component]
fn Bar(
    /// 0 to 100; values out of range are clamped
    #[prop(into)]
    percent: Signal<f32>,
    /// "fill-cpu" or "fill-load"
    fill: &'static str,
) -> impl IntoView {
    view! {
        <svg class=format!("bar {fill}") viewBox="0 0 100 8" preserveAspectRatio="none" aria-hidden="true">
            <rect height="8" width=move || format!("{:.1}", percent.get().clamp(0.0, 100.0)) />
        </svg>
    }
}

/// A labeled bar with its value, as in the cores and load cards.
#[component]
fn BarRow(
    #[prop(into)] label: String,
    #[prop(into)] percent: Signal<f32>,
    fill: &'static str,
) -> impl IntoView {
    view! {
        <div class="barrow">
            <span>{label}</span>
            <Bar percent=percent fill=fill />
            <span class="num">{move || format_percent(percent.get())}</span>
        </div>
    }
}

/// Card title row: icon, title and a short hint on the right.
#[component]
fn CardHead(icon: &'static str, title: &'static str, hint: &'static str) -> impl IntoView {
    view! {
        <div class="card-head">
            <Icon name=icon />
            <h2 class="label">{title}</h2>
            <span class="hint">{hint}</span>
        </div>
    }
}

/// CPU now, its trend, peak and average, and the 5-minute chart with the 80% line.
#[component]
fn CpuCard(
    #[prop(into)] health: Signal<HealthResponse>,
    #[prop(into)] history: Signal<CpuHistory>,
) -> impl IntoView {
    let paths = Memo::new(move |_| history.with(CpuHistory::chart_paths));
    let trend = move || history.with(CpuHistory::trend);
    let title = move || {
        let now = health.with(|h| h.cpu_percent);
        history.with(|h| match (h.low(), h.peak()) {
            (Some(low), Some(peak)) => format!(
                "Uso de CPU nos últimos 5 minutos: agora {}, entre {} e {}",
                format_percent(now),
                format_percent(low),
                format_percent(peak)
            ),
            _ => "Uso de CPU nos últimos 5 minutos".to_string(),
        })
    };

    view! {
        <article class="card cpu">
            <CardHead icon="cpu" title="CPU" hint="últimos 5 minutos" />
            <div class="big num needs-data">{move || format_number(health.with(|h| h.cpu_percent))}<small>"%"</small></div>
            <div class="skel skel-big"></div>
            <div class="cpu-line needs-data">
                <span class="trend">
                    <svg class="icon" aria-hidden="true"><use href=move || format!("#i-{}", trend().icon()) /></svg>
                    <span>{move || trend().text()}</span>
                </span>
                <span>"pico "<b class="num">{move || history.with(CpuHistory::peak).map(format_percent).unwrap_or_default()}</b></span>
                <span>"média "<b class="num">{move || history.with(CpuHistory::average).map(format_percent).unwrap_or_default()}</b></span>
            </div>
            <div class="chart">
                <div class="y-labels" aria-hidden="true">
                    <span class="y100">"100%"</span>
                    <span class="y80">"80%"</span>
                    <span class="y50">"50%"</span>
                    <span class="y0">"0%"</span>
                </div>
                <div class="plot">
                    <svg viewBox="0 0 600 200" preserveAspectRatio="none" role="img" aria-labelledby="cpu-title">
                        <title id="cpu-title">{title}</title>
                        <defs>
                            <linearGradient id="fill" x1="0" y1="0" x2="0" y2="1">
                                <stop offset="0" stop-color="var(--cpu)" stop-opacity=".34" />
                                <stop offset="1" stop-color="var(--cpu)" stop-opacity="0" />
                            </linearGradient>
                        </defs>
                        <line class="gridline" x1="0" y1="0" x2="600" y2="0" />
                        <line class="gridline" x1="0" y1="100" x2="600" y2="100" />
                        <line class="gridline" x1="0" y1="200" x2="600" y2="200" />
                        // the 80% line: 200 - 80% of 200
                        <line class="limit" x1="0" y1="40" x2="600" y2="40" />
                        <path class="needs-data" fill="url(#fill)" d=move || paths.get().1 />
                        <path class="line needs-data" d=move || paths.get().0 />
                    </svg>
                </div>
            </div>
            <div class="x-labels" aria-hidden="true"><span>"5 min atrás"</span><span>"agora"</span></div>
        </article>
    }
}

/// Memory in use as a ring, and used, cache and free as a stacked bar with a legend.
#[component]
fn MemoryCard(#[prop(into)] health: Signal<HealthResponse>) -> impl IntoView {
    let used = move || health.with(|h| h.memory_percent.clamp(0.0, 100.0));
    let cache = move || health.with(|h| h.memory_cache_percent.clamp(0.0, 100.0));
    let free = move || health.with(memory_free_percent);

    view! {
        <article class="card memory">
            <CardHead icon="memory-stick" title="Memória" hint="em % do total" />
            <div class="ring">
                <svg viewBox="0 0 120 120" aria-hidden="true">
                    <circle class="track" cx="60" cy="60" r="50" stroke-width="11" pathLength="100" />
                    <circle class="arc needs-data" cx="60" cy="60" r="50" stroke-width="11" pathLength="100"
                        stroke-dasharray=move || format!("{:.1} 100", used()) />
                </svg>
                <div class="ring-text">
                    <div class="v num needs-data">{move || format_number(used())}<small>"%"</small></div>
                    <div class="sub">"em uso"</div>
                </div>
            </div>
            <svg class="stack needs-data" viewBox="0 0 100 10" preserveAspectRatio="none" role="img"
                aria-label=move || format!(
                    "Memória: {} em uso, {} em cache, o resto livre",
                    format_percent(used()),
                    format_percent(cache())
                )>
                <rect class="used" height="10" width=move || format!("{:.1}", used()) />
                <rect class="cache" height="10" x=move || format!("{:.1}", used())
                    width=move || format!("{:.1}", cache().min(100.0 - used())) />
            </svg>
            <div class="legend needs-data">
                <span><span><i class="sw-used"></i>"em uso"</span><b class="num">{move || format_percent(used())}</b></span>
                <span><span><i class="sw-cache"></i>"cache"</span><b class="num">{move || format_percent(cache())}</b></span>
                <span><span><i class="sw-free"></i>"livre"</span><b class="num">{move || format_percent(free())}</b></span>
            </div>
        </article>
    }
}

/// One bar per core, and the CPU the cloud took (steal).
#[component]
fn CoresCard(#[prop(into)] health: Signal<HealthResponse>) -> impl IntoView {
    view! {
        <article class="card">
            <CardHead icon="layers" title="Por núcleo" hint="agora" />
            <div class="bars needs-data">
                {move || {
                    health
                        .with(|h| h.cpu_cores_percent.clone())
                        .into_iter()
                        .enumerate()
                        .map(|(i, core)| view! { <BarRow label=format!("Núcleo {}", i + 1) percent=core fill="fill-cpu" /> })
                        .collect_view()
                }}
            </div>
            <div class="card-foot needs-data">
                <span>"Usada pela nuvem"</span>
                <b class="num">{move || format_percent(health.with(|h| h.cpu_steal_percent))}</b>
            </div>
        </article>
    }
}

/// Load average for 1, 5 and 15 minutes, as % of the cores. It can pass 100%; the bar stops there.
#[component]
fn LoadCard(#[prop(into)] health: Signal<HealthResponse>) -> impl IntoView {
    let m1 = Signal::derive(move || health.with(|h| h.load_percent.m1));
    let m5 = Signal::derive(move || health.with(|h| h.load_percent.m5));
    let m15 = Signal::derive(move || health.with(|h| h.load_percent.m15));

    view! {
        <article class="card">
            <CardHead icon="gauge" title="Carga média" hint="em % dos núcleos" />
            <div class="bars needs-data">
                <BarRow label="1 min" percent=m1 fill="fill-load" />
                <BarRow label="5 min" percent=m5 fill="fill-load" />
                <BarRow label="15 min" percent=m15 fill="fill-load" />
            </div>
        </article>
    }
}

/// Disk use as a small ring, and how long the server has been up, in whole days.
#[component]
fn DiskCard(#[prop(into)] health: Signal<HealthResponse>) -> impl IntoView {
    let disk = move || health.with(|h| h.disk_percent.clamp(0.0, 100.0));

    view! {
        <article class="card">
            <CardHead icon="hard-drive" title="Disco" hint="em % do total" />
            <div class="disk-row needs-data">
                <svg class="mini-ring" viewBox="0 0 120 120" aria-hidden="true">
                    <circle class="track" cx="60" cy="60" r="48" stroke-width="15" pathLength="100" />
                    <circle class="arc" cx="60" cy="60" r="48" stroke-width="15" pathLength="100"
                        stroke-dasharray=move || format!("{:.1} 100", disk()) />
                </svg>
                <div>
                    <div class="mid num">{move || format_number(disk())}<small>"%"</small></div>
                    <div class="sub">"usado"</div>
                </div>
            </div>
            <div class="card-foot needs-data">
                <span class="foot-label"><Icon name="clock" />"Ligado há"</span>
                <b class="num">{move || uptime_text(health.with(|h| h.uptime_days))}</b>
            </div>
        </article>
    }
}

/// The CPU average of each minute in the last hour, from the server. Missing minutes show as empty squares.
#[component]
fn HeatCard(#[prop(into)] health: Signal<HealthResponse>) -> impl IntoView {
    let cells = move || {
        health.with(|h| {
            let start = h.cpu_minutes.len().saturating_sub(HEAT_MINUTES);
            let minutes = &h.cpu_minutes[start..];
            let missing = HEAT_MINUTES - minutes.len();
            let empty = (0..missing).map(|slot| {
                view! { <span class="none" title=format!("{} min atrás: sem leitura", HEAT_MINUTES - slot)></span> }
                    .into_any()
            });
            let filled = minutes.iter().enumerate().map(|(i, cpu)| {
                let minutes_ago = HEAT_MINUTES - missing - i;
                view! {
                    <span class=format!("h{}", heat_level(*cpu))
                        title=format!("{minutes_ago} min atrás: {}", format_percent(*cpu))></span>
                }
                .into_any()
            });
            empty.chain(filled).collect_view()
        })
    };

    view! {
        <article class="card heat">
            <CardHead icon="activity" title="CPU na última hora" hint="um quadrado por minuto" />
            <div class="heatgrid needs-data" role="img"
                aria-label="Mapa de calor do uso de CPU, um quadrado por minuto na última hora">
                {cells}
            </div>
            <div class="heatscale">
                <span class="from">"60 min atrás"</span>
                <span class="scale">"0%"<span class="ramp"></span>"100%"</span>
                <span>"agora"</span>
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
    /// CPU readings since the page opened
    #[prop(optional)]
    history: RwSignal<CpuHistory>,
) -> impl IntoView {
    let status = move || status_line(&state.get(), paused.get(), now_seconds.get());
    let page_summary = move || history.with(|h| summary(&state.get(), h));
    // With no reading yet, the cards keep their place and show placeholders.
    let has_data = move || matches!(state.get(), PanelState::Ready(_) | PanelState::Stale(_));
    let health = Memo::new(move |_| match state.get() {
        PanelState::Ready(view) | PanelState::Stale(view) => view.health,
        PanelState::Loading | PanelState::Unavailable => HealthResponse::default(),
    });

    view! {
        <main class=move || if has_data() { "page" } else { "page is-loading" }>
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
                <About />
            </header>

            <p class=move || format!("summary {}", page_summary().kind()) role="status">
                <svg class="icon" aria-hidden="true"><use href=move || format!("#i-{}", page_summary().icon()) /></svg>
                <span><b>{move || page_summary().title()}</b>" "{move || page_summary().detail()}</span>
            </p>

            <section class="board" aria-label="Uso do servidor">
                <CpuCard health=health history=history />
                <MemoryCard health=health />
                <CoresCard health=health />
                <LoadCard health=health />
                <DiskCard health=health />
                <HeatCard health=health />
            </section>
        </main>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel::HealthView;
    use crate::types::LoadPercent;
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

    /// A made-up reading, with every field set.
    fn reading() -> HealthView {
        HealthView {
            health: HealthResponse {
                cpu_percent: 3.46,
                memory_percent: 45.2,
                memory_cache_percent: 30.0,
                cpu_cores_percent: vec![10.0, 20.0],
                cpu_steal_percent: 0.6,
                disk_percent: 47.0,
                load_percent: LoadPercent {
                    m1: 12.5,
                    m5: 140.0,
                    m15: 9.0,
                },
                uptime_days: 3,
                cpu_minutes: vec![20.0, 55.5],
            },
            fetched_at: 1000,
        }
    }

    fn history(samples: &[f32]) -> RwSignal<CpuHistory> {
        let mut history = CpuHistory::default();
        for cpu in samples {
            history.push(*cpu);
        }
        RwSignal::new(history)
    }

    fn render(state: PanelState, samples: &[f32]) -> String {
        // why: signals live in the test Owner's arena, so the history is made inside it
        render_component(|| {
            let history = history(samples);
            view! { <PanelView state=state now_seconds=1004 history=history /> }
        })
    }

    #[test]
    fn test_loading_state() {
        let html = render(PanelState::Loading, &[]);
        assert!(
            html.contains("page is-loading"),
            "cards wait as placeholders"
        );
        assert!(html.contains("Conectando ao servidor."));
        assert!(html.contains("Conectando…"));
        assert!(html.contains("role=\"status\""));
        assert!(!html.contains("· há"), "no age without a reading");
    }

    #[test]
    fn test_ready_state() {
        let html = render(PanelState::Ready(reading()), &[3.46]);
        assert!(!html.contains("is-loading"));
        assert!(html.contains("Tudo tranquilo."));
        assert!(html.contains("summary ok"));
        assert!(html.contains("Ao vivo"));
        assert!(html.contains("· há 4 s"));
        // CPU, memory and its legend
        assert!(html.contains(">3,5<"), "big CPU number");
        assert!(html.contains("45,2%"));
        assert!(html.contains("stroke-dasharray=\"45.2 100\""));
        assert!(html.contains("24,8%"), "free memory: 100 - 45.2 - 30");
        // cores, steal and load, whose bar stops at 100
        assert!(html.contains("Núcleo 2"));
        assert!(html.contains("Usada pela nuvem"));
        assert!(html.contains("0,6%"));
        assert!(html.contains("140,0%"));
        assert!(html.contains("width=\"100.0\""));
        // disk and uptime in whole days
        assert!(html.contains(">47,0<"));
        assert!(html.contains("mais de 3 dias"));
        // heat map: 58 empty minutes, then 20% and 55.5%
        assert_eq!(html.matches("class=\"none\"").count(), 58);
        assert!(html.contains("class=\"h2\""));
        assert!(html.contains("class=\"h6\""));
        assert!(html.contains("1 min atrás: 55,5%"));
    }

    #[test]
    fn test_no_inline_styles() {
        // why: the CSP forbids inline styles; sizes go in SVG attributes and shades in classes
        let html = render(PanelState::Ready(reading()), &[3.46, 50.0]);
        assert!(!html.contains("style="), "found an inline style");
    }

    #[test]
    fn test_cpu_high_state() {
        let html = render(PanelState::Ready(reading()), &[90.0; 8]);
        assert!(html.contains("summary warn"));
        assert!(html.contains("CPU alta."));
        assert!(html.contains("Acima de 80% em 40 dos últimos 60 segundos."));
    }

    #[test]
    fn test_stale_state() {
        let html = render(PanelState::Stale(reading()), &[3.46]);
        assert!(html.contains("summary bad"));
        assert!(html.contains("Sem conexão com o servidor."));
        assert!(html.contains("Mostrando os últimos valores recebidos."));
        assert!(html.contains("status is-stale"));
        assert!(html.contains("· há 4 s"));
        assert!(html.contains("45,2%"), "keeps the last values");
    }

    #[test]
    fn test_unavailable_state() {
        let html = render(PanelState::Unavailable, &[]);
        assert!(html.contains("page is-loading"));
        assert!(html.contains("Sem conexão com o servidor."));
        assert!(html.contains("Tentando de novo."));
        assert!(!html.contains("· há"));
    }

    #[test]
    fn test_theme_menu_starts_closed() {
        let html = render_component(|| {
            view! { <ThemeMenu /> }
        });
        assert!(html.contains("id=\"theme-btn\""));
        assert!(html.contains("aria-expanded=\"false\""));
        assert!(html.contains("role=\"menu\""));
        assert!(html.contains("Alto contraste"));
        assert!(html.contains("#i-monitor"));
        assert_eq!(html.matches("role=\"menuitemradio\"").count(), 4);
        assert_eq!(html.matches("aria-checked=\"true\"").count(), 1);
    }

    #[test]
    fn test_about_starts_closed() {
        let html = render(PanelState::Loading, &[]);
        assert!(html.contains("aria-label=\"Sobre o painel\""));
        assert!(html.contains("Sobre o Server Pulse"));
        assert!(html.contains("rel=\"noopener noreferrer\""));
        let dialog_tag = &html[html.find("<dialog").unwrap()..];
        let dialog_tag = &dialog_tag[..dialog_tag.find('>').unwrap()];
        assert!(
            !dialog_tag.contains("open"),
            "the dialog opens only on click"
        );
    }

    #[test]
    fn test_sprite_has_all_icons() {
        assert_eq!(ICON_SPRITE.matches("<symbol").count(), 30);
        assert!(ICON_SPRITE.contains("id=\"i-check\""));
    }
}

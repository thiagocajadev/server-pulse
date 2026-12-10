#[cfg(feature = "ssr")]
use axum::Router;
#[cfg(feature = "ssr")]
use leptos::config::{LeptosOptions, get_configuration};
#[cfg(feature = "ssr")]
use leptos_axum::{LeptosRoutes, generate_route_list};
#[cfg(feature = "ssr")]
use server_pulse::api::{ApiState, router};
#[cfg(feature = "ssr")]
use server_pulse::app::shell;
#[cfg(feature = "ssr")]
use server_pulse::proc_reader::ProcReader;
#[cfg(feature = "ssr")]
use server_pulse::{healthcheck, security};

#[cfg(feature = "ssr")]
#[tokio::main]
async fn main() {
    // `server-pulse --healthcheck`: the container's health check asks the running server and exits.
    if std::env::args().nth(1).as_deref() == Some("--healthcheck") {
        let addr = get_configuration(None).unwrap().leptos_options.site_addr;
        std::process::exit(if healthcheck::is_healthy(addr) { 0 } else { 1 });
    }

    // Initialize proc reader and spawn background task
    let proc_reader = ProcReader::new();
    let server_state = proc_reader.state();
    proc_reader.spawn();

    // Create API router
    let api_state = ApiState { server_state };
    let api_router = router(api_state);

    // Leptos options and routes
    let options = get_configuration(None).unwrap().leptos_options;
    let addr = options.site_addr;
    let routes = generate_route_list(server_pulse::app::App);

    // Page router with Leptos
    let shell_options = options.clone();
    let page_router = Router::new()
        .leptos_routes(&options, routes, move || shell(shell_options.clone()))
        .fallback(leptos_axum::file_and_error_handler::<LeptosOptions, _>(
            shell,
        ))
        .with_state(options);

    // Merge API and page routers, with the security headers and limits around both
    let app = security::harden(api_router.merge(page_router));

    // Bind to address from options
    println!("Servidor iniciado");

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

#[cfg(not(feature = "ssr"))]
fn main() {}

//! Server-pulse library
//!
//! Backend with `ssr` feature, frontend with `hydrate` feature.

#[cfg(feature = "ssr")]
pub mod api;

pub mod app;

pub mod panel;

pub mod theme;

#[cfg(feature = "ssr")]
pub mod healthcheck;

#[cfg(feature = "ssr")]
pub mod proc_reader;

#[cfg(feature = "ssr")]
pub mod security;

#[cfg(feature = "hydrate")]
pub mod poll;

pub mod types;

#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    console_error_panic_hook::set_once();
    leptos::mount::hydrate_body(app::App);
}

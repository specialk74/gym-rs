//! Gym: weight training web app (Leptos full-stack).
//!
//! - [`model`]: routine, sessions and progression rules (shared, no I/O)
//! - [`app`]: user interface
//! - [`api`]: server functions called by the UI
//! - [`device`]: what the phone offers (storage, sound, screen always on)
//! - [`db`]: SQLite access (server only)

/// `GYM_VERSION` set at build time by tools/version.sh (GitHub Actions), otherwise
/// the `version` in Cargo.toml.
pub const VERSION: &str = match option_env!("GYM_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};

pub mod api;
pub mod app;
pub mod device;
pub mod model;

#[cfg(feature = "ssr")]
pub mod db;

/// Entry point of the WASM bundle: makes the server-rendered page interactive.
#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    console_error_panic_hook::set_once();
    leptos::mount::hydrate_body(app::App);
}

//! Gym web server.
//!
//! Usage: `gym-rs --port 9085 --path <data-dir> [--site <dir>]`

use std::net::SocketAddr;
use std::path::PathBuf;

use axum::Router;
use axum::http::{HeaderValue, header};
use axum::response::Response;
use axum::routing::{get, post};
use clap::Parser;
use gym_rs::app::shell;
use gym_rs::VERSION;
use leptos::prelude::*;
use tower_http::services::ServeDir;

#[derive(Parser, Debug)]
#[command(about = "Gym - weight training web server", version = gym_rs::VERSION)]
struct Args {
    /// TCP port to listen on, on all interfaces
    #[arg(long, default_value_t = 9085)]
    port: u16,
    /// Directory containing gym.db (created if missing)
    #[arg(long, default_value = "data")]
    path: PathBuf,
    /// Directory with the web assets built by cargo-leptos.
    /// Default: `site` next to the executable if present, otherwise target/site.
    #[arg(long)]
    site: Option<PathBuf>,
}

/// Makes the browser check every time that its copy of the files is still current:
/// after an update, old WASM on new pages would not work.
async fn no_cache(mut response: Response) -> Response {
    response.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    response
}

/// `site` directory next to the executable, used when deployed.
fn site_next_to_exe() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.join("site");
    dir.join("pkg").is_dir().then_some(dir)
}

async fn health() -> (axum::http::StatusCode, &'static str) {
    match gym_rs::db::with(|conn| gym_rs::db::load(conn, 0)) {
        Ok(_) => (axum::http::StatusCode::OK, "ok"),
        Err(_) => (axum::http::StatusCode::INTERNAL_SERVER_ERROR, "database"),
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    // Settings from cargo-leptos during development; the values below make the
    // binary work also when built otherwise (e.g. cross-compiled for the Pi).
    let mut options = get_configuration(None)?.leptos_options;
    options.output_name = "gym".into();
    options.site_addr = SocketAddr::from(([0, 0, 0, 0], args.port));
    if let Some(site) = args.site.or_else(site_next_to_exe) {
        options.site_root = site.to_string_lossy().into_owned().into();
    }
    gym_rs::db::init(&args.path)?;
    // normally done by `generate_route_list`, not used here: there is one page
    any_spawner::Executor::init_tokio()?;

    let addr = options.site_addr;
    let site = options.site_root.to_string();
    let page = leptos_axum::render_app_to_stream(move || shell(options.clone()));
    let app = Router::new()
        .route("/", get(page))
        .route("/api/{*fn_name}", post(leptos_axum::handle_server_fns))
        // for tools/install-release.sh: the version, and the database answers
        .route("/version", get(|| async { VERSION }))
        .route("/health", get(health))
        .fallback_service(ServeDir::new(&site))
        .layer(axum::middleware::map_response(no_cache));

    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("Database: {}", args.path.join("gym.db").display());
    println!("Assets:   {site}");
    println!("Gym {VERSION}, listening on http://{addr}/");
    axum::serve(listener, app.into_make_service()).await?;
    Ok(())
}

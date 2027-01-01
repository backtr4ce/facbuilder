mod mcp;

use dioxus::prelude::*;
use dioxus::server::{FullstackState, axum};
use facbuilder::{Design, construction::Catalogue, export, generate, plan::Plan};
use std::path::PathBuf;
use std::sync::OnceLock;
use tower_http::services::ServeDir;

static CATALOGUE: OnceLock<Catalogue> = OnceLock::new();

#[post("/api/design")]
async fn design(plan: Plan, download: bool) -> Result<Design, ServerFnError> {
    tokio::task::spawn_blocking(move || {
        let catalogue = CATALOGUE.get().ok_or("Missing material catalogue")?;
        let mut result = generate(&plan, catalogue)?;
        if download {
            result.nbt = Some(export::encode(&result.blocks).map_err(|error| error.to_string())?);
        }
        Ok::<Design, String>(result)
    })
    .await
    .map_err(ServerFnError::new)?
    .map_err(ServerFnError::new)
}

fn assets_directory() -> std::io::Result<PathBuf> {
    let executable = std::env::current_exe()?;
    let bundled = executable.with_file_name("public");
    if bundled.is_dir() {
        return Ok(bundled);
    }
    Ok(std::env::current_dir()?.join("public"))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let public = assets_directory()?;
    let catalogue = std::fs::read(public.join("catalogue.json"))?;
    CATALOGUE
        .set(serde_json::from_slice(&catalogue)?)
        .map_err(|_| "Catalogue already loaded")?;

    let router = axum::Router::new()
        .register_server_functions()
        .layer(axum::extract::DefaultBodyLimit::disable())
        .fallback_service(ServeDir::new(public))
        .with_state(FullstackState::headless())
        .merge(mcp::routes());

    let listener = tokio::net::TcpListener::bind("127.0.0.1:8147").await?;
    println!("Open http://127.0.0.1:8147");
    axum::serve(listener, router).await?;
    Ok(())
}

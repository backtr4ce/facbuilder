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
    // Cargo supplies this at runtime. Packaged launches use their own assets.
    if let Some(root) = std::env::var_os("CARGO_MANIFEST_DIR") {
        let root = PathBuf::from(root);
        if root.join("web/studio.ts").is_file() {
            return Ok(root.join("public"));
        }
    }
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
    println!("Serving editor from {}", public.display());
    let index = std::fs::read_to_string(public.join("index.html"))?;
    let build = index.split_once("data-editor-build=\"").and_then(|(_,tail)|tail.split('"').next()).ok_or("Outdated editor files. Run pnpm run build in the repository or refresh the packaged public directory.")?;
    println!("Editor build {build}");
    let catalogue = std::fs::read(public.join("catalogue.json"))?;
    CATALOGUE
        .set(serde_json::from_slice(&catalogue)?)
        .map_err(|_| "Catalogue already loaded")?;

    let router = axum::Router::new()
        .register_server_functions()
        .layer(axum::extract::DefaultBodyLimit::disable())
        .fallback_service(ServeDir::new(public))
        .layer(axum::middleware::map_response(
            |mut response: axum::response::Response| async move {
                response.headers_mut().insert(
                    axum::http::header::CACHE_CONTROL,
                    axum::http::HeaderValue::from_static("no-cache"),
                );
                response
            },
        ))
        .with_state(FullstackState::headless())
        .merge(mcp::routes());

    let listener = tokio::net::TcpListener::bind("127.0.0.1:8147").await.map_err(|error| {
        if error.kind()==std::io::ErrorKind::AddrInUse {
            std::io::Error::new(error.kind(),"Port 8147 is already in use. Stop the running server before starting this build.")
        }else{error}
    })?;
    println!("Open http://127.0.0.1:8147");
    axum::serve(listener, router).await?;
    Ok(())
}

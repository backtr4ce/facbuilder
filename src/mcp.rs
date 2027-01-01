//! Local Model Context Protocol tools for editable designs and schematic export.

mod editing;
use crate::CATALOGUE;
use base64::{Engine, engine::general_purpose::STANDARD};
use editing::{Close, Edit, History, Open, Read, Save};
use facbuilder::{
    Design, export, generate,
    plan::{Layer, Plan, Portal, Profile, Site},
};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use rmcp::{
    ServerHandler,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::{CallToolResult, ContentBlock},
    schemars::{self, JsonSchema},
    tool, tool_handler, tool_router,
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
    },
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read as _;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Footprint {
    /// Usable interior as inclusive grid rows [z, first_x, last_x].
    /// Overlapping rows are allowed. Omit cells for an irregular footprint.
    rows: Vec<[i32; 3]>,
    /// Optional excluded exterior cells as pairs [x, z].
    #[serde(default)]
    excluded: BTreeSet<Site>,
    /// Built-in profile name or versioned profile configuration.
    profile: Option<Value>,
    /// Minimum clear interior height in blocks. Defaults to 8.
    clearance: Option<i32>,
    /// Exterior allowance in blocks. Defaults to 2.
    allowance: Option<i32>,
    /// Unsigned 32-bit seed for the initial alternative.
    seed: Option<u32>,
    /// Add an automatic pedestrian entrance by default. Set false to omit it.
    entrance: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
struct DesignCode {
    /// Editable design code from create_design or the Foundry editor.
    code: String,
}

#[derive(Deserialize, JsonSchema)]
struct SchematicRequest {
    /// Editable design code from create_design or the Foundry editor.
    code: String,
    /// User-selected filename without extension.
    name: String,
}

#[derive(Serialize, Deserialize)]
struct Project {
    plan: Plan,
    #[serde(default)]
    alternatives: Vec<Plan>,
    #[serde(
        default,
        rename = "alternativeIndex",
        skip_serializing_if = "Option::is_none"
    )]
    alternative_index: Option<usize>,
}

// Limit expansion of tool arguments and compressed transfers independently of
// the generator. Large projects can still be opened through the editor's JSON import.
const MAX_TRANSFER_BYTES: usize = 16 << 20;
const ESTIMATED_BYTES_PER_CELL: usize = 24;

impl Footprint {
    fn plan(self) -> Result<Plan, String> {
        let mut cells = BTreeSet::new();
        let mut requested = 0_usize;
        for [z, first, last] in self.rows {
            if first > last
                || [z, first, last]
                    .iter()
                    .any(|value| value.unsigned_abs() > facbuilder::plan::WORLD_LIMIT)
            {
                return Err(format!("Invalid footprint row at Z {z}"));
            }
            requested += (i64::from(last) - i64::from(first) + 1) as usize;
            if requested > MAX_TRANSFER_BYTES / ESTIMATED_BYTES_PER_CELL {
                return Err("Footprint exceeds the MCP design transfer budget. Use the editor for this plan.".into());
            }
            cells.extend((first..=last).map(|x| (x, z, 0)));
        }

        let profile = match self.profile {
            None => Profile::builtin(None)?,
            Some(value) => {
                serde_json::from_value(value).map_err(|_| "Unknown building profile".to_owned())?
            }
        };
        let seed = self.seed.unwrap_or_default();
        let layer = |enabled, amount| Layer {
            enabled,
            amount,
            seed: 0,
            frozen_seed: None,
            count: None,
            beside: false,
        };
        let layers = BTreeMap::from([
            ("shell".into(), layer(true, 0)),
            ("roof".into(), layer(true, 2)),
            ("openings".into(), layer(true, 100)),
            ("foundation".into(), layer(true, 1)),
            ("supports".into(), layer(false, 4)),
            ("floor".into(), layer(false, 5)),
            ("partitions".into(), layer(false, 3)),
            ("details".into(), layer(true, 10)),
        ]);

        Ok(Plan {
            seed: Some(seed),
            framing: Default::default(),
            stacks: facbuilder::plan::Stacks {
                yard_depth: 7,
                ..Default::default()
            },
            yard: Default::default(),
            cells: cells.into_iter().collect(),
            excluded: self.excluded,
            profile,
            clearance: self.clearance.unwrap_or(8),
            allowance: self.allowance.unwrap_or(2),
            expand: false,
            layers,
            windows: 3,
            columns: true,
            ports: self
                .entrance
                .unwrap_or(true)
                .then_some(Portal {
                    io: None,
                    at: None,
                    kind: "Pedestrian".to_owned(),
                    width: 2,
                    height: 3,
                    sill: 0,
                    sealed: false,
                })
                .into_iter()
                .collect(),
            zones: BTreeMap::new(),
            complexity: 2,
            palette_seed: None,
            palette: BTreeMap::new(),
            edits: Vec::new(),
            permitted: None,
            locked_blocks: BTreeMap::new(),
        })
    }
}

impl Project {
    fn decode(code: &str) -> Result<Self, String> {
        serde_json::from_value(Self::document(code)?)
            .map_err(|e| format!("Invalid Foundry project: {e}"))
    }

    fn document(code: &str) -> Result<Value, String> {
        if code.len() > MAX_TRANSFER_BYTES * 2 {
            return Err("Design code exceeds the MCP transfer budget".into());
        }
        let compact: String = code
            .chars()
            .filter(|character| !character.is_ascii_whitespace())
            .collect();
        let bytes = STANDARD
            .decode(compact)
            .map_err(|_| "Invalid Base64 design code")?;
        let mut json = Vec::new();
        if bytes.starts_with(&[0x1f, 0x8b]) {
            GzDecoder::new(bytes.as_slice())
                .take(MAX_TRANSFER_BYTES as u64 + 1)
                .read_to_end(&mut json)
                .map_err(|error| error.to_string())?;
        } else {
            json = bytes;
        }
        if json.len() > MAX_TRANSFER_BYTES {
            return Err("Design code exceeds the MCP transfer budget".into());
        }
        serde_json::from_slice(&json).map_err(|error| format!("Invalid Foundry project: {error}"))
    }

    fn encode(&self) -> Result<String, String> {
        Self::pack(self)
    }

    fn pack(document: &impl Serialize) -> Result<String, String> {
        use std::io::Write;

        let json = serde_json::to_vec(document).map_err(|error| error.to_string())?;
        if json.len() > MAX_TRANSFER_BYTES {
            return Err("Design code exceeds the MCP transfer budget".into());
        }
        let mut gzip = GzEncoder::new(Vec::new(), Compression::default());
        gzip.write_all(&json).map_err(|error| error.to_string())?;
        let bytes = gzip.finish().map_err(|error| error.to_string())?;
        Ok(STANDARD.encode(bytes))
    }

    fn generate(&self) -> Result<Design, String> {
        generate(
            &self.plan,
            CATALOGUE.get().ok_or("Missing material catalogue")?,
        )
    }
}

fn summarize(design: &Design) -> Value {
    let mut materials = BTreeMap::new();
    for block in &design.blocks {
        *materials.entry(&block.id).or_insert(0) += 1;
    }
    let zones: BTreeSet<_> = design.zones.iter().map(|cell| cell.2).collect();
    json!({
        "blocks": design.blocks.len(),
        "zones": zones.len(),
        "materials": materials,
        "palette": design.palette,
        "connections": design.ports,
        "warnings": design.warnings,
    })
}

async fn run(work: impl FnOnce() -> Result<Value, String> + Send + 'static) -> CallToolResult {
    match tokio::task::spawn_blocking(work).await {
        Ok(Ok(value)) => CallToolResult::structured(value),
        Ok(Err(error)) => CallToolResult::error(vec![ContentBlock::text(error)]),
        Err(error) => CallToolResult::error(vec![ContentBlock::text(error.to_string())]),
    }
}

fn schematic(name: &str, design: &Design) -> Result<Value, String> {
    let name = name.trim();
    if name.is_empty()
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b' ' | b'-' | b'_'))
    {
        return Err("Use letters, digits, spaces, hyphens or underscores in the filename.".into());
    }

    let encoded = export::encode(&design.blocks).map_err(|error| error.to_string())?;
    Ok(json!({
        "filename": format!("{name}.nbt"),
        "nbt_base64": encoded,
        "warnings": design.warnings,
    }))
}
#[derive(Clone)]
struct Foundry {
    tool_router: ToolRouter<Self>,
}

#[tool_router]
impl Foundry {
    fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        description = "Start editing from exactly one source: an existing design code, a footprint with rows [z,first_x,last_x], or editable project JSON. Returns session_id and revision. In-memory sessions expire after 60 idle minutes. Save before stopping Foundry."
    )]
    async fn open_session(&self, Parameters(input): Parameters<Open>) -> CallToolResult {
        run(move || input.execute()).await
    }

    #[tool(
        description = "Read the current design. Choose connections (resolved inputs, outputs and wall runs), settings, blocks (filter by box/layer/material), slice (ASCII top view at y), cells (resolved zones), materials (valid palette choices), or project (full JSON). Coordinates are [x,y,z], y up."
    )]
    async fn read_session(&self, Parameters(input): Parameters<Read>) -> CallToolResult {
        run(move || input.execute()).await
    }

    #[tool(
        description = "Apply ordered operations as one validated edit. Pass the current revision. Use preview=true to check changes without committing. Failed edits leave the session unchanged. Use set_io and remove_io for named inputs and outputs. Read connections first."
    )]
    async fn edit_session(&self, Parameters(input): Parameters<Edit>) -> CallToolResult {
        run(move || input.execute()).await
    }

    #[tool(
        description = "Undo or redo one committed batch. Returns a new revision. A new edit clears redo."
    )]
    async fn history_session(&self, Parameters(input): Parameters<History>) -> CallToolResult {
        run(move || input.execute()).await
    }

    #[tool(
        description = "Get the current editable design code, or supply a schematic name for a Base64 .nbt export. The session remains open."
    )]
    async fn save_session(&self, Parameters(input): Parameters<Save>) -> CallToolResult {
        run(move || input.execute()).await
    }

    #[tool(
        description = "Discard an in-memory editing session and its history. Save first to keep the project."
    )]
    async fn close_session(&self, Parameters(input): Parameters<Close>) -> CallToolResult {
        run(move || input.execute()).await
    }

    #[tool(
        description = "Generate a Victorian industrial building from footprint rows. Return a Base64 design_code the user can paste into Foundry's Design code dialog."
    )]
    async fn create_design(&self, Parameters(footprint): Parameters<Footprint>) -> CallToolResult {
        run(move || {
            let project = Project {
                plan: footprint.plan()?,
                alternatives: Vec::new(),
                alternative_index: None,
            };
            let design = project.generate()?;
            Ok(json!({ "design_code": project.encode()?, "summary": summarize(&design) }))
        })
        .await
    }

    #[tool(
        description = "Inspect an editable Foundry design code and return block counts, connections and warnings."
    )]
    async fn inspect_design(&self, Parameters(input): Parameters<DesignCode>) -> CallToolResult {
        run(move || {
            let design = Project::decode(&input.code)?.generate()?;
            Ok(summarize(&design))
        })
        .await
    }

    #[tool(
        description = "Export an editable Foundry design code. Return a user-named .nbt and its Base64-encoded gzip NBT bytes. Use a Create placement mode that skips air."
    )]
    async fn export_schematic(
        &self,
        Parameters(input): Parameters<SchematicRequest>,
    ) -> CallToolResult {
        run(move || schematic(&input.name, &Project::decode(&input.code)?.generate()?)).await
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for Foundry {}

pub fn routes() -> dioxus::server::axum::Router {
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_allowed_origins(["http://127.0.0.1:8147", "http://localhost:8147"]);
    let service = StreamableHttpService::new(
        || Ok(Foundry::new()),
        LocalSessionManager::default().into(),
        config,
    );
    dioxus::server::axum::Router::new().route_service("/mcp", service)
}

//! Capability-based editing independent of HTTP connection lifetime.
//! Keep compressed documents so browser-only fields and inactive alternatives survive.
use super::{Footprint, Project, schematic, summarize};
use crate::CATALOGUE;
use facbuilder::{
    Design, LAYERS, Position,
    plan::{Plan, Profile},
};
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{LazyLock, Mutex, MutexGuard},
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, String>;
const IDLE: Duration = Duration::from_secs(3600);
const MAX_SESSIONS: usize = 32;
const MAX_HISTORY: usize = 20;
const MAX_STORAGE: usize = 128 << 20;
const MAX_BLOCK_OPS: usize = 32768;

struct Session {
    touched: Instant,
    revision: u64,
    current: String,
    undo: VecDeque<String>,
    redo: VecDeque<String>,
}

type Store = BTreeMap<String, Session>;
static SESSIONS: LazyLock<Mutex<Store>> = LazyLock::new(Mutex::default);

fn store() -> Result<MutexGuard<'static, Store>> {
    let mut sessions = SESSIONS.lock().map_err(|_| "Editing store unavailable")?;
    sessions.retain(|_, s| s.touched.elapsed() < IDLE);
    Ok(sessions)
}

fn check_capacity(sessions: &Store, extra: usize) -> Result<()> {
    let used: usize = sessions
        .values()
        .map(|s| s.current.len() + s.undo.iter().chain(&s.redo).map(String::len).sum::<usize>())
        .sum();
    if used + extra > MAX_STORAGE {
        return Err("Session storage full. Save and close unused sessions.".into());
    }
    Ok(())
}

fn lookup<'a>(sessions: &'a mut Store, id: &str, revision: Option<u64>) -> Result<&'a mut Session> {
    let session = sessions
        .get_mut(id)
        .ok_or("Unknown or expired session. Reopen a saved design.")?;
    session.touched = Instant::now();
    if revision.is_some_and(|rev| rev != session.revision) {
        return Err(format!(
            "Stale revision. Current revision is {}. Read the session before retrying.",
            session.revision
        ));
    }
    Ok(session)
}

// Release the global lock before decoding or generating. Writers check the
// revision a second time when committing so concurrent edits cannot be lost.
fn snapshot(id: &str, revision: Option<u64>) -> Result<(u64, String)> {
    let mut sessions = store()?;
    let session = lookup(&mut sessions, id, revision)?;
    Ok((session.revision, session.current.clone()))
}

fn generate(document: &Value) -> Result<Design> {
    let plan: Plan = serde_json::from_value(document["plan"].clone())
        .map_err(|e| format!("Invalid plan: {e}"))?;
    facbuilder::generate(&plan, CATALOGUE.get().ok_or("Missing catalogue")?)
}

fn report(id: &str, revision: u64, design: &Design) -> Value {
    let mut low = [i32::MAX; 3];
    let mut high = [i32::MIN; 3];
    for b in &design.blocks {
        for i in 0..3 {
            low[i] = low[i].min(b.pos[i]);
            high[i] = high[i].max(b.pos[i]);
        }
    }
    let bounds = (!design.blocks.is_empty()).then_some([low, high]);
    json!({"session_id":id,"revision":revision,"bounds":bounds,"summary":summarize(design)})
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Open {
    code: Option<String>,
    footprint: Option<Footprint>,
    project: Option<Value>,
}

impl Open {
    pub fn execute(self) -> Result<Value> {
        let mut document = match (self.code, self.footprint, self.project) {
            (Some(code), None, None) => Project::document(&code)?,
            (None, Some(footprint), None) => json!({"plan":footprint.plan()?,"alternatives":[]}),
            (None, None, Some(project)) => project,
            _ => return Err("Supply exactly one of code, footprint or project".into()),
        };
        if !document.is_object() {
            return Err("Expected a project containing plan".into());
        }
        if document.get("alternatives").is_none() {
            document["alternatives"] = json!([])
        }
        let project: Project = serde_json::from_value(document.clone())
            .map_err(|e| format!("Invalid project: {e}"))?;
        if project
            .alternative_index
            .is_some_and(|i| i > project.alternatives.len())
        {
            return Err("Invalid alternative index".into());
        }
        let design = project.generate()?;
        if document["plan"]["profile"].is_string() {
            document["plan"]["profile"] = json!(project.plan.profile)
        }
        let current = Project::pack(&document)?;
        let id = format!("{:032x}", rand::random::<u128>());
        let mut sessions = store()?;
        if sessions.len() >= MAX_SESSIONS {
            return Err("Too many sessions. Save and close an unused session.".into());
        }
        check_capacity(&sessions, current.len())?;
        sessions.insert(
            id.clone(),
            Session {
                touched: Instant::now(),
                revision: 0,
                current,
                undo: VecDeque::new(),
                redo: VecDeque::new(),
            },
        );
        Ok(report(&id, 0, &design))
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum View {
    Connections,
    Settings,
    Blocks,
    Slice,
    Cells,
    Materials,
    Project,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Read {
    session_id: String,
    view: View,
    /// Inclusive corners [x,y,z]. Both required together.
    min: Option<Position>,
    max: Option<Position>,
    /// Required for a horizontal slice. Rows increase in z, columns in x.
    y: Option<i32>,
    layer: Option<String>,
    material: Option<String>,
    /// Zero-based offset for blocks and cells. Each page contains up to 200 entries.
    offset: Option<usize>,
}

fn bounds(min: Option<Position>, max: Option<Position>) -> Result<(Position, Position)> {
    match (min, max) {
        (None, None) => Ok(([i32::MIN; 3], [i32::MAX; 3])),
        (Some(a), Some(b)) if (0..3).all(|i| a[i] <= b[i]) => Ok((a, b)),
        _ => Err("Provide ordered min and max [x,y,z] corners".into()),
    }
}

fn page(items: impl Iterator<Item = impl serde::Serialize>, offset: usize) -> Value {
    let mut rows: Vec<_> = items.skip(offset).take(201).collect();
    let next = (rows.len() > 200).then(|| offset + 200);
    rows.truncate(200);
    json!({"items":rows,"next_offset":next})
}

impl Read {
    pub fn execute(self) -> Result<Value> {
        let (revision, code) = snapshot(&self.session_id, None)?;
        let mut document = Project::document(&code)?;
        let (min, max) = bounds(self.min, self.max)?;
        let offset = self.offset.unwrap_or(0);
        let data = match self.view {
            View::Project => document,
            View::Connections => {
                let plan: Plan =
                    serde_json::from_value(document["plan"].clone()).map_err(|e| e.to_string())?;
                let layout = facbuilder::layout::design(&plan)?;
                let runs = layout.fronts.iter().map(|front| {
                    json!({
                        "side": facbuilder::plan::Side::from_normal(front.outward),
                        "zone": front.zone,
                        "first": front.wall.first(),
                        "last": front.wall.last(),
                        "width": front.wall.len(),
                        "eave": layout.masses[&front.zone].eave,
                        "outward": front.outward
                    })
                });
                let walls = page(runs, offset);
                json!({"connections":generate(&document)?.ports,"walls":walls})
            }
            View::Settings => {
                let plan = document["plan"].as_object_mut().ok_or("Invalid plan")?;
                for field in ["cells", "edits", "locked_blocks"] {
                    plan.remove(field);
                }
                json!(plan)
            }
            View::Materials => {
                let catalogue = CATALOGUE.get().ok_or("Missing catalogue")?;
                json!({"optional":catalogue.optional,"roles":catalogue.choices(),"families":catalogue.families,"profiles":serde_json::from_str::<Value>(include_str!("../../web/profiles.json")).map_err(|e|e.to_string())?["profiles"].as_object().unwrap().keys().collect::<Vec<_>>()})
            }
            View::Cells => page(
                generate(&document)?.zones.into_iter().filter(|&(x, z, _)| {
                    (min[0]..=max[0]).contains(&x) && (min[2]..=max[2]).contains(&z)
                }),
                offset,
            ),
            View::Blocks | View::Slice => {
                let design = generate(&document)?;
                let blocks = design.blocks.iter().filter(|b| {
                    self.layer.as_ref().is_none_or(|l| l == &b.layer)
                        && self.material.as_ref().is_none_or(|m| m == &b.id)
                        && (0..3).all(|i| (min[i]..=max[i]).contains(&b.pos[i]))
                });
                if matches!(self.view, View::Blocks) {
                    page(blocks, offset)
                } else {
                    let y = self.y.ok_or("Supply y for slice")?;
                    let mut pixels = BTreeMap::new();
                    let mut legend = BTreeMap::new();
                    let mut symbols =
                        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789".chars();
                    for block in blocks.filter(|b| b.pos[1] == y) {
                        let symbol = *legend
                            .entry(&block.id)
                            .or_insert_with(|| symbols.next().unwrap_or('?'));
                        pixels.insert((block.pos[0], block.pos[2]), symbol);
                    }
                    let Some(&(mut left, mut top)) = pixels.keys().next() else {
                        return Ok(
                            json!({"session_id":self.session_id,"revision":revision,"data":{"rows":[],"legend":{}}}),
                        );
                    };
                    let (mut right, mut bottom) = (left, top);
                    for &(x, z) in pixels.keys() {
                        left = left.min(x);
                        right = right.max(x);
                        top = top.min(z);
                        bottom = bottom.max(z);
                    }
                    if left.abs_diff(right) >= 120 || top.abs_diff(bottom) >= 120 {
                        return Err("Slice exceeds 120 x 120. Narrow min and max.".into());
                    }
                    let rows: Vec<String> = (top..=bottom)
                        .map(|z| {
                            (left..=right)
                                .map(|x| *pixels.get(&(x, z)).unwrap_or(&'.'))
                                .collect()
                        })
                        .collect();
                    json!({"origin":[left,y,top],"rows":rows,"legend":legend})
                }
            }
        };
        Ok(json!({"session_id":self.session_id,"revision":revision,"data":data}))
    }
}

#[derive(Deserialize, serde::Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Flow {
    Input,
    Output,
}

#[derive(Deserialize, serde::Serialize, JsonSchema)]
enum Transport {
    Conveyor,
    Pipe,
    Shaft,
    Cable,
    Freight,
    Rail,
    Pedestrian,
    Custom,
}

#[derive(Deserialize, serde::Serialize, JsonSchema)]
enum WallSide {
    North,
    East,
    South,
    West,
    Auto,
}

fn set_connection(plan: &mut Value, name: &str, replacement: Option<Value>) -> Result<()> {
    if plan["layers"]["openings"]["locked"] == true
        || plan["locked_blocks"].get("openings").is_some()
    {
        return Err("Unlock the openings layer before editing connections.".into());
    }
    let ports = plan["ports"].as_array_mut().ok_or("Missing ports")?;
    let index = ports.iter().position(|port| port["io"]["name"] == name);
    match (index, replacement) {
        (Some(i), Some(port)) => ports[i] = port,
        (None, Some(port)) => ports.push(port),
        (Some(i), None) => {
            ports.remove(i);
        }
        (None, None) => return Err(format!("No input or output named {name}")),
    }
    Ok(())
}

#[derive(Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Operation {
    /// Add a required wall passage or replace a named one. Other ports are retained. North is -Z, East is +X. Omit at for automatic placement. Does not place machinery.
    SetIo {
        name: String,
        flow: Flow,
        kind: Transport,
        side: Option<WallSide>,
        /// Wall center [x,z] from the connections view.
        at: Option<[i32; 2]>,
        /// Defaults to the chosen transport's standard size.
        width: Option<i32>,
        height: Option<i32>,
        /// Bottom elevation in blocks above the walking surface.
        sill: Option<i32>,
    },
    /// Remove only the named input or output.
    RemoveIo { name: String },
    /// Update only supplied settings. Layers and palette merge by name. Arrays replace the previous list.
    Configure {
        profile: Option<Value>,
        clearance: Option<i32>,
        allowance: Option<i32>,
        windows: Option<i32>,
        complexity: Option<u8>,
        expand: Option<bool>,
        columns: Option<bool>,
        /// Replace framing settings: style Auto/Beam/Warren/Pratt, material Auto/Timber/Metal/Masonry, spacing, span and depth in blocks, spread_footings (3x3 column bases). Zero selects defaults.
        framing: Option<Value>,
        /// Replace chimney settings: size Auto/Compact/Wide, side Auto/North/East/South/West, gap, yard_depth in blocks.
        stacks: Option<Value>,
        /// Detached chimney land as [x,z] cells. Empty restores automatic exterior.
        yard: Option<Vec<[i32; 2]>>,
        /// Global design seed. Resets local variations and the palette seed, preserving locked layers and pinned materials.
        seed: Option<u32>,
        /// Rotate automatic wall, trim, wood and roof colors. Explicit palette roles stay fixed.
        palette_seed: Option<u32>,
        /// Allowed family IDs. Include at least one option per role. Optional walls require opt-in.
        permitted: Option<Vec<String>>,
        /// Map role to a family from read_session materials.
        palette: Option<BTreeMap<String, String>>,
        /// Replace zone settings keyed by numeric zone ID, each with height and roof.
        zones: Option<BTreeMap<String, Value>>,
        /// Replace connections. Each has kind, at ([x,z] or null), width, height, sill, sealed.
        ports: Option<Vec<Value>>,
        excluded: Option<Vec<[i32; 2]>>,
    },
    /// Set one layer. Names: shell, roof, openings, foundation, supports, floor, partitions, details. Count 0 restores profile default.
    Layer {
        name: String,
        enabled: Option<bool>,
        seed: Option<u32>,
        amount: Option<i32>,
        count: Option<usize>,
        beside: Option<bool>,
    },
    /// Add or rezone interior cells in an inclusive XZ rectangle. Set remove=true to cut out cells.
    Rectangle {
        min: [i32; 2],
        max: [i32; 2],
        zone: Option<usize>,
        remove: Option<bool>,
    },
    /// Place a block or fill an inclusive box. Empty id removes blocks. Optional replace matches only that generated block ID.
    Fill {
        min: Position,
        max: Position,
        id: String,
        properties: Option<BTreeMap<String, String>>,
        replace: Option<String>,
    },
    /// Clear manual overrides within the box so generation owns these positions again.
    Reset { min: Position, max: Position },
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Edit {
    session_id: String,
    revision: u64,
    operations: Vec<Operation>,
    preview: Option<bool>,
}

fn apply(document: &mut Value, operations: Vec<Operation>) -> Result<()> {
    if operations.is_empty() || operations.len() > 256 {
        return Err("Use 1 to 256 operations per edit".into());
    }
    let mut budget = MAX_BLOCK_OPS;
    for op in operations {
        let original = if matches!(
            op,
            Operation::Fill {
                replace: Some(_),
                ..
            }
        ) {
            Some(generate(document)?)
        } else {
            None
        };
        let plan = &mut document["plan"];
        match op {
            Operation::SetIo {
                name,
                flow,
                kind,
                side,
                at,
                width,
                height,
                sill,
            } => {
                let name = name.trim();
                let (w, h) = match kind {
                    Transport::Conveyor => (3, 2),
                    Transport::Freight => (5, 5),
                    Transport::Rail => (7, 6),
                    Transport::Pedestrian => (2, 3),
                    Transport::Custom => (3, 3),
                    _ => (1, 1),
                };
                let port = json!({
                    "io":{"name":name,"flow":flow,"side":side.unwrap_or(WallSide::Auto)},
                    "kind":kind,"at":at,"width":width.unwrap_or(w),"height":height.unwrap_or(h),"sill":sill.unwrap_or(0),"sealed":false
                });
                set_connection(plan, name, Some(port))?;
            }
            Operation::RemoveIo { name } => set_connection(plan, name.trim(), None)?,
            Operation::Configure {
                profile,
                clearance,
                allowance,
                windows,
                complexity,
                expand,
                columns,
                framing,
                stacks,
                yard,
                seed,
                palette_seed,
                permitted,
                palette,
                zones,
                ports,
                excluded,
            } => {
                for (key, layer, value) in [
                    ("framing", "supports", framing),
                    ("stacks", "details", stacks),
                ] {
                    if let Some(settings) = value {
                        if plan["layers"][layer]["locked"] == true
                            || plan["locked_blocks"].get(layer).is_some()
                        {
                            return Err(format!("Layer {layer} is locked"));
                        }
                        plan[key] = settings;
                    }
                }
                if let Some(root) = seed {
                    plan["seed"] = json!(root);
                    plan["palette_seed"] = Value::Null;
                    for key in LAYERS {
                        if plan["layers"][key]["locked"] != true
                            && plan["locked_blocks"].get(key).is_none()
                        {
                            plan["layers"][key]["seed"] = json!(0);
                        }
                    }
                }
                if let Some(cells) = yard {
                    plan["yard"] = json!(cells);
                }
                if let Some(value) = profile {
                    let profile: Profile = serde_json::from_value(value)
                        .map_err(|e| format!("Invalid profile: {e}"))?;
                    plan["profile"] = json!(profile);
                }
                if let Some(choices) = palette {
                    for (key, value) in choices {
                        if !CATALOGUE
                            .get()
                            .ok_or("Missing catalogue")?
                            .choices()
                            .contains_key(&key)
                        {
                            return Err(format!("Unknown role {key}"));
                        }
                        plan["palette"][key] = json!(value);
                    }
                }
                let fields = json!({"palette_seed":palette_seed,"permitted":permitted,"clearance":clearance,"allowance":allowance,"windows":windows,"complexity":complexity,"expand":expand,"columns":columns,"zones":zones,"ports":ports,"excluded":excluded});
                for (key, value) in fields.as_object().unwrap() {
                    if !value.is_null() {
                        plan[key] = value.clone()
                    }
                }
            }
            Operation::Layer {
                name,
                enabled,
                seed,
                amount,
                count,
                beside,
            } => {
                if !LAYERS.contains(&name.as_str()) {
                    return Err(format!("Unknown layer {name}"));
                }
                if plan["layers"][&name]["locked"] == true
                    || plan["locked_blocks"].get(&name).is_some()
                {
                    return Err(format!("Layer {name} is locked"));
                }
                if name != "details" && (count.is_some() || beside.is_some()) {
                    return Err("Only details accepts chimney count and beside".into());
                }
                let layer = &mut plan["layers"][&name];
                if let Some(n) = count {
                    layer["count"] = json!((n != 0).then_some(n))
                }
                if let Some(v) = enabled {
                    layer["enabled"] = json!(v)
                }
                if let Some(v) = seed {
                    layer["seed"] = json!(v)
                }
                if let Some(v) = amount {
                    layer["amount"] = json!(v)
                }
                if let Some(v) = beside {
                    layer["beside"] = json!(v)
                }
            }
            Operation::Rectangle {
                min: [x, z],
                max: [end, last],
                zone,
                remove,
            } => {
                reserve(&mut budget, [x, 0, z], [end, 0, last])?;
                let cells = plan["cells"].as_array_mut().ok_or("Missing cells")?;
                cells.retain(|c| {
                    !((x..=end).contains(&(c[0].as_i64().unwrap() as i32))
                        && (z..=last).contains(&(c[1].as_i64().unwrap() as i32)))
                });
                if !remove.unwrap_or(false) {
                    for i in x..=end {
                        for j in z..=last {
                            cells.push(json!([i, j, zone.unwrap_or(0)]));
                        }
                    }
                }
            }
            Operation::Reset { min, max } => {
                bounds(Some(min), Some(max))?;
                plan["edits"]
                    .as_array_mut()
                    .ok_or("Missing edits")?
                    .retain(|e| {
                        !(0..3).all(|i| {
                            (min[i]..=max[i]).contains(&(e["pos"][i].as_i64().unwrap() as i32))
                        })
                    });
            }
            Operation::Fill {
                min,
                max,
                id,
                properties,
                replace,
            } => {
                reserve(&mut budget, min, max)?;
                let targets = original.map(|design| {
                    design
                        .blocks
                        .into_iter()
                        .filter(|b| Some(&b.id) == replace.as_ref())
                        .map(|b| b.pos)
                        .collect::<std::collections::BTreeSet<_>>()
                });
                let properties = properties.unwrap_or_default();
                let edits = plan["edits"].as_array_mut().ok_or("Missing edits")?;
                for x in min[0]..=max[0] {
                    for y in min[1]..=max[1] {
                        for z in min[2]..=max[2] {
                            let pos = [x, y, z];
                            if targets.as_ref().is_none_or(|set| set.contains(&pos)) {
                                edits.push(json!({"pos":pos,"id":id,"properties":properties,"layer":"manual"}));
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

fn reserve(budget: &mut usize, min: Position, max: Position) -> Result<()> {
    bounds(Some(min), Some(max))?;
    let volume = (0..3).try_fold(1usize, |n, i| {
        n.checked_mul(min[i].abs_diff(max[i]) as usize + 1)
    });
    *budget = volume
        .and_then(|n| budget.checked_sub(n))
        .ok_or("Edit exceeds 32768 positions. Split the region.")?;
    Ok(())
}

impl Edit {
    pub fn execute(self) -> Result<Value> {
        let id = &self.session_id;
        let (revision, previous) = snapshot(id, Some(self.revision))?;
        let mut document = Project::document(&previous)?;
        let before = generate(&document)?;
        apply(&mut document, self.operations)?;
        let code = Project::pack(&document)?;
        let design = generate(&document)?;
        let mut old: BTreeMap<_, _> = before.blocks.iter().map(|b| (b.pos, b)).collect();
        let (mut added, mut changed) = (0, 0);
        for block in &design.blocks {
            match old.remove(&block.pos) {
                None => added += 1,
                Some(b) if b != block => changed += 1,
                _ => {}
            }
        }
        let preview = self.preview.unwrap_or(false);
        let mut result = report(id, revision, &design);
        result["changes"] = json!({"added":added,"changed":changed,"removed":old.len()});
        result["preview"] = json!(preview);
        if !preview {
            let mut sessions = store()?;
            check_capacity(&sessions, code.len())?;
            let s = lookup(&mut sessions, id, Some(revision))?;
            s.undo.push_back(std::mem::replace(&mut s.current, code));
            if s.undo.len() > MAX_HISTORY {
                s.undo.pop_front();
            }
            s.redo.clear();
            s.revision += 1;
            result["revision"] = json!(s.revision);
        }
        Ok(result)
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Direction {
    Undo,
    Redo,
}

#[derive(Deserialize, JsonSchema)]
pub(super) struct History {
    session_id: String,
    revision: u64,
    direction: Direction,
}
impl History {
    pub fn execute(self) -> Result<Value> {
        let id = &self.session_id;
        let code = {
            let mut sessions = store()?;
            let s = lookup(&mut sessions, id, Some(self.revision))?;
            let (from, to) = match self.direction {
                Direction::Undo => (&mut s.undo, &mut s.redo),
                Direction::Redo => (&mut s.redo, &mut s.undo),
            };
            let code = from
                .pop_back()
                .ok_or("No further history in that direction")?;
            to.push_back(std::mem::replace(&mut s.current, code));
            s.revision += 1;
            s.current.clone()
        };
        Ok(report(
            id,
            self.revision + 1,
            &Project::decode(&code)?.generate()?,
        ))
    }
}

#[derive(Deserialize, JsonSchema)]
pub(super) struct Save {
    session_id: String,
    revision: u64,
    schematic_name: Option<String>,
}
impl Save {
    pub fn execute(self) -> Result<Value> {
        let (revision, code) = snapshot(&self.session_id, Some(self.revision))?;
        if let Some(name) = self.schematic_name {
            return schematic(&name, &Project::decode(&code)?.generate()?);
        }
        Ok(json!({"design_code":code,"revision":revision}))
    }
}

#[derive(Deserialize, JsonSchema)]
pub(super) struct Close {
    session_id: String,
    revision: u64,
}
impl Close {
    pub fn execute(self) -> Result<Value> {
        let mut sessions = store()?;
        lookup(&mut sessions, &self.session_id, Some(self.revision))?;
        sessions.remove(&self.session_id);
        Ok(json!({"closed":true}))
    }
}

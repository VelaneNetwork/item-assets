use serde_json::Value;

use crate::Assets;
use crate::banner::{self, Kind, Pattern};

pub type Vec3 = [f32; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceName {
    Up,
    Down,
    North,
    South,
    East,
    West,
}

pub const FACES: [FaceName; 6] =
    [FaceName::Up, FaceName::Down, FaceName::North, FaceName::South, FaceName::East, FaceName::West];

impl FaceName {
    fn key(self) -> &'static str {
        match self {
            FaceName::Up => "up",
            FaceName::Down => "down",
            FaceName::North => "north",
            FaceName::South => "south",
            FaceName::East => "east",
            FaceName::West => "west",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Face {
    pub name: FaceName,
    /// Texture as `namespace:path`.
    pub texture: String,
    pub uv: [f32; 4],
    pub rotation: u32,
    pub tint: Option<Tint>,
}

/// A layer or face color. Dyeable ones (dyes, potions, firework stars, maps) give way to a style color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tint {
    pub rgb: [u8; 3],
    pub dyeable: bool,
}

#[derive(Debug, Clone)]
pub struct Element {
    pub from: Vec3,
    pub to: Vec3,
    pub faces: Vec<Face>,
    pub rotation: Option<(Vec3, char, f32)>,
}

#[derive(Debug, Clone)]
pub struct Gui {
    pub rotation: Vec3,
    pub translation: Vec3,
    pub scale: Vec3,
}

#[derive(Debug, Clone)]
pub enum Render {
    Flat(Vec<(String, Option<Tint>)>),
    /// `lit` is false for models with `gui_light: front`, which the game draws without side shading.
    Model {
        elements: Vec<Element>,
        gui: Gui,
        lit: bool,
    },
}

const GRASS: Tint = Tint { rgb: [0x7c, 0xbd, 0x6b], dyeable: false };
const DYEABLE: [&str; 4] = ["dye", "potion", "firework", "map_color"];
const FOLIAGE: [&str; 6] = ["grass", "fern", "vine", "lily_pad", "leaves", "sugar_cane"];
const DEFAULT_GUI: Gui = Gui { rotation: [30.0, 225.0, 0.0], translation: [0.0; 3], scale: [0.625; 3] };

/// `oak_log` and `minecraft:oak_log` to ("minecraft", "oak_log").
pub fn split(id: &str) -> (&str, &str) {
    match id.split_once(':') {
        Some((ns, path)) => (ns, path),
        None => ("minecraft", id),
    }
}

fn full(name: &str) -> String {
    let (ns, path) = split(name);
    format!("{ns}:{path}")
}

fn rgb(color: i64) -> [u8; 3] {
    [(color >> 16) as u8, (color >> 8) as u8, color as u8]
}

fn tint_color(tint: Option<&Value>) -> Option<Tint> {
    let tint = tint?;
    let kind = split(tint.get("type")?.as_str().unwrap_or_default()).1;
    if kind == "grass" {
        return Some(GRASS);
    }
    let value = tint.get("value").and_then(Value::as_i64).or_else(|| tint.get("default").and_then(Value::as_i64))?;
    Some(Tint { rgb: rgb(value), dyeable: DYEABLE.contains(&kind) })
}

struct Definition {
    model: String,
    tints: Vec<Value>,
    special: Option<String>,
    /// The dye of a banner's special model.
    color: Option<String>,
}

/// The model an item definition shows by default: fallbacks of selects and conditions, the first of composites.
fn definition_model(node: &Value, depth: u32) -> Option<Definition> {
    if depth > 8 || !node.is_object() {
        return None;
    }
    let kind = node.get("type").and_then(Value::as_str).map(|t| split(t).1).unwrap_or("model");
    let child = |key: &str| node.get(key).and_then(|n| definition_model(n, depth + 1));
    match kind {
        "model" => Some(Definition {
            model: full(node.get("model")?.as_str()?),
            tints: node.get("tints").and_then(Value::as_array).cloned().unwrap_or_default(),
            special: None,
            color: None,
        }),
        "special" => Some(Definition {
            model: full(node.get("base")?.as_str()?),
            tints: Vec::new(),
            special: node.pointer("/model/type").and_then(Value::as_str).map(|t| split(t).1.to_owned()),
            color: node.pointer("/model/color").and_then(Value::as_str).map(str::to_owned),
        }),
        "composite" => node.get("models")?.get(0).and_then(|n| definition_model(n, depth + 1)),
        "condition" => child("on_false").or_else(|| child("on_true")),
        "select" => {
            child("fallback").or_else(|| node.pointer("/cases/0/model").and_then(|n| definition_model(n, depth + 1)))
        }
        "range_dispatch" => {
            child("fallback").or_else(|| node.pointer("/entries/0/model").and_then(|n| definition_model(n, depth + 1)))
        }
        _ => child("fallback"),
    }
}

struct Resolved {
    textures: serde_json::Map<String, Value>,
    elements: Option<Vec<Value>>,
    gui: Option<Value>,
    gui_light: Option<String>,
    generated: bool,
}

impl Resolved {
    /// Follows `#key` references; newer versions may write a texture as `{ sprite, force_translucent }`.
    fn texture(&self, reference: Option<&Value>) -> Option<String> {
        let mut current = reference?.clone();
        for _ in 0..16 {
            if let Some(sprite) = current.get("sprite") {
                current = sprite.clone();
            }
            let name = current.as_str()?;
            match name.strip_prefix('#') {
                Some(key) => current = self.textures.get(key)?.clone(),
                None => return Some(full(name)),
            }
        }
        None
    }
}

/// Parent chain merged: textures from all, elements and the gui display from the nearest model that has them.
fn resolve(assets: &Assets, name: &str) -> Resolved {
    let mut out =
        Resolved { textures: Default::default(), elements: None, gui: None, gui_light: None, generated: false };
    let mut current = Some(full(name));
    for _ in 0..16 {
        let Some(name) = current.take() else { break };
        match name.as_str() {
            "minecraft:builtin/generated" => {
                out.generated = true;
                break;
            }
            "minecraft:builtin/entity" => break,
            _ => {}
        }
        let (ns, path) = split(&name);
        let Some(model) = assets.json(&format!("assets/{ns}/models/{path}.json")) else {
            break;
        };
        if let Some(textures) = model.get("textures").and_then(Value::as_object) {
            for (key, value) in textures {
                out.textures.entry(key.clone()).or_insert_with(|| value.clone());
            }
        }
        if out.elements.is_none() {
            out.elements = model.get("elements").and_then(Value::as_array).cloned();
        }
        if out.gui.is_none() {
            out.gui = model.pointer("/display/gui").cloned();
        }
        if out.gui_light.is_none() {
            out.gui_light = model.get("gui_light").and_then(Value::as_str).map(str::to_owned);
        }
        current = model.get("parent").and_then(Value::as_str).map(full);
    }
    out
}

fn vec3(value: Option<&Value>, default: Vec3) -> Vec3 {
    let Some(list) = value.and_then(Value::as_array) else {
        return default;
    };
    let mut out = default;
    for (slot, v) in out.iter_mut().zip(list) {
        if let Some(n) = v.as_f64() {
            *slot = n as f32;
        }
    }
    out
}

fn default_uv(face: FaceName, [x1, y1, z1]: Vec3, [x2, y2, z2]: Vec3) -> [f32; 4] {
    match face {
        FaceName::Up => [x1, z1, x2, z2],
        FaceName::Down => [x1, 16.0 - z2, x2, 16.0 - z1],
        FaceName::North => [16.0 - x2, 16.0 - y2, 16.0 - x1, 16.0 - y1],
        FaceName::South => [x1, 16.0 - y2, x2, 16.0 - y1],
        FaceName::East => [16.0 - z2, 16.0 - y2, 16.0 - z1, 16.0 - y1],
        FaceName::West => [z1, 16.0 - y2, z2, 16.0 - y1],
    }
}

/// How an item is drawn in an inventory slot, `None` when it has no definition or only an entity renderer.
pub fn render_of(assets: &Assets, id: &str) -> Option<Render> {
    render_with(assets, id, None, &[])
}

/// [`render_of`] for a stack: `color` is the base color of banners and shields, `patterns` their layers.
pub(crate) fn render_with(assets: &Assets, id: &str, color: Option<[u8; 3]>, patterns: &[Pattern]) -> Option<Render> {
    let (ns, path) = split(id);
    let definition = match assets.json(&format!("assets/{ns}/items/{path}.json")) {
        Some(file) => definition_model(file.get("model")?, 0)?,
        None => Definition { model: format!("{ns}:item/{path}"), tints: Vec::new(), special: None, color: None },
    };
    build(assets, path, definition, color, patterns)
}

/// Models an item steps through over time, like the clock and the compass: the entries of the first range
/// dispatch on `time` or `compass` in its definition, in order. `None` for every other item.
pub(crate) fn dispatch_renders(
    assets: &Assets,
    id: &str,
    color: Option<[u8; 3]>,
    patterns: &[Pattern],
) -> Option<Vec<Render>> {
    let (ns, path) = split(id);
    let file = assets.json(&format!("assets/{ns}/items/{path}.json"))?;
    let entries = moving_dispatch(file.get("model")?, 0)?;
    let renders: Vec<Render> = entries
        .iter()
        .filter_map(|entry| definition_model(entry.get("model")?, 0))
        .filter_map(|definition| build(assets, path, definition, color, patterns))
        .collect();
    (renders.len() > 1).then_some(renders)
}

fn moving_dispatch(node: &Value, depth: u32) -> Option<&Vec<Value>> {
    if depth > 8 {
        return None;
    }
    let kind = node.get("type").and_then(Value::as_str).map(|t| split(t).1);
    let property = node.get("property").and_then(Value::as_str).map(|p| split(p).1);
    if kind == Some("range_dispatch") && matches!(property, Some("time" | "compass")) {
        return node.get("entries")?.as_array();
    }
    let cases = node.get("cases").and_then(Value::as_array).into_iter().flatten().filter_map(|c| c.get("model"));
    let children = ["on_false", "on_true", "fallback"].into_iter().filter_map(|key| node.get(key));
    let models = node.get("models").and_then(Value::as_array).into_iter().flatten();
    cases.chain(children).chain(models).find_map(|child| moving_dispatch(child, depth + 1))
}

fn build(
    assets: &Assets,
    path: &str,
    definition: Definition,
    color: Option<[u8; 3]>,
    patterns: &[Pattern],
) -> Option<Render> {
    let model = resolve(assets, &definition.model);
    let exists = |texture: &str| {
        let (ns, path) = split(texture);
        assets.has(&format!("assets/{ns}/textures/{path}.png"))
    };

    if model.generated {
        let mut layers = Vec::new();
        for layer in 0..8 {
            let Some(texture) = model.texture(model.textures.get(&format!("layer{layer}"))) else {
                break;
            };
            if exists(&texture) {
                layers.push((texture, tint_color(definition.tints.get(layer))));
            }
        }
        return (!layers.is_empty()).then_some(Render::Flat(layers));
    }

    let gui = model.gui.as_ref();
    let gui = Gui {
        rotation: vec3(gui.and_then(|g| g.get("rotation")), DEFAULT_GUI.rotation),
        translation: vec3(gui.and_then(|g| g.get("translation")), DEFAULT_GUI.translation),
        scale: vec3(gui.and_then(|g| g.get("scale")), DEFAULT_GUI.scale),
    };
    let lit = model.gui_light.as_deref() != Some("front");
    let entity = match definition.special.as_deref() {
        Some("banner") => Some(Kind::Banner),
        Some("shield") => Some(Kind::Shield),
        _ => None,
    };
    if let Some(kind) = entity {
        let base = color.or_else(|| definition.color.as_deref().and_then(banner::dye));
        return Some(Render::Model { elements: banner::elements(assets, kind, base, patterns), gui, lit });
    }

    let mut elements = model.elements.clone().unwrap_or_default();
    // Chests and shulker boxes are drawn by an entity renderer; a box of their particle texture stands in.
    let boxed = definition.special.as_deref().is_some_and(|s| s.contains("chest") || s.contains("shulker_box"));
    if elements.is_empty() && boxed && model.texture(model.textures.get("particle")).is_some() {
        let face = serde_json::json!({ "texture": "#particle", "uv": [0, 0, 16, 16] });
        let faces: serde_json::Map<String, Value> = FACES.iter().map(|f| (f.key().to_owned(), face.clone())).collect();
        elements.push(serde_json::json!({ "from": [1, 0, 1], "to": [15, 14, 15], "faces": faces }));
    }
    let foliage = FOLIAGE.iter().any(|word| path.contains(word));
    let mut built = Vec::new();
    for element in elements.iter().take(256) {
        let from = vec3(element.get("from"), [0.0; 3]);
        let to = vec3(element.get("to"), [16.0; 3]);
        let mut faces = Vec::new();
        for name in FACES {
            let Some(face) = element.pointer(&format!("/faces/{}", name.key())) else {
                continue;
            };
            let Some(texture) = model.texture(face.get("texture")) else {
                continue;
            };
            if !exists(&texture) {
                continue;
            }
            let uv = match face.get("uv").and_then(Value::as_array) {
                Some(uv) if uv.len() == 4 => {
                    let n = |i: usize| uv[i].as_f64().unwrap_or(0.0) as f32;
                    [n(0), n(1), n(2), n(3)]
                }
                _ => default_uv(name, from, to),
            };
            let tint = face
                .get("tintindex")
                .and_then(Value::as_u64)
                .and_then(|index| tint_color(definition.tints.get(index as usize)).or(foliage.then_some(GRASS)));
            let rotation = face.get("rotation").and_then(Value::as_u64).unwrap_or(0) as u32 % 360;
            faces.push(Face { name, texture, uv, rotation, tint });
        }
        if faces.is_empty() {
            continue;
        }
        let rotation = element.get("rotation").and_then(|r| {
            let axis = r.get("axis")?.as_str()?.chars().next().filter(|c| matches!(c, 'x' | 'y' | 'z'))?;
            let angle = r.get("angle")?.as_f64()? as f32;
            (angle != 0.0).then(|| (vec3(r.get("origin"), [8.0; 3]), axis, angle))
        });
        built.push(Element { from, to, faces, rotation });
    }
    if built.is_empty() {
        return None;
    }
    Some(Render::Model { elements: built, gui, lit })
}

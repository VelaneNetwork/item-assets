//! Inventory icons for Minecraft items, rendered from the official client jar and resource packs, plus player
//! heads and front views from skins. Nothing of Mojang's is bundled: callers bring the jar.

pub mod anim;
pub mod banner;
pub mod inventory;
pub mod model;
mod render;
pub mod skin;
mod webp;
mod zip;

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::{Arc, Mutex};

use image::RgbaImage;

type Files = HashMap<String, Vec<u8>>;

/// Files of the client jar and of resource packs layered over it; later layers win.
pub struct Assets {
    layers: Vec<Arc<Files>>,
    decoded: Mutex<HashMap<String, Option<Arc<RgbaImage>>>>,
    animations: Mutex<HashMap<String, Option<Arc<anim::Animation>>>>,
}

fn wanted(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("assets/") else {
        return false;
    };
    let Some((_, path)) = rest.split_once('/') else {
        return false;
    };
    (path.starts_with("textures/") && (name.ends_with(".png") || name.ends_with(".png.mcmeta")))
        || ((path.starts_with("models/") || path.starts_with("items/")) && name.ends_with(".json"))
}

impl Assets {
    /// The textures, models and item definitions of a client jar or resource pack.
    pub fn from_zip(zip: &[u8]) -> Result<Assets, String> {
        Ok(Assets::from_files(zip::read(zip, wanted)?))
    }

    pub fn from_files(files: HashMap<String, Vec<u8>>) -> Assets {
        Assets { layers: vec![Arc::new(files)], decoded: Mutex::default(), animations: Mutex::default() }
    }

    /// These assets with a resource pack on top. The base layers are shared, not copied.
    pub fn with_pack(&self, zip: &[u8]) -> Result<Assets, String> {
        let mut layers = self.layers.clone();
        layers.push(Arc::new(zip::read(zip, wanted)?));
        Ok(Assets { layers, decoded: Mutex::default(), animations: Mutex::default() })
    }

    /// Every file name, from all layers; may repeat.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.layers.iter().flat_map(|layer| layer.keys()).map(String::as_str)
    }

    pub fn get(&self, path: &str) -> Option<&[u8]> {
        self.layers.iter().rev().find_map(|layer| layer.get(path)).map(Vec::as_slice)
    }

    pub(crate) fn has(&self, path: &str) -> bool {
        self.get(path).is_some()
    }

    pub(crate) fn json(&self, path: &str) -> Option<serde_json::Value> {
        serde_json::from_slice(self.get(path)?).ok()
    }

    /// A decoded texture; animated strips are cut to their first frame.
    pub fn image(&self, path: &str) -> Option<Arc<RgbaImage>> {
        if let Some(hit) = self.decoded.lock().unwrap_or_else(|e| e.into_inner()).get(path) {
            return hit.clone();
        }
        let decoded = self.get(path).and_then(|bytes| image::load_from_memory(bytes).ok()).map(|image| {
            let mut image = image.to_rgba8();
            let w = image.width();
            if image.height() > w && w > 0 {
                image = image::imageops::crop_imm(&image, 0, 0, w, w).to_image();
            }
            Arc::new(image)
        });
        self.decoded.lock().unwrap_or_else(|e| e.into_inner()).insert(path.to_owned(), decoded.clone());
        decoded
    }

    /// Item ids with a definition in `namespace`, sorted, without `air`.
    pub fn items(&self, namespace: &str) -> Vec<String> {
        let prefix = format!("assets/{namespace}/items/");
        let mut ids: Vec<String> = self
            .layers
            .iter()
            .flat_map(|layer| layer.keys())
            .filter_map(|name| name.strip_prefix(&prefix)?.strip_suffix(".json"))
            .filter(|id| *id != "air" && !id.contains('/'))
            .map(str::to_owned)
            .collect();
        ids.sort();
        ids.dedup();
        ids
    }
}

/// The icon of an item as the inventory shows it, `size` x `size` pixels. `id` is `oak_log`, `minecraft:oak_log`
/// or `namespace:id` for items from a resource pack.
pub fn render_item(assets: &Assets, id: &str, size: u32) -> Option<RgbaImage> {
    render_item_styled(assets, id, size, &Style::default())
}

/// What an item stack adds to the plain icon. Build it with `..Default::default()` so new fields keep compiling.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Style {
    /// The enchantment shimmer.
    pub glint: bool,
    /// Replaces the dye, potion or firework color of the layers that have one: leather armor, potions, tipped
    /// arrows, firework stars, filled maps. For banners and shields it is the base color.
    pub color: Option<[u8; 3]>,
    /// Pattern layers of banners and shields, bottom first; at most [`banner::MAX_PATTERNS`] are drawn.
    pub patterns: Vec<banner::Pattern>,
}

/// [`render_item`] with glint, color and patterns.
pub fn render_item_styled(assets: &Assets, id: &str, size: u32, style: &Style) -> Option<RgbaImage> {
    let render = model::render_with(assets, id, style.color, &style.patterns)?;
    let mut icon = render::draw(assets, &render, style.color, size.clamp(1, 1024), None);
    if style.glint {
        render::glint(assets, &mut icon, 0.0);
    }
    Some(icon)
}

pub use anim::{Frame, render_item_frames};

/// A WebP of animation frames, looping; one frame gives a still WebP. Lossless, like the PNGs.
pub fn webp(frames: &[Frame]) -> Vec<u8> {
    webp::encode(frames)
}

pub fn png(image: &RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    image.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png).expect("encoding to memory");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_of(color: [u8; 4], w: u32, h: u32) -> Vec<u8> {
        png(&RgbaImage::from_pixel(w, h, image::Rgba(color)))
    }

    fn assets() -> Assets {
        let mut files = Files::new();
        let mut put = |name: &str, body: &str| files.insert(name.to_owned(), body.as_bytes().to_vec());
        put("assets/minecraft/models/item/generated.json", r#"{"parent":"builtin/generated"}"#);
        put(
            "assets/minecraft/items/ruby.json",
            r#"{"model":{"type":"minecraft:model","model":"minecraft:item/ruby"}}"#,
        );
        put(
            "assets/minecraft/models/item/ruby.json",
            r##"{"parent":"item/generated","textures":{"layer0":"item/ruby"}}"##,
        );
        put(
            "assets/minecraft/models/block/cube_all.json",
            r##"{"elements":[{"from":[0,0,0],"to":[16,16,16],"faces":{"up":{"texture":"#all"},"north":{"texture":"#all"},"west":{"texture":"#all"},"south":{"texture":"#all"},"east":{"texture":"#all"},"down":{"texture":"#all"}}}]}"##,
        );
        put(
            "assets/minecraft/items/stone.json",
            r#"{"model":{"type":"minecraft:model","model":"minecraft:block/stone"}}"#,
        );
        put(
            "assets/minecraft/models/block/stone.json",
            r#"{"parent":"block/cube_all","textures":{"all":"block/stone"}}"#,
        );
        files.insert("assets/minecraft/textures/item/ruby.png".into(), png_of([200, 0, 0, 255], 16, 32));
        files.insert("assets/minecraft/textures/block/stone.png".into(), png_of([128, 128, 128, 255], 16, 16));
        Assets::from_files(files)
    }

    #[test]
    fn flat_items_fill_the_icon() {
        let icon = render_item(&assets(), "ruby", 32).unwrap();
        assert_eq!(icon.dimensions(), (32, 32));
        assert_eq!(icon.get_pixel(0, 0), &image::Rgba([200, 0, 0, 255]));
    }

    #[test]
    fn blocks_are_drawn_from_above_with_shaded_sides() {
        let icon = render_item(&assets(), "minecraft:stone", 64).unwrap();
        assert_eq!(icon.get_pixel(0, 0)[3], 0, "corners stay empty");
        assert_eq!(icon.get_pixel(32, 12), &image::Rgba([128, 128, 128, 255]), "top is unshaded");
        let left = icon.get_pixel(18, 40);
        let right = icon.get_pixel(46, 40);
        assert!(left[0] > right[0] && right[0] > 0, "left {left:?} lighter than right {right:?}");
    }

    #[test]
    fn style_color_replaces_dyeable_tints_only() {
        let mut files = Files::new();
        let mut put = |name: &str, body: &str| files.insert(name.to_owned(), body.as_bytes().to_vec());
        put("assets/minecraft/models/item/generated.json", r#"{"parent":"builtin/generated"}"#);
        put(
            "assets/minecraft/items/cap.json",
            r#"{"model":{"type":"model","model":"item/cap","tints":[{"type":"minecraft:dye","default":-6265536},{"type":"minecraft:constant","value":255}]}}"#,
        );
        put("assets/minecraft/models/item/cap.json", r#"{"parent":"item/generated","textures":{"layer0":"item/cap"}}"#);
        files.insert("assets/minecraft/textures/item/cap.png".into(), png_of([255, 255, 255, 255], 16, 16));
        let assets = Assets::from_files(files);
        let plain = render_item(&assets, "cap", 16).unwrap();
        assert_eq!(plain.get_pixel(0, 0), &image::Rgba([0xa0, 0x65, 0x40, 255]));
        let style = Style { color: Some([10, 20, 30]), ..Default::default() };
        let dyed = render_item_styled(&assets, "cap", 16, &style).unwrap();
        assert_eq!(dyed.get_pixel(0, 0), &image::Rgba([10, 20, 30, 255]));
        let ruby = render_item_styled(&self::assets(), "ruby", 16, &style).unwrap();
        assert_eq!(ruby.get_pixel(0, 0), &image::Rgba([200, 0, 0, 255]), "no tint, no change");
    }

    #[test]
    fn glint_brightens_drawn_pixels_only() {
        let mut assets = assets();
        let mut files = (*assets.layers[0]).clone();
        files.insert(
            "assets/minecraft/textures/misc/enchanted_glint_item.png".into(),
            png_of([128, 64, 255, 255], 8, 8),
        );
        assets.layers = vec![Arc::new(files)];
        let style = Style { glint: true, ..Default::default() };
        let ruby = render_item_styled(&assets, "ruby", 16, &style).unwrap();
        assert_eq!(ruby.get_pixel(0, 0), &image::Rgba([236, 9, 143, 255]));
        let stone = render_item_styled(&assets, "stone", 64, &style).unwrap();
        assert_eq!(stone.get_pixel(0, 0)[3], 0, "transparent corners stay transparent");
    }

    #[test]
    fn packs_layer_over_the_base() {
        let base = assets();
        assert_eq!(base.items("minecraft"), vec!["ruby", "stone"]);
        assert!(render_item(&base, "velane:gem", 16).is_none());
        let mut pack = Files::new();
        pack.insert(
            "assets/velane/items/gem.json".into(),
            br#"{"model":{"type":"minecraft:model","model":"velane:gem"}}"#.to_vec(),
        );
        pack.insert(
            "assets/velane/models/gem.json".into(),
            br#"{"parent":"minecraft:item/generated","textures":{"layer0":"velane:gem"}}"#.to_vec(),
        );
        pack.insert("assets/velane/textures/gem.png".into(), png_of([0, 0, 200, 255], 16, 16));
        let layered = Assets {
            layers: vec![base.layers[0].clone(), Arc::new(pack)],
            decoded: Mutex::default(),
            animations: Mutex::default(),
        };
        assert_eq!(layered.items("velane"), vec!["gem"]);
        assert_eq!(render_item(&layered, "velane:gem", 16).unwrap().get_pixel(3, 3), &image::Rgba([0, 0, 200, 255]));
    }
}

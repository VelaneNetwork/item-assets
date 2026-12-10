//! Banners and shields, which the game draws with entity models: rebuilt here as model elements so the regular
//! renderer can draw them, with the base color and pattern layers on the front.

use crate::Assets;
use crate::model::{Element, Face, FaceName, Tint, Vec3};

/// One pattern layer: a dye color and a pattern name like `stripe_top` or `creeper`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    pub color: [u8; 3],
    pub pattern: String,
}

/// The game draws at most this many layers.
pub const MAX_PATTERNS: usize = 16;

const DYES: [(&str, u32); 16] = [
    ("white", 0xF9FFFE),
    ("orange", 0xF9801D),
    ("magenta", 0xC74EBD),
    ("light_blue", 0x3AB3DA),
    ("yellow", 0xFED83D),
    ("lime", 0x80C71F),
    ("pink", 0xF38BAA),
    ("gray", 0x474F52),
    ("light_gray", 0x9D9D97),
    ("cyan", 0x169C9C),
    ("purple", 0x8932B8),
    ("blue", 0x3C44AA),
    ("brown", 0x835432),
    ("green", 0x5E7C16),
    ("red", 0xB02E26),
    ("black", 0x1D1D21),
];

/// The color the game tints banners, shields and beds with for a dye name like `light_blue`.
pub fn dye(name: &str) -> Option<[u8; 3]> {
    let name = name.strip_prefix("minecraft:").unwrap_or(name);
    DYES.iter().find(|(dye, _)| *dye == name).map(|(_, c)| [(c >> 16) as u8, (c >> 8) as u8, *c as u8])
}

/// Pattern names the assets have a texture for, sorted.
pub fn patterns(assets: &Assets) -> Vec<String> {
    let mut names: Vec<String> = assets
        .files()
        .filter_map(|name| name.strip_prefix("assets/minecraft/textures/entity/banner/")?.strip_suffix(".png"))
        .filter(|name| !matches!(*name, "base" | "banner_base"))
        .map(str::to_owned)
        .collect();
    names.sort();
    names.dedup();
    names
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Banner,
    Shield,
}

/// A box of an entity model in its own pixels (y down), with its texture offset.
struct Cube {
    at: Vec3,
    size: Vec3,
    tex: [f32; 2],
}

/// The game turns entity models upside down and back to front (`scale` with negative y and z) and moves them by
/// `translation` pixels. Positions are mirrored in x around the block center, which puts the shield where the game
/// shows it with the same `display.gui` the block models use; banners sit on that center anyway.
fn element(cube: &Cube, translation: Vec3, scale: Vec3, faces: &[(FaceName, String, Option<Tint>)]) -> Element {
    let ends = |i: usize| {
        let a = translation[i] + scale[i] * cube.at[i];
        let b = translation[i] + scale[i] * (cube.at[i] + cube.size[i]);
        (a.min(b), a.max(b))
    };
    let (x, y, z) = (ends(0), ends(1), ends(2));
    let x = (16.0 - x.1, 16.0 - x.0);
    let [w, h, d] = cube.size;
    let [u, v] = cube.tex;
    let px = |rect: [f32; 4]| rect.map(|c| c / 4.0);
    let built = faces
        .iter()
        .map(|(name, texture, tint)| {
            let uv = match name {
                FaceName::Up => [u + d, v, u + d + w, v + d],
                FaceName::Down => [u + d + w, v, u + d + 2.0 * w, v + d],
                FaceName::South => [u + d, v + d, u + d + w, v + d + h],
                FaceName::North => [u + 2.0 * d + w, v + d, u + 2.0 * d + 2.0 * w, v + d + h],
                FaceName::West => [u, v + d, u + d, v + d + h],
                FaceName::East => [u + d + w, v + d, u + 2.0 * d + w, v + d + h],
            };
            Face { name: *name, texture: texture.clone(), uv: px(uv), rotation: 0, tint: *tint }
        })
        .collect();
    Element { from: [x.0, y.0, z.0], to: [x.1, y.1, z.1], faces: built, rotation: None }
}

const ALL: [FaceName; 6] =
    [FaceName::Up, FaceName::Down, FaceName::North, FaceName::South, FaceName::East, FaceName::West];

/// The elements of a banner or shield item. `base` is the base color; a shield without base and patterns shows
/// plain wood. Like the game, base and patterns cover the whole flag or plate, each side from its part of the texture.
pub(crate) fn elements(assets: &Assets, kind: Kind, base: Option<[u8; 3]>, patterns: &[Pattern]) -> Vec<Element> {
    let (folder, translation, scale, body, front) = match kind {
        Kind::Banner => (
            "banner",
            [8.0, 0.0, 8.0],
            [2.0 / 3.0, -2.0 / 3.0, -2.0 / 3.0],
            vec![
                Cube { at: [-1.0, -42.0, -1.0], size: [2.0, 42.0, 2.0], tex: [44.0, 0.0] },
                Cube { at: [-10.0, -44.0, -1.0], size: [20.0, 2.0, 2.0], tex: [0.0, 42.0] },
            ],
            Cube { at: [-10.0, -44.0, -2.0], size: [20.0, 40.0, 1.0], tex: [0.0, 0.0] },
        ),
        Kind::Shield => (
            "shield",
            [0.0; 3],
            [1.0, -1.0, -1.0],
            vec![Cube { at: [-1.0, -3.0, -1.0], size: [2.0, 6.0, 6.0], tex: [26.0, 0.0] }],
            Cube { at: [-6.0, -11.0, -2.0], size: [12.0, 22.0, 1.0], tex: [0.0, 0.0] },
        ),
    };
    let decorated = kind == Kind::Banner || base.is_some() || !patterns.is_empty();
    let wood = match (kind, decorated) {
        (Kind::Banner, _) => "minecraft:entity/banner/banner_base",
        (Kind::Shield, true) => "minecraft:entity/shield/shield_base",
        (Kind::Shield, false) => "minecraft:entity/shield/shield_base_nopattern",
    };
    let all = |texture: &str, tint: Option<Tint>| -> Vec<(FaceName, String, Option<Tint>)> {
        ALL.iter().map(|face| (*face, texture.to_owned(), tint)).collect()
    };
    let mut out: Vec<Element> = body.iter().map(|cube| element(cube, translation, scale, &all(wood, None))).collect();
    out.push(element(&front, translation, scale, &all(wood, None)));
    if !decorated {
        return out;
    }
    let tint = |rgb: [u8; 3]| Some(Tint { rgb, dyeable: false });
    let base = base.or(dye("white")).unwrap_or([255; 3]);
    out.push(element(&front, translation, scale, &all(&format!("minecraft:entity/{folder}/base"), tint(base))));
    for layer in patterns.iter().take(MAX_PATTERNS) {
        let texture = format!("minecraft:entity/{folder}/{}", layer.pattern);
        if !assets.has(&format!("assets/minecraft/textures/entity/{folder}/{}.png", layer.pattern)) {
            continue;
        }
        out.push(element(&front, translation, scale, &all(&texture, tint(layer.color))));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Style, png, render_item, render_item_styled};

    fn assets() -> Assets {
        let solid = |c: [u8; 4]| png(&image::RgbaImage::from_pixel(64, 64, image::Rgba(c)));
        let mut files = std::collections::HashMap::new();
        files.insert(
            "assets/minecraft/items/red_banner.json".to_owned(),
            br#"{"model":{"type":"special","base":"item/template_banner","model":{"type":"banner","color":"red"}}}"#
                .to_vec(),
        );
        files.insert(
            "assets/minecraft/models/item/template_banner.json".to_owned(),
            br#"{"gui_light":"front","display":{"gui":{"rotation":[0,0,0],"translation":[0,-6,0],"scale":[0.5,0.5,0.5]}}}"#
                .to_vec(),
        );
        files.insert("assets/minecraft/textures/entity/banner/banner_base.png".into(), solid([90, 60, 30, 255]));
        files.insert("assets/minecraft/textures/entity/banner/base.png".into(), solid([255, 255, 255, 255]));
        files.insert("assets/minecraft/textures/entity/banner/cross.png".into(), solid([255, 255, 255, 255]));
        Assets::from_files(files)
    }

    #[test]
    fn dyes_by_name() {
        assert_eq!(dye("red"), Some([0xB0, 0x2E, 0x26]));
        assert_eq!(dye("minecraft:light_blue"), Some([0x3A, 0xB3, 0xDA]));
        assert_eq!(dye("teal"), None);
        assert_eq!(patterns(&assets()), vec!["cross"]);
    }

    #[test]
    fn banners_show_their_color_and_patterns() {
        let assets = assets();
        let plain = render_item(&assets, "red_banner", 64).unwrap();
        assert_eq!(plain.get_pixel(32, 24), &image::Rgba([0xB0, 0x2E, 0x26, 255]));
        let style = Style {
            patterns: vec![Pattern { color: dye("blue").unwrap(), pattern: "cross".into() }],
            ..Default::default()
        };
        let crossed = render_item_styled(&assets, "red_banner", 64, &style).unwrap();
        assert_eq!(crossed.get_pixel(32, 24), &image::Rgba([0x3C, 0x44, 0xAA, 255]));
        let unknown = Style { patterns: vec![Pattern { color: [0; 3], pattern: "nope".into() }], ..Default::default() };
        assert_eq!(render_item_styled(&assets, "red_banner", 64, &unknown).unwrap(), plain);
    }
}

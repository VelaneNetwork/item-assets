//! Moving icons: textures with `.mcmeta` animations, items that step through models (clock, compass) and the
//! glint, as frames for an animated WebP.

use std::sync::Arc;

use image::{RgbaImage, imageops};
use serde_json::Value;

use crate::{Assets, Style, model, render};

/// One game tick, the unit of `.mcmeta` frame times.
const TICK_MS: u32 = 50;
/// Clocks and compasses show each of their models this many ticks.
const DISPATCH_TICKS: u32 = 1;
/// One pass of the glint.
const GLINT_TICKS: u32 = 60;
/// Longer loops (prismarine takes 5.5 minutes) are sampled, not drawn tick by tick.
const MAX_FRAMES: u32 = 64;
const MAX_TICKS: u32 = 20 * 60 * 10;

/// A frame of an animated icon and how long it shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub image: RgbaImage,
    pub millis: u32,
}

/// A texture's `.mcmeta` animation: its frames cut from the strip and the order they show in.
pub(crate) struct Animation {
    frames: Vec<Arc<RgbaImage>>,
    sequence: Vec<(usize, u32)>,
    interpolate: bool,
}

impl Animation {
    fn parse(image: &RgbaImage, meta: &Value) -> Option<Animation> {
        let animation = meta.get("animation")?;
        let (width, height) = image.dimensions();
        let number = |key: &str| animation.get(key).and_then(Value::as_u64).map(|n| n as u32);
        let w = number("width").unwrap_or(width.min(height));
        let h = number("height").unwrap_or(w);
        if w == 0 || h == 0 || w > width || h > height {
            return None;
        }
        let columns = width / w;
        let count = (columns * (height / h)) as usize;
        let frames = (0..count as u32)
            .map(|i| Arc::new(imageops::crop_imm(image, i % columns * w, i / columns * h, w, h).to_image()))
            .collect();
        let frametime = number("frametime").unwrap_or(1).max(1);
        let sequence: Vec<(usize, u32)> = match animation.get("frames").and_then(Value::as_array) {
            Some(list) => list
                .iter()
                .filter_map(|frame| {
                    let (index, time) = match frame {
                        Value::Number(n) => (n.as_u64()?, frametime),
                        _ => (
                            frame.get("index")?.as_u64()?,
                            frame.get("time").and_then(Value::as_u64).map_or(frametime, |t| t as u32),
                        ),
                    };
                    ((index as usize) < count).then_some((index as usize, time.max(1)))
                })
                .collect(),
            None => (0..count).map(|i| (i, frametime)).collect(),
        };
        let interpolate = animation.get("interpolate").and_then(Value::as_bool).unwrap_or(false);
        (sequence.len() > 1).then_some(Animation { frames, sequence, interpolate })
    }

    pub(crate) fn cycle(&self) -> u32 {
        self.sequence.iter().map(|(_, time)| time).sum()
    }

    /// The texture at `tick`; interpolated animations blend into the next frame like the game does.
    pub(crate) fn at(&self, tick: u32) -> Arc<RgbaImage> {
        let mut t = tick % self.cycle().max(1);
        for (i, (index, time)) in self.sequence.iter().enumerate() {
            if t >= *time {
                t -= time;
                continue;
            }
            let current = &self.frames[*index];
            if !self.interpolate || t == 0 {
                return current.clone();
            }
            let next = &self.frames[self.sequence[(i + 1) % self.sequence.len()].0];
            let f = t as f32 / *time as f32;
            return Arc::new(RgbaImage::from_fn(current.width(), current.height(), |x, y| {
                let (a, b) = (current.get_pixel(x, y), next.get_pixel(x, y));
                image::Rgba(std::array::from_fn(|c| (a[c] as f32 + (b[c] as f32 - a[c] as f32) * f).round() as u8))
            }));
        }
        self.frames[self.sequence[0].0].clone()
    }
}

impl Assets {
    /// The animation of a texture with a `.mcmeta` next to it, `None` for still textures.
    pub(crate) fn animation(&self, path: &str) -> Option<Arc<Animation>> {
        let mut cache = self.animations.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(hit) = cache.get(path) {
            return hit.clone();
        }
        let parsed = self.json(&format!("{path}.mcmeta")).and_then(|meta| {
            let image = image::load_from_memory(self.get(path)?).ok()?.to_rgba8();
            Animation::parse(&image, &meta).map(Arc::new)
        });
        cache.insert(path.to_owned(), parsed.clone());
        parsed
    }
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// The icon over one loop of everything that moves in it. A still icon is one frame.
pub fn render_item_frames(assets: &Assets, id: &str, size: u32, style: &Style) -> Option<Vec<Frame>> {
    let size = size.clamp(1, 1024);
    let renders = match model::dispatch_renders(assets, id, style.color, &style.patterns) {
        Some(renders) => renders,
        None => vec![model::render_with(assets, id, style.color, &style.patterns)?],
    };
    let mut cycles = Vec::new();
    if renders.len() > 1 {
        cycles.push(renders.len() as u32 * DISPATCH_TICKS);
    }
    if style.glint {
        cycles.push(GLINT_TICKS);
    }
    let mut textures: Vec<String> = renders.iter().flat_map(render::textures).collect();
    textures.sort();
    textures.dedup();
    cycles.extend(textures.iter().filter_map(|path| assets.animation(path)).map(|a| a.cycle()));
    let lcm = cycles.iter().try_fold(1u32, |acc, c| {
        let next = acc / gcd(acc, *c) * c;
        (next <= MAX_TICKS).then_some(next)
    });
    let length = lcm.unwrap_or_else(|| cycles.iter().copied().max().unwrap_or(1).min(MAX_TICKS));
    let step = length.div_ceil(MAX_FRAMES).max(1);

    let mut frames: Vec<Frame> = Vec::new();
    for tick in (0..length).step_by(step as usize) {
        let render = &renders[(tick / DISPATCH_TICKS) as usize % renders.len()];
        let mut image = render::draw(assets, render, style.color, size, Some(tick));
        if style.glint {
            render::glint(assets, &mut image, (tick % GLINT_TICKS) as f32 / GLINT_TICKS as f32);
        }
        let millis = step.min(length - tick) * TICK_MS;
        match frames.last_mut() {
            Some(last) if last.image == image => last.millis += millis,
            _ => frames.push(Frame { image, millis }),
        }
    }
    Some(frames)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::{png, render_item};

    fn assets(mcmeta: &str) -> Assets {
        let mut strip = RgbaImage::from_pixel(16, 32, image::Rgba([200, 0, 0, 255]));
        for y in 16..32 {
            for x in 0..16 {
                strip.put_pixel(x, y, image::Rgba([0, 0, 200, 255]));
            }
        }
        let mut files = HashMap::new();
        let mut put = |name: &str, body: &str| files.insert(name.to_owned(), body.as_bytes().to_vec());
        put("assets/minecraft/models/item/generated.json", r#"{"parent":"builtin/generated"}"#);
        put("assets/minecraft/models/item/gem.json", r#"{"parent":"item/generated","textures":{"layer0":"item/gem"}}"#);
        put("assets/minecraft/textures/item/gem.png.mcmeta", mcmeta);
        files.insert("assets/minecraft/textures/item/gem.png".into(), png(&strip));
        Assets::from_files(files)
    }

    #[test]
    fn mcmeta_frames_with_their_times() {
        let assets = assets(r#"{"animation":{"frametime":2,"frames":[1,{"index":0,"time":4}]}}"#);
        let frames = render_item_frames(&assets, "gem", 16, &Style::default()).unwrap();
        assert_eq!(frames.iter().map(|f| f.millis).collect::<Vec<_>>(), vec![100, 200]);
        assert_eq!(frames[0].image.get_pixel(0, 0), &image::Rgba([0, 0, 200, 255]));
        assert_eq!(frames[1].image.get_pixel(0, 0), &image::Rgba([200, 0, 0, 255]));
        let still = render_item(&assets, "gem", 16).unwrap();
        assert_eq!(still.get_pixel(0, 0), &image::Rgba([200, 0, 0, 255]), "PNGs show the top frame");
    }

    #[test]
    fn interpolated_frames_blend() {
        let assets = assets(r#"{"animation":{"frametime":4,"interpolate":true}}"#);
        let frames = render_item_frames(&assets, "gem", 16, &Style::default()).unwrap();
        assert_eq!(frames.len(), 8);
        assert_eq!(frames[2].image.get_pixel(0, 0), &image::Rgba([100, 0, 100, 255]));
    }

    #[test]
    fn still_items_are_one_frame() {
        let assets = assets("{}");
        let frames = render_item_frames(&assets, "gem", 16, &Style::default()).unwrap();
        assert_eq!(frames.len(), 1);
    }
}

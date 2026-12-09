//! Heads and front views from a player skin. Works with 64x64 skins, legacy 64x32 skins and HD skins.

use image::{Rgba, RgbaImage, imageops};

struct Skin<'a> {
    image: &'a RgbaImage,
    /// Pixels per skin unit: 1 for 64 px wide skins, 2 for 128 and so on.
    r: u32,
    legacy: bool,
}

impl Skin<'_> {
    fn new(image: &RgbaImage) -> Option<Skin<'_>> {
        let w = image.width();
        let r = w / 64;
        let legacy = image.height() * 2 == w;
        (r > 0 && w.is_multiple_of(64) && (image.height() == w || legacy)).then_some(Skin { image, r, legacy })
    }

    /// Copies a w x h part from (sx, sy) to (dx, dy) of `out`, all in skin units. Base layers are drawn opaque, like the game.
    fn blit(
        &self,
        out: &mut RgbaImage,
        (sx, sy, w, h): (u32, u32, u32, u32),
        (dx, dy): (u32, u32),
        overlay: bool,
        mirror: bool,
    ) {
        let r = self.r;
        for y in 0..h * r {
            for x in 0..w * r {
                let source_x = if mirror { sx * r + w * r - 1 - x } else { sx * r + x };
                let mut p = *self.image.get_pixel(source_x, sy * r + y);
                if !overlay {
                    p[3] = 255;
                } else if p[3] == 0 {
                    continue;
                }
                blend(out.get_pixel_mut(dx * r + x, dy * r + y), p);
            }
        }
    }

    /// Old skins often fill the hat with an opaque colour; the game treats a fully opaque hat as no hat.
    fn has_hat(&self) -> bool {
        if !self.legacy {
            return true;
        }
        let r = self.r;
        (40 * r..48 * r).any(|x| (8 * r..16 * r).any(|y| self.image.get_pixel(x, y)[3] < 255))
    }
}

fn blend(dst: &mut Rgba<u8>, src: Rgba<u8>) {
    let a = src[3] as u32;
    if a == 255 {
        *dst = src;
        return;
    }
    let da = dst[3] as u32;
    let out_a = a + da * (255 - a) / 255;
    if out_a == 0 {
        return;
    }
    for i in 0..3 {
        dst[i] = ((src[i] as u32 * a + dst[i] as u32 * da * (255 - a) / 255) / out_a) as u8;
    }
    dst[3] = out_a as u8;
}

fn scale(image: &RgbaImage, width: u32, height: u32) -> RgbaImage {
    imageops::resize(image, width, height, imageops::FilterType::Nearest)
}

/// The face with the hat layer, `size` x `size` pixels. `None` when the image is no skin.
pub fn head(skin: &RgbaImage, size: u32) -> Option<RgbaImage> {
    let skin = Skin::new(skin)?;
    let mut out = RgbaImage::new(8 * skin.r, 8 * skin.r);
    skin.blit(&mut out, (8, 8, 8, 8), (0, 0), false, false);
    if skin.has_hat() {
        skin.blit(&mut out, (40, 8, 8, 8), (0, 0), true, false);
    }
    Some(scale(&out, size, size))
}

/// The whole player seen from the front, `height` pixels high and half as wide. `slim` is the Alex model with
/// three pixel arms.
pub fn body(skin: &RgbaImage, slim: bool, height: u32) -> Option<RgbaImage> {
    let s = Skin::new(skin)?;
    let arm = if slim { 3 } else { 4 };
    let mut out = RgbaImage::new(16 * s.r, 32 * s.r);
    s.blit(&mut out, (8, 8, 8, 8), (4, 0), false, false);
    s.blit(&mut out, (20, 20, 8, 12), (4, 8), false, false);
    s.blit(&mut out, (44, 20, arm, 12), (4 - arm, 8), false, false);
    s.blit(&mut out, (4, 20, 4, 12), (4, 20), false, false);
    if s.legacy {
        s.blit(&mut out, (44, 20, arm, 12), (12, 8), false, true);
        s.blit(&mut out, (4, 20, 4, 12), (8, 20), false, true);
    } else {
        s.blit(&mut out, (36, 52, arm, 12), (12, 8), false, false);
        s.blit(&mut out, (20, 52, 4, 12), (8, 20), false, false);
        s.blit(&mut out, (20, 36, 8, 12), (4, 8), true, false);
        s.blit(&mut out, (44, 36, arm, 12), (4 - arm, 8), true, false);
        s.blit(&mut out, (52, 52, arm, 12), (12, 8), true, false);
        s.blit(&mut out, (4, 36, 4, 12), (4, 20), true, false);
        s.blit(&mut out, (4, 52, 4, 12), (8, 20), true, false);
    }
    if s.has_hat() {
        s.blit(&mut out, (40, 8, 8, 8), (4, 0), true, false);
    }
    Some(scale(&out, (height / 2).max(1), height))
}

/// One visible side of the head cube on screen: where texel (0,0) lands, the screen step per texel along u and v,
/// the texture rectangle in skin units and a light factor.
struct Face {
    origin: (f32, f32),
    u: (f32, f32),
    v: (f32, f32),
    tex: (u32, u32),
    light: f32,
    overlay: bool,
}

const COS30: f32 = 0.866_025_4;

/// Screen position of a cube point: `a` along the front, `b` down, `c` into the depth.
fn project(a: f32, b: f32, c: f32) -> (f32, f32) {
    ((a + c) * COS30, (a - c) * 0.5 + b)
}

/// Front, the player's left side and the top, for the head and then for the hat half a unit larger.
fn faces(hat: bool) -> Vec<Face> {
    let mut out = Vec::new();
    let layers: &[(f32, f32, u32, bool)] =
        if hat { &[(0.0, 8.0, 0, false), (-0.5, 8.5, 32, true)] } else { &[(0.0, 8.0, 0, false)] };
    for &(lo, hi, dx, overlay) in layers {
        let step = (hi - lo) / 8.0;
        let along_front = (COS30 * step, 0.5 * step);
        let down = (0.0, step);
        let into_depth = (COS30 * step, -0.5 * step);
        let towards_front = (-into_depth.0, -into_depth.1);
        out.push(Face { origin: project(lo, lo, lo), u: along_front, v: down, tex: (8 + dx, 8), light: 0.82, overlay });
        out.push(Face { origin: project(hi, lo, lo), u: into_depth, v: down, tex: (16 + dx, 8), light: 0.66, overlay });
        out.push(Face {
            origin: project(lo, lo, hi),
            u: along_front,
            v: towards_front,
            tex: (8 + dx, 0),
            light: 1.0,
            overlay,
        });
    }
    out
}

/// An isometric 3D head with the hat layer, `size` x `size` pixels, four samples per pixel. `None` when the image is
/// no skin.
pub fn head_iso(skin: &RgbaImage, size: u32) -> Option<RgbaImage> {
    let s = Skin::new(skin)?;
    let faces = faces(s.has_hat());
    let r = s.r as f32;
    // Screen extent of the hat cube.
    let (min_x, max_x, min_y, max_y) = (-COS30, 17.0 * COS30, -5.0f32, 13.0f32);
    let scale = size as f32 / (max_x - min_x).max(max_y - min_y);
    let off_x = (size as f32 - (max_x - min_x) * scale) / 2.0;
    let off_y = (size as f32 - (max_y - min_y) * scale) / 2.0;
    let sample = |sx: f32, sy: f32| {
        let (px, py) = ((sx - off_x) / scale + min_x, (sy - off_y) / scale + min_y);
        let mut color = Rgba([0, 0, 0, 0]);
        for face in &faces {
            let det = face.u.0 * face.v.1 - face.u.1 * face.v.0;
            let (dx, dy) = (px - face.origin.0, py - face.origin.1);
            let a = (dx * face.v.1 - dy * face.v.0) / det;
            let b = (face.u.0 * dy - face.u.1 * dx) / det;
            if !(0.0..8.0).contains(&a) || !(0.0..8.0).contains(&b) {
                continue;
            }
            let x = face.tex.0 * s.r + (a * r) as u32;
            let y = face.tex.1 * s.r + (b * r) as u32;
            let mut p = *s.image.get_pixel(x, y);
            if !face.overlay {
                p[3] = 255;
            } else if p[3] == 0 {
                continue;
            }
            for c in p.0.iter_mut().take(3) {
                *c = (*c as f32 * face.light).round() as u8;
            }
            blend(&mut color, p);
        }
        color
    };
    Some(RgbaImage::from_fn(size, size, |x, y| {
        let (x, y) = (x as f32, y as f32);
        let samples = [
            sample(x + 0.25, y + 0.25),
            sample(x + 0.75, y + 0.25),
            sample(x + 0.25, y + 0.75),
            sample(x + 0.75, y + 0.75),
        ];
        let alpha: u32 = samples.iter().map(|p| p[3] as u32).sum();
        if alpha == 0 {
            return Rgba([0, 0, 0, 0]);
        }
        let channel = |i: usize| (samples.iter().map(|p| p[i] as u32 * p[3] as u32).sum::<u32>() / alpha) as u8;
        Rgba([channel(0), channel(1), channel(2), (alpha / 4) as u8])
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skin(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, y| Rgba([x as u8, y as u8, 7, 255]))
    }

    #[test]
    fn head_takes_the_face() {
        let head = head(&skin(64, 64), 16).unwrap();
        assert_eq!(head.dimensions(), (16, 16));
        // The hat is opaque in this skin, so it covers the face.
        assert_eq!(head.get_pixel(0, 0), &Rgba([40, 8, 7, 255]));
    }

    #[test]
    fn legacy_skins_with_opaque_hats_show_the_face() {
        let head = head(&skin(64, 32), 8).unwrap();
        assert_eq!(head.get_pixel(0, 0), &Rgba([8, 8, 7, 255]));
    }

    #[test]
    fn body_has_the_right_shape() {
        let body = body(&skin(64, 64), true, 64).unwrap();
        assert_eq!(body.dimensions(), (32, 64));
        // Slim arms leave the outer column empty.
        assert_eq!(body.get_pixel(0, 20)[3], 0);
        assert!(head(&skin(50, 50), 8).is_none());
    }

    #[test]
    fn iso_head_shows_front_side_and_top() {
        // Red face, green top, yellow left side, transparent hat.
        let mut texture = RgbaImage::new(64, 64);
        for v in 0..8 {
            for u in 0..8 {
                texture.put_pixel(8 + u, 8 + v, Rgba([255, 0, 0, 255]));
                texture.put_pixel(8 + u, v, Rgba([0, 255, 0, 255]));
                texture.put_pixel(16 + u, 8 + v, Rgba([255, 255, 0, 255]));
            }
        }
        let head = head_iso(&texture, 128).unwrap();
        assert_eq!(head.dimensions(), (128, 128));
        assert_eq!(head.get_pixel(0, 0)[3], 0);
        let opaque: Vec<_> = head.pixels().filter(|p| p[3] == 255).collect();
        assert!(opaque.iter().any(|p| p[0] > 150 && p[1] < 50), "front");
        assert!(opaque.iter().any(|p| p[1] > 200 && p[0] < 50), "top");
        assert!(opaque.iter().any(|p| p[0] > 120 && p[1] > 120 && p[2] < 50), "side");
        assert_eq!(head_iso(&skin(128, 128), 32).unwrap().dimensions(), (32, 32));
        assert!(head_iso(&skin(50, 50), 8).is_none());
    }
}

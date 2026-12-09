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
}

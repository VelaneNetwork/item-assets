use image::{Rgba, RgbaImage};

use crate::Assets;
use crate::model::{Element, Face, FaceName, Gui, Render, Vec3, split};

fn rotate([x, y, z]: Vec3, axis: char, degrees: f32) -> Vec3 {
    let (s, c) = degrees.to_radians().sin_cos();
    match axis {
        'x' => [x, y * c - z * s, y * s + z * c],
        'y' => [x * c + z * s, y, -x * s + z * c],
        _ => [x * c - y * s, x * s + y * c, z],
    }
}

fn texture(assets: &Assets, name: &str) -> Option<std::sync::Arc<RgbaImage>> {
    let (ns, path) = split(name);
    assets.image(&format!("assets/{ns}/textures/{path}.png"))
}

fn over(dst: &mut Rgba<u8>, src: [f32; 4]) {
    let a = src[3];
    if a <= 0.0 {
        return;
    }
    let da = dst[3] as f32 / 255.0;
    let out_a = a + da * (1.0 - a);
    for i in 0..3 {
        let d = dst[i] as f32 / 255.0;
        let c = (src[i] * a + d * da * (1.0 - a)) / out_a;
        dst[i] = (c * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    dst[3] = (out_a * 255.0).round() as u8;
}

fn texel(image: &RgbaImage, u: f32, v: f32, tint: Option<[u8; 3]>, shade: f32) -> [f32; 4] {
    let w = image.width();
    let x = ((u / 16.0 * w as f32).floor() as i64).clamp(0, w as i64 - 1) as u32;
    let y = ((v / 16.0 * w as f32).floor() as i64).clamp(0, w as i64 - 1) as u32;
    let p = image.get_pixel(x, y);
    let t = tint.unwrap_or([255, 255, 255]);
    [
        p[0] as f32 / 255.0 * t[0] as f32 / 255.0 * shade,
        p[1] as f32 / 255.0 * t[1] as f32 / 255.0 * shade,
        p[2] as f32 / 255.0 * t[2] as f32 / 255.0 * shade,
        p[3] as f32 / 255.0,
    ]
}

fn flat(assets: &Assets, layers: &[(String, Option<[u8; 3]>)], size: u32) -> RgbaImage {
    let mut out = RgbaImage::new(size, size);
    for (name, tint) in layers {
        let Some(image) = texture(assets, name) else {
            continue;
        };
        for y in 0..size {
            for x in 0..size {
                let u = (x as f32 + 0.5) / size as f32 * 16.0;
                let v = (y as f32 + 0.5) / size as f32 * 16.0;
                over(out.get_pixel_mut(x, y), texel(&image, u, v, *tint, 1.0));
            }
        }
    }
    out
}

/// Corners of a face as seen from outside: top left, top right, bottom right, bottom left.
fn corners(face: FaceName, [x1, y1, z1]: Vec3, [x2, y2, z2]: Vec3) -> [Vec3; 4] {
    match face {
        FaceName::South => [[x1, y2, z2], [x2, y2, z2], [x2, y1, z2], [x1, y1, z2]],
        FaceName::North => [[x2, y2, z1], [x1, y2, z1], [x1, y1, z1], [x2, y1, z1]],
        FaceName::East => [[x2, y2, z2], [x2, y2, z1], [x2, y1, z1], [x2, y1, z2]],
        FaceName::West => [[x1, y2, z1], [x1, y2, z2], [x1, y1, z2], [x1, y1, z1]],
        FaceName::Up => [[x1, y2, z1], [x2, y2, z1], [x2, y2, z2], [x1, y2, z2]],
        FaceName::Down => [[x1, y1, z2], [x2, y1, z2], [x2, y1, z1], [x1, y1, z1]],
    }
}

fn normal(face: FaceName) -> Vec3 {
    match face {
        FaceName::Up => [0.0, 1.0, 0.0],
        FaceName::Down => [0.0, -1.0, 0.0],
        FaceName::North => [0.0, 0.0, -1.0],
        FaceName::South => [0.0, 0.0, 1.0],
        FaceName::East => [1.0, 0.0, 0.0],
        FaceName::West => [-1.0, 0.0, 0.0],
    }
}

fn shade(face: FaceName) -> f32 {
    match face {
        FaceName::Up => 1.0,
        FaceName::Down => 0.5,
        FaceName::North | FaceName::South => 0.8,
        FaceName::East | FaceName::West => 0.6,
    }
}

struct Canvas {
    size: u32,
    color: RgbaImage,
    depth: Vec<f32>,
}

impl Canvas {
    fn triangle(&mut self, p: [[f32; 3]; 3], uv: [[f32; 2]; 3], image: &RgbaImage, tint: Option<[u8; 3]>, light: f32) {
        let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        if area.abs() < 1e-6 {
            return;
        }
        let min_x = p.iter().map(|q| q[0]).fold(f32::MAX, f32::min).floor().max(0.0) as u32;
        let max_x = p.iter().map(|q| q[0]).fold(f32::MIN, f32::max).ceil().min(self.size as f32) as u32;
        let min_y = p.iter().map(|q| q[1]).fold(f32::MAX, f32::min).floor().max(0.0) as u32;
        let max_y = p.iter().map(|q| q[1]).fold(f32::MIN, f32::max).ceil().min(self.size as f32) as u32;
        for y in min_y..max_y {
            for x in min_x..max_x {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let w0 = ((p[1][0] - px) * (p[2][1] - py) - (p[2][0] - px) * (p[1][1] - py)) / area;
                let w1 = ((p[2][0] - px) * (p[0][1] - py) - (p[0][0] - px) * (p[2][1] - py)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                    continue;
                }
                let z = w0 * p[0][2] + w1 * p[1][2] + w2 * p[2][2];
                let index = (y * self.size + x) as usize;
                if z < self.depth[index] - 1e-3 {
                    continue;
                }
                let u = w0 * uv[0][0] + w1 * uv[1][0] + w2 * uv[2][0];
                let v = w0 * uv[0][1] + w1 * uv[1][1] + w2 * uv[2][1];
                let color = texel(image, u, v, tint, light);
                if color[3] < 0.03 {
                    continue;
                }
                over(self.color.get_pixel_mut(x, y), color);
                self.depth[index] = z;
            }
        }
    }
}

fn model(assets: &Assets, elements: &[Element], gui: &Gui, lit: bool, size: u32) -> RgbaImage {
    let ss = if size <= 64 {
        4
    } else if size <= 256 {
        2
    } else {
        1
    };
    let n = size * ss;
    let mut canvas = Canvas { size: n, color: RgbaImage::new(n, n), depth: vec![f32::MIN; (n * n) as usize] };
    let k = n as f32 / 16.0;
    let [rx, ry, rz] = gui.rotation;
    let view = |v: Vec3| rotate(rotate(rotate(v, 'z', rz), 'y', -ry), 'x', rx);
    let place = |element: &Element, p: Vec3| -> [f32; 3] {
        let p = match element.rotation {
            Some((origin, axis, angle)) => {
                let r = rotate([p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]], axis, angle);
                [r[0] + origin[0], r[1] + origin[1], r[2] + origin[2]]
            }
            None => p,
        };
        let c = [(p[0] - 8.0) * gui.scale[0], (p[1] - 8.0) * gui.scale[1], (p[2] - 8.0) * gui.scale[2]];
        let v = view(c);
        let v = [v[0] + gui.translation[0], v[1] + gui.translation[1], v[2] + gui.translation[2]];
        [(v[0] + 8.0) * k, (8.0 - v[1]) * k, v[2]]
    };

    for element in elements {
        for Face { name, texture: tex, uv, rotation, tint } in &element.faces {
            let mut facing = normal(*name);
            if let Some((_, axis, angle)) = element.rotation {
                facing = rotate(facing, axis, angle);
            }
            if view(facing)[2] < -1e-3 {
                continue;
            }
            let Some(image) = texture(assets, tex) else {
                continue;
            };
            let points = corners(*name, element.from, element.to).map(|c| place(element, c));
            let [u1, v1, u2, v2] = *uv;
            let base = [[u1, v1], [u2, v1], [u2, v2], [u1, v2]];
            let turn = (*rotation / 90) as usize;
            let uvs: [[f32; 2]; 4] = std::array::from_fn(|i| base[(i + 4 - turn) % 4]);
            let light = if lit { shade(*name) } else { 1.0 };
            canvas.triangle([points[0], points[1], points[2]], [uvs[0], uvs[1], uvs[2]], &image, *tint, light);
            canvas.triangle([points[0], points[2], points[3]], [uvs[0], uvs[2], uvs[3]], &image, *tint, light);
        }
    }
    downsample(&canvas.color, ss)
}

/// Box filter with premultiplied alpha, so edges of rotated faces come out smooth.
fn downsample(image: &RgbaImage, factor: u32) -> RgbaImage {
    if factor == 1 {
        return image.clone();
    }
    let size = image.width() / factor;
    RgbaImage::from_fn(size, size, |x, y| {
        let mut sum = [0.0f32; 4];
        for dy in 0..factor {
            for dx in 0..factor {
                let p = image.get_pixel(x * factor + dx, y * factor + dy);
                let a = p[3] as f32 / 255.0;
                for i in 0..3 {
                    sum[i] += p[i] as f32 * a;
                }
                sum[3] += a;
            }
        }
        if sum[3] <= 0.0 {
            return Rgba([0, 0, 0, 0]);
        }
        let count = (factor * factor) as f32;
        Rgba([
            (sum[0] / sum[3]).round() as u8,
            (sum[1] / sum[3]).round() as u8,
            (sum[2] / sum[3]).round() as u8,
            (sum[3] / count * 255.0).round() as u8,
        ])
    })
}

pub fn draw(assets: &Assets, render: &Render, size: u32) -> RgbaImage {
    match render {
        Render::Flat(layers) => flat(assets, layers, size),
        Render::Model { elements, gui, lit } => model(assets, elements, gui, *lit, size),
    }
}

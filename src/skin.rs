//! Heads and front views from a player skin. Works with 64x64 skins, legacy 64x32 skins and HD skins.

use image::{Rgba, RgbaImage, imageops};

use crate::Assets;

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

/// Camera angles in degrees. `yaw` walks around the player: 0 looks at the face, 90 at the player's left side, 180 at
/// the back. `pitch` looks down from above, negative values from below. The default is the isometric angle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub yaw: f32,
    pub pitch: f32,
}

impl View {
    pub const ISO: View = View { yaw: 45.0, pitch: 35.264_39 };
}

impl Default for View {
    fn default() -> View {
        View::ISO
    }
}

type Vec3 = [f32; 3];

fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

const COS30: f32 = 0.866_025_4;

/// Model space: x towards the player's left, y down, z towards the back.
struct Camera {
    /// Screen right and screen down. `None` is the isometric angle, kept as its own formula so it renders exactly
    /// like 0.2.
    axes: Option<(Vec3, Vec3)>,
    /// From the model towards the camera.
    toward: Vec3,
}

impl Camera {
    fn new(view: View) -> Camera {
        if view == View::ISO {
            let k = 1.0 / 3f32.sqrt();
            return Camera { axes: None, toward: [k, -k, -k] };
        }
        let (sy, cy) = view.yaw.to_radians().sin_cos();
        let (sp, cp) = view.pitch.clamp(-90.0, 90.0).to_radians().sin_cos();
        Camera { axes: Some(([cy, 0.0, sy], [sp * sy, cp, -sp * cy])), toward: [cp * sy, -sp, -cp * cy] }
    }

    fn project(&self, p: Vec3) -> (f32, f32) {
        match self.axes {
            None => ((p[0] + p[2]) * COS30, (p[0] - p[2]) * 0.5 + p[1]),
            Some((right, down)) => (dot(p, right), dot(p, down)),
        }
    }
}

/// A rotation followed by a move: `m * p + t`.
#[derive(Clone, Copy)]
struct Affine {
    m: [Vec3; 3],
    t: Vec3,
}

impl Affine {
    fn dir(&self, v: Vec3) -> Vec3 {
        [dot(self.m[0], v), dot(self.m[1], v), dot(self.m[2], v)]
    }

    fn apply(&self, p: Vec3) -> Vec3 {
        let q = self.dir(p);
        [q[0] + self.t[0], q[1] + self.t[1], q[2] + self.t[2]]
    }

    /// This transform followed by a turn of `degrees` around the line through `pivot` along axis 0 (x), 1 (y) or
    /// 2 (z), counter-clockwise when the axis points at the viewer.
    fn then_turn(self, pivot: Vec3, axis: usize, degrees: f32) -> Affine {
        let (s, c) = degrees.to_radians().sin_cos();
        let (i, j) = ((axis + 1) % 3, (axis + 2) % 3);
        let mut r = [[0.0; 3]; 3];
        r[axis][axis] = 1.0;
        (r[i][i], r[i][j], r[j][i], r[j][j]) = (c, -s, s, c);
        let turn = Affine { m: r, t: [0.0; 3] };
        let column = |col: usize| [self.m[0][col], self.m[1][col], self.m[2][col]];
        let m = [0, 1, 2].map(|row| [0, 1, 2].map(|col| dot(r[row], column(col))));
        let moved = turn.dir([self.t[0] - pivot[0], self.t[1] - pivot[1], self.t[2] - pivot[2]]);
        Affine { m, t: [moved[0] + pivot[0], moved[1] + pivot[1], moved[2] + pivot[2]] }
    }

    fn then_move(self, by: Vec3) -> Affine {
        Affine { t: [self.t[0] + by[0], self.t[1] + by[1], self.t[2] + by[2]], ..self }
    }
}

const IDENTITY: Affine = Affine { m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], t: [0.0; 3] };

/// A box of the player model in model units with its texture origin on its sheet.
#[derive(Clone, Copy)]
struct Part {
    from: Vec3,
    to: Vec3,
    uv: (u32, u32),
    inflate: f32,
    overlay: bool,
    /// Legacy skins draw the left limbs with the right limbs' texture mirrored.
    mirror: bool,
    /// Index into the texture sheets; 0 is the skin.
    sheet: usize,
    /// `None` for boxes that stay put, which keeps their arithmetic exactly as without turns.
    turn: Option<Affine>,
    /// Texels along x, y and z when they differ from the size in model units. A depth of 0 is a flat plane that shows
    /// its front texture on both sides.
    grid: Option<[u32; 3]>,
}

impl Part {
    fn new(from: Vec3, to: Vec3, uv: (u32, u32)) -> Part {
        Part { from, to, uv, inflate: 0.0, overlay: false, mirror: false, sheet: 0, turn: None, grid: None }
    }

    fn layer(self, uv: (u32, u32), inflate: f32) -> Part {
        Part { uv, inflate, overlay: true, ..self }
    }

    fn turned(self, pivot: Vec3, axis: usize, degrees: f32) -> Part {
        Part { turn: Some(self.turn.unwrap_or(IDENTITY).then_turn(pivot, axis, degrees)), ..self }
    }

    fn moved(self, by: Vec3) -> Part {
        Part { turn: Some(self.turn.unwrap_or(IDENTITY).then_move(by)), ..self }
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        let d = self.inflate;
        let lo = [self.from[0] - d, self.from[1] - d, self.from[2] - d];
        let hi = [self.to[0] + d, self.to[1] + d, self.to[2] + d];
        (lo, hi)
    }

    fn corners(&self) -> impl Iterator<Item = Vec3> {
        let (lo, hi) = self.bounds();
        let turn = self.turn;
        (0..8).map(move |i| {
            let p = [
                if i & 1 == 0 { lo[0] } else { hi[0] },
                if i & 2 == 0 { lo[1] } else { hi[1] },
                if i & 4 == 0 { lo[2] } else { hi[2] },
            ];
            turn.map_or(p, |t| t.apply(p))
        })
    }
}

/// One side of a box on screen: where texel (0,0) lands, the screen step per texel along u and v, the depth there and
/// its change per texel, the texture rectangle in skin units and a light factor.
struct Face {
    origin: (f32, f32),
    u: (f32, f32),
    v: (f32, f32),
    det: f32,
    depth: (f32, f32, f32),
    tex: (u32, u32),
    size: (u32, u32),
    mirror: bool,
    light: f32,
    overlay: bool,
    sheet: usize,
}

/// The sides of `part` that face the camera, with the usual Minecraft box UV layout.
fn faces(part: &Part, camera: &Camera, out: &mut Vec<Face>) {
    let (lo, hi) = part.bounds();
    let [w, h, d] = part.grid.unwrap_or([0, 1, 2].map(|i| (part.to[i] - part.from[i]) as u32));
    let x = [(hi[0] - lo[0]) / w as f32, 0.0, 0.0];
    let y = [0.0, (hi[1] - lo[1]) / h as f32, 0.0];
    let z = [0.0, 0.0, (hi[2] - lo[2]) / d as f32];
    let neg = |a: Vec3| [-a[0], -a[1], -a[2]];
    let (u0, v0) = part.uv;
    let (mut west, mut east) = ((u0, v0 + d), (u0 + d + w, v0 + d));
    if part.mirror {
        (west, east) = (east, west);
    }
    let back = if d == 0 { (u0, v0) } else { (u0 + 2 * d + w, v0 + d) };
    // normal, corner at texel (0,0), u, v, texture, texture size, light
    let sides = [
        ([0.0, 0.0, -1.0], [lo[0], lo[1], lo[2]], x, y, (u0 + d, v0 + d), (w, h), 0.82),
        ([1.0, 0.0, 0.0], [hi[0], lo[1], lo[2]], z, y, east, (d, h), 0.66),
        ([0.0, -1.0, 0.0], [lo[0], lo[1], hi[2]], x, neg(z), (u0 + d, v0), (w, d), 1.0),
        ([0.0, 0.0, 1.0], [hi[0], lo[1], hi[2]], neg(x), y, back, (w, h), 0.82),
        ([-1.0, 0.0, 0.0], [lo[0], lo[1], hi[2]], neg(z), y, west, (d, h), 0.66),
        ([0.0, 1.0, 0.0], [lo[0], hi[1], lo[2]], x, z, (u0 + d + w, v0), (w, d), 0.5),
    ];
    for (mut normal, mut corner, mut u, mut v, tex, size, light) in sides {
        if size.0 == 0 || size.1 == 0 {
            continue;
        }
        if let Some(turn) = part.turn {
            (normal, corner, u, v) = (turn.dir(normal), turn.apply(corner), turn.dir(u), turn.dir(v));
        }
        if dot(normal, camera.toward) <= 1e-4 {
            continue;
        }
        let (u_screen, v_screen) = (camera.project(u), camera.project(v));
        out.push(Face {
            origin: camera.project(corner),
            u: u_screen,
            v: v_screen,
            det: u_screen.0 * v_screen.1 - u_screen.1 * v_screen.0,
            depth: (dot(corner, camera.toward), dot(u, camera.toward), dot(v, camera.toward)),
            tex,
            size,
            mirror: part.mirror,
            light,
            overlay: part.overlay,
            sheet: part.sheet,
        });
    }
}

/// A texture with its pixels per model unit.
type Sheet<'a> = (&'a RgbaImage, u32);

/// Draws `parts` into a `size` x `size` image with four samples per pixel, framed to the boxes in `fit`.
fn draw_parts(sheets: &[Sheet], parts: &[Part], fit: &[Part], view: View, size: u32) -> RgbaImage {
    let camera = Camera::new(view);
    let mut sides = Vec::new();
    for part in parts {
        faces(part, &camera, &mut sides);
    }
    let (mut min_x, mut max_x, mut min_y, mut max_y) =
        (f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY);
    for (x, y) in fit.iter().flat_map(Part::corners).map(|c| camera.project(c)) {
        (min_x, max_x, min_y, max_y) = (min_x.min(x), max_x.max(x), min_y.min(y), max_y.max(y));
    }
    let scale = size as f32 / (max_x - min_x).max(max_y - min_y);
    let off_x = (size as f32 - (max_x - min_x) * scale) / 2.0;
    let off_y = (size as f32 - (max_y - min_y) * scale) / 2.0;
    let sample = |sx: f32, sy: f32| {
        let (px, py) = ((sx - off_x) / scale + min_x, (sy - off_y) / scale + min_y);
        let mut hits = [(0.0f32, Rgba([0u8; 4])); 32];
        let mut n = 0;
        for face in &sides {
            let (dx, dy) = (px - face.origin.0, py - face.origin.1);
            let a = (dx * face.v.1 - dy * face.v.0) / face.det;
            let b = (face.u.0 * dy - face.u.1 * dx) / face.det;
            if !(0.0..face.size.0 as f32).contains(&a) || !(0.0..face.size.1 as f32).contains(&b) {
                continue;
            }
            let (image, r) = sheets[face.sheet];
            let (w, h) = (face.size.0 * r, face.size.1 * r);
            let mut tx = ((a * r as f32) as u32).min(w - 1);
            if face.mirror {
                tx = w - 1 - tx;
            }
            let ty = ((b * r as f32) as u32).min(h - 1);
            let mut p = *image.get_pixel(face.tex.0 * r + tx, face.tex.1 * r + ty);
            if !face.overlay {
                p[3] = 255;
            } else if p[3] == 0 {
                continue;
            }
            for c in p.0.iter_mut().take(3) {
                *c = (*c as f32 * face.light).round() as u8;
            }
            if n < hits.len() {
                hits[n] = (face.depth.0 + a * face.depth.1 + b * face.depth.2, p);
                n += 1;
            }
        }
        // Far to near. The sort is stable, so faces at the same depth keep their order.
        hits[..n].sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut color = Rgba([0, 0, 0, 0]);
        for &(_, p) in &hits[..n] {
            blend(&mut color, p);
        }
        color
    };
    RgbaImage::from_fn(size, size, |x, y| {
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
    })
}

/// A 3D head with the hat layer, `size` x `size` pixels. `None` when the image is no skin.
pub fn head_iso(skin: &RgbaImage, size: u32, view: View) -> Option<RgbaImage> {
    let s = Skin::new(skin)?;
    let head = Part::new([0.0; 3], [8.0; 3], (0, 0));
    let fit = [head, head.layer((32, 0), 0.5)];
    let parts = if s.has_hat() { &fit[..] } else { &fit[..1] };
    Some(draw_parts(&[(s.image, s.r)], parts, &fit, view, size))
}

/// A fixed stance for [`player_3d`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pose {
    #[default]
    Stand,
    /// Mid stride, right leg forward.
    Walk,
    /// Right arm raised.
    Wave,
    /// Legs forward, as on a horse or in a boat.
    Sit,
}

impl Pose {
    pub const ALL: [Pose; 4] = [Pose::Stand, Pose::Walk, Pose::Wave, Pose::Sit];

    pub fn name(self) -> &'static str {
        match self {
            Pose::Stand => "stand",
            Pose::Walk => "walk",
            Pose::Wave => "wave",
            Pose::Sit => "sit",
        }
    }

    pub fn parse(name: &str) -> Option<Pose> {
        Pose::ALL.into_iter().find(|p| p.name().eq_ignore_ascii_case(name))
    }
}

/// One armor piece: a material from the client jar and, for leather, a dye.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArmorPiece {
    /// `leather`, `chainmail`, `iron`, `gold`, `diamond`, `netherite`, `copper` or `turtle_scute`; resource packs may
    /// add more.
    pub material: String,
    pub dye: Option<[u8; 3]>,
}

impl ArmorPiece {
    /// `diamond`, `golden`, `leather#3366ff`; `None` for an empty piece or a name with odd characters.
    fn parse(text: &str) -> Option<ArmorPiece> {
        let text = text.trim().to_ascii_lowercase();
        let (name, dye) = match text.split_once('#') {
            Some((name, hex)) => (name, Some(hex_color(hex)?)),
            None => (text.as_str(), None),
        };
        let name = name.strip_prefix("minecraft:").unwrap_or(name);
        let material = match name {
            "golden" => "gold",
            "chain" => "chainmail",
            "turtle" => "turtle_scute",
            other => other,
        };
        let valid =
            !material.is_empty() && material.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        (valid && material != "none").then(|| ArmorPiece { material: material.to_owned(), dye })
    }

    /// Short text naming the piece, the same as what [`parse_armor`] reads.
    pub fn key(&self) -> String {
        match self.dye {
            Some([r, g, b]) => format!("{}#{r:02x}{g:02x}{b:02x}", self.material),
            None => self.material.clone(),
        }
    }
}

fn hex_color(hex: &str) -> Option<[u8; 3]> {
    let value = u32::from_str_radix(hex, 16).ok().filter(|_| hex.len() == 6)?;
    Some([(value >> 16) as u8, (value >> 8) as u8, value as u8])
}

/// Armor from a short text, helmet to boots: one material for all four pieces (`diamond`, `leather#3366ff`), or four
/// comma separated pieces (`iron,,leather#ff0000,gold`) where an empty entry or `none` leaves the slot free. `None`
/// for text that is neither.
pub fn parse_armor(spec: &str) -> Option<[Option<ArmorPiece>; 4]> {
    let entries: Vec<&str> = spec.split(',').collect();
    match entries[..] {
        [one] => {
            let piece = ArmorPiece::parse(one)?;
            Some([0, 1, 2, 3].map(|_| Some(piece.clone())))
        }
        [a, b, c, d] => {
            let pieces = [a, b, c, d].map(|e| (e.trim(), ArmorPiece::parse(e)));
            let bad = pieces.iter().any(|(text, piece)| piece.is_none() && !text.is_empty() && *text != "none");
            (!bad).then(|| pieces.map(|(_, piece)| piece))
        }
        _ => None,
    }
}

/// The texture of an armor piece for `slot` (0 helmet, 1 chestplate, 2 leggings, 3 boots) from the client jar or a
/// resource pack, ready for [`Look::armor`]. Leather is dyed, undyed leather is the game's brown. `None` when the jar
/// has no such texture, for example turtle leggings.
pub fn armor(assets: &Assets, piece: &ArmorPiece, slot: usize) -> Option<RgbaImage> {
    let folder = if slot == 2 { "humanoid_leggings" } else { "humanoid" };
    let path = |name: &str| format!("assets/minecraft/textures/entity/equipment/{folder}/{name}.png");
    let base = assets.image(&path(&piece.material))?;
    if piece.material != "leather" {
        return Some((*base).clone());
    }
    let [r, g, b] = piece.dye.unwrap_or([0xa0, 0x65, 0x40]);
    let mut sheet = (*base).clone();
    for p in sheet.pixels_mut() {
        for (c, dye) in p.0.iter_mut().zip([r, g, b]) {
            *c = (*c as u32 * dye as u32 / 255) as u8;
        }
    }
    if let Some(overlay) = assets.image(&path("leather_overlay")).filter(|o| o.dimensions() == sheet.dimensions()) {
        for (dst, src) in sheet.pixels_mut().zip(overlay.pixels()) {
            if src[3] > 0 {
                blend(dst, *src);
            }
        }
    }
    Some(sheet)
}

/// What the player wears and how they stand.
#[derive(Clone, Copy, Default)]
pub struct Look<'a> {
    /// The Alex model with three pixel arms.
    pub slim: bool,
    /// A cape texture: 64x32 or a multiple of it, or an old 22x17 cape.
    pub cape: Option<&'a RgbaImage>,
    pub pose: Pose,
    /// Armor textures from helmet to boots, as [`armor`] makes them.
    pub armor: [Option<&'a RgbaImage>; 4],
    /// An item in the right hand, usually an icon from [`crate::render_item`].
    pub item: Option<&'a RgbaImage>,
}

/// The whole player in 3D with the second skin layer, `size` x `size` pixels. `slim` is the Alex model with three
/// pixel arms. `None` when the image is no skin.
pub fn body_3d(skin: &RgbaImage, slim: bool, size: u32, view: View) -> Option<RgbaImage> {
    player_3d(skin, Look { slim, ..Look::default() }, size, view)
}

/// Old capes are 22x17; the game reads them as the top left of a 64x32 sheet.
fn cape_sheet(cape: &RgbaImage) -> Option<(RgbaImage, u32)> {
    let (w, h) = cape.dimensions();
    if w >= 64 && w.is_multiple_of(64) && h * 2 == w {
        return Some((cape.clone(), w / 64));
    }
    if w.is_multiple_of(22) && h.is_multiple_of(17) && w / 22 == h / 17 && w > 0 {
        let r = w / 22;
        let mut sheet = RgbaImage::new(64 * r, 32 * r);
        imageops::overlay(&mut sheet, cape, 0, 0);
        return Some((sheet, r));
    }
    None
}

/// Like [`body_3d`], with what `look` adds. A cape or armor texture of an unknown size is left out.
pub fn player_3d(skin: &RgbaImage, look: Look, size: u32, view: View) -> Option<RgbaImage> {
    let s = Skin::new(skin)?;
    let arm = if look.slim { 3.0 } else { 4.0 };
    let (shoulder, hip) = (10.0, 20.0);
    let pose = |part: Part, pivot: Vec3, [x, y, z]: [f32; 3]| {
        if x == 0.0 && y == 0.0 && z == 0.0 {
            part
        } else {
            part.turned(pivot, 0, x).turned(pivot, 1, y).turned(pivot, 2, z)
        }
    };
    // Degrees around x (positive swings the lower end back), y and z (positive swings it to the player's right),
    // for the right arm, left arm, right leg and left leg.
    let [mut ra, la, rl, ll] = match look.pose {
        Pose::Stand => [[0.0; 3]; 4],
        Pose::Walk => [[35.0, 0.0, 0.0], [-35.0, 0.0, 0.0], [-30.0, 0.0, 0.0], [30.0, 0.0, 0.0]],
        Pose::Wave => [[-10.0, 0.0, 145.0], [0.0, 0.0, -5.0], [0.0; 3], [0.0; 3]],
        Pose::Sit => [[-36.0, 0.0, 0.0], [-36.0, 0.0, 0.0], [-81.0, 18.0, 0.0], [-81.0, -18.0, 0.0]],
    };
    if look.item.is_some() && look.pose != Pose::Wave {
        // Held items lift the arm a little, like in game.
        ra[0] -= 18.0;
    }
    let head = Part::new([4.0, 0.0, 0.0], [12.0, 8.0, 8.0], (0, 0));
    let torso = Part::new([4.0, 8.0, 2.0], [12.0, 20.0, 6.0], (16, 16));
    let right_arm = pose(Part::new([4.0 - arm, 8.0, 2.0], [4.0, 20.0, 6.0], (40, 16)), [3.0, shoulder, 4.0], ra);
    let mut left_arm = pose(Part::new([12.0, 8.0, 2.0], [12.0 + arm, 20.0, 6.0], (32, 48)), [13.0, shoulder, 4.0], la);
    let right_leg = pose(Part::new([4.0, 20.0, 2.0], [8.0, 32.0, 6.0], (0, 16)), [6.0, hip, 4.0], rl);
    let mut left_leg = pose(Part::new([8.0, 20.0, 2.0], [12.0, 32.0, 6.0], (16, 48)), [10.0, hip, 4.0], ll);
    let hat = head.layer((32, 0), 0.5);
    let layers = [
        hat,
        torso.layer((16, 32), 0.25),
        right_arm.layer((40, 32), 0.25),
        left_arm.layer((48, 48), 0.25),
        right_leg.layer((0, 32), 0.25),
        left_leg.layer((0, 48), 0.25),
    ];
    if s.legacy {
        left_arm = Part { uv: right_arm.uv, mirror: true, ..left_arm };
        left_leg = Part { uv: right_leg.uv, mirror: true, ..left_leg };
    }
    let mut parts = vec![head, torso, right_arm, left_arm, right_leg, left_leg];
    if !s.legacy {
        parts.extend(&layers[1..]);
    }
    if s.has_hat() {
        parts.push(hat);
    }
    let mut fit = layers.to_vec();
    let cape = look.cape.and_then(cape_sheet);
    let item = look.item.and_then(item_sheet);
    let mut sheets = vec![(s.image, s.r)];
    let mut extra = Vec::new();
    if let Some((image, r)) = &cape {
        // Hangs from the shoulders behind the back, turned so its outside faces back, tilted a little like in game.
        // A chestplate pushes it one unit further back.
        let behind = if look.armor[1].is_some() { 1.0 } else { 0.0 };
        let cape = Part::new([3.0, 8.0, 6.0 + behind], [13.0, 24.0, 7.0 + behind], (0, 0));
        let cape = Part { sheet: push(&mut sheets, image, *r), ..cape }
            .turned([8.0, 16.0, 6.5 + behind], 1, 180.0)
            .turned([8.0, 8.0, 6.0 + behind], 0, 6.0);
        extra.push(cape);
    }
    // Armor uses four pixel arms on every model, a bit larger than the second layer, with the left limbs mirrored.
    let armor_arm = |left: bool, inflate: f32, sheet: usize| {
        let (x, pivot, turn) = if left { (12.0, 13.0, la) } else { (0.0, 3.0, ra) };
        let box_ = Part::new([x, 8.0, 2.0], [x + 4.0, 20.0, 6.0], (40, 16)).layer((40, 16), inflate);
        pose(Part { sheet, mirror: left, ..box_ }, [pivot, shoulder, 4.0], turn)
    };
    let armor_leg = |left: bool, inflate: f32, sheet: usize| {
        let (x, turn) = if left { (8.0, ll) } else { (4.0, rl) };
        let box_ = Part::new([x, 20.0, 2.0], [x + 4.0, 32.0, 6.0], (0, 16)).layer((0, 16), inflate);
        pose(Part { sheet, mirror: left, ..box_ }, [x + 2.0, hip, 4.0], turn)
    };
    for (slot, texture) in look.armor.iter().enumerate() {
        let Some(texture) =
            texture.filter(|t| t.width() >= 64 && t.width().is_multiple_of(64) && t.height() * 2 == t.width())
        else {
            continue;
        };
        let i = push(&mut sheets, texture, texture.width() / 64);
        match slot {
            0 => extra.push(Part { sheet: i, ..head.layer((0, 0), 1.0) }),
            1 => extra.extend([
                Part { sheet: i, ..torso.layer((16, 16), 1.0) },
                armor_arm(false, 1.0, i),
                armor_arm(true, 1.0, i),
            ]),
            2 => extra.extend([
                Part { sheet: i, ..torso.layer((16, 16), 0.5) },
                armor_leg(false, 0.5, i),
                armor_leg(true, 0.5, i),
            ]),
            _ => extra.extend([armor_leg(false, 1.0, i), armor_leg(true, 1.0, i)]),
        }
    }
    if let Some((image, r)) = &item {
        // A flat 10 unit square in the right hand, pointing forward with the grip at the bottom left.
        let plane = Part {
            sheet: push(&mut sheets, image, *r),
            grid: Some([16, 16, 0]),
            ..Part::new([0.0; 3], [10.0, 10.0, 0.0], (0, 0)).layer((0, 0), 0.0)
        };
        let held = plane.turned([0.0; 3], 1, 90.0).moved([4.0 - arm / 2.0, 11.4, 5.9]);
        extra.push(pose(held, [3.0, shoulder, 4.0], ra));
    }
    parts.extend(&extra);
    fit.extend(&extra);
    Some(draw_parts(&sheets, &parts, &fit, view, size))
}

fn push<'a>(sheets: &mut Vec<Sheet<'a>>, image: &'a RgbaImage, r: u32) -> usize {
    sheets.push((image, r));
    sheets.len() - 1
}

/// An item icon as a 16 texel sheet; other sizes are scaled to the next multiple of 16.
fn item_sheet(icon: &RgbaImage) -> Option<(RgbaImage, u32)> {
    let edge = icon.width().max(icon.height());
    if edge == 0 {
        return None;
    }
    let r = edge.div_ceil(16);
    Some((scale(icon, 16 * r, 16 * r), r))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The 0.2 isometric head, kept to check that the default view still renders the same.
    mod v0_2 {
        use super::super::{Skin, blend};
        use image::{Rgba, RgbaImage};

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
                out.push(Face {
                    origin: project(lo, lo, lo),
                    u: along_front,
                    v: down,
                    tex: (8 + dx, 8),
                    light: 0.82,
                    overlay,
                });
                out.push(Face {
                    origin: project(hi, lo, lo),
                    u: into_depth,
                    v: down,
                    tex: (16 + dx, 8),
                    light: 0.66,
                    overlay,
                });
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
        pub(super) fn head_iso(skin: &RgbaImage, size: u32) -> Option<RgbaImage> {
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
    }

    fn skin(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, y| Rgba([x as u8, y as u8, 7, 255]))
    }

    /// Every pixel different, with a see-through hat and second layer in places.
    fn noisy(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, y| {
            let h = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)).wrapping_mul(2_654_435_761);
            let alpha = if (y < 32 && x < 32) || h % 3 != 0 { 255 } else { (h >> 8) as u8 % 2 * 128 };
            Rgba([(h >> 24) as u8, (h >> 16) as u8, (h >> 8) as u8, alpha])
        })
    }

    /// A skin where every face of every box has one flat colour, so a render shows which faces are visible.
    fn faces_marked(slim: bool) -> RgbaImage {
        let mut texture = RgbaImage::new(64, 64);
        let arm = if slim { 3 } else { 4 };
        let boxes = [(0, 0, 8, 8, 8), (16, 16, 8, 12, 4), (40, 16, arm, 12, 4), (32, 48, arm, 12, 4)];
        for (u, v, w, h, d) in boxes {
            let rects = [
                ((u + d, v + d, w, h), FRONT),
                ((u + 2 * d + w, v + d, w, h), BACK),
                ((u + d, v, w, d), TOP),
                ((u, v + d, d, h), SIDE),
                ((u + d + w, v + d, d, h), SIDE),
            ];
            for ((x0, y0, w, h), color) in rects {
                for y in y0..y0 + h {
                    for x in x0..x0 + w {
                        texture.put_pixel(x, y, color);
                    }
                }
            }
        }
        texture
    }

    const FRONT: Rgba<u8> = Rgba([255, 0, 0, 255]);
    const BACK: Rgba<u8> = Rgba([0, 0, 255, 255]);
    const TOP: Rgba<u8> = Rgba([0, 255, 0, 255]);
    const SIDE: Rgba<u8> = Rgba([255, 255, 0, 255]);

    fn shows(image: &RgbaImage, color: Rgba<u8>) -> bool {
        image.pixels().any(|p| p[3] == 255 && (0..3).all(|i| p[i].abs_diff(color[i]) <= 3))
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
    fn default_view_renders_like_0_2() {
        for texture in [noisy(64, 64), noisy(64, 32), noisy(128, 128), skin(64, 64)] {
            for size in [16, 48, 64, 100, 128, 256] {
                let now = head_iso(&texture, size, View::default()).unwrap();
                assert!(
                    now == v0_2::head_iso(&texture, size).unwrap(),
                    "{}x{} at {size}",
                    texture.width(),
                    texture.height()
                );
            }
        }
    }

    #[test]
    fn iso_head_shows_front_side_and_top() {
        let head = head_iso(&faces_marked(false), 128, View::ISO).unwrap();
        assert_eq!(head.dimensions(), (128, 128));
        assert_eq!(head.get_pixel(0, 0)[3], 0);
        let opaque: Vec<_> = head.pixels().filter(|p| p[3] == 255).collect();
        assert!(opaque.iter().any(|p| p[0] > 150 && p[1] < 50), "front");
        assert!(opaque.iter().any(|p| p[1] > 200 && p[0] < 50), "top");
        assert!(opaque.iter().any(|p| p[0] > 120 && p[1] > 120 && p[2] < 50), "side");
        assert_eq!(head_iso(&skin(128, 128), 32, View::ISO).unwrap().dimensions(), (32, 32));
        assert!(head_iso(&skin(50, 50), 8, View::ISO).is_none());
    }

    #[test]
    fn turning_around_shows_the_back() {
        let texture = faces_marked(false);
        let front = View { yaw: 0.0, pitch: 0.0 };
        let back = View { yaw: 180.0, pitch: 0.0 };
        let head = head_iso(&texture, 64, front).unwrap();
        assert!(shows(&head, Rgba([209, 0, 0, 255])) && !shows(&head, Rgba([0, 0, 209, 255])));
        let head = head_iso(&texture, 64, back).unwrap();
        assert!(shows(&head, Rgba([0, 0, 209, 255])) && !shows(&head, Rgba([209, 0, 0, 255])));
        let body = body_3d(&texture, false, 128, back).unwrap();
        assert!(shows(&body, Rgba([0, 0, 209, 255])) && !shows(&body, Rgba([209, 0, 0, 255])));
    }

    #[test]
    fn poses_move_the_limbs() {
        let texture = noisy(64, 64);
        let standing = body_3d(&texture, false, 96, View::ISO).unwrap();
        let look = |pose| Look { pose, ..Look::default() };
        assert!(player_3d(&texture, look(Pose::Stand), 96, View::ISO).unwrap() == standing);
        for pose in [Pose::Walk, Pose::Wave, Pose::Sit] {
            let posed = player_3d(&texture, look(pose), 96, View::ISO).unwrap();
            assert!(posed != standing && posed.pixels().any(|p| p[3] == 255), "{}", pose.name());
            assert_eq!(Pose::parse(&pose.name().to_uppercase()), Some(pose));
        }
        assert_eq!(Pose::parse("dab"), None);
    }

    #[test]
    fn armor_text_is_read() {
        let piece = |m: &str, dye| Some(ArmorPiece { material: m.into(), dye });
        assert_eq!(parse_armor("Diamond"), Some([0, 1, 2, 3].map(|_| piece("diamond", None))));
        assert_eq!(
            parse_armor("golden,,leather#3366FF,none"),
            Some([piece("gold", None), None, piece("leather", Some([0x33, 0x66, 0xff])), None])
        );
        assert_eq!(parse_armor("leather#3366ff").unwrap()[0].as_ref().unwrap().key(), "leather#3366ff");
        for bad in ["", "../x", "a,b", "leather#12", "iron,iron,iron,i/on"] {
            assert_eq!(parse_armor(bad), None, "{bad}");
        }
    }

    #[test]
    fn armor_and_items_are_worn() {
        let texture = faces_marked(false);
        let cyan = Rgba([0, 255, 255, 255]);
        let mut sheet = RgbaImage::new(64, 32);
        for (x, y) in [(20, 20), (21, 25), (44, 22)] {
            sheet.put_pixel(x, y, cyan);
        }
        let front = View { yaw: 0.0, pitch: 0.0 };
        let plain = player_3d(&texture, Look::default(), 128, front).unwrap();
        let look = Look { armor: [None, Some(&sheet), None, None], ..Look::default() };
        let armored = player_3d(&texture, look, 128, front).unwrap();
        assert!(!shows(&plain, Rgba([0, 209, 209, 255])) && shows(&armored, Rgba([0, 209, 209, 255])));
        let icon = RgbaImage::from_pixel(16, 16, Rgba([255, 0, 255, 255]));
        let side = View { yaw: 270.0, pitch: 0.0 };
        let holding = player_3d(&texture, Look { item: Some(&icon), ..Look::default() }, 128, side).unwrap();
        assert!(shows(&holding, Rgba([209, 0, 209, 255])));
        let wrong = RgbaImage::new(10, 10);
        let ignored = player_3d(&texture, Look { armor: [Some(&wrong); 4], ..Look::default() }, 128, front).unwrap();
        assert!(ignored == plain);
    }

    #[test]
    fn capes_hang_behind_the_back() {
        let texture = faces_marked(false);
        let mut cape = RgbaImage::new(64, 32);
        for y in 1..17 {
            for x in 1..11 {
                cape.put_pixel(x, y, Rgba([255, 0, 255, 255]));
            }
        }
        let magenta = Rgba([209, 0, 209, 255]);
        let look = Look { cape: Some(&cape), ..Look::default() };
        let back = player_3d(&texture, look, 128, View { yaw: 180.0, pitch: 0.0 }).unwrap();
        assert!(shows(&back, magenta));
        let front = player_3d(&texture, look, 128, View { yaw: 0.0, pitch: 0.0 }).unwrap();
        assert!(!shows(&front, magenta));
        let old = image::imageops::crop_imm(&cape, 0, 0, 22, 17).to_image();
        let back =
            player_3d(&texture, Look { cape: Some(&old), ..look }, 128, View { yaw: 180.0, pitch: 0.0 }).unwrap();
        assert!(shows(&back, magenta));
        let odd = RgbaImage::new(30, 30);
        let without = player_3d(&texture, Look { cape: Some(&odd), ..look }, 64, View::ISO).unwrap();
        assert!(without == body_3d(&texture, false, 64, View::ISO).unwrap());
    }

    #[test]
    fn body_3d_draws_every_box() {
        for slim in [false, true] {
            let body = body_3d(&faces_marked(slim), slim, 128, View { yaw: 0.0, pitch: 0.0 }).unwrap();
            assert_eq!(body.dimensions(), (128, 128));
            // Straight from the front the player is about half as wide as high.
            let columns = (0..128).filter(|&x| (0..128).any(|y| body.get_pixel(x, y)[3] > 0)).count();
            let rows = (0..128).filter(|&y| (0..128).any(|x| body.get_pixel(x, y)[3] > 0)).count();
            assert!(rows > 120 && columns > 50 && columns < 70, "{slim}: {columns}x{rows}");
            assert!(shows(&body, Rgba([209, 0, 0, 255])));
        }
        let iso = body_3d(&noisy(64, 64), false, 64, View::default()).unwrap();
        assert!(iso.pixels().any(|p| p[3] == 255));
        assert!(body_3d(&noisy(64, 32), false, 64, View { yaw: 300.0, pitch: -20.0 }).is_some());
        assert!(body_3d(&noisy(128, 128), true, 64, View { yaw: 90.0, pitch: 90.0 }).is_some());
        assert!(body_3d(&skin(50, 50), false, 64, View::default()).is_none());
    }
}

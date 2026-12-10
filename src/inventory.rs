//! Inventories as one image: the vanilla container texture, item icons in their slots and stack counts in the
//! game's font.

use image::imageops::{self, FilterType};
use image::{Rgba, RgbaImage};

use crate::{Assets, Style, render_item_styled};

const GENERIC: &str = "assets/minecraft/textures/gui/container/generic_54.png";
const PLAYER: &str = "assets/minecraft/textures/gui/container/inventory.png";
const HOTBAR: &str = "assets/minecraft/textures/gui/sprites/hud/hotbar.png";
const FONT: &str = "assets/minecraft/textures/font/ascii.png";
/// Placeholders the game shows in empty armor and offhand slots, by slot number.
const EMPTY: [(usize, &str); 5] = [(36, "boots"), (37, "leggings"), (38, "chestplate"), (39, "helmet"), (40, "shield")];

/// Which inventory to draw. Slot numbers follow the game: chests count rows from the top left; the player
/// inventory has the hotbar at 0 to 8, the main rows at 9 to 35, boots, leggings, chestplate and helmet at 36 to
/// 39 and the offhand at 40.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Chest,
    DoubleChest,
    Player,
    Hotbar,
}

impl Kind {
    /// `chest`, `double_chest`, `player` or `hotbar`.
    pub fn parse(name: &str) -> Option<Kind> {
        match name {
            "chest" => Some(Kind::Chest),
            "double_chest" => Some(Kind::DoubleChest),
            "player" => Some(Kind::Player),
            "hotbar" => Some(Kind::Hotbar),
            _ => None,
        }
    }

    pub fn slots(self) -> usize {
        match self {
            Kind::Chest => 27,
            Kind::DoubleChest => 54,
            Kind::Player => 41,
            Kind::Hotbar => 9,
        }
    }

    /// Top left pixel of a slot's 16x16 item area at scale 1.
    fn position(self, slot: usize) -> Option<(u32, u32)> {
        if slot >= self.slots() {
            return None;
        }
        let (col, row) = ((slot % 9) as u32, (slot / 9) as u32);
        Some(match self {
            Kind::Chest | Kind::DoubleChest => (8 + 18 * col, 8 + 18 * row),
            Kind::Hotbar => (3 + 20 * col, 3),
            Kind::Player => match slot {
                0..=8 => (8 + 18 * col, 142),
                9..=35 => (8 + 18 * col, 84 + 18 * (row - 1)),
                36..=39 => (8, 8 + 18 * (39 - slot as u32)),
                _ => (77, 62),
            },
        })
    }

    fn background(self, assets: &Assets) -> Option<RgbaImage> {
        match self {
            Kind::Chest | Kind::DoubleChest => {
                let texture = assets.image(GENERIC)?;
                let rows = if self == Kind::Chest { 3 } else { 6 };
                let mut out = RgbaImage::new(176, 14 + 18 * rows);
                imageops::replace(&mut out, &imageops::crop_imm(&*texture, 0, 0, 176, 7).to_image(), 0, 0);
                imageops::replace(&mut out, &imageops::crop_imm(&*texture, 0, 17, 176, 18 * rows).to_image(), 0, 7);
                imageops::replace(
                    &mut out,
                    &imageops::crop_imm(&*texture, 0, 215, 176, 7).to_image(),
                    0,
                    7 + 18 * rows as i64,
                );
                Some(out)
            }
            Kind::Player => Some(imageops::crop_imm(&*assets.image(PLAYER)?, 0, 0, 176, 166).to_image()),
            Kind::Hotbar => Some((*assets.image(HOTBAR)?).clone()),
        }
    }
}

/// An item icon in a slot. The icon is scaled to the slot; `count` is drawn when it is not 1.
#[derive(Debug, Clone)]
pub struct Stack {
    pub slot: usize,
    pub icon: RgbaImage,
    pub count: u32,
}

/// An item by id in a slot, for [`render_inventory`].
#[derive(Debug, Clone, Default)]
pub struct Slot {
    pub slot: usize,
    pub id: String,
    pub count: u32,
    pub style: Style,
}

/// Glyph columns of a digit in the font texture, `None` when the texture has no such glyph.
fn glyph(font: &RgbaImage, digit: u32) -> Option<(u32, u32, u32)> {
    let cell = font.width() / 16;
    let code = 0x30 + digit;
    let (x, y) = (code % 16 * cell, code / 16 * cell);
    if y + cell > font.height() {
        return None;
    }
    let width = (0..cell).rev().find(|dx| (0..cell).any(|dy| font.get_pixel(x + dx, y + dy)[3] > 0))? + 1;
    Some((x, y, width * 8 / cell))
}

fn text(out: &mut RgbaImage, font: &RgbaImage, digits: &str, right: u32, top: u32, scale: u32) {
    let cell = font.width() / 16;
    let glyphs: Vec<_> = digits.chars().filter_map(|c| glyph(font, c.to_digit(10)?)).collect();
    let width: u32 = glyphs.iter().map(|(_, _, w)| w + 1).sum();
    let mut x = right.saturating_sub(width);
    for (gx, gy, w) in glyphs {
        // The game draws text with a shadow one pixel down and right, at a quarter of the color.
        for (dx, dy, color) in [(1, 1, Rgba([63, 63, 63, 255])), (0, 0, Rgba([255, 255, 255, 255]))] {
            for py in 0..8 * scale {
                for px in 0..w * scale {
                    let fx = gx + px * cell / (8 * scale);
                    let fy = gy + py * cell / (8 * scale);
                    if font.get_pixel(fx, fy)[3] == 0 {
                        continue;
                    }
                    let (ox, oy) = ((x + dx) * scale + px, (top + dy) * scale + py);
                    if ox < out.width() && oy < out.height() {
                        out.put_pixel(ox, oy, color);
                    }
                }
            }
        }
        x += w + 1;
    }
}

/// The inventory with the given stacks, `scale` times the game's GUI pixels (1 to 8). Stacks in slots the kind
/// does not have are left out. `None` when the assets have no texture for the kind.
pub fn draw_inventory(assets: &Assets, kind: Kind, stacks: &[Stack], scale: u32) -> Option<RgbaImage> {
    let scale = scale.clamp(1, 8);
    let background = kind.background(assets)?;
    let (w, h) = background.dimensions();
    let mut out = imageops::resize(&background, w * scale, h * scale, FilterType::Nearest);
    let size = 16 * scale;
    let place = |out: &mut RgbaImage, icon: &RgbaImage, (x, y): (u32, u32)| {
        let icon = if icon.dimensions() == (size, size) {
            icon.clone()
        } else {
            imageops::resize(icon, size, size, FilterType::Triangle)
        };
        imageops::overlay(out, &icon, (x * scale) as i64, (y * scale) as i64);
    };
    if kind == Kind::Player {
        for (slot, sprite) in EMPTY {
            let path = format!("assets/minecraft/textures/gui/sprites/container/slot/{sprite}.png");
            if let (false, Some(icon), Some(at)) =
                (stacks.iter().any(|s| s.slot == slot), assets.image(&path), kind.position(slot))
            {
                place(&mut out, &icon, at);
            }
        }
    }
    let font = assets.image(FONT);
    for stack in stacks {
        let Some(at) = kind.position(stack.slot) else {
            continue;
        };
        place(&mut out, &stack.icon, at);
        if let (Some(font), true) = (&font, stack.count != 1) {
            text(&mut out, font, &stack.count.to_string(), at.0 + 17, at.1 + 9, scale);
        }
    }
    Some(out)
}

/// [`draw_inventory`] with icons rendered from the same assets. Unknown items leave their slot empty.
pub fn render_inventory(assets: &Assets, kind: Kind, slots: &[Slot], scale: u32) -> Option<RgbaImage> {
    let size = 16 * scale.clamp(1, 8);
    let stacks: Vec<Stack> = slots
        .iter()
        .filter_map(|slot| {
            let icon = render_item_styled(assets, &slot.id, size, &slot.style)?;
            Some(Stack { slot: slot.slot, icon, count: slot.count })
        })
        .collect();
    draw_inventory(assets, kind, &stacks, scale)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::png;

    fn assets() -> Assets {
        let mut files = HashMap::new();
        files.insert(GENERIC.to_owned(), png(&RgbaImage::from_pixel(256, 256, Rgba([198, 198, 198, 255]))));
        files.insert(HOTBAR.to_owned(), png(&RgbaImage::from_pixel(182, 22, Rgba([80, 80, 80, 255]))));
        let mut font = RgbaImage::new(128, 128);
        for y in 24..32 {
            for x in 8..13 {
                font.put_pixel(x, y, Rgba([255, 255, 255, 255]));
            }
        }
        files.insert(FONT.to_owned(), png(&font));
        Assets::from_files(files)
    }

    #[test]
    fn slots_and_counts() {
        let red = RgbaImage::from_pixel(16, 16, Rgba([200, 0, 0, 255]));
        let stacks = [Stack { slot: 10, icon: red.clone(), count: 11 }, Stack { slot: 99, icon: red, count: 1 }];
        let chest = draw_inventory(&assets(), Kind::Chest, &stacks, 2).unwrap();
        assert_eq!(chest.dimensions(), (352, 136));
        assert_eq!(chest.get_pixel(2 * 26, 2 * 26), &Rgba([200, 0, 0, 255]), "slot 10 is row 2, column 2");
        assert_eq!(chest.get_pixel(2 * 8 + 1, 2 * 8 + 1), &Rgba([198, 198, 198, 255]), "slot 0 stays empty");
        // "11" is two glyphs five wide plus a pixel each, right aligned to x 43, from y 35.
        assert_eq!(chest.get_pixel(2 * 31, 2 * 35), &Rgba([255, 255, 255, 255]));
        assert_eq!(chest.get_pixel(2 * 32 + 1, 2 * 36 + 1), &Rgba([255, 255, 255, 255]));
        let hotbar = draw_inventory(&assets(), Kind::Hotbar, &[], 1).unwrap();
        assert_eq!(hotbar.dimensions(), (182, 22));
        assert!(draw_inventory(&assets(), Kind::Player, &[], 1).is_none(), "no texture, no image");
    }

    #[test]
    fn player_slot_layout() {
        assert_eq!(Kind::Player.position(0), Some((8, 142)));
        assert_eq!(Kind::Player.position(9), Some((8, 84)));
        assert_eq!(Kind::Player.position(35), Some((152, 120)));
        assert_eq!(Kind::Player.position(39), Some((8, 8)));
        assert_eq!(Kind::Player.position(36), Some((8, 62)));
        assert_eq!(Kind::Player.position(40), Some((77, 62)));
        assert_eq!(Kind::Player.position(41), None);
        assert_eq!(Kind::parse("double_chest"), Some(Kind::DoubleChest));
    }
}

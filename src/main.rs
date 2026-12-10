use std::path::Path;
use std::process::ExitCode;

use velane_render::model::{Render, render_of};
use velane_render::skin::View;
use velane_render::{Assets, Style, png, render_item, render_item_styled, skin};

const USAGE: &str = "usage:
  velane-render index <client.jar> <version> <index.json>   list every item and how its icon is drawn
  velane-render render <client.jar> <out-dir> [size]        write one PNG per item (default 64 px)
  velane-render item <client.jar> <id> <out.png> [size] [glint] [#rrggbb] [dye:pattern...]   one icon, animated if out ends in .webp
  velane-render inventory <client.jar> <kind> <out.png> [slot:id[:count[:glint]]...]   chest, double_chest, player, hotbar
  velane-render head <skin.png> <out.png> [size]            face with hat layer
  velane-render body <skin.png> <out.png> [height] [slim]   front view
  velane-render head3d <skin.png> <out.png> [size]          3D head with hat layer
  velane-render body3d <skin.png> <out.png> [size] [slim]   3D player with the second layer

head3d and body3d take --yaw <degrees> and --pitch <degrees>; the default is the isometric angle.
body3d takes --cape <cape.png>, --pose stand|walk|wave|sit, and with --jar <client.jar> also --armor <material>
or <helmet,chestplate,leggings,boots> (leather takes #rrggbb) and --item <id> for the right hand.";

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let flags = Flags {
        cape: take(&mut args, "--cape"),
        pose: take(&mut args, "--pose"),
        jar: take(&mut args, "--jar"),
        armor: take(&mut args, "--armor"),
        item: take(&mut args, "--item"),
    };
    let (args, view) = match split_view(args) {
        Ok(parsed) => parsed,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let slim = args.get(4).is_some_and(|a| a == "slim");
    let result = match args.first().map(String::as_str) {
        Some("index") if args.len() == 4 => index(&args[1], &args[2], &args[3]),
        Some("render") if args.len() >= 3 => render(&args[1], &args[2], number(args.get(3), 64)),
        Some("item") if args.len() >= 4 => item(&args[1], &args[2], &args[3], &args[4..]),
        Some("inventory") if args.len() >= 4 => inventory(&args[1], &args[2], &args[3], &args[4..]),
        Some("head") if args.len() >= 3 => player(&args[1], &args[2], |s| skin::head(s, number(args.get(3), 64))),
        Some("head3d") if args.len() >= 3 => {
            player(&args[1], &args[2], |s| skin::head_iso(s, number(args.get(3), 128), view))
        }
        Some("body") if args.len() >= 3 => {
            player(&args[1], &args[2], |s| skin::body(s, slim, number(args.get(3), 128)))
        }
        Some("body3d") if args.len() >= 3 => {
            let size = number(args.get(3), 256);
            body3d(&args[1], &args[2], size, slim, view, flags)
        }
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

/// Takes `--yaw` and `--pitch` out of the arguments.
fn split_view(args: Vec<String>) -> Result<(Vec<String>, View), String> {
    let mut view = View::default();
    let mut rest = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let angle = match arg.as_str() {
            "--yaw" => &mut view.yaw,
            "--pitch" => &mut view.pitch,
            _ => {
                rest.push(arg);
                continue;
            }
        };
        *angle = args.next().and_then(|a| a.parse().ok()).ok_or(format!("{arg} needs a number of degrees"))?;
    }
    Ok((rest, view))
}

fn number(arg: Option<&String>, default: u32) -> u32 {
    arg.and_then(|a| a.parse().ok()).unwrap_or(default)
}

fn load(jar: &str) -> Result<Assets, String> {
    let bytes = std::fs::read(jar).map_err(|e| format!("{jar}: {e}"))?;
    Assets::from_zip(&bytes)
}

fn index(jar: &str, version: &str, out: &str) -> Result<(), String> {
    let assets = load(jar)?;
    let items: Vec<serde_json::Value> = assets
        .items("minecraft")
        .into_iter()
        .map(|id| {
            let icon = match render_of(&assets, &id) {
                Some(Render::Flat(_)) => "flat",
                Some(Render::Model { .. }) => "model",
                None => "none",
            };
            serde_json::json!({ "id": id, "icon": icon })
        })
        .collect();
    let missing = items.iter().filter(|i| i["icon"] == "none").count();
    let body = serde_json::to_string_pretty(&serde_json::json!({ "version": version, "items": items })).unwrap();
    std::fs::write(out, format!("{body}\n")).map_err(|e| format!("{out}: {e}"))?;
    println!("{version}: {} items, {missing} without icon", items.len());
    Ok(())
}

fn render(jar: &str, dir: &str, size: u32) -> Result<(), String> {
    let assets = load(jar)?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{dir}: {e}"))?;
    let (mut drawn, mut missing) = (0, Vec::new());
    for id in assets.items("minecraft") {
        match render_item(&assets, &id, size) {
            Some(icon) => {
                std::fs::write(Path::new(dir).join(format!("{id}.png")), png(&icon)).map_err(|e| e.to_string())?;
                drawn += 1;
            }
            None => missing.push(id),
        }
    }
    println!("{drawn} icons, {} without: {}", missing.len(), missing.join(" "));
    Ok(())
}

fn player(input: &str, out: &str, draw: impl Fn(&image::RgbaImage) -> Option<image::RgbaImage>) -> Result<(), String> {
    let image = image::open(input).map_err(|e| format!("{input}: {e}"))?.to_rgba8();
    let drawn = draw(&image).ok_or("not a skin")?;
    std::fs::write(out, png(&drawn)).map_err(|e| format!("{out}: {e}"))
}

fn item(jar: &str, id: &str, out: &str, extra: &[String]) -> Result<(), String> {
    let assets = load(jar)?;
    let mut size = 64;
    let mut style = Style::default();
    for arg in extra {
        if arg == "glint" {
            style.glint = true;
        } else if let Some((dye, pattern)) = arg.split_once(':') {
            let color = velane_render::banner::dye(dye).ok_or_else(|| format!("not a dye: {dye}"))?;
            style.patterns.push(velane_render::banner::Pattern { color, pattern: pattern.to_owned() });
        } else if let Some(hex) = arg.strip_prefix('#') {
            let value = u32::from_str_radix(hex, 16).map_err(|_| format!("not a color: {arg}"))?;
            style.color = Some([(value >> 16) as u8, (value >> 8) as u8, value as u8]);
        } else {
            size = arg.parse().map_err(|_| format!("unknown option: {arg}"))?;
        }
    }
    let missing = || format!("{id} has no icon");
    let bytes = if out.ends_with(".webp") {
        let frames = velane_render::render_item_frames(&assets, id, size, &style).ok_or_else(missing)?;
        println!("{} frames, {} ms", frames.len(), frames.iter().map(|f| f.millis).sum::<u32>());
        velane_render::webp(&frames)
    } else {
        png(&render_item_styled(&assets, id, size, &style).ok_or_else(missing)?)
    };
    std::fs::write(out, bytes).map_err(|e| format!("{out}: {e}"))
}

/// Removes `flag` and its value from the arguments.
fn take(args: &mut Vec<String>, flag: &str) -> Option<String> {
    let at = args.iter().position(|a| a == flag)?;
    args.remove(at);
    (at < args.len()).then(|| args.remove(at))
}

struct Flags {
    cape: Option<String>,
    pose: Option<String>,
    jar: Option<String>,
    armor: Option<String>,
    item: Option<String>,
}

fn body3d(input: &str, out: &str, size: u32, slim: bool, view: View, flags: Flags) -> Result<(), String> {
    let cape = flags.cape.map(|path| image::open(&path).map(|c| c.to_rgba8()).map_err(|e| format!("{path}: {e}")));
    let cape = cape.transpose()?;
    let pose = match flags.pose.as_deref() {
        Some(name) => skin::Pose::parse(name).ok_or("--pose is one of stand, walk, wave, sit")?,
        None => skin::Pose::Stand,
    };
    let assets = match (&flags.jar, flags.armor.is_some() || flags.item.is_some()) {
        (Some(jar), true) => Some(load(jar)?),
        (None, true) => return Err("--armor and --item need --jar <client.jar>".into()),
        _ => None,
    };
    let mut armor: [Option<image::RgbaImage>; 4] = Default::default();
    if let (Some(spec), Some(assets)) = (&flags.armor, &assets) {
        let pieces = skin::parse_armor(spec).ok_or("--armor is one material or four separated by commas")?;
        for (slot, piece) in pieces.iter().enumerate() {
            armor[slot] = piece.as_ref().and_then(|piece| skin::armor(assets, piece, slot));
        }
    }
    let item = match (&flags.item, &assets) {
        (Some(id), Some(assets)) => Some(render_item(assets, id, 64).ok_or(format!("{id}: no such item"))?),
        _ => None,
    };
    let look = skin::Look {
        slim,
        cape: cape.as_ref(),
        pose,
        armor: [0, 1, 2, 3].map(|i| armor[i].as_ref()),
        item: item.as_ref(),
    };
    player(input, out, |s| skin::player_3d(s, look, size, view))
}

fn inventory(jar: &str, kind: &str, out: &str, stacks: &[String]) -> Result<(), String> {
    use velane_render::inventory::{Kind, Slot, render_inventory};
    let assets = load(jar)?;
    let kind = Kind::parse(kind).ok_or_else(|| format!("unknown kind: {kind}"))?;
    let mut slots = Vec::new();
    for spec in stacks {
        let parts: Vec<&str> = spec.split(':').collect();
        let (Some(slot), Some(id)) = (parts.first().and_then(|s| s.parse().ok()), parts.get(1)) else {
            return Err(format!("not slot:id: {spec}"));
        };
        let count = parts.get(2).and_then(|c| c.parse().ok()).unwrap_or(1);
        let style = Style { glint: parts.get(3) == Some(&"glint"), ..Default::default() };
        slots.push(Slot { slot, id: (*id).to_owned(), count, style });
    }
    let image = render_inventory(&assets, kind, &slots, 2).ok_or("no texture for this inventory")?;
    std::fs::write(out, png(&image)).map_err(|e| format!("{out}: {e}"))
}

use std::path::Path;
use std::process::ExitCode;

use item_assets::model::{Render, render_of};
use item_assets::{Assets, png, render_item, skin};

const USAGE: &str = "usage:
  item-assets index <client.jar> <version> <index.json>   list every item and how its icon is drawn
  item-assets render <client.jar> <out-dir> [size]        write one PNG per item (default 64 px)
  item-assets head <skin.png> <out.png> [size]            face with hat layer
  item-assets body <skin.png> <out.png> [height] [slim]   front view
  item-assets head3d <skin.png> <out.png> [size]          isometric head with hat layer";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("index") if args.len() == 4 => index(&args[1], &args[2], &args[3]),
        Some("render") if args.len() >= 3 => render(&args[1], &args[2], number(args.get(3), 64)),
        Some("head") if args.len() >= 3 => player(&args[1], &args[2], |s| skin::head(s, number(args.get(3), 64))),
        Some("head3d") if args.len() >= 3 => {
            player(&args[1], &args[2], |s| skin::head_iso(s, number(args.get(3), 128)))
        }
        Some("body") if args.len() >= 3 => {
            let slim = args.get(4).is_some_and(|a| a == "slim");
            player(&args[1], &args[2], |s| skin::body(s, slim, number(args.get(3), 128)))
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

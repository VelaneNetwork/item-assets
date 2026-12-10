<div align="center">

<img src="https://raw.githubusercontent.com/VelaneNetwork/.github/main/profile/assets/logo.png" alt="Velane" width="96" />

# velane-render

Minecraft item icons, inventories and player skins in 2D and 3D, rendered from the official client jar.

![Rust](https://img.shields.io/badge/Rust-2024-B7410E?logo=rust&logoColor=white)
![Version](https://img.shields.io/badge/version-0.11.0-fd8032)
![Minecraft](https://img.shields.io/badge/Minecraft-26.4-62B47A)
![Items](https://img.shields.io/badge/items-1685-fd8032)
![License](https://img.shields.io/badge/license-MIT-181717)
[![CI](https://github.com/VelaneNetwork/velane-render/actions/workflows/ci.yml/badge.svg)](https://github.com/VelaneNetwork/velane-render/actions/workflows/ci.yml)

[velane.net](https://velane.net) · [dashboard](https://github.com/VelaneNetwork/dashboard) · [Discord](https://discord.gg/velane)

<br/>

<img src="https://api.velane.net/v1/items/grass_block/icon?size=64" width="48" alt="grass block" />
<img src="https://api.velane.net/v1/items/oak_log/icon?size=64" width="48" alt="oak log" />
<img src="https://api.velane.net/v1/items/enchanting_table/icon?size=64" width="48" alt="enchanting table" />
<img src="https://api.velane.net/v1/items/beacon/icon?size=64" width="48" alt="beacon" />
<img src="https://api.velane.net/v1/items/netherite_pickaxe/icon?size=64" width="48" alt="netherite pickaxe" />
<img src="https://api.velane.net/v1/items/golden_apple/icon?size=64" width="48" alt="golden apple" />
<img src="https://api.velane.net/v1/items/elytra/icon?size=64" width="48" alt="elytra" />
<img src="https://api.velane.net/v1/players/vensin/head/3d?size=64" width="48" alt="vensin head" />
<img src="https://api.velane.net/v1/players/vxnsin/head/3d?size=64" width="48" alt="vxnsin head" />
<img src="https://api.velane.net/v1/players/vensin/body/3d?size=128&pose=wave" width="48" alt="vensin waving" />
<img src="https://api.velane.net/v1/players/vxnsin/body/3d?size=128&yaw=150&pitch=15&pose=walk" width="48" alt="vxnsin walking, with cape" />

<sub>Rendered live by api.velane.net with this crate</sub>

</div>

## How it fits together

The repo holds no Mojang textures. Minecraft's EULA does not allow passing the game's files on, so whoever needs an
icon downloads the client jar from Mojang and renders it there. This repo keeps the renderer and `index.json`: the
newest release and its item ids, each with how its icon is drawn (`flat`, `model`, or `none` for the items the game
draws with an entity renderer, like mob heads, decorated pots and the trident).

A workflow checks Mojang's version manifest every day at 05:17 UTC. When a new release is out, it downloads the
client jar, renders every icon as a check and commits the new `index.json`. The images are thrown away afterwards.

Velane's own API uses the crate and caches the PNGs. The website, the panel and the Nexo pack in the panel take
their item images and player heads from there.

```mermaid
flowchart LR
    Manifest[Mojang version manifest] -->|daily| Update[update workflow]
    Update -->|index.json| Repo[velane-render]
    Repo -->|crate| API[api.velane.net]
    Jar[client jar from Mojang] --> API
    Pack[resource packs, e.g. Nexo] --> API
    Skins[Mojang and Geyser skins] --> API
    API -->|PNG, cached| Website[velane.net]
    API -->|PNG, cached| Panel[panel]
```

## What it renders

| | |
|---|---|
| Flat items | texture layers with their tints (leather armor, potions, spawn eggs) |
| Blocks and 3D models | the inventory angle from the model's `display.gui` rotation, translation and scale; sides shaded like the game, `gui_light: front` models unshaded |
| Item definitions (1.21.4+) | `assets/<namespace>/items/*.json`: the default model of selects, conditions and range dispatches, the first model of composites |
| Resource packs | layered over the jar, so custom items with their own namespace render the same way |
| Glint and colors | the enchantment shimmer from the jar's glint texture; a color for the dyeable layers of leather armor, potions, tipped arrows, firework stars and maps |
| Banners and shields | rebuilt from their entity models: base color and up to 16 pattern layers from the jar's pattern textures |
| Animations | `.mcmeta` texture animations (interpolated ones blended like the game), clocks and compasses stepping through their models, and the moving glint, as a looping lossless WebP |
| Inventories | chest, double chest, player inventory with armor and offhand, and hotbar on the game's GUI textures, with stack counts in the game's font |
| Skins | flat heads, front views, and 3D heads and bodies with the second layer, the cape, armor and an item in hand from any angle, standing, walking, waving or sitting; Steve or Alex arms, from 64x64, legacy 64x32 and HD skins |

<div align="center">

| Flat | Model | 3D head | Body | 3D body |
|:---:|:---:|:---:|:---:|:---:|
| <img src="https://api.velane.net/v1/items/elytra/icon?size=128" width="64" alt="elytra" /> | <img src="https://api.velane.net/v1/items/grass_block/icon?size=128" width="64" alt="grass block" /> | <img src="https://api.velane.net/v1/players/vensin/head/3d?size=128" width="64" alt="vensin head" /> | <img src="https://api.velane.net/v1/players/vxnsin/body?size=128" width="64" alt="vxnsin body" /> | <img src="https://api.velane.net/v1/players/vensin/body/3d?size=128" width="64" alt="vensin 3D body" /> |

</div>

<div align="center">

| Glint | Dyed | Potion | Banner | Shield | Animated |
|:---:|:---:|:---:|:---:|:---:|:---:|
| <img src="https://api.velane.net/v1/items/netherite_sword/icon?size=128&glint=true" width="64" alt="enchanted netherite sword" /> | <img src="https://api.velane.net/v1/items/leather_chestplate/icon?size=128&color=3366ff" width="64" alt="blue leather tunic" /> | <img src="https://api.velane.net/v1/items/potion/icon?size=128&color=e02020&glint=true" width="64" alt="red potion" /> | <img src="https://api.velane.net/v1/items/red_banner/icon?size=128&patterns=yellow:stripe_top,black:creeper" width="64" alt="red banner with a creeper" /> | <img src="https://api.velane.net/v1/items/shield/icon?size=128&color=blue&patterns=white:cross,red:circle" width="64" alt="blue shield with a cross" /> | <img src="https://api.velane.net/v1/items/clock/icon?size=128&format=webp" width="64" alt="clock, animated" /> |

<img src="https://api.velane.net/v1/render/inventory?kind=chest&scale=2&slots=0:diamond:64,1:oak_log:32,4:diamond_sword:1:glint,10:grass_block:12,13:red_banner,26:ender_pearl:16" width="352" alt="chest with items" />

</div>

## Library

```toml
velane-render = { git = "https://github.com/VelaneNetwork/velane-render", tag = "v0.11.0" }
```

```rust
let vanilla = velane_render::Assets::from_zip(&client_jar)?;
let icon = velane_render::render_item(&vanilla, "minecraft:oak_log", 64);

let with_pack = vanilla.with_pack(&resource_pack_zip)?;
let custom = velane_render::render_item(&with_pack, "velane:ruby", 64);

let style = velane_render::Style { glint: true, color: Some([0x33, 0x66, 0xff]), ..Default::default() };
let enchanted = velane_render::render_item_styled(&vanilla, "leather_chestplate", 64, &style);

let creeper = velane_render::banner::Pattern { color: velane_render::banner::dye("black").unwrap(), pattern: "creeper".into() };
let banner = velane_render::Style { patterns: vec![creeper], ..Default::default() };
let flag = velane_render::render_item_styled(&vanilla, "red_banner", 64, &banner);

let frames = velane_render::render_item_frames(&vanilla, "clock", 64, &Default::default());
let clock_webp = frames.map(|frames| velane_render::webp(&frames));

use velane_render::inventory::{Kind, Slot, render_inventory};
let slots = [Slot { slot: 0, id: "diamond".into(), count: 64, ..Default::default() }];
let chest = render_inventory(&vanilla, Kind::Chest, &slots, 2);

let head = velane_render::skin::head(&skin, 64);
let head_3d = velane_render::skin::head_iso(&skin, 128, View::default());
let body_3d = velane_render::skin::body_3d(&skin, slim, 256, View { yaw: 30.0, pitch: 20.0 });
let armor = parse_armor("iron,,leather#3366ff,gold").unwrap();
let sheets = [0, 1, 2, 3].map(|slot| armor[slot].as_ref().and_then(|piece| skin::armor(&vanilla, piece, slot)));
let sword = velane_render::render_item(&vanilla, "diamond_sword", 64);
let look = Look {
    slim,
    cape: Some(&cape),
    pose: Pose::Wave,
    armor: sheets.each_ref().map(Option::as_ref),
    item: sword.as_ref(),
};
let waving = velane_render::skin::player_3d(&skin, look, 256, View::default());
let body = velane_render::skin::body(&skin, slim, 128);
```

## CLI

```bash
cargo run --release -- index  <client.jar> <version> index.json
cargo run --release -- render <client.jar> icons/ 64
cargo run --release -- item   <client.jar> leather_chestplate tunic.png 128 glint '#3366ff'
cargo run --release -- item   <client.jar> red_banner banner.png 128 yellow:stripe_top black:creeper
cargo run --release -- item   <client.jar> clock clock.webp 128
cargo run --release -- inventory <client.jar> chest chest.png 0:diamond:64 4:diamond_sword:1:glint
cargo run --release -- head   skin.png head.png 64
cargo run --release -- head3d skin.png head3d.png 128 --yaw 330 --pitch 15
cargo run --release -- body   skin.png body.png 128 slim
cargo run --release -- body3d skin.png body3d.png 256 slim --yaw 30 --pitch 20
cargo run --release -- body3d skin.png caped.png 256 --cape cape.png --pose walk --yaw 150 --pitch 15
cargo run --release -- body3d skin.png knight.png 256 --jar <client.jar> --armor diamond --item diamond_sword
```

## Stack

| | Used for |
|---|---|
| Rust 2024 (1.90+) | library and CLI |
| `image` (PNG and WebP) | drawing and encoding; the animated WebP container is written here |
| `flate2` | reading the client jar and resource packs without a full zip crate |
| `serde_json` | models, item definitions, `index.json` |
| GitHub Actions | CI and the daily index update |

## License

MIT for the code in this repo. Minecraft and its assets belong to Mojang.

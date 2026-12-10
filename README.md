<div align="center">

<img src="https://raw.githubusercontent.com/VelaneNetwork/.github/main/profile/assets/logo.png" alt="Velane" width="96" />

# item-assets

Inventory icons of Minecraft items, and heads and bodies of player skins, rendered from the official client jar.

![Rust](https://img.shields.io/badge/Rust-2024-B7410E?logo=rust&logoColor=white)
![Version](https://img.shields.io/badge/version-0.2.0-fd8032)
![Minecraft](https://img.shields.io/badge/Minecraft-26.4-62B47A)
![Items](https://img.shields.io/badge/items-1685-fd8032)
![License](https://img.shields.io/badge/license-MIT-181717)
[![CI](https://github.com/VelaneNetwork/item-assets/actions/workflows/ci.yml/badge.svg)](https://github.com/VelaneNetwork/item-assets/actions/workflows/ci.yml)

[velane.net](https://velane.net) · [API docs](https://api.velane.net/docs) · [dashboard](https://github.com/VelaneNetwork/dashboard) · [Discord](https://discord.gg/velane)

<br/>

<img src="https://api.velane.net/v1/items/grass_block/icon?size=64" width="48" alt="grass block" />
<img src="https://api.velane.net/v1/items/oak_log/icon?size=64" width="48" alt="oak log" />
<img src="https://api.velane.net/v1/items/enchanting_table/icon?size=64" width="48" alt="enchanting table" />
<img src="https://api.velane.net/v1/items/beacon/icon?size=64" width="48" alt="beacon" />
<img src="https://api.velane.net/v1/items/netherite_pickaxe/icon?size=64" width="48" alt="netherite pickaxe" />
<img src="https://api.velane.net/v1/items/golden_apple/icon?size=64" width="48" alt="golden apple" />
<img src="https://api.velane.net/v1/items/elytra/icon?size=64" width="48" alt="elytra" />
<img src="https://api.velane.net/v1/players/MHF_Steve/head/3d?size=64" width="48" alt="Steve head" />
<img src="https://api.velane.net/v1/players/MHF_Alex/head/3d?size=64" width="48" alt="Alex head" />

<sub>Rendered live by api.velane.net with this crate</sub>

</div>

## How it fits together

The repo holds no Mojang textures. Minecraft's EULA does not allow passing the game's files on, so whoever needs an
icon downloads the client jar from Mojang and renders it there. This repo keeps the renderer and `index.json`: the
newest release and its item ids, each with how its icon is drawn (`flat`, `model`, or `none` for the items the game
draws with an entity renderer, like banners, chests and the trident).

A workflow checks Mojang's version manifest every day at 05:17 UTC. When a new release is out, it downloads the
client jar, renders every icon as a check and commits the new `index.json`. The images are thrown away afterwards.

The [Velane API](https://api.velane.net/docs) renders on request and caches the PNGs. The website, the panel and
the Nexo pack in the panel all take their item images and player heads from there.

```mermaid
flowchart LR
    Manifest[Mojang version manifest] -->|daily| Update[update workflow]
    Update -->|index.json| Repo[item-assets]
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
| Skins | flat and isometric 3D heads with the hat layer, and front views with Steve or Alex arms, from 64x64, legacy 64x32 and HD skins |

<div align="center">

| Flat | Model | 3D head | Body |
|:---:|:---:|:---:|:---:|
| <img src="https://api.velane.net/v1/items/elytra/icon?size=128" width="64" alt="elytra" /> | <img src="https://api.velane.net/v1/items/grass_block/icon?size=128" width="64" alt="grass block" /> | <img src="https://api.velane.net/v1/players/MHF_Alex/head/3d?size=128" width="64" alt="Alex head" /> | <img src="https://api.velane.net/v1/players/MHF_Alex/body?size=128" width="64" alt="Alex body" /> |

</div>

## Library

```toml
item-assets = { git = "https://github.com/VelaneNetwork/item-assets", tag = "v0.2.0" }
```

```rust
let vanilla = item_assets::Assets::from_zip(&client_jar)?;
let icon = item_assets::render_item(&vanilla, "minecraft:oak_log", 64);

let with_pack = vanilla.with_pack(&resource_pack_zip)?;
let custom = item_assets::render_item(&with_pack, "velane:ruby", 64);

let head = item_assets::skin::head(&skin, 64);
let head_3d = item_assets::skin::head_iso(&skin, 128);
let body = item_assets::skin::body(&skin, slim, 128);
```

## CLI

```bash
cargo run --release -- index  <client.jar> <version> index.json
cargo run --release -- render <client.jar> icons/ 64
cargo run --release -- head   skin.png head.png 64
cargo run --release -- head3d skin.png head3d.png 128
cargo run --release -- body   skin.png body.png 128 slim
```

## Over HTTP

Without Rust, the same renders come from the Velane API. `size` is one of 16, 32, 48, 64, 96, 128, 256 or 512.

| Route | Returns |
|---|---|
| `GET /v1/items/{id}/icon?size=64` | item icon, `minecraft:` may be left out |
| `GET /v1/players/{player}/head` | flat head |
| `GET /v1/players/{player}/head/3d` | isometric head |
| `GET /v1/players/{player}/body` | front view |

`{player}` is a UUID, a Java name or a Bedrock gamertag with Floodgate's `.` prefix. Every response carries an
`ETag`, so a browser asks again only when the image changed.

## Stack

| | Used for |
|---|---|
| Rust 2024 (1.90+) | library and CLI |
| `image` (PNG only) | drawing and encoding |
| `flate2` | reading the client jar and resource packs without a full zip crate |
| `serde_json` | models, item definitions, `index.json` |
| GitHub Actions | CI and the daily index update |

## License

MIT for the code in this repo. Minecraft and its assets belong to Mojang.

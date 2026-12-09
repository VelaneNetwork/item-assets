# item-assets

Inventory icons for Minecraft items, and heads and front views of player skins. The Velane API uses it for item
images on the website and in the panel.

The repo holds no Mojang textures. Minecraft's EULA does not allow passing the game's files on, so the icons are
rendered wherever they are needed, from the official client jar that the caller downloads from Mojang. What is
stored here is the renderer and `index.json`: the newest release and its item ids, each with how its icon is drawn
(`flat`, `model`, or `none` for items the game draws with an entity renderer, like banners and mob heads).

A workflow checks Mojang's version manifest every day. When a new release is out, it downloads the client jar,
renders every icon as a check and commits the new `index.json`. The rendered images are thrown away afterwards.

## What it renders

- Flat items from their texture layers, tints included.
- Block and other 3D models in the inventory angle: the model's `display.gui` rotation, translation and scale, sides
  shaded like the game, `gui_light: front` models unshaded.
- Item definitions from 1.21.4 on (`assets/<namespace>/items/*.json`): the default model of selects, conditions and
  range dispatches, the first model of composites.
- Resource packs layered over the jar, so custom items with their own namespace work the same way.
- Heads (face with hat layer, flat or isometric 3D) and front views (Steve and Alex arms) of 64x64, legacy 64x32 and HD skins.

## Library

```toml
item-assets = { git = "https://github.com/VelaneNetwork/item-assets", tag = "v0.1.0" }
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

```
cargo run --release -- index <client.jar> <version> index.json
cargo run --release -- render <client.jar> icons/ 64
cargo run --release -- head skin.png head.png 64
cargo run --release -- head3d skin.png head3d.png 128
cargo run --release -- body skin.png body.png 128 slim
```

## License

MIT for the code in this repo. Minecraft and its assets belong to Mojang.

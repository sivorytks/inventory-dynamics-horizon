# Inventory Dynamics

Lively inventory screens for Horizon (Minecraft 26.3 in Rust).

![Held items swinging and shedding particles](docs/media/inventory-dynamics.gif)

- The stack on the cursor hangs from it and swings as you move it: tools by the handle,
  blocks from their top, long items (bread, ingots, buckets) from one end.
- Items shed particles of their kind while held and where stacks land or leave slots:
  pieces cut from the item's own texture, falling sand, dripping liquids, sparkles on
  metals and gems, steam from cooked food, flames, lava embers, ender motes, totem
  glitter, music notes, sculk souls, enchanting glyphs, fuse smoke and more. The
  textures used are the game's own, read at run time; the mod ships none.
- Shift-clicked stacks fly to their new slot.
- Optionally the hovered slot, or every slot, sheds too.

## Settings

The button beside the inventory, or **Ctrl+O**, opens the settings screen: tabs for general,
spawning, physics and the item list. Point at an item and press **Ctrl+H** to add it to the
blacklist or whitelist. Both keys can be changed in Controls, and the settings are also under
**Options > Mods > Inventory Dynamics > Config**.

## Install

1. Download `inventory_dynamics.hmod` from the releases page.
2. Put it in your profile's `horizon-native-mods/` folder and enable the mod in Horizon Launcher.
3. Choose **Build and play** and accept the native code prompt.

## Compatibility

Client only. Uses native mixins, so a package works on exactly one game build:
Nightly `11cd443`. It has to be rebuilt and re-tested for every other build, and the
launcher asks you to trust its native code on install.

## Origin

An original implementation written from watching how the Java mods *Inventory
Interactions* and *Inventory Particles* (by LopyMine) behave. It contains none of
their code or assets and is not affiliated with their author.

## License

MIT, see `LICENSE`.

## Credits

Thanks to LopyMine for the original idea and to Nexus for suggesting it. Written by AI coding
agents (Claude Code and Antigravity) with human direction and testing.

Special thanks to the contributors of [Hopper](https://usehopper.dev)
([source](https://github.com/hopper-rust/hopper), MIT), a tool for porting Java client mods to
Horizon.

## Bugs and ideas

Open an issue on this repository and say which screen or item it is. A short clip helps.

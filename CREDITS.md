# Credits

## Lucent Obsidian

Nyxbar is built on [Lucent Obsidian](https://github.com/Ayoub-Yone/Lucent-Obsidian) 3.0.20 by Ayoub-Yone and its
contributors, MIT License ([LICENSE](LICENSE)). The dock, the glass renderer, the Start menu, the window animations and most
widgets are theirs. Nyxbar is a separate project: please do not send its bugs to them.

Added in Nyxbar: the Control Center, Timer, Power and Recycle Bin panels, the design modes and colours, the Windows
arrangement of the bar, the top panel, live wallpapers, the logos and the app icon (drawn for Nyxbar), 30 small widgets
(`widgets/extra.rs`), 16 more in 0.7.0 (`widgets/more.rs` and the new providers), the void glass, the screen rim light
(`win32/ambient.rs`), simple settings, quiet hours, and the changed defaults.

The widget set follows the list published on lumabar.xyz; no code, text, artwork or logo of Lumabar is used. Brand names
(Shopify, Paddle, Linear and the others) are their owners'; the tiles show a plain letter mark, not their logos.

The WinGlass design mode brings back how Lucent looked under its first name, WinGlass (same project, same licence). Midnight
and Pearl are Nyxbar' own; dense docks of live tiles such as lumabar inspired them, and none of its code or artwork is used.

## Live wallpapers

- 26 shader scenes are the example wallpapers of [Piko Wallpaper](https://github.com/fursonek/piko-wallpaper), licensed
  MIT OR Apache-2.0 by the Piko Wallpaper contributors and used here under MIT
  ([licence text](crates/lucent-app/assets/wallpapers/scenes/LICENSE-MIT.txt)). Nyxbar follows Piko's wallpaper format
  (spec 1, same licence). No code of the Piko application, which is GPL, is included.
- 6 pixel-art landscapes come from OpenGameArt under CC0 1.0: Mountain Dusk, Autumn Forest, Warped City and Tall Forest by
  ansimuz (Luis Zuno), Bridge City by Gustavo Saraiva, Green Valley by MatiasVME. Each `pack.json` names its source.
- The way to the desktop layer under the icons and the Media Foundation player follow
  [LiteWallpaper](https://github.com/mybugga/LiteWallpaper) (MIT, Copyright (c) 2026 mybugga), rewritten in Rust.
- Ribbons, Galaxy, Glass bubbles, the five anime-style scenes (Sakura gate, Summer sky, Night line, Starfall, Spell) and the
  six historical ones (Old Kyiv, Cossack steppe, Ancient Egypt, Viking ship, Medieval castle, Greek temple) were written for
  Nyxbar. They show no existing characters or works.

- The videos of [motionbgs.com](https://motionbgs.com/) are not part of Nyxbar. A click in Settings downloads one from the
  site to the user's own folder; they stay their authors' property.

## Data

Coin prices: Binance's public market data. Currencies: the European Central Bank through frankfurter.dev, and the National
Bank of Ukraine for the hryvnia. Weather: Open-Meteo.

## Orchard Core (concepts only)

Lucent's module vocabulary borrows ideas from [Orchard Core](https://github.com/OrchardCMS/OrchardCore),
the open-source .NET CMS by the .NET Foundation and contributors, licensed under the BSD 3-Clause License
([LICENSE.txt](https://github.com/OrchardCMS/OrchardCore/blob/main/LICENSE.txt)).

Ideas taken, re-implemented from scratch:

- **Modules you can switch on and off** (Orchard "features"): Settings › Modules hides a widget module from the
  dock and the picker without losing its place in the layout (`disabledModules`).
- **Recipes**: a JSON file that sets up a site in one step in Orchard; here a `.lucent-recipe.json` holds a dock
  layout and its look.
- **Declared capabilities per module** (Orchard module manifests): each widget lists what it reads or changes on
  the PC (`capabilities`), shown as badges in Settings › Modules.

No Orchard Core source code, assets or text are included in Lucent.

## Libraries

Dependencies keep their own licenses, listed in `Cargo.toml` and the crates' manifests (winit, wgpu, the `windows`
crate, rusqlite, reqwest and the others). `vendor/glyphon` is a patched copy of
[glyphon](https://github.com/grovesNL/glyphon) (MIT, Apache 2.0 or zlib). The Inter typeface is under the SIL Open Font
License (`crates/lucent-render/fonts/Inter-LICENSE.txt`). Glyphs come from [Lucide](https://lucide.dev) (ISC).
Brand logos belong to their owners.

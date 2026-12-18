<p align="center">
  <img src="docs/media/banner.png" alt="Nyxbar: the taskbar for Windows, made for gamers" width="100%">
</p>

<p align="center">
  <b>A gamer taskbar for Windows 10 and 11.</b><br>
  Dark void glass · a rim lit by your screen · live wallpapers · 113 widgets · free and open source
</p>

<p align="center">
  <a href="docs/media/nyxbar-trailer.mp4"><b>▶ Watch the trailer</b></a> ·
  <a href="docs/media/nyxbar-overview.mp4">Overview video</a> ·
  <a href="README.uk.md">Українською</a>
</p>

<p align="center">
  <img src="docs/media/hero.gif" alt="The Nyxbar rim glowing with the colours of the wallpaper" width="680">
</p>

## What is Nyxbar

Nyxbar replaces the Windows taskbar with a dark glass dock: your apps, your games and your PC at a glance, in one calm
line. It works on desktops and laptops, and **Ctrl + Alt + Shift + R** brings the normal Windows taskbar back at any
time.

### Lit by your screen

The edge of the bar takes the colours at the left, centre and right of your screen, eight times a second, like Ambilight
on a TV. An explosion in a game, a sunset in a film, the colours of a stream: the bar glows with them. It is on from the
first start and turns off with one switch (Settings › Design › Rim light: From screen / RGB / Off). It stops on battery.

<img src="docs/media/shot-glow.jpg" alt="Rim light from screen" width="100%">

### Built for gamers

- **Three gamer modes** on *void glass*, the darkest glass in Nyxbar: **Arena** (red), **RGB** (a rainbow runs round the
  rim) and **Stealth** (green). A fresh install opens in Arena.
- **Your rig on the bar:** GPU load, CPU temperature, your game library and a one-click Play.
- **Game mode:** the bar steps aside while you play, and **quiet hours** hold every alert until morning.
- **13 Start logos**, the *Night eye* by default, or your own picture or GIF.

### Live wallpapers

46 looping scenes (Kyiv at dusk, Sakura, a Viking fjord, Starfall, a temple, Egypt and more) or your own MP4, WebM, GIF,
picture or `.wgsl` shader. Paused in games and on battery.

<img src="docs/media/shot-wallgrid.jpg" alt="Live wallpapers" width="100%">

### 113 widgets

GPU, CPU, RAM, temperatures, network, storage, media, weather, clocks, timers, todos and notes; AI limits (Claude,
ChatGPT, Gemini, Cursor and others); revenue from Stripe, Polar, Shopify, Paddle, Lemon Squeezy and Gumroad; GitHub,
Linear, Plausible, Dub, Resend and Supabase; a stock watchlist, quick commands, the audio output switch, Downloads and
Screenshots. **Simple settings** are on by default, so you only see the seven tabs most people need.

<img src="docs/media/shot-widgets.jpg" alt="Widgets" width="100%">

## Build it

1. Install [Rust](https://rustup.rs) and accept the Visual Studio C++ Build Tools when the installer offers them.
2. Install [NSIS 3](https://nsis.sourceforge.io/Download) for the installer.
3. Double-click `BUILD.bat`. The installer appears in `target\dist\bundle\nsis`.

Or without installing anything: fork the repository, open **Actions › build › Run workflow** and download
`Nyxbar-setup` when it finishes. The app is not code-signed yet, so SmartScreen will warn on the first start.

## Privacy

No account and no telemetry. Settings live in `%APPDATA%\nyxbar`. A widget goes online only while it is on the bar,
and only to its own service with the key you paste in Settings › Accounts. The screen rim light reads the screen on your
PC only and never sends it anywhere.

## Status

Version **0.7.0**. It builds on GitHub's Windows runner, every test passes, and the installer is attached to each
build (Actions › build › Nyxbar-setup). It has not yet been tried by hand on a real Windows 11 PC, so please check the
screen rim light, the store and developer widgets (they need real keys) and the stock watchlist first, and
[open an issue](../../issues) if something breaks.

## Credits

Nyxbar is built on [Lucent Obsidian](https://github.com/Ayoub-Yone/Lucent-Obsidian) 3.0.20 by Ayoub-Yone and its
contributors (MIT). Nyxbar is a separate project, so please do not send its bugs to them. The widget set follows the
list published on lumabar.xyz; no code, text, artwork or logo of Lumabar is used. See [CREDITS.md](CREDITS.md) and
[LICENSE](LICENSE).

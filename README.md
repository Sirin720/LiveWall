# LiveWall for muOS

A live wallpaper manager, theme customizer, and downloader built for **muOS 2606.0 (Andromeda) and newer**.

> **Status & Compatibility:** Tested on **Anbernic RG35XX H** (`640×480`, Allwinner H700 / Mali-G31, muOS `2606.0`). Theme layouts and video encoding scale automatically using muOS screen configuration, though other screen sizes and non-H700 GPUs (such as PowerVR on TrimUI devices) have not been physically tested yet — feedback and bug reports are welcome.

## Features

- **Dedicated `LiveWall` Theme:** Automatically creates `/mnt/mmc/MUOS/theme/LiveWall/` on first launch without touching any of your existing themes.
- **Live 15 FPS Video Preview & Per-Video Crop:** Smooth raw video preview right inside the app, with per-wallpaper horizontal/vertical crop alignment for `16:9` / `9:16` videos (drag on preview or use the Crop controls).
- **Theme Customization (`Appearance`):**
  - Home layouts: `Dock`, `4×2`, `Rail`, `List`
  - Games layouts: `3×2`, `4×2`, `List` (with automatic balanced console logo sizing)
  - Removable label bar (`Off` / `Compact` / `Wide`), font scale, glass opacity (`None` to `Solid`), borders, corner radius, icon tint, clock & footer toggles
  - Video fit, brightness, bottom shade, playback speed, start/length trim, optional screensaver update
- **Free Catalog (`Free`):** Browse, search, and download live MP4 wallpapers directly from `motionbgs.com` — no Steam account required.
- **Steam Wallpaper Engine (`Wallpaper Engine`):**
  - Single QR code sign-in unlocks **Browse**, **Subscribed**, **Downloads**, and **on-device Scene shader setup** (uses `DepotDownloader`; requires owning Wallpaper Engine on Steam).
  - Full Workshop filters: `Video + Scene`, age ratings, sort order, time window, resolution, max file size, and 25 genres.
  - Infinite scrolling grid with fast batched thumbnails (including GIF/WebP previews).
  - **On-device `scene.pkg` rendering:** Renders Wallpaper Engine scenes directly on the handheld's GPU via `apolline-scene` into seamless 12-second H.264 MP4 loops (2.5s smooth crossfade). On your first Scene download, required Wallpaper Engine shader assets (~80 MB) are downloaded **once** from your own Steam account — no copyrighted assets are bundled in the `.muxapp`.
- **Download Queue (`Downloads`):** Enqueue multiple items, watch live multi-stage progress (download %, H.264 encode %, or GPU render frame count), cancel, remove, or retry failed items.
- **Built-in Wi-Fi Uploader:** Upload MP4, WEBM, MOV, or MKV videos from any phone/PC browser (`http://<device-ip>:8765`). Videos added externally are automatically optimized to screen-matched H.264 on launch.
- **Controller Friendly:** `L1/R1` or `L2/R2` switch tabs, `B` goes back, `Y` opens the on-screen keyboard, `Start+Select` exits.

## Requirements

- **muOS `2606.0 Andromeda` or newer** (earlier versions do not support native `.mp4` live video wallpapers or open-folder themes).
- Wi-Fi connection (for `Free` / `Wallpaper Engine` downloads and Wi-Fi upload).
- A Steam account that owns **Wallpaper Engine** (only needed for the `Wallpaper Engine` tab; the `Free` tab and local/Wi-Fi videos work without Steam).

## Installation

1. Download **`LiveWall.muxapp`** from the [Releases](../../releases) page.
2. Copy `LiveWall.muxapp` to `/mnt/mmc/ARCHIVE/` on your SD card.
3. On the handheld, open **Applications → Archive Manager** and install **`LiveWall.muxapp`**.
4. Launch **LiveWall** once from **Applications** (it will automatically generate the `LiveWall` theme).
5. Open **Configuration → Customisation → Theme Picker** and select **`LiveWall`**.

## Bundled Tools & Credits

- **[apolline-scene](https://github.com/Pisosenie/apolline-scene)** — Rust/GLES Wallpaper Engine scene renderer (used by `scene-baker`)
- **[DepotDownloader](https://github.com/SteamRE/DepotDownloader)** — Steam Workshop download utility (Linux ARM64)
- **[FFmpeg](https://ffmpeg.org/)** — Static ARM64 build with `libx264` for clean H.264 video encoding
- **[egui](https://github.com/emilk/egui)** — UI framework via `eframe-muos`
- **[WenQuanYi Micro Hei](https://sourceforge.net/projects/wqy/)** — Compact Unicode/CJK fallback font
- **[motionbgs.com](https://motionbgs.com/)** — Source for the login-free `Free` catalog

## License

MIT License (see `LICENSE`). Third-party bundled binaries retain their own respective licenses.

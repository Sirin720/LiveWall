# LiveWall

A live wallpaper manager and theme builder for muOS (2606.0 Andromeda and newer).
It lets you grab looping videos from a free catalog, Steam Wallpaper Engine (including scenes), or your own browser over Wi-Fi, then apply them to a dedicated `LiveWall` theme.

## Requirements

- muOS 2606.0 Andromeda or newer (native MP4 video wallpapers and open-folder themes were added in 2606.0; older versions will only show the static fallback image)
- Wi-Fi for browsing/downloading and browser uploads
- A Steam account that owns Wallpaper Engine (only needed for the `Wallpaper Engine` tab)

## Install

1. Download `LiveWall.muxapp` from the Releases page.
2. Put it in `/mnt/mmc/ARCHIVE/` on your SD card.
3. Open Applications -> Archive Manager and install `LiveWall.muxapp`.
4. Launch `LiveWall` once so it creates `/mnt/mmc/MUOS/theme/LiveWall/`.
5. Go to Configuration -> Customisation -> Theme Picker and choose `LiveWall`.

## How it works

**Dedicated theme**
On first launch LiveWall copies the structure of `MustardOS` into `/mnt/mmc/MUOS/theme/LiveWall/` and only ever edits that folder. Your other themes, system configs, ROMs, saves, and bootlogo are left alone. Grid console logos are copied and resized inside `MUOS/theme/LiveWall/catalogue/Folder/grid/` so global logos are not modified either. To remove everything cleanly, switch to another theme and delete `MUOS/application/LiveWall` and `MUOS/theme/LiveWall`.

**Wallpapers tab**
Shows everything in `MUOS/application/LiveWall/videos/` with a live 15 fps raw preview streamed through ffmpeg. If a video is wider or taller than your screen (like 16:9 or 9:16), it keeps the extra width/height when optimizing so you can shift the crop area left/right (or drag directly on the preview). Each video remembers its own crop position, centered by default.

**Appearance tab**
Controls the layout and styling of the `LiveWall` theme: home layout (Dock, 4x2, Rail, List), games layout (3x2, 4x2, List), label bar (Off, Compact, Wide), font size, tone, glass opacity, borders, corner radius, icon tint, clock, footer, video fit, brightness, bottom shade, speed, trim, and optional screensaver output.

**Free tab**
Searches and downloads looping MP4s directly from `motionbgs.com` using a small Python helper. No Steam login needed.

**Wallpaper Engine tab**
Uses `DepotDownloader` for a single QR code sign-in. Once signed in, the app reads the saved refresh token from `account.config` to generate and silently renew the Steam web cookie for `Browse`, `Subscribed`, and age-filtered searches. Videos are downloaded and encoded to screen-matched H.264 MP4 (`libx264`).

**Scene wallpapers (`scene.pkg`)**
Live Shader/WebGL wallpapers can't run live inside muOS's menu, so when you download a Scene item, a separate helper (`scene-baker`, built on `apolline-scene`) opens an offscreen OpenGL ES 3.0 context, renders 12 seconds of the scene on the GPU with a 2.5s crossfade at the seam, and pipes the frames into ffmpeg as an H.264 MP4. On your first Scene download, the required Wallpaper Engine shader/effect assets (~80 MB, skipping the large unused `datasets` folder) are pulled once from your own Steam account so no copyrighted files are included in the `.muxapp`.

**Downloads tab & Wi-Fi uploader**
Multiple downloads queue automatically with live progress for downloading, H.264 encoding, and GPU scene rendering (with cancel and retry). Tapping `Wi-Fi` starts a local upload page on `http://<device-ip>:8765` for sending MP4/WEBM/MOV/MKV files from a phone or PC. Videos dropped into `videos/` manually are auto-optimized in the background on next launch.

## Controls

- `L1 / R1` or `L2 / R2`: switch tabs
- `B`: go back / cancel QR
- `Y`: on-screen keyboard
- `Start + Select`: quit

## Notes / Things to watch out for

- Only physically tested on an Anbernic RG35XX H (`640x480`, Allwinner H700 / Mali-G31, muOS `2606.0`). Theme coordinates and encoding read the resolution from `/opt/muos/device/config/mux/` (falling back to `screen/`), so other resolutions should scale, but they haven't been checked on real hardware yet.
- Non-H700 GPUs (like PowerVR on TrimUI devices) haven't been tested with `scene-baker`; if a scene fails to bake or renders completely black, it is rejected and logged to `/tmp/lw_baker.log`. Video/Free downloads still work normally.
- Very complex scenes or scenes using unsupported features (like certain custom shaders, 3D cameras, or scripted effects) may fail to render or skip an effect.
- The `Free` catalog depends on `motionbgs.com`'s current HTML layout and may break if the site changes.
- Steam downloads require owning Wallpaper Engine on the signed-in account.

## How it was built

- App UI: Rust + `egui` using an SDL2/GLES3 `eframe` bridge (`vendor/eframe-muos`), cross-compiled for `aarch64-unknown-linux-gnu` against glibc 2.38.
- Scene baker: separate Rust binary using `apolline-scene` + `glow` over headless EGL PBuffer (with hidden SDL2 GLES fallback).
- Encoding: bundled static ARM64 `ffmpeg` with `libx264` (`-preset superfast`, `-crf 16`, High profile) to avoid banding and double-compression. Metadata probing uses system `ffprobe` with fallback to the bundled `ffmpeg`.
- Helpers: `workshop_helper.py` (Python 3 stdlib) for Steam Workshop/Free catalog scraping, batched thumbnails (including GIF/WebP), and Steam cookie sync; `scene_extract.py` as a fallback for embedded videos inside `.pkg` files.

## Credits

- `apolline-scene` by Pisosenie
- `DepotDownloader` by SteamRE
- `FFmpeg` (static ARM64 build)
- `egui` by emilk
- `WenQuanYi Micro Hei` fallback font (CJK/Unicode titles)
- `motionbgs.com` for the free catalog

## License

MIT License for LiveWall code (`LICENSE`). Third-party binaries keep their own licenses.

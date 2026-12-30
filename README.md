# LiveWall

Live wallpaper manager and theme customizer for **muOS 2606.0+**.

Tested on **Anbernic RG35XX H** (`640x480`, Allwinner H700 / Mali-G31, muOS `2606.0`). Other resolutions and GPUs are not physically tested yet.

## Screenshots

<p align="center">
  <img src="https://github.com/user-attachments/assets/83dfa1a9-96e1-4231-8f81-7960802b4919" width="49%" alt="LiveWall screenshot 1" />
  <img src="https://github.com/user-attachments/assets/80e58d74-f86b-4024-9871-b66ddccc51c6" width="49%" alt="LiveWall screenshot 2" />
  <br />
  <img src="https://github.com/user-attachments/assets/f4a90099-a581-4c18-99d3-2de0b72340e7" width="49%" alt="LiveWall screenshot 3" />
  <img src="https://github.com/user-attachments/assets/d4499012-2d17-470f-969c-1d8554c70631" width="49%" alt="LiveWall screenshot 4" />
</p>

## Features

- Dedicated `LiveWall` theme (leaves other themes, system configs, and bootlogo untouched)
- Theme customization: home and games layouts, label bar, font size, opacity, borders, colors, clock/footer, fit, crop, shade, speed, and trim
- Free catalog (`motionbgs.com`) with search and direct download, no account required
- Steam Wallpaper Engine tab via QR sign-in (browse, search, filters, subscriptions, downloads; requires owning Wallpaper Engine)
- On-device `scene.pkg` rendering to 12s looping MP4 via `apolline-scene` (downloads required shader assets once from your Steam account on first scene)
- Download queue and Wi-Fi upload page (`http://<device-ip>:8765`)

## Requirements

- **muOS 2606.0 (Andromeda) or newer** (video wallpapers and open-folder themes were added in 2606.0)
- Wi-Fi for downloads and browser upload
- Wallpaper Engine on Steam (only for the `Wallpaper Engine` tab)

## Install

1. Download `LiveWall.muxapp` from Releases.
2. Copy it to `/mnt/mmc/ARCHIVE/`.
3. Install it via **Applications -> Archive Manager**.
4. Open **LiveWall** once, then select **`LiveWall`** in **Theme Picker**.

To remove it cleanly, switch to another theme and delete `MUOS/application/LiveWall` and `MUOS/theme/LiveWall`.

## Controls

- `L1 / R1` (or `L2 / R2`): switch tabs
- `B`: back
- `Y`: on-screen keyboard
- `Start + Select`: quit

## Notes

- Layout coordinates and encoding scale using muOS screen config (`/opt/muos/device/config/mux/`), though only `640x480` has been tested on hardware.
- `scene.pkg` rendering is only tested on Mali-G31. Some scenes with unsupported shaders fail and log to `/tmp/lw_baker.log`. Video and Free downloads are unaffected.
- Copyrighted Wallpaper Engine assets are not bundled in the `.muxapp`.
- The `Free` tab scrapes `motionbgs.com` and may break if the site changes.
- Converting 4K videos (especially 60fps) can take a while on the handheld.

## Built with

- [egui](https://github.com/emilk/egui) by [emilk](https://github.com/emilk) (with the [crmne/egui](https://github.com/crmne/egui) fork) — UI framework via `eframe-muos`
- [apolline-scene](https://github.com/Pisosenie/apolline-scene) by [Pisosenie](https://github.com/Pisosenie) — Wallpaper Engine `scene.pkg` OpenGL ES renderer
- [DepotDownloader](https://github.com/SteamRE/DepotDownloader) by [SteamRE](https://github.com/SteamRE) — Steam Workshop downloader
- [FFmpeg](https://ffmpeg.org/) ([static ARM64 build](https://johnvansickle.com/ffmpeg/) by John Van Sickle) — `libx264` video encoding
- [MustardOS](https://github.com/MustardOS/MustardOS) — base theme structure and launcher integration
- [WenQuanYi Micro Hei](https://sourceforge.net/projects/wqy/) — fallback Unicode/CJK font
- [motionbgs.com](https://motionbgs.com/) — free live wallpaper catalog

## License

MIT (`LICENSE`). Bundled third-party binaries keep their own licenses.

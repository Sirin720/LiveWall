#!/usr/bin/env python3
"""Pure-Python Wallpaper Engine scene.pkg extractor using libx264 when available."""
import os, shutil, struct, subprocess, sys

VIDEO_EXTS = (".mp4", ".webm", ".mov", ".mkv", ".m4v")
IMG_EXTS = (".png", ".jpg", ".jpeg", ".gif")

def ff_bin():
    here = os.path.dirname(os.path.abspath(__file__))
    loc = os.path.join(here, "ffmpeg")
    return loc if os.path.isfile(loc) else "ffmpeg"

def codec_args(ff):
    if ff != "ffmpeg":
        return ["-c:v", "libx264", "-preset", "superfast", "-crf", "16", "-profile:v", "high", "-level", "4.0"]
    return ["-c:v", "mpeg4", "-q:v", "1", "-mbd", "2", "-vtag", "mp4v"]

def read_u32(f):
    b = f.read(4)
    if len(b) < 4: raise EOFError("eof")
    return struct.unpack("<I", b)[0]

def unpack_pkg(pkg_path, out_dir):
    os.makedirs(out_dir, exist_ok=True)
    files = []
    with open(pkg_path, "rb") as f:
        hlen = read_u32(f)
        if hlen > 64: raise ValueError("bad pkg")
        header = f.read(hlen).decode("ascii", "ignore")
        if not header.startswith("PKGV"): raise ValueError("not PKGV")
        count = read_u32(f)
        entries = []
        for _ in range(count):
            nlen = read_u32(f)
            name = f.read(nlen).decode("utf-8", "ignore").replace("\\", "/").lstrip("/")
            off = read_u32(f); sz = read_u32(f)
            entries.append((name, off, sz))
        base = f.tell()
        for name, off, sz in entries:
            safe = os.path.normpath(name)
            if safe.startswith(".."): continue
            dst = os.path.join(out_dir, safe)
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            f.seek(base + off)
            with open(dst, "wb") as out: out.write(f.read(sz))
            files.append(dst)
    return files

def carve_image_from_tex(tex_path, out_dir):
    data = open(tex_path, "rb").read()
    stem = os.path.splitext(os.path.basename(tex_path))[0]
    p = data.find(b"\x89PNG\r\n\x1a\n")
    if p != -1:
        end = data.find(b"IEND\xaeB`\x82", p)
        if end != -1 and (end - p) > 25000:
            os.makedirs(out_dir, exist_ok=True)
            dst = os.path.join(out_dir, stem + "_carved.png")
            open(dst, "wb").write(data[p:end+8]); return dst
    j = data.find(b"\xff\xd8\xff")
    if j != -1:
        end = data.rfind(b"\xff\xd9")
        if end != -1 and (end - j) > 25000:
            os.makedirs(out_dir, exist_ok=True)
            dst = os.path.join(out_dir, stem + "_carved.jpg")
            open(dst, "wb").write(data[j:end+2]); return dst
    return None

def make_mp4_from_video_or_gif(src, dst, tw=640, th=480):
    ff = ff_bin()
    cmd = [ff, "-y", "-nostdin", "-loglevel", "error", "-threads", "4", "-i", src,
           "-threads", "4", "-vf", f"scale={tw}:{th}:flags=fast_bilinear:force_original_aspect_ratio=increase,crop={tw}:{th}",
           "-pix_fmt", "yuv420p", "-an"] + codec_args(ff) + ["-movflags", "+faststart", dst]
    return subprocess.run(cmd).returncode == 0

def make_mp4_from_image(img_path, dst, secs=12):
    ff = ff_bin()
    vf = "scale=704:528:flags=fast_bilinear:force_original_aspect_ratio=increase,crop=704:528,crop=640:480:'32+24*sin(2*PI*t/12)':'24+16*cos(2*PI*t/12)'"
    cmd = [ff, "-y", "-nostdin", "-loglevel", "error", "-loop", "1", "-t", str(secs), "-i", img_path,
           "-threads", "4", "-vf", vf, "-r", "24", "-pix_fmt", "yuv420p", "-an"] + codec_args(ff) + ["-movflags", "+faststart", dst]
    return subprocess.run(cmd).returncode == 0

def convert_scene_folder(folder, out_mp4, tw=640, th=480):
    tmp = "/tmp/lw_scene_ext"
    shutil.rmtree(tmp, ignore_errors=True); os.makedirs(tmp, exist_ok=True)
    extracted = []
    for root, _, fns in os.walk(folder):
        for fn in fns:
            p = os.path.join(root, fn)
            if fn.lower().endswith((".pkg", ".mpkg")):
                try: extracted.extend(unpack_pkg(p, os.path.join(tmp, "pkg")))
                except Exception: pass
            elif fn.lower().endswith(VIDEO_EXTS + IMG_EXTS) and not fn.lower().startswith("preview."):
                extracted.append(p)
    vids = sorted([f for f in extracted if f.lower().endswith(VIDEO_EXTS)], key=lambda x: os.path.getsize(x), reverse=True)
    if vids and make_mp4_from_video_or_gif(vids[0], out_mp4, tw, th):
        shutil.rmtree(tmp, ignore_errors=True); print("OK:VIDEO"); return 0
    shutil.rmtree(tmp, ignore_errors=True)
    print("ERR:no embedded video inside scene.pkg"); return 1

if __name__ == "__main__":
    if len(sys.argv) < 3: sys.exit(1)
    tw = int(sys.argv[3]) if len(sys.argv) > 3 else 640
    th = int(sys.argv[4]) if len(sys.argv) > 4 else 480
    sys.exit(convert_scene_folder(sys.argv[1], sys.argv[2], tw, th))

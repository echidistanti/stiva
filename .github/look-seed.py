"""look-seed.py <data folder> <width> <height> <videos> [word...]: settings.json and queue.json for one screen."""
import json
import os
import sys

data, w, h, videos, *words = sys.argv[1:]
os.makedirs(data, exist_ok=True)
flags = {}
for word in words:
    k, _, v = word.partition("=")
    flags[k] = v


def web():
    return {
        "container": "Mp4", "video_codec": "X264", "crf": 22, "preset": "medium", "audio_codec": "Aac", "audio_kbps": 160,
        "mixdown": "Stereo", "gain_db": 0.0, "bit_depth": 8, "max_size": [1920, 1080], "rate": "Quality",
    }


enc = web()
kind = flags.get("encode")
if kind == "svt":
    enc |= {"container": "Mkv", "video_codec": "SvtAv1", "crf": 30, "preset": "8", "audio_codec": "Opus", "bit_depth": 10,
            "max_size": None, "film_grain": 8}
elif kind == "size":
    enc |= {"rate": "TargetSize", "target_mb": 700, "two_pass": True, "max_size": [1600, 900]}
elif kind == "bitrate":
    enc |= {"rate": "Bitrate", "video_kbps": 2500}
elif kind == "crop":
    enc |= {"filters": {"crop": {"Manual": {"left": 10, "top": 20, "right": 0, "bottom": 4}}, "flip_h": True, "grayscale": True}}
elif kind == "copy":
    enc |= {"audio_codec": "Copy"}
elif kind == "mp3":
    enc |= {"container": "Mp3", "audio_codec": "Mp3", "audio_kbps": 192}
settings = {
    "dest_mode": flags.get("dest", "Folder"), "dest_dir": None, "on_exists": flags.get("exists", "Rename"), "ffmpeg_dir": None, "encode": enc,
    "preset": "My phone" if "mine" in flags else "Web 1080p",
    "window": {"pos": [20.0, 20.0], "size": [float(w), float(h)], "maximized": False},
    "zoom": float(flags["zoom"]) if "zoom" in flags else None, "customize": "customize" in flags,
}
with open(f"{data}/settings.json", "w") as f:
    json.dump(settings, f, indent=1)
if "mine" in flags:
    os.makedirs(f"{data}/presets", exist_ok=True)
    with open(f"{data}/presets/My phone.json", "w") as f:
        json.dump({"name": "My phone", "settings": web() | {"crf": 26, "max_size": [854, 480]}}, f)


def job(name, **more):
    src = {
        "path": f"{videos}/{name}", "container": "matroska", "duration": 600.0, "size": 734003200, "bit_rate": 9000000,
        "video": {"codec": "h264", "width": 1920, "height": 1080, "fps": 24.0, "pix_fmt": "yuv420p", "bit_rate": None},
        "audio": [{"index": n + 1, "codec": "ac3", "channels": 6, "layout": "5.1", "sample_rate": 48000, "lang": lang, "title": "",
                   "bit_rate": 448000, "default": n == 0} for n, lang in enumerate(["ita", "eng", "jpn"])],
        "subs": [{"index": 4, "codec": "subrip", "lang": "ita", "title": "", "forced": True, "default": False},
                 {"index": 5, "codec": "hdmv_pgs_subtitle", "lang": "eng", "title": "Signs", "forced": False, "default": False}],
        "chapters": [],
    }
    stem = name.rsplit(".", 1)[0]
    return {"src": src, "audio_sel": [0, 2], "sub_sel": [0, 1], "settings": web(), "range": more.get("range"), "out": f"{videos}/Stiva/{stem}.mp4"}


if "queue" in flags:
    states = {
        "waiting": [("Film.mkv", "Waiting", {"range": [60.0, 180.0]}), ("Second film.mkv", "Waiting", {})],
        "done": [
            ("Film.mkv", {"Done": {"out": f"{videos}/Stiva/Film.mp4", "bytes": 314572800, "secs": 423.0}}, {}),
            ("Broken.mkv", {"Failed": "Error while opening encoder: maybe incorrect parameters such as bit_rate, rate, width or height"}, {}),
            ("Halted.mkv", "Stopped", {}),
            ("Twice.mkv", {"Skipped": f"{videos}/Stiva/Twice.mp4"}, {}),
        ],
    }
    items = [{"id": n + 1, "job": job(name, **more), "state": state} for n, (name, state, more) in enumerate(states[flags["queue"]])]
    with open(f"{data}/queue.json", "w") as f:
        json.dump({"items": items}, f)

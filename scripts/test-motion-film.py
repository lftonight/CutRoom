"""Regression for a local 74 s fixture. No footage or text is copied into this repository.

python scripts/test-motion-film.py path/to/cutroom.exe film.cutroom scratch [--render] [--reference original.cutroom]
The fixture needs 17 editable shots, two audio tracks and sample-based beats.
"""
import argparse
import hashlib
import json
from pathlib import Path
import runpy
import subprocess
import tempfile
import time
from uuid import uuid4

tools = runpy.run_path(str(Path(__file__).with_name("test-motion.py")))
check = tools["check"]


def render(call, result, width, height):
    job = call("export", output_path=str(result), width=width, height=height, shape="original",
               fps=30, codec="libx264", quality="high", format="mp4",
               burn_captions=False, range_only=False)
    deadline = time.monotonic() + 3600
    while time.monotonic() < deadline:
        response = call("export_status", job_id=job["job_id"])
        if response["state"] == "done":
            break
        check(response["state"] in ("queued", "running"), str(response))
        time.sleep(.5)
    else:
        raise TimeoutError("Full timeline export")
    info = json.loads(subprocess.check_output(["ffprobe", "-v", "error", "-show_streams",
                                               "-of", "json", str(result)]))
    types = {s["codec_type"]: s for s in info["streams"]}
    check(len(info["streams"]) == 2 and set(types) == {"audio", "video"}, "Unexpected streams")
    v, a = types["video"], types["audio"]
    check((v["width"], v["height"], int(v["nb_frames"]), v["r_frame_rate"]) ==
          (width, height, 2220, "30/1") and float(v["duration"]) == 74, "Unexpected video")
    check(int(a["sample_rate"]) == 48000 and int(a["channels"]) == 2 and
          abs(float(a["duration"]) - 74) < .024, "Unexpected audio")
    subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-xerror", "-i", str(result),
                    "-f", "null", "-"], check=True)


def compare(call, clip):
    info = call("scene_inspect", clip_id=clip["id"])
    scene = info["scene"]
    layers = [x for x in scene["overlays"] if x["type"] == "text" and x["visible"] and x["text"].strip()]
    for layer in sorted(layers, key=lambda x: x["size"]*(x["end"]-x["start"]), reverse=True):
        frame = (layer["start"] + layer["end"]) // 2
        patch = dict(op="set_layer", layer_id=layer["id"], field="text", value="TEST")
        r = call("scene_patch", project_id=info["projectId"], expected_rev=info["projectRev"],
                 clip_id=clip["id"], scene_id=scene["id"], scope="instance", ops=[patch],
                 preview_frame=frame, dry_run=True, request_id=uuid4().hex)
        if r["beforePng"] != r["afterPng"]:
            check(not r["audioChanged"], "Text edit affected audio")
            check(call("scene_inspect", clip_id=clip["id"])["projectRev"] == info["projectRev"],
                  "Preview wrote to project")
            return dict(frame=frame, layers=len(scene["overlays"]), texts=len(layers),
                        changedFrames=r["timelineFrames"])
    raise AssertionError("No visible editable title in shot at t=" + str(clip["start"]))


def check_layout(project, reference):
    """Layout changes may move layers, but must retain the same edit and score."""
    for key in ("fps", "tracks", "beats", "markers", "captions", "captionsHidden", "inPoint", "outPoint"):
        check(project.get(key) == reference.get(key), "Unexpected change to " + key)

    def timeline(p):
        return [{k: v for k, v in c.items() if k != "assetId" or c["kind"] != "video"}
                for c in p["clips"]]

    def content(p):
        fields = ("id", "type", "start", "end", "text", "hash", "assetId", "visible", "follow")
        # Hand-authored files can omit fields that a native save materializes.
        # Match Overlay's serde defaults, keeping explicit False distinct.
        defaults = dict(visible=True, text="", hash="", assetId="", follow="")
        return [(s["id"], s["durationFrames"],
                 [tuple(x.get(k, defaults.get(k)) for k in fields) for x in s["overlays"]])
                for s in p["motionScenes"]["scenes"]]

    def sources(p):
        return {a["id"]: hashlib.sha256(Path(a["path"]).read_bytes()).hexdigest()
                for a in p["assets"] if a["kind"] in ("audio", "image")}

    check(timeline(project) == timeline(reference), "Clip timing or audio edit changed")
    check(content(project) == content(reference), "Layer content or timing changed")
    check(sources(project) == sources(reference), "Source media changed")


def run(opts):
    path = opts.project.resolve(strict=True)
    original = hashlib.sha256(path.read_bytes()).hexdigest()
    p = tools["read"](path)
    w, h = p["width"], p["height"]
    check(all((s["width"], s["height"]) == (w, h) for s in p["motionScenes"]["scenes"]),
          "A scene still uses another canvas size")
    if opts.reference:
        check_layout(p, tools["read"](opts.reference.resolve(strict=True)))
    clips = sorted([c for c in p["clips"] if c["kind"] == "video"], key=lambda c: c["start"])
    check(len(clips) == 17 and len({c["sceneId"] for c in clips}) == 17, "Expected 17 unique scenes")
    check(p["fps"] == 30 and p["captionsHidden"], "Frame rate or caption state")
    check(len({c["trackId"] for c in p["clips"] if c["kind"] == "audio"}) == 2, "Audio stems")
    check(p["beats"] and any(b["locked"] for b in p["beats"]), "Beat anchors missing")
    n = 0
    for c in clips:
        check(round(c["start"] * 30) == n, "Timeline gap or overlap")
        n += round(c["duration"] * 30)
    check(n == 2220, "Unexpected duration")
    opts.output.mkdir(exist_ok=True, parents=True)
    out = Path(tempfile.mkdtemp(prefix="film-", dir=opts.output.resolve()))
    print(out, flush=True)
    with tools["server"](opts.exe.resolve(strict=True), out) as client:
        call = client.call
        call("load_project", path=str(path))
        shots = [compare(call, c) for c in clips]
        copy = out / "test.cutroom"
        call("save_project", path=str(copy))
        saved = tools["read"](copy)
        check(saved["motionScenes"] == p["motionScenes"] and saved["beats"] == p["beats"],
              "Roundtrip changed the fixture")
        call("load_project", path=str(copy))
        if opts.render:
            render(call, out / "export.mp4", w, h)
    check(original == hashlib.sha256(path.read_bytes()).hexdigest(), "Source changed")
    tools["write"](out / "film.json", dict(sha256=original, frames=n, beats=len(p["beats"]),
                                          width=w, height=h, referenceChecked=bool(opts.reference),
                                          shots=shots, exported=opts.render))
    print("PASS", len(shots), "edits,", n, "frames, saved and reopened")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("project", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--render", action="store_true")
    parser.add_argument("--reference", type=Path)
    run(parser.parse_args())

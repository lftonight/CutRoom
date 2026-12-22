"""Verify isolated and composite previews against the same native timeline export.

Usage: python scripts/test-motion-composite.py path/to/cutroom.exe path/to/output
Python 3.9+, FFmpeg and FFprobe. All inputs are built-in graphics and a V2 title.
"""
import argparse
import base64
import json
from pathlib import Path
import runpy
import subprocess
import tempfile
import time

smoke = runpy.run_path(str(Path(__file__).with_name("test-motion.py")))
server, check, write = (smoke[k] for k in ("server", "check", "write"))
SIZE = 640 * 360 * 3


def rgb(path, select=None):
    vf = r"scale=640:360,format=rgb24"
    if select is not None:
        expr = "+".join(f"eq(n,{n})" for n in select)
        vf = f"select='{expr}',{vf}"
    return subprocess.check_output([
        "ffmpeg", "-v", "error", "-xerror", "-nostdin", "-i", str(path),
        "-an", "-vf", vf, "-fps_mode", "passthrough", "-f", "rawvideo", "pipe:1"
    ], timeout=120)


def preview(mcp, out, mode, frames, args):
    reply = mcp.call("scene_preview", mode=mode, frames=frames, **args)
    check(reply["mode"] == mode, "Incorrect preview mode")
    check([v["frame"] for v in reply["frames"]] == frames, "Request order lost")
    samples = {}
    for v in reply["frames"]:
        n = v["frame"]
        check(v["localFrame"] == n - 30, "Wrong scene offset")
        data = base64.b64decode(v["png"], validate=True)
        check(data[:8] == b"\x89PNG\r\n\x1a\n", "Invalid PNG")
        path = out / f"{mode}-{n}.png"
        if n in samples:
            check(data == path.read_bytes(), "Duplicate preview frame changed")
            continue
        path.write_bytes(data)
        samples[n] = rgb(path)
        check(len(samples[n]) == SIZE, "Unexpected preview size")
    return samples


def greens(frame):
    # V2 is bright green in the top strip. The source scene has no such title.
    top = frame[:640 * 115 * 3]
    return sum(g > r + 65 and g > b + 65
               for r, g, b in zip(top[::3], top[1::3], top[2::3]))


def error(a, b):
    return round(sum(abs(x-y) for x, y in zip(a, b)) / len(a), 5)


def exercise(mcp, out):
    call = mcp.call
    call("new_project", name="Composite QA", width=1920, height=1080, fps=30)
    info = call("scene_inspect")
    project = info["projectId"]
    print("Creating Vibe scene", flush=True)
    scene = call("scene_create", project_id=project, expected_rev=info["projectRev"],
                 request_id="insert", template="vibe", track_id="V1", start_frame=30)
    clip = scene["clipId"]
    title = call("add_title", text="V2  CUTROOM", start=1.45, duration=2.85, track="V2")
    call("set_title_style", clip_id=title["added"]["id"], color="#00DA42", x=.07, y=.09,
         font_size=105, outline=False, shadow=False, animation="none")
    initial = call("scene_inspect", clip_id=clip)
    rev = initial["projectRev"]
    args = dict(project_id=project, expected_rev=rev, clip_id=clip,
                ops=[dict(op="set_layer", layer_id="subtitle", field="text", value="MOTION / 04"),
                     dict(op="set_key_value", layer_id="dot", key_id="k090", field="x", value=1300),
                     dict(op="set_key_value", layer_id="dot", key_id="k090", field="y", value=875)])
    frames = [120, 30, 149, 120]
    mcp.expect_error("FRAME_OUT_OF_RANGE", "scene_preview", mode="composite", frames=[29], **args)
    print("Rendering isolated and composite previews", flush=True)
    isolated = preview(mcp, out, "isolated", frames, args)
    composite = preview(mcp, out, "composite", frames, args)
    after = call("scene_inspect", clip_id=clip)
    check(after["projectRev"] == rev and after["scene"] == initial["scene"],
          "Preview changed project state")
    check(greens(composite[120]) > 200 and greens(isolated[120]) < 10,
          "V2 title not confined to composite preview")
    check(greens(composite[30]) < 10 and greens(composite[149]) < 10, "V2 timing shifted")

    edited = call("scene_patch", scene_id=scene["sceneId"], scope="instance",
                  request_id="change", dry_run=False, **args)
    check(edited["projectRev"] == rev + 1, "Commit revision mismatch")
    check(any(item["field"] == "text" for item in edited["diff"]), "Missing edit summary")
    print("Exporting timeline", flush=True)
    video = out / "composite.mp4"
    job = call("export", output_path=str(video), codec="libx264", width=1920, height=1080,
               fps=30, quality="high", burn_captions=True)
    deadline = time.monotonic() + 300
    while time.monotonic() < deadline:
        status = call("export_status", job_id=job["job_id"])
        if status["state"] == "done":
            break
        check(status["state"] not in ("failed", "cancelled"), str(status))
        time.sleep(.5)
    else:
        raise TimeoutError("Export did not complete")
    count = subprocess.check_output([
        "ffprobe", "-v", "error", "-count_frames", "-select_streams", "v:0",
        "-show_entries", "stream=nb_read_frames", "-of", "json", str(video)
    ], timeout=120)
    check(int(json.loads(count)["streams"][0]["nb_read_frames"]) == 150, "Missing output frames")
    unique = sorted(set(frames))
    pixels = rgb(video, unique)
    check(len(pixels) == SIZE * len(unique), "Unexpected sample count")
    report = {"frames": 150, "samples": [], "previewUnchanged": True,
              "order": frames, "revisionDelta": edited["projectRev"] - rev}
    for i, n in enumerate(unique):
        frame = pixels[i * SIZE:(i + 1) * SIZE]
        e = error(frame, composite[n])
        report["samples"].append({"frame": n, "local": n - 30, "mae": e,
                                  "isolatedGreen": greens(isolated[n]),
                                  "previewGreen": greens(composite[n]),
                                  "exportGreen": greens(frame)})
        check(e < 4, f"Preview/export mismatch at {n}: {e}")
        check(abs(greens(composite[n]) - greens(frame)) < 100, "Title area mismatch")
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    out = Path(tempfile.mkdtemp(prefix="composite-", dir=str(args.output.resolve())))
    print(out, flush=True)
    with server(args.exe.resolve(strict=True), out) as mcp:
        report = exercise(mcp, out)
    write(out / "composite.json", report)
    print("PASS", json.dumps(report), flush=True)


if __name__ == "__main__":
    main()

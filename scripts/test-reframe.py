"""Local end-to-end check: python scripts/test-reframe.py cutroom.exe scratch

The fixture is synthesized by FFmpeg, with two hard cuts in a single A/V clip.
No downloads, project templates or third-party test footage.
"""
import argparse
import json
from pathlib import Path
import runpy
import subprocess as sp
import tempfile
import time
from uuid import uuid4

tools = runpy.run_path(str(Path(__file__).with_name("test-motion.py")))
check = tools["check"]


def source(path):
    # An isolated subject near one edge, a cut to the other edge, then two subjects.
    graph = ("color=c=0x152337:s=960x540:r=30:d=3,"
             "drawbox=x=122:y=120:w=124:h=300:c=0xff6b4b:t=fill:enable='not(between(n,30,59))',"
             "drawbox=x=714:y=120:w=124:h=300:c=0x38ccef:t=fill:enable='gte(n,30)'")
    sp.run(["ffmpeg", "-nostdin", "-v", "error", "-f", "lavfi", "-i", graph,
            "-f", "lavfi", "-i", "sine=frequency=400:sample_rate=48000:duration=3",
            "-c:v", "libx264", "-c:a", "aac", str(path)], check=True)


def render(call, path, shape, height):
    job = call("export", output_path=str(path), codec="libx264", fps=30, shape=shape,
               height=720, quality="high", burn_captions=False)
    deadline = time.monotonic() + 180
    while time.monotonic() < deadline:
        status = call("export_status", job_id=job["job_id"])
        if status["state"] == "done":
            break
        check(status["state"] in ("running", "queued"), str(status))
        time.sleep(.25)
    else:
        raise TimeoutError("Export did not finish")
    meta = json.loads(sp.check_output(["ffprobe", "-v", "error", "-show_streams", "-of", "json", str(path)]))
    v, a = meta["streams"]
    check((v["width"], v["height"], int(v["nb_frames"])) == (720, height, 90), "Dimensions or duration")
    check(a["codec_type"] == "audio" and a["sample_rate"] == "48000", "Missing audio")
    raw = sp.check_output(["ffmpeg", "-v", "error", "-xerror", "-i", str(path), "-vf",
                           "select='eq(n,15)+eq(n,45)+eq(n,75)',scale=72:96:flags=area",
                           "-fps_mode", "passthrough", "-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
    check(len(raw) == 3 * 72 * 96 * 3, "Expected three distinct sample frames")
    def rgb(i, x, y):
        b = 3 * (i * 72 * 96 + y * 72 + x)
        return tuple(raw[b:b+3])
    # Avoid sampling the title running across the centre of the first subject.
    check(rgb(0, 36, 35)[0] > 200 and rgb(1, 36, 35)[2] > 200, "Off-centre subjects were lost")
    check(rgb(2, 14, 48)[0] > 190 and rgb(2, 58, 48)[2] > 180, "Wide shot was cropped")
    check(all(max(rgb(i, 36, y)) > 12 for i in range(3) for y in (1, 94)), "Letterbox detected")
    return sp.check_output(["ffmpeg", "-v", "error", "-i", str(path), "-map", "0:a:0",
                            "-c:a", "copy", "-f", "hash", "-hash", "sha256", "-"]).decode().strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("scratch", type=Path)
    args = parser.parse_args()
    args.scratch.mkdir(parents=True, exist_ok=True)
    out = Path(tempfile.mkdtemp(prefix="reframe-", dir=args.scratch.resolve()))
    print(out, flush=True)
    src = out / "subject.mp4"
    source(src)
    hashes = []
    with tools["server"](args.exe.resolve(strict=True), out) as client:
        call = client.call
        call("new_project", width=1920, height=1080, fps=30, name="Switch sides")
        asset = call("import_media", paths=[str(src)])["imported"][0]
        call("add_clip", asset_id=asset["id"], start=0, duration=3)
        call("add_title", text="FRAME BY FRAME", start=0, duration=1, track="V2")
        original = out / "source.cutroom"
        call("save_project", path=str(original))
        base = tools["read"](original)
        for aspect, fmt, height in [("3:4", "portrait34", 960), ("9:16", "vertical", 1280)]:
            call("load_project", path=str(original))
            r = call("scene_inspect")
            params = dict(shape=aspect, width=720, project_id=r["projectId"], expected_rev=r["projectRev"])
            plan = call("auto_reframe", request_id=uuid4().hex, dry_run=True, **params)
            check(call("scene_inspect")["projectRev"] == r["projectRev"], "Dry run changed project")
            check(plan["shots"] == 3, str(plan))
            key = uuid4().hex
            result = call("auto_reframe", request_id=key, dry_run=False, **params)
            check(result["plan"] == plan["plan"], "Plan changed on apply")
            check(call("auto_reframe", request_id=key, dry_run=False, **params) == result, "Replay")
            client.expect_error("REV_CONFLICT", "auto_reframe", request_id=uuid4().hex, dry_run=False, **params)
            check(call("history", action="undo")["changed"], "Undo")
            check(call("scene_inspect")["projectId"] == base["id"], "Undo lost source")
            check(call("history", action="redo")["changed"], "Redo")
            dst = out / (fmt + ".cutroom")
            call("save_project", path=str(dst))
            doc = tools["read"](dst)
            check(doc["id"] != base["id"] and tools["read"](original) == base, "Source overwritten")
            audio = lambda p: [c for c in p["clips"] if c["kind"] == "audio"]
            check(audio(doc) == audio(base), "Audio edit changed")
            call("load_project", path=str(dst))
            hashes.append(render(call, out / (fmt + ".mp4"), fmt, height))
            print("PASS", aspect, plan["shots"], flush=True)
    check(hashes[0] == hashes[1], "Audio changed with aspect")


if __name__ == "__main__":
    main()

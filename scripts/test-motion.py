"""Headless CutRoom motion smoke test. Python 3.9+, ffmpeg and ffprobe on PATH.

Run: python scripts/test-motion.py path/to/cutroom.exe path/to/output [--only-after]
A fresh subdirectory holds each run. Only the child process launched here is stopped.
"""

import argparse
import base64
from contextlib import contextmanager
from fractions import Fraction
import http.client
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
from uuid import uuid4


def check(ok, message):
    if not ok:
        raise AssertionError(message)


def read(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def write(path, obj):
    path.write_text(json.dumps(obj, indent=2, ensure_ascii=False), encoding="utf-8")


class ToolError(RuntimeError):
    pass


class MCP:
    def __init__(self, port):
        self.port = port
        self.session = "motion-" + uuid4().hex
        self.seq = 0

    def call(self, name, /, **args):
        self.seq += 1
        message = {"jsonrpc": "2.0", "method": "tools/call", "id": self.seq,
                   "params": {"name": name, "arguments": args}}
        httpc = http.client.HTTPConnection("127.0.0.1", self.port, timeout=240)
        try:
            httpc.request("POST", "/mcp?session=" + self.session,
                          json.dumps(message).encode(), {"Content-Type": "application/json"})
            response = httpc.getresponse()
            check(response.status == 200, f"{name} HTTP {response.status}")
            raw = json.loads(response.read())
        finally:
            httpc.close()
        if "error" in raw:
            raise ToolError(f"{name} RPC {raw['error']}")
        result = raw["result"]
        body = result["content"][0]["text"]
        if result.get("isError"):
            raise ToolError(f"{name} {body}")
        return json.loads(body)

    def expect_error(self, code, name, **args):
        try:
            self.call(name, **args)
        except ToolError as error:
            check(code in str(error), str(error))
        else:
            raise AssertionError(f"{name} did not reject {code}")


@contextmanager
def server(exe, out):
    port_file = out / "port.json"
    env = dict(os.environ)
    env["CUTROOM_DATA_HOME"] = str(out.resolve())
    for key in ("LOCALAPPDATA", "APPDATA", "XDG_DATA_HOME", "XDG_CACHE_HOME"):
        (out / key).mkdir()
        env[key] = str(out / key)
    cmd = [str(exe), "--headless", "--port", "0", "--port-file", str(port_file)]
    with (out / "server.log").open("wb") as log:
        proc = subprocess.Popen(cmd, cwd=out, env=env, stdin=subprocess.DEVNULL, stdout=log,
                                stderr=subprocess.STDOUT,
                                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        try:
            deadline = time.monotonic() + 90
            while time.monotonic() < deadline:
                check(proc.poll() is None, f"CutRoom exited during startup. See {log.name}")
                try:
                    info = read(port_file)
                except (FileNotFoundError, json.JSONDecodeError):
                    time.sleep(0.1)
                    continue
                check(info.get("pid", proc.pid) == proc.pid, "Wrong server process")
                port = int(info["port"])
                check(0 < port < 65536 and info["headless"], f"Invalid server metadata {info}")
                yield MCP(port)
                return
            raise TimeoutError(f"CutRoom port file missing. See {log.name}")
        finally:
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait()


def verify_video(path, target):
    probe = json.loads(subprocess.check_output([
        "ffprobe", "-v", "error", "-count_frames", "-select_streams", "v:0",
        "-show_streams", "-of", "json", str(path)
    ], timeout=120))["streams"][0]
    check((probe["width"], probe["height"]) == (1920, 1080), "Unexpected canvas size")
    check(int(probe["nb_read_frames"]) == 120, "Unexpected frame count")
    check(Fraction(probe["avg_frame_rate"]) == 30, "Unexpected frame rate")
    check(abs(float(probe["duration"]) - 4.0) < 0.001, "Unexpected duration")
    # Force decoding of the entire video, returning only two cropped RGB samples.
    raw = subprocess.check_output([
        "ffmpeg", "-v", "error", "-xerror", "-nostdin", "-i", str(path), "-map", "0:v:0",
        "-vf", r"select=eq(n\,45)+eq(n\,119),crop=768:400:832:416",
        "-fps_mode", "passthrough", "-pix_fmt", "rgb24", "-f", "rawvideo", "pipe:1"
    ], timeout=120)
    size = 768 * 400 * 3
    check(len(raw) == size * 2, "Could not decode both sample frames")
    centers = []
    for i, (x, y) in enumerate([(960, 530), (target, 740)]):
        hits = []
        for j in range(i * size, (i + 1) * size, 3):
            r, g, b = raw[j:j + 3]
            if b > 150 and b > r + 80 and b > g + 40:
                row, col = divmod((j - i * size) // 3, 768)
                hits.append((832.5 + col, 416.5 + row))
        check(1350 < len(hits) < 2000, f"Unexpected blue area {len(hits)} in {path.name}")
        cx, cy = [sum(axis) / len(hits) for axis in zip(*hits)]
        check(abs(cx - x) <= 1 and abs(cy - y) <= 1,
              f"Expected {(x, y)}, observed {(cx, cy)} in {path.name}")
        centers.append([round(cx, 3), round(cy, 3)])
    return {"file": path.name, "frames": 120, "fps": 30, "centers": centers}


def export(mcp, path, target):
    print("Exporting", path, flush=True)
    job = mcp.call("export", output_path=str(path), codec="libx264",
                   width=1920, height=1080, fps=30, quality="high", burn_captions=False)
    deadline = time.monotonic() + 300
    while time.monotonic() < deadline:
        status = mcp.call("export_status", job_id=job["job_id"])
        if status["state"] == "done":
            video = verify_video(path, target)
            video["encoder"] = status.get("encoderUsed")
            return video
        check(status["state"] not in ("failed", "cancelled", "canceled"), str(status))
        time.sleep(0.4)
    raise TimeoutError(f"Export timed out for {path.name}")


def exercise(mcp, out, only_after):
    def save(name, **args):
        path = out / (name + ".cutroom")
        mcp.call("save_project", path=str(path), **args)
        return read(path)

    def load(name):
        return mcp.call("load_project", path=str(out / (name + ".cutroom")))

    mcp.call("new_project", name="Motion QA", width=1920, height=1080, fps=30)
    initial = mcp.call("scene_inspect")
    project = initial["projectId"]
    created = mcp.call("scene_create", project_id=project, expected_rev=initial["projectRev"],
                       request_id="insert-01", track_id="V1", start_frame=0)
    clip = created["clipId"]

    def inspect(expected_x):
        info = mcp.call("scene_inspect", project_id=project, clip_id=clip)
        last = info["scene"]["layers"][0]["keys"][-1]
        check(last["id"] == "d" and last["x"] == expected_x, f"Unexpected end key {last}")
        return info["projectRev"]

    report = {"exports": []}
    rev = inspect(1540)
    check(rev == initial["projectRev"] + 1, "Insert was not a single transaction")
    save("before")
    if not only_after:
        report["exports"].append(export(mcp, out / "before.mp4", 1540))
    op = {"op": "set_key_value", "layer_id": "dot", "key_id": "d", "field": "x", "value": 1300}
    args = dict(project_id=project, expected_rev=rev, clip_id=clip,
                scene_id=created["sceneId"], scope="instance", ops=[op])
    preview = mcp.call("scene_patch", **args, request_id="try-01", dry_run=True)
    check(preview["localFrames"] == preview["timelineFrames"] == [[46, 120]], "Bad frame range")
    check(preview["audioChanged"] is False, "Unexpected audio change")
    check(preview["beforePng"] != preview["afterPng"], "Missing visual change")
    for key in ("beforePng", "afterPng"):
        png = base64.b64decode(preview[key], validate=True)
        check(png.startswith(b"\x89PNG\r\n\x1a\n"), "Invalid PNG preview")
        (out / (key + ".png")).write_bytes(png)
    report["range"] = preview["localFrames"]
    check(inspect(1540) == rev, "Preview mutated project")
    applied = mcp.call("scene_patch", **args, request_id="apply-01", dry_run=False)
    check(applied["projectRev"] == rev + 1, "Patch was not a single transaction")
    repeated = mcp.call("scene_patch", **args, request_id="apply-01", dry_run=False)
    check(repeated == applied, "Replayed request changed result")
    mcp.expect_error("REV_CONFLICT", "scene_patch", **args, request_id="stale", dry_run=False)
    check(inspect(1300) == rev + 1, "Replay or conflict changed revision")
    check(mcp.call("history", action="undo")["changed"], "Undo failed")
    check(inspect(1540) == rev + 2, "Undo did not advance revision")
    check(mcp.call("history", action="redo")["changed"], "Redo failed")
    check(inspect(1300) == rev + 3, "Redo did not advance revision")
    edited = save("after")
    mcp.call("new_project", name="Unrelated")
    load("after")
    inspect(1300)

    # Break only a copy of the path. The live cache and the original project stay intact.
    proxy_id = next(c["assetId"] for c in edited["clips"] if c["id"] == clip)
    asset = next(a for a in edited["assets"] if a["id"] == proxy_id)
    check(Path(asset["path"]).is_file(), "Missing playback proxy before test")
    asset["path"] = str(out / "unavailable.mp4")
    write(out / "missing-proxy.cutroom", edited)
    load("missing-proxy")
    inspect(1300)
    report["exports"].append(export(mcp, out / "after.mp4", 1300))
    flat = save("legacy", flatten_motion=True)
    check("motionScenes" not in flat and all("sceneId" not in c for c in flat["clips"]),
          "Flatten left editable references")
    load("legacy")
    old = save("legacy-reopened")
    check("motionScenes" not in old and len(old["clips"]) == 1, "Legacy round-trip failed")
    media_id = old["clips"][0]["assetId"]
    source = next(a for a in old["assets"] if a["id"] == media_id)
    check(Path(source["path"]).is_file(), "Flattened video is missing")
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--only-after", action="store_true")
    args = parser.parse_args()
    exe = args.exe.resolve(strict=True)
    args.output.mkdir(parents=True, exist_ok=True)
    out = Path(tempfile.mkdtemp(prefix="motion-", dir=str(args.output.resolve())))
    print(out, flush=True)
    with server(exe, out) as mcp:
        report = exercise(mcp, out, args.only_after)
    write(out / "report.json", report)
    print("PASS", json.dumps(report), flush=True)


if __name__ == "__main__":
    main()

"""Offline two-shot interaction. Only the two imported test helpers and FFmpeg are needed."""
import json
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import time

helper = runpy.run_path(str(Path(__file__).with_name("test-motion.py")))
check = helper["check"]


def build(part):
    x = 1255 if not part else 1470
    # Continue the same pointer path through the edit, in scene-local time.
    layers = [
        dict(id="wash", type="panel", start=0, end=60, x=960, y=540, width=1920, height=1080,
             color="#216eff", opacity=0.08, mask=dict(x=-100, y=-100, width=1030, height=1280, feather=68)),
        dict(id="prompt", type="text", start=0, end=60, x=475, y=515, size=67,
             text="把蓝点向右移。", color="#111726", typeFrames=34, clockOffset=60*part),
        dict(id="caret", type="cursor", start=34 if not part else 0, end=60, visible=not part,
             color="#006fff", x=735, y=515, width=5, height=65),
        dict(id="guide", type="pointer", start=0, end=60, color="#0b1f39", clockOffset=60*part,
             path=[dict(frame=f, x=px, y=py) for f, px, py in
                   [(0, 330, 678), (40, 778, 565), (80, 1270, 555), (119, 1590, 555)]])
    ]
    keys = [dict(id='a', frame=0, x=1255, y=525, rx=39, ry=39, hole=0,
                 glow=0.26, rgb=[0, 99, 255], ease='smoothstep'),
            dict(id='b', frame=46, x=x, y=525, rx=39, ry=39, hole=0,
                 glow=0.26, rgb=[0, 99, 255], ease='hold')]
    return dict(schemaVersion=1, id=f'shot-{part}', width=1920, height=1080, durationFrames=60,
                fps=dict(num=30, den=1), background="#ffffff",
                layers=[dict(id="dot", type="ring", keys=keys)], overlays=layers)


def run(mcp, out):
    call = mcp.call
    call("new_project", name="Dialogue", width=1920, height=1080, fps=30)
    for n in range(2):
        state = call("scene_inspect")
        call("scene_create", project_id=state["projectId"], expected_rev=state["projectRev"],
             request_id=f"insert-{n}", track_id="V1", start_frame=n * 60, scene=build(n))
    project = out / "shots.cutroom"
    call("save_project", path=str(project))
    loaded = helper["read"](project)
    inputs = {a["id"]: a["path"] for a in loaded["assets"]}
    clips = sorted(loaded["clips"], key=lambda c: c["start"])
    paths = [inputs[c["assetId"]] for c in clips]
    video = out / "shots.mp4"
    job = call("export", output_path=str(video), fps=30, width=1920, height=1080,
               codec="libx264", quality="high", burn_captions=False)
    for _ in range(600):
        status = call("export_status", job_id=job["job_id"])
        if status["state"] == "done":
            break
        check(status["state"] not in ("cancelled", "failed"), status)
        time.sleep(.5)
    else:
        raise TimeoutError("Export timeout")
    # Decoder-side comparison of every frame, including both sides of the cut.
    graph = ("[0:v][1:v]concat=n=2:v=1:a=0,format=yuv420p,settb=1/30,setpts=N[p];"
             "[2:v]format=yuv420p,settb=1/30,setpts=N[v];[p][v]blend=all_mode=difference,"
             "signalstats,metadata=print:key=lavfi.signalstats.YAVG:file=-")
    command = ["ffmpeg", "-loglevel", "error", "-nostdin", "-xerror", "-i", paths[0],
               "-i", paths[1], "-i", str(video), "-filter_complex", graph, "-f", "null", "-"]
    raw = subprocess.check_output(command, timeout=180).decode("ascii")
    diffs = [float(s.split("=")[1]) for s in raw.splitlines() if "YAVG=" in s]
    check(len(diffs) == 120 and max(diffs) < 3, (len(diffs), max(diffs, default=0)))
    return {"frames": len(diffs), "maximumFrameLumaMAE": max(diffs),
            "cut": diffs[59:61], "frameErrors": diffs}


if __name__ == "__main__":
    target = Path(sys.argv[2]).resolve()
    target.mkdir(exist_ok=True, parents=True)
    folder = Path(tempfile.mkdtemp(prefix="layers-", dir=target))
    print(folder, flush=True)
    with helper["server"](Path(sys.argv[1]).resolve(), folder) as client:
        result = run(client, folder)
    helper["write"](folder / "layers.json", result)
    print("PASS", result["frames"], result["maximumFrameLumaMAE"])

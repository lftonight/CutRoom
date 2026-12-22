"""Offline 74 s audio regression. Run: python scripts/test-beats.py cutroom.exe out"""
import argparse
from array import array
import hashlib
import json
from pathlib import Path
import runpy
import struct
import subprocess
import sys
import tempfile
import time
import wave
from uuid import uuid4

smoke = runpy.run_path(str(Path(__file__).with_name("test-motion.py")))
check = smoke["check"]
RATE = 48000
N = 74 * RATE


def pulses(dest, length, positions):
    data = bytearray(length * 4)
    for sample in positions:
        struct.pack_into("<hh", data, sample * 4, 20000, 20000)
    with wave.open(str(dest), "wb") as f:
        f.setparams((2, 2, RATE, length, "NONE", ""))
        f.writeframes(data)


def decoded(path, expected, lossless):
    raw = subprocess.check_output([
        "ffmpeg", "-v", "error", "-xerror", "-nostdin", "-i", str(path),
        "-map", "0:a:0", "-ac", "1", "-ar", str(RATE), "-f", "s16le", "-"
    ])
    pcm = array("h", raw)
    if sys.byteorder == "big":
        pcm.byteswap()
    check(N <= len(pcm) < N + (1 if lossless else 1024), f"length {len(pcm)}")
    if lossless:
        check([i for i, x in enumerate(pcm) if x != 0] == expected, "extra or missing impulses")
    observed = [max(range(i-50, i+51), key=lambda k: abs(pcm[k])) for i in expected]
    check(observed == expected, (observed, expected))
    check(all(abs(pcm[i]) > 2500 for i in observed), "missing pulses")
    check(all(abs(pcm[i]) < 200 for i in [678000, 714000]), "old accents present")
    return dict(samples=len(pcm), peaks=observed)


def exercise(client, d, with_motion=False):
    music, click = d/"music.wav", d/"fx.wav"
    pulses(music, N, [678000, 714000, 720000, 768000, N-4800])
    pulses(click, RATE, [2000])
    call = client.call
    width, height = (1920, 1080) if with_motion else (320, 180)
    call("new_project", name="beat-test", width=width, height=height, fps=30)
    assets = []
    for path in [music, click]:
        media = call("import_media", paths=[str(path)])
        check(not media["errors"], str(media["errors"]))
        assets.append(media["imported"][0]["id"])
    music_id, fx_id = [
        call("add_clip", asset_id=aid, start=pos, track=tr)["added"][0]["id"]
        for aid, pos, tr in zip(assets, [0, 31], ["A1", "A2"])
    ]

    def params(ops):
        s = call("get_project")
        return dict(expected_rev=s["projectRev"], project_id=s["projectId"],
                    request_id=uuid4().hex, dry_run=False, ops=ops)

    def proof():
        scene = call("scene_inspect", clip_id=motion_id)["scene"]
        paths = [Path(a["path"]) for a in call("list_media") if a.get("notes") == "CutRoom motion proxy"]
        check(len(paths) == 1, "Expected one motion proxy")
        p = paths[0]
        return scene, p, p.stat().st_mtime_ns, hashlib.sha256(p.read_bytes()).hexdigest()

    if with_motion:
        info = call("scene_inspect")
        motion_id = call("scene_create", project_id=info["projectId"], expected_rev=info["projectRev"],
                         request_id="visual", track_id="V1", start_frame=390)["clipId"]
        before = proof()

    cue = RATE*19+19  # Not an integer number of milliseconds.
    points = [648000, 678000, 714000, 720000, 768000, cue]
    markers = [dict(op="put", beat=dict(id=str(i), sample=n, locked=i in (0, 3, 4)))
               for i, n in enumerate(points)]
    call("beat_patch", **params(markers))
    shift = [dict(op="shift", id=str(i), sample=n, clip_id=music_id)
             for i, n in [(1, 672000), (2, 708000)]]
    shift.append(dict(op="snap", id="5", clip_id=fx_id))
    client.expect_error("Beat locked", "beat_patch", **params(shift + [dict(op="delete", id="3")]))
    client.expect_error("adjacent beats", "beat_patch", **params([dict(shift[0], sample=640000)]))
    preview = call("beat_patch", **dict(params(shift), dry_run=True))
    check([m["to"] - m["from"] for m in preview["moves"]] == [-6000,-6000], preview)
    check([b["sample"] for b in call("get_project")["beats"]] == points, "preview wrote state")
    opts = params(shift)
    result = call("beat_patch", **opts)
    check(result == call("beat_patch", **opts), "idempotence")
    client.expect_error("REV_CONFLICT", "beat_patch", **dict(opts, request_id=uuid4().hex))
    check(call("history", action="undo")["changed"], "undo")
    check([b["sample"] for b in call("get_project")["beats"]] == points, "undo state")
    check(call("history", action="redo")["changed"], "redo")
    if with_motion:
        check(proof() == before, "Music edit replaced motion scene or proxy")
    path = d/"beats.cutroom"
    call("save_project", path=str(path))
    saved = smoke["read"](path)
    check(len(saved["beatEdits"]) == 1, "one materialization per music clip")
    item = next(a for a in saved["assets"] if a.get("notes") == "CutRoom beat render")
    expected = [672000, 708000, 720000, 768000, N-4800]
    a = decoded(item["path"], expected, True)
    # A cache miss on a copy must be recoverable from the retained music.
    item["path"] = str(d/"unavailable.wav")
    copy = d/"cold.cutroom"
    smoke["write"](copy, saved)
    call("load_project", path=str(copy))
    restored = next(a for a in call("list_media") if a.get("notes") == "CutRoom beat render")
    check(decoded(restored["path"], expected, True) == a, "recovered impulses")
    damaged = d/"damaged.wav"
    damaged.write_bytes(b"RIFF")
    item["path"] = str(damaged)
    smoke["write"](copy, saved)
    call("load_project", path=str(copy))
    repaired = next(a for a in call("list_media") if a.get("notes") == "CutRoom beat render")
    check(decoded(repaired["path"], expected, True) == a, "corrupt audio ignored")
    if with_motion:
        check(proof() == before, "Audio recovery invalidated unrelated video")
    check(call("get_project")["beats"] == result["beats"], "saved markers")
    print("PASS edits, atomicity, persistence and reconstruction", flush=True)
    video = d/"mix.mp4"
    job = call("export", output_path=str(video), width=320, height=180, fps=30,
               quality="high", codec="libx264", burn_captions=False)
    for _ in range(600):
        status = call("export_status", job_id=job["job_id"])
        if status["state"] == "done":
            break
        check(status["state"] not in ("failed", "cancelled", "canceled"), status)
        time.sleep(.25)
    else:
        raise TimeoutError("Audio regression export timeout")
    aac = decoded(video, sorted(expected + [cue+2000]), False)
    report = dict(rate=RATE, dryRun=preview["moves"], pcm=a, aac=aac,
                  atomicUndo=True, cacheRecovery=True, corruptionRecovery=True, locked=True,
                  unchangedVideoSha256=before[-1] if with_motion else None)
    smoke["write"](d/"beats.json", report)
    print("PASS", json.dumps(report))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("exe", type=Path)
    p.add_argument("output", type=Path)
    p.add_argument("--with-motion", action="store_true")
    a = p.parse_args()
    a.output.mkdir(parents=True, exist_ok=True)
    out = Path(tempfile.mkdtemp(prefix="beats-", dir=a.output.resolve()))
    print(out, flush=True)
    with smoke["server"](a.exe.resolve(strict=True), out) as mcp:
        exercise(mcp, out, a.with_motion)

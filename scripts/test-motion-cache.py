"""Run: python scripts/test-motion-cache.py path/to/cutroom.exe path/to/output"""
import argparse
import os
from pathlib import Path
import runpy
import tempfile
import time

smoke = runpy.run_path(str(Path(__file__).with_name("test-motion.py")))
check = smoke["check"]


def exercise(mcp, out):
    call = mcp.call
    call("new_project", name="Block QA", width=1920, height=1080, fps=30)
    init = call("scene_inspect")
    project = init["projectId"]
    check(init["chunkFrames"] == 30, "Expected 30-frame chunks")
    created = call("scene_create", project_id=project, expected_rev=init["projectRev"],
                   request_id="add", track_id="V1", start_frame=0)
    clip = created["clipId"]
    report = {}

    def stats(label, response, expected):
        cache = response["cache"]
        blocks = cache["blocks"]
        check([b["hit"] for b in blocks] == expected, (label, cache))
        check([(b["first"], b["end"]) for b in blocks] ==
              [(i, i+30) for i in range(0, 120, 30)], cache)
        check((cache["hits"], cache["misses"]) == (sum(expected), 4 - sum(expected)), cache)
        report[label] = cache
        print(label, cache["hits"], "hits", cache["misses"], "misses", flush=True)

    def inspect(x):
        state = call("scene_inspect", project_id=project, clip_id=clip)
        check(state["scene"]["layers"][0]["keys"][-1]["x"] == x, "Stale edit applied")
        return state["projectRev"]

    def warm(rev, quality="proxy"):
        return call("scene_render", project_id=project, expected_rev=rev,
                    clip_id=clip, quality=quality)["jobId"]

    def status(job, action="status"):
        return call("scene_job", project_id=project, job_id=job, action=action)

    def wait(job, target="done"):
        deadline = time.monotonic() + 120
        while time.monotonic() < deadline:
            info = status(job)
            if info["state"] not in ("queued", "running"):
                check(info["state"] == target, info)
                return info
            time.sleep(.05)
        raise TimeoutError(job)

    stats("cold", created, [False]*4)
    rev = inspect(1540)
    stats("hot", wait(warm(rev)), [True]*4)

    # This process owns this new, isolated directory. Corrupt a single fragment
    # without changing its length to prove the content check is effective.
    cache_dir = out / "CutRoom" / "cache" / "motion-chunks-v1"
    records = list(cache_dir.glob("*/*.json"))
    check(len(records) == 4, records)
    media = next(r.with_suffix(".mp4") for r in records if smoke["read"](r)["frames"] == [30, 60])
    check(out.resolve() in media.resolve().parents, "Unexpected cache path")
    original = media.read_bytes()
    media.write_bytes(original[:-1] + bytes([original[-1] ^ 1]))
    stats("repair", wait(warm(rev)), [True, False, True, True])
    check(media.read_bytes() != original[:-1] + bytes([original[-1] ^ 1]), "Repair failed")

    args = dict(project_id=project, expected_rev=rev, clip_id=clip, scene_id=created["sceneId"],
                scope="instance", ops=[dict(op="set_key_value", layer_id="dot", key_id="d",
                                            field="x", value=1300)])
    dry = call("scene_patch", **args, request_id="dry", dry_run=True)
    check(dry["dirtyChunks"] == [1, 2, 3] and inspect(1540) == rev, "Incorrect preview")
    applied = call("scene_patch", **args, request_id="apply", dry_run=False)
    stats("edit", applied, [True, False, False, False])
    check(wait(applied["jobId"])["cache"] == applied["cache"], "Inconsistent job accounting")
    rev = inspect(1300)
    stats("warmEdit", wait(warm(rev)), [True]*4)

    # No lossless fragments have been requested yet. Cancel before encoding
    # completes, then change the active revision during a separate render.
    job = warm(rev, "lossless")
    check(warm(rev, "lossless") == job, "Duplicate render was not coalesced")
    status(job, "cancel")
    report["cancel"] = wait(job, "cancelled")["errorCode"]
    check(inspect(1300) == rev, "Cancellation mutated the project")
    job = warm(rev, "lossless")
    check(call("history", action="undo")["changed"], "Undo failed")
    report["stale"] = wait(job, "stale")["errorCode"]
    check(inspect(1540) > rev, "Undo lost the revision")
    check(call("history", action="redo")["changed"], "Redo failed")
    rev = inspect(1300)
    wait(warm(rev, "lossless"))
    stats("lossless", wait(warm(rev, "lossless")), [True]*4)
    check(inspect(1300) == rev, "Background work mutated the project")
    report["video"] = smoke["export"](mcp, out / "after.mp4", 1300)
    return report


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("exe", type=Path)
    p.add_argument("output", type=Path)
    args = p.parse_args()
    args.output.mkdir(exist_ok=True, parents=True)
    out = Path(tempfile.mkdtemp(prefix="chunks-", dir=str(args.output.resolve())))
    print(out, flush=True)
    os.environ["CUTROOM_MOTION_CHUNKS"] = "1"
    os.environ["CUTROOM_MOTION_CACHE_MB"] = "256"
    with smoke["server"](args.exe.resolve(strict=True), out) as mcp:
        report = exercise(mcp, out)
    smoke["write"](out / "report.json", report)
    print("PASS", report["cancel"], report["stale"], report["video"], flush=True)


if __name__ == "__main__":
    main()

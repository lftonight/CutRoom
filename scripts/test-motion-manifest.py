"""python scripts/test-motion-manifest.py OUTPUT_DIR [path/to/cutroom.exe]

Create two transparent, procedural branches and test a cold start from PNGs.
With an executable, verify random seeks, alpha, group placement, growth,
seed validation, a real edit, and save/reload using the local headless server.
"""
import base64
from pathlib import Path
import runpy
import struct
import subprocess
import sys
import tempfile
import zlib

source = Path(__file__).resolve().parent
smoke = runpy.run_path(str(source/"test-motion.py"))
compile_project = runpy.run_path(str(source/"motion-manifest.py"))["compile_project"]
check = smoke["check"]


def branch(file, color):
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    w, h = 140, 150
    pixels = bytearray()
    for y in range(h):
        pixels.append(0)
        for x in range(w):
            d = abs(abs(x-70)-max(0, y-70)*0.7)
            alpha = 255 if d <= 2 else (128 if d <= 3 else 0)
            pixels.extend((*color, alpha))
    data = (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(pixels)) + chunk(b"IEND", b""))
    file.write_bytes(data)


def create(out):
    (out/"inputs").mkdir()
    branch(out/"inputs/red.png", [255, 0, 0])
    branch(out/"inputs/blue.png", [0, 0, 255])
    obj = dict(schemaVersion=1, id="tree", width=640, height=360, fps=30, durationFrames=45,
               groups=[dict(id="root", origin=[170, 105]),
                       dict(id="child", parent="root", origin=[10, 0])],
               layers=[
                   dict(id="red", group="child", file="inputs/red.png",
                        growth=dict(frames=40, seeds=[[70, 0]], feather=0)),
                   dict(id="blue", group="child", file="inputs/blue.png", origin=[140, 0],
                        growth=dict(frames=40, origin=[70, -10], feather=0.05))])
    manifest = out/"stack.json"
    smoke["write"](manifest, obj)
    project = compile_project(manifest)
    scene, = project["motionScenes"]["scenes"]
    check([l["x"] for l in scene["overlays"]] == [250, 390], "Wrong group offset")
    check([l["y"] for l in scene["overlays"]] == [180, 180], "Wrong vertical offset")
    smoke["write"](out/"stack.cutroom", project)
    malformed = out/"cycle.json"
    obj["groups"][0]["parent"] = "child"
    smoke["write"](malformed, obj)
    try:
        compile_project(malformed)
    except ValueError as exc:
        check("cyclic" in str(exc), str(exc))
    else:
        raise AssertionError("Parent cycle accepted")
    return project


def exercise(out, exe, proj):
    cid = proj["clips"][0]["id"]
    with smoke["server"](exe, out) as client:
        call = client.call
        call("load_project", path=str(out/"stack.cutroom"))
        info = call("scene_inspect", clip_id=cid)
        args = dict(clip_id=cid, project_id=info["projectId"], expected_rev=info["projectRev"])
        samples = call("scene_preview", **args, mode="isolated", frames=[39, 0, 20, 44])["frames"]
        full, blank, mid, hold = [base64.b64decode(i["png"]) for i in samples]
        check(hold == full, "Last reveal frame does not hold")
        for i in samples:
            (out/f'frame-{i["frame"]}.png').write_bytes(base64.b64decode(i["png"]))

        def rgb(png):
            raw = subprocess.check_output(["ffmpeg", "-v", "error", "-i", "pipe:0",
                                          "-pix_fmt", "rgb24", "-f", "rawvideo", "pipe:1"], input=png)
            check(len(raw) == 640*360*3, "Invalid RGB frame")
            def pixel(x, y):
                begin = ((y+90)*640+x+160)*3
                return tuple(raw[begin:begin+3])
            return pixel

        first, middle, last = map(rgb, [blank, mid, full])
        for x, color in [(90, (255, 0, 0)), (230, (0, 0, 255))]:
            check(first(x, 15) == (255, 255, 255) and middle(x, 15) == color, "Growth start")
            check(middle(x+49, 155) == (255, 255, 255) and last(x+49, 155) == color, "Branch path")
        check(last(93, 15) == (255, 127, 127), "Source alpha was lost")
        op = dict(op="set_layer", layer_id="red", field="growth", value=dict(frames=10, seeds=[[1, 0]]))
        client.expect_error("GROWTH_SEED_OFF_MASK", "scene_preview", **args,
                            mode="isolated", frames=[20], ops=[op])
        op["value"]["seeds"] = [[70, 0]]
        call("scene_patch", **args, request_id="retime", scope="instance", dry_run=False,
             scene_id="tree", ops=[op], preview_frame=20)
        path = out/"retimed.cutroom"
        call("save_project", path=str(path))
        table = smoke["read"](path)["motionScenes"]
        check("layerManifests" in table, "Manifest missing after save")
        call("load_project", path=str(path))
        info = call("scene_inspect", clip_id=cid)
        check(info["scene"]["overlays"][0]["growth"]["frames"] == 10, "Retime did not persist")
        args["expected_rev"] = info["projectRev"]
        frame = call("scene_preview", **args, mode="isolated", frames=[20])["frames"][0]
        retimed = rgb(base64.b64decode(frame["png"]))
        check(retimed(139, 155) == (255, 0, 0) and retimed(279, 155) == (255, 255, 255), "Timing leaked")
        smoke["write"](out/"manifest-report.json", dict(frames=[39, 0, 20, 44], alpha=last(93,15),
                                                        layers=2, redFrames=10, blueFrames=40))


if __name__ == "__main__":
    dest = Path(sys.argv[1]).resolve()
    dest.mkdir(parents=True, exist_ok=True)
    out = Path(tempfile.mkdtemp(dir=dest, prefix="manifest-"))
    print(out, flush=True)
    obj = create(out)
    print("PASS stack conversion")
    if len(sys.argv) > 2:
        exercise(out, Path(sys.argv[2]).resolve(strict=True), obj)
        print("PASS cold load, PNG alpha, seed validation, branch reveal, retime and reload")

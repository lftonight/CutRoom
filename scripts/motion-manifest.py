"""Convert an ordered transparent PNG stack to a native editable CutRoom project.

  python scripts/motion-manifest.py stack.json stack.cutroom

Source paths must be relative to stack.json. Bottom-to-top layer order.
Origins are top-left canvas coordinates. Nested group offsets and delays add.
Growth seeds and origin are in the original PNG's pixel coordinates.
Example (use scripts/test-motion-manifest.py to generate a complete fixture):
{"schemaVersion":1,"id":"tree","width":1920,"height":1080,"fps":30,
 "durationFrames":120,"groups":[{"id":"art","origin":[40,20]}],
 "layers":[{"id":"twig","group":"art","file":"inputs/twig.png",
   "origin":[100,50],"growth":{"frames":80,"origin":[10,0]}}]}

The project keeps the source stack in motionScenes.layerManifests. For group
edits, change the input manifest and compile a new project. Normal layer edits
are native. Playback proxies are built by CutRoom on first open.
"""
import argparse
import hashlib
import json
import math
from pathlib import Path
import re
import struct
import uuid


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def ident(value):
    require(isinstance(value, str) and value.strip() and len(value.encode()) <= 128
            and value.isprintable(), "Invalid id")
    return value


def number(x, low, high):
    require(type(x) in (float, int) and low <= x <= high, f"Expected number in [{low}, {high}]")
    return x


def integer(x, low, high):
    require(type(x) is int, "Expected integer frame or pixel")
    return number(x, low, high)


def origin(node):
    x, y = node.get("origin", [0, 0])
    return number(x, -65536, 65536), number(y, -65536, 65536)


def png(root, name):
    require(isinstance(name, str) and not Path(name).anchor and ":" not in name, "Relative PNG required")
    source = (root / name).resolve(strict=True)
    require(root in source.parents and source.suffix.lower() == ".png" and source.is_file()
            and source.stat().st_size <= 64 * 1024**2, "PNG outside manifest or too large")
    data = source.read_bytes()
    require(len(data) >= 33 and data[:16] == b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR", "Missing PNG header")
    w, h, bits, color = struct.unpack(">IIBB", data[16:26])
    require(0 < w <= 8192 and 0 < h <= 8192 and w * h <= 16777216
            and bits in (8, 16) and color in (2, 6), "Expected RGB or RGBA PNG")
    sha = hashlib.sha256(data).hexdigest()
    asset = dict(id="png-" + sha, path=str(source), name=source.name, kind="image",
                 width=w, height=h, fps=0, duration=5, hasAudio=False, codec="png")
    return asset, sha


def compile_project(manifest):
    manifest = Path(manifest).resolve(strict=True)
    require(manifest.stat().st_size <= 1024 * 1024, "Manifest too large")
    obj = json.loads(manifest.read_text(encoding="utf-8-sig"))
    require(obj["schemaVersion"] == 1, "Unsupported layer manifest version")
    name = ident(obj["id"])
    w, h = (integer(obj[k], 2, 8192) for k in ("width", "height"))
    require(w % 2 == h % 2 == 0 and w*h <= 4096*2304, "Invalid canvas")
    fps = integer(obj.get("fps", 30), 12, 120)
    frames = integer(obj["durationFrames"], math.ceil(fps * 0.05), 18000)
    bg = obj.get("background", "#ffffff")
    require(re.fullmatch("#[0-9a-fA-F]{6}", bg), "Invalid background")
    groups = obj.get("groups", [])
    layers = obj["layers"]
    require(1 <= len(layers) <= 48 and len(groups) <= 48, "Stack exceeds scene limits")
    ids = [ident(node["id"]) for node in groups + layers] + ["stack-anchor"]
    require(len(ids) == len(set(ids)), "Duplicate or reserved id")
    by_id = {g["id"]: g for g in groups}

    def chain(gid):
        seen = set()
        while gid is not None:
            require(gid in by_id and gid not in seen, "Missing or cyclic parent group")
            seen.add(gid)
            yield by_id[gid]
            gid = by_id[gid].get("parent")

    for gid in by_id:
        list(chain(gid))
    overlays, assets, parsed = [], {}, {}
    for row in layers:
        file = row["file"]
        if file not in parsed:
            parsed[file] = png(manifest.parent, file)
        asset, digest = parsed[file]
        require(row.get("sha256", digest) == digest, "Image digest mismatch")
        assets[asset["id"]] = asset
        x, y, opacity, visible, delay = 0, 0, 1, True, 0
        for node in [row, *chain(row.get("group"))]:
            dx, dy = origin(node)
            x += dx
            y += dy
            opacity *= number(node.get("opacity", 1), 0, 1)
            require(type(node.get("visible", True)) is bool, "Invalid visibility")
            visible &= node.get("visible", True)
            delay += integer(node.get("delay", 0), 0, frames)
        start = integer(row.get("start", 0), 0, frames-1) + delay
        end = min(frames, integer(row.get("end", frames), 1, frames) + delay)
        require(start < end, "Layer outside scene")
        scale = number(row.get("scale", 1), 0.001, 128)
        ox = number(x + asset["width"] * scale / 2, -65536, 65536)
        oy = number(y + asset["height"] * scale / 2, -65536, 65536)
        layer = dict(id=row["id"], type="image", assetId=asset["id"], hash=digest,
                     start=start, end=end, visible=visible, opacity=opacity,
                     scale=scale, x=ox, y=oy)
        if "growth" in row:
            g = row["growth"]
            integer(g["frames"], 2, 18000)
            number(g.get("feather", 0.025), 0, 1)
            require(len(g.get("seeds", [])) <= 4096, "Too many growth seeds")
            if "origin" in g:
                for v in origin(g):
                    integer(v, -65536, 65536)
            for sx, sy in g.get("seeds", []):
                integer(sx, 0, asset["width"] - 1)
                integer(sy, 0, asset["height"] - 1)
            layer["growth"] = g
        for k in ("fadeIn", "fadeOut", "path", "mask", "toScale", "toX", "toY"):
            if k in row:
                layer[k] = row[k]
        overlays.append(layer)
    require(sum(a["width"] * a["height"] for a in assets.values()) <= 64 * 1024**2,
            "Stack exceeds decoded image cache. Crop transparent margins and update origins")
    key = dict(id="still", frame=0, x=-8, y=-8, rx=1, ry=1, hole=0, rgb=[0, 0, 0], ease="hold")
    scene = dict(schemaVersion=1, id=name, width=w, height=h, fps=dict(num=fps, den=1),
                 durationFrames=frames, background=bg, overlays=overlays,
                 layers=[dict(id="stack-anchor", type="ring", keys=[key])])
    tracks = [dict(id=t, name=t, kind="video" if t.startswith("V") else "audio")
              for t in ("V1", "V2", "A1", "A2")]
    clip = dict(id=str(uuid.uuid4()), trackId="V1", kind="video", name=name,
                start=0, duration=frames/fps, sceneId=name)
    return dict(id=str(uuid.uuid4()), name=name, width=w, height=h, fps=fps,
                assets=list(assets.values()), clips=[clip], tracks=tracks,
                motionScenes=dict(schemaVersion=1, scenes=[scene], layerManifests=[obj]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("project", type=Path)
    args = parser.parse_args()
    require(args.project.suffix.lower() == ".cutroom", "Output must end in .cutroom")
    project = compile_project(args.manifest)
    data = json.dumps(project, ensure_ascii=False, allow_nan=False, indent=2)
    with args.project.open("x", encoding="utf8") as f:
        f.write(data)
    print(args.project)


if __name__ == "__main__":
    main()

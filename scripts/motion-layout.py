"""Reuse an authored alternate canvas for a revision of the same motion edit.

python scripts/motion-layout.py revised.cutroom layout.cutroom new.cutroom

Use trusted local projects. The layout supplies geometry, typography, paths, masks
and animation. The revision supplies text, image references, visibility, timeline
and audio. A changed scene loses its proxy and CutRoom rebuilds it on load.
The new file references existing assets. No media is transcoded by this script.
"""
import argparse
import copy
import json
from pathlib import Path
from uuid import uuid4


def require(condition, message):
    if not condition:
        raise ValueError(message)


def index(items):
    by_id = {x["id"]: x for x in items}
    require(len(items) == len(by_id), "Duplicate identifier")
    return by_id


def clips(project):
    return [c for c in project["clips"] if c["kind"] == "video"]


def adapt(source, layout):
    p = copy.deepcopy(source)
    width, height = layout["width"], layout["height"]
    require(width > 0 and height > 0 and layout["fps"] == p["fps"], "Incompatible canvas or fps")
    scenes = index(p["motionScenes"]["scenes"])
    templates = index(layout["motionScenes"]["scenes"])
    require(scenes and scenes.keys() == templates.keys(), "Scene IDs differ")
    assets, other_assets = index(p["assets"]), index(layout["assets"])
    changed = set()
    for sid, source_scene in scenes.items():
        target = copy.deepcopy(templates[sid])
        require((target["width"], target["height"]) == (width, height), sid + ": canvas mismatch")
        require(all(target[k] == source_scene[k] for k in ("durationFrames", "fps", "schemaVersion")),
                sid + ": incompatible timing or schema")
        for group in ("layers", "overlays"):
            left, right = source_scene[group], target[group]
            require(list(index(left)) == list(index(right)), sid + ": layer IDs or order differ")
            for a, b in zip(left, right):
                require(all(a.get(k) == b.get(k) for k in ("type", "start", "end", "follow")),
                        sid + ": incompatible layer " + a["id"])
                if group == "layers":
                    continue
                if a["type"] == "image":
                    x, y = assets[a["assetId"]], other_assets[b["assetId"]]
                    require(x["kind"] == y["kind"] == "image" and
                            (x["width"], x["height"]) == (y["width"], y["height"]),
                            sid + ": reframe replacement image " + a["id"])
                    b.update(assetId=x["id"], hash=a["hash"])
                elif a["type"] == "text":
                    b["text"] = a["text"]
                if a.get("visible", True) != b.get("visible", True):
                    b["visible"] = a.get("visible", True)
        if target != templates[sid]:
            changed.add(sid)
        source_scene.update(target)

    def timing(doc):
        return [(c.get("sceneId"), c["start"], c["duration"], c["sourceStart"], c["speed"])
                for c in clips(doc)]

    require(timing(p) == timing(layout) and {c.get("sceneId") for c in clips(p)} == scenes.keys(),
            "Expected the same all-motion video timeline")
    old = {c.get("assetId") for c in clips(p)}
    p["assets"] = [a for a in p["assets"] if a["id"] not in old or a.get("notes") != "CutRoom motion proxy"]
    kept = index(p["assets"])
    for c, template in zip(clips(p), clips(layout)):
        proxy = other_assets.get(template.get("assetId"))
        c["assetId"] = None
        if c["sceneId"] in changed or not proxy or proxy.get("notes") != "CutRoom motion proxy":
            continue
        if not Path(proxy["path"]).is_file():
            continue
        key = proxy["id"]
        require(key not in kept or kept[key] == proxy, "Proxy ID collision")
        if key not in kept:
            kept[key] = proxy
            p["assets"].append(copy.deepcopy(proxy))
        c["assetId"] = key
    p.update(width=width, height=height, id=str(uuid4()), name=layout["name"])
    return p


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for field in ("source", "layout", "output"):
        parser.add_argument(field, type=Path)
    args = parser.parse_args()
    try:
        require(args.output.suffix.lower() == ".cutroom", "Expected a .cutroom output")
        p = adapt(*(json.loads(f.read_text(encoding="utf-8-sig")) for f in (args.source, args.layout)))
        p["filePath"] = str(args.output.resolve())
        payload = json.dumps(p, ensure_ascii=False, allow_nan=False, indent=2)
        with args.output.open("x", encoding="utf-8") as fp:
            fp.write(payload)
        print(args.output, len(clips(p)), "shots,", sum(not c["assetId"] for c in clips(p)), "to rebuild")
    except (OSError, ValueError, TypeError, KeyError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()

"""Offline preflight of CutRoom file references and publication review points.

python scripts/motion-preflight.py demo.cutroom --out review.json [--media [final.mp4]]

Only inspect files inside the project folder and an explicitly supplied final file.
Never copy project strings, filenames or tag values into the report. Locators are
zero-based array positions, frame ranges are [start,end). This is a review aid,
not OCR, face recognition, transcription, visual redaction or approval to publish.
"""
import argparse
from collections import Counter, defaultdict
import hashlib
import json
import math
import os
from pathlib import Path, PureWindowsPath
import re
import stat
import subprocess
import sys

PATTERNS = {
    "email": r"[^\s@]{1,128}@[^\s@]{1,256}\.\w+",
    "mobile": r"(?<!\d)(?:\+?86[\s-]?)?1[3-9]\d(?:[\s-]?\d{4}){2}(?!\d)",
    "national_id": r"(?<!\d)\d{6}(?:19|20)\d{6}\d{3}[0-9x](?!\d)",
    "record_number": r"病[案历]号|住院号|门诊号|身份证|病人编号|patient[_ -]?id|\bmrn\b",
    "person_field": r"姓名|患者名|病人名|联系人|联系电话|出生日期|家庭住址|详细地址|patient[_ -]?name",
    "numeric_identifier": r"(?<![\da-f])\d{6,18}(?![\da-f])",
    "calendar_date": r"(?<!\d)(?:19|20)\d{2}[-./年]\d{1,2}[-./月]\d{1,2}(?!\d)",
    "external_reference": r"(?:https?|ftp|smb|file|data|blob):|^(?:\\\\|//)",
    "absolute_path": r"(?:\b[a-z]:[\\/]|^/|^\\\\)",
}
SIGNALS = [(name, re.compile(regex, re.I)) for name, regex in PATTERNS.items()]
# UUIDs and content digests often contain long numeric runs. Check the rest
# of their containing strings rather than treating those runs as a chart ID.
GENERATED = re.compile(r"(?i)(?<![0-9a-f])(?:[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}"
                       r"|[a-f0-9]{64})(?![a-f0-9])")
SAFE_TAGS = {"major_brand", "minor_version", "compatible_brands", "encoder", "language",
             "handler_name", "vendor_id", "duration", "time_base", "start_time"}


def local_file(value, base, explicit=False):
    """Reject shares, URLs and redirected path components before media probing."""
    if not value:
        return None, "missing"
    if re.search(r"^(?:[\\/]{2}|[a-zA-Z]{2,}:)", str(value)):
        return None, "external"
    if os.name != "nt" and PureWindowsPath(value).drive:
        return None, "outside"
    candidate = Path(os.path.abspath(base / value))
    if not explicit and base not in candidate.parents:
        return None, "outside"
    if os.name == "nt":
        import ctypes
        if ctypes.windll.kernel32.GetDriveTypeW(candidate.anchor) == 4:
            return None, "external"
    try:
        for component in list(reversed(candidate.parents)) + [candidate]:
            st = component.lstat()
            if stat.S_ISLNK(st.st_mode) or getattr(st, "st_file_attributes", 0) & 0x400:
                # Cloud placeholders are also reparse points. Avoid implicit retrieval.
                if component.is_symlink() or getattr(st, "st_reparse_tag", 0) == 0xA0000003:
                    return None, "redirected"
            if getattr(st, "st_file_attributes", 0) & (0x1000 | 0x40000 | 0x400000):
                return None, "offline"
        if stat.S_ISREG(st.st_mode):
            return candidate, None
    except OSError:
        pass
    return None, "missing"


def probe(path):
    # Restrict demuxers to local containers. Never resolve playlists or protocols.
    args = ["ffprobe", "-v", "error", "-protocol_whitelist", "file",
            "-format_whitelist", "mov,matroska,avi,wav,mp3,flac,aac,ogg,png_pipe,jpeg_pipe,webp_pipe,bmp_pipe,gif",
            "-show_entries", "format_tags:stream_tags:stream_disposition=attached_pic",
            "-of", "json", str(path)]
    raw = subprocess.run(args, stdin=subprocess.DEVNULL, capture_output=True, timeout=15, check=True)
    return json.loads(raw.stdout)


def preflight(project, media=None):
    path, problem = local_file(str(project), Path.cwd(), True)
    if problem or path.stat().st_size > 128 * 1024**2:
        raise ValueError("Project unavailable or too large")
    obj = json.loads(path.read_text(encoding="utf-8-sig"))
    issues = set()
    fps = float(obj["fps"])
    if not math.isfinite(fps) or not 1 <= fps <= 240:
        raise ValueError("Invalid fps")
    clips, assets = obj.get("clips", []), obj.get("assets", [])
    table = obj.get("motionScenes") or {}
    scenes, captions = table.get("scenes", []), obj.get("captions", [])
    tracks = {t["id"]: t for t in obj.get("tracks", [])}
    end_time = max([c["start"] + c["duration"] for c in clips] + [c["end"] for c in captions] + [0])
    frames = max(0, math.ceil(end_time*fps - 1e-6))
    review, ranges, used, refs = set(), [], set(), defaultdict(list)
    fingerprints = defaultdict(set)
    counts = Counter()

    def flag(loc, code):
        issues.add((loc, code))

    def inspect(loc, value):
        if isinstance(value, str):
            value = GENERATED.sub("_", value)
            for key, regex in SIGNALS:
                if key == "email" and "@" not in value:
                    continue
                if regex.search(value):
                    flag(loc, key)
        elif isinstance(value, list):
            for v in value:
                inspect(loc, v)
        elif isinstance(value, dict):
            for k, v in value.items():
                inspect(loc, k)
                if ("color" in k.lower() or k == "background") and isinstance(v, str) and \
                        re.fullmatch(r"#[0-9a-fA-F]{6}(?:[0-9a-fA-F]{2})?", v):
                    continue
                inspect(loc, v)

    def edge(f):
        review.update(i for i in (f-1, f, f+1) if 0 <= i < frames)

    def span(loc, a, b):
        a, b = max(0, a), min(frames, b)
        if a < b:
            ranges.append(dict(at=loc, first=a, end=b))
            edge(a)
            edge(b-1)
            edge((a+b-1)//2)

    def inspect_file(loc, value, explicit=False, expected=None):
        # A user-supplied final path is not itself embedded in the video.
        inspect(loc, Path(value).name if explicit else str(value))
        f, reason = local_file(value, path.parent, explicit)
        if reason:
            flag(loc, reason + "_file")
            return
        counts["filesChecked"] += 1
        try:
            with f.open("rb") as fp:
                if expected:
                    digest = hashlib.file_digest(fp, "sha256").hexdigest()
                    counts["fingerprintsChecked"] += 1
                    if expected != {digest}:
                        flag(loc, "source_content_changed")
                    fp.seek(0)
                header = fp.read(1024*1024)
                if header.startswith(b"\x89PNG\r\n\x1a\n") and f.stat().st_size > len(header):
                    fp.seek(-len(header), os.SEEK_END)
                    header += fp.read(len(header))
            if any(mark in header for mark in (b"Exif\x00\x00", b"eXIf", b"tEXt", b"iTXt", b"zTXt",
                                               b"http://ns.adobe.com/xap/", b"ID3\x03", b"ID3\x04")):
                flag(loc, "embedded_metadata")
            if media is not None:
                info = probe(f)
                counts["ffprobeChecked"] += 1
                for stream in [info.get("format", {}), *info.get("streams", [])]:
                    tags = stream.get("tags", {})
                    if any(key.lower() not in SAFE_TAGS for key in tags):
                        flag(loc, "metadata_fields")
                    inspect(loc, tags)
                    if stream.get("disposition", {}).get("attached_pic"):
                        flag(loc, "attached_picture")
        except (OSError, ValueError, subprocess.SubprocessError):
            flag(loc, "media_unchecked")

    inspect("project", {k: v for k, v in obj.items() if k not in {"assets", "clips", "motionScenes", "captions"}})
    inspect("projectFile", path.name)
    inspect("sceneTable", {k: v for k, v in table.items() if k != "scenes"})
    for i, c in enumerate(captions):
        loc = f"caption[{i}]"
        inspect(loc, c)
        flag(loc, "hidden_caption" if obj.get("captionsHidden") else "caption")
        span(loc, round(c["start"]*fps), round(c["end"]*fps))
    for i, c in enumerate(clips):
        loc = f"clip[{i}]"
        inspect(loc, c)
        track = tracks.get(c.get("trackId"), {})
        if track.get("hidden") or track.get("muted"):
            flag(loc, "hidden_or_muted")
        if c.get("text"):
            flag(loc, "text")
        if c.get("assetId"):
            used.add(c["assetId"])
        if c.get("sceneId"):
            refs[c["sceneId"]].append(c)
        a, b = round(c["start"]*fps), round((c["start"]+c["duration"])*fps)
        span(loc, a, b)
        if c.get("mask") or c.get("transform") or c.get("motion"):
            flag(loc, "moving_or_masked")
        transition = c.get("transitionIn")
        if transition:
            edge(a + round(transition["duration"]*fps))
    for i, s in enumerate(scenes):
        loc = f"scene[{i}]"
        inspect(loc, {k: v for k, v in s.items() if k != "overlays"})
        instances = refs.pop(s["id"], [])
        if not instances:
            flag(loc, "unused_scene")
        if s.get("backgroundAssetId"):
            used.add(s["backgroundAssetId"])
        for n, l in enumerate(s.get("overlays", [])):
            key = f"{loc}.layer[{n}]"
            inspect(key, l)
            if l.get("text"):
                flag(key, "text")
            if not l.get("visible", True) or l.get("opacity", 1) == 0:
                flag(key, "hidden_layer")
            if l.get("assetId"):
                used.add(l["assetId"])
                if l.get("hash"):
                    fingerprints[l["assetId"]].add(l["hash"].lower())
            if l.get("mask") or l.get("path") or any(l.get(v) is not None for v in ("toX", "toY", "toScale")):
                flag(key, "moving_or_masked")
            for c in instances:
                a, b = round(c["start"]*fps), round((c["start"] + c["duration"])*fps)
                def global_frame(f):
                    return a + round((f - c.get("sourceStart", 0)*fps) / c.get("speed", 1))
                start = max(a, global_frame(l["start"]))
                end = min(b, global_frame(l["end"]))
                span(key, start, end)
                for p in l.get("path", []):
                    frame = global_frame(l["start"] + p["frame"] - l.get("clockOffset", 0))
                    if start <= frame < end:
                        edge(frame)
    if refs:
        flag("project", "missing_scene")
    for edit in obj.get("beatEdits", []):
        used.update([edit["assetId"], edit["sourceId"]])
        # sourceHash covers decoded PCM, not the original audio file bytes.
        # Only outputHash describes the on-disk WAV container.
        if edit.get("outputHash"):
            fingerprints[edit["assetId"]].add(edit["outputHash"].lower())
    for i, asset in enumerate(assets):
        loc = f"asset[{i}]"
        inspect(loc, {k: v for k, v in asset.items() if k != "waveform"})
        if asset["id"] not in used:
            flag(loc, "unused_asset")
        if asset.get("notes") == "CutRoom motion proxy":
            flag(loc, "playback_proxy")
        inspect_file(loc, asset.get("path"), expected=fingerprints.get(asset["id"]))
        if asset.get("thumbPath"):
            flag(loc, "thumbnail")
            inspect_file(loc+".thumb", asset["thumbPath"])
    known = {a["id"] for a in assets}
    if len(known) != len(assets):
        flag("project", "duplicate_asset_id")
    if used - known:
        flag("project", "missing_asset_reference")
    if media:
        inspect_file("final", media, explicit=True)
    return dict(schemaVersion=1, scope="metadata_and_timeline", visualReviewRequired=True,
                notChecked=["faces", "voices", "visible_text_in_pixels", "mask_coverage", "source_consent"],
                fps=fps, frameCount=frames, checks=dict(counts), ffprobeEnabled=media is not None,
                summary=dict(Counter(code for loc, code in sorted(issues))),
                findings=[dict(at=loc, risk=code) for loc, code in sorted(issues)],
                reviewFrames=sorted(review), reviewRanges=ranges)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("project", type=Path)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--media", nargs="?", const="", metavar="FINAL_FILE")
    opt = p.parse_args()
    try:
        result = preflight(opt.project, opt.media)
        if opt.out.suffix.lower() != ".json" or re.search(r"^(?:[\\/]{2}|[a-zA-Z]{2,}:)", str(opt.out)):
            raise ValueError()
        with opt.out.open("x", encoding="utf8") as fp:
            json.dump(result, fp, indent=2)
    except (OSError, ValueError, AttributeError, TypeError, KeyError, OverflowError, ZeroDivisionError, RecursionError):
        sys.exit("Preflight failed. Check local project schema, media paths and unused JSON destination.")
    print(json.dumps(dict(summary=result["summary"], reviewFrames=len(result["reviewFrames"]),
                          visualReviewRequired=True)))


if __name__ == "__main__":
    main()

"""Offline self-test. All input is synthetic and uses reserved example addresses."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

script = Path(__file__).with_name("motion-preflight.py")
output = Path(sys.argv[1]).resolve()
output.mkdir(parents=True, exist_ok=True)
out = Path(tempfile.mkdtemp(prefix="preflight-", dir=output))
print(out, flush=True)
fixture = out/"test-only.cutroom"
report = out/"review.json"
# A small audio stream carrying synthetic private metadata. The optional ffprobe
# step must flag metadata but must not leak its contents into the report.
tone = out/"tone.wav"
subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "sine=d=0.3",
                "-metadata", "title=fictional@example.invalid", str(tone)], check=True)
clip = dict(trackId="V1", assetId="proxy", sceneId="graph", start=1, duration=2,
            transitionIn=dict(duration=0.5))
layer = dict(id="mask", type="image", start=5, end=35, assetId="x",
              path=[dict(frame=20, x=0, y=0)], visible=False)
hidden = dict(type="text", start=0, end=60, visible=False,
              text="住院号 TEST0000000 姓名 示例测试对象")
data = dict(name="NeverEchoProjectName", fps=30, tracks=[dict(id="V1", hidden=True)], clips=[clip],
            assets=[dict(id="proxy", path=str(tone), notes="CutRoom motion proxy"),
                    dict(id="x", path="unknown.png", thumbPath="private-thumbnail.png"),
                    dict(id="unused", path="https://example.invalid/do-not-open"),
                    dict(id="unused2", path="../outside.png")],
            beatEdits=[dict(assetId="proxy", sourceId="proxy", outputHash="0"*64)],
            captionsHidden=True, captions=[dict(start=1, end=2, text="日期 2001-02-03")],
            motionScenes=dict(scenes=[dict(id="graph", overlays=[layer, hidden])]))
fixture.write_text(json.dumps(data, ensure_ascii=False), encoding="utf8")
cmd = [sys.executable, "-B", str(script), str(fixture), "--media", "--out", str(report)]
run = subprocess.run(cmd, capture_output=True, check=True)
raw = report.read_text(encoding="utf8") + run.stdout.decode() + run.stderr.decode()
result = json.loads(report.read_text(encoding="utf8"))
expected = {"hidden_layer", "hidden_or_muted", "text", "record_number", "person_field",
            "moving_or_masked", "hidden_caption", "calendar_date", "thumbnail",
            "absolute_path", "unused_asset", "outside_file", "external_file", "missing_file",
            "email", "metadata_fields", "source_content_changed", "playback_proxy"}
assert expected <= set(result["summary"]), expected - set(result["summary"])
assert result["checks"]["ffprobeChecked"] == 1
assert result["checks"]["fingerprintsChecked"] == 1
assert {29, 30, 35, 45, 55, 64, 89} <= set(result["reviewFrames"])
for token in ["TEST0000000", "示例测试对象", "NeverEchoProjectName", "example.invalid",
              "2001-02-03", "private-thumbnail", str(out), "unknown.png"]:
    assert token not in raw and token not in repr(result)
assert subprocess.run(cmd, capture_output=True).returncode != 0
assert json.loads(report.read_text(encoding="utf8")) == result
print("PASS offline preflight, timed review, redacted metadata, no overwrite")

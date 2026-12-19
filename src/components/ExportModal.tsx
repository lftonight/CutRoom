import React, { useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { CheckCircle2, FolderOpen, Rocket, X, AlertTriangle } from "lucide-react";
import { ExportJobStatus, ExportRequest, Project, RuntimeInfo } from "../types";

interface ExportModalProps {
  project: Project;
  runtime: RuntimeInfo;
  activeJob: ExportJobStatus | null;
  onClose: () => void;
  onStartExport: (req: ExportRequest) => Promise<void>;
  onOpenInExplorer: (path: string) => void;
}

export const ExportModal: React.FC<ExportModalProps> = ({
  project,
  runtime,
  activeJob,
  onClose,
  onStartExport,
  onOpenInExplorer,
}) => {
  const [shape, setShape] = useState<ExportRequest["shape"]>("original");
  const [height, setHeight] = useState<number>(project.height || 1080);
  const [codec, setCodec] = useState<ExportRequest["codec"]>(
    runtime.nvencH264 ? "h264_nvenc" : "libx264"
  );
  const [quality, setQuality] = useState<ExportRequest["quality"]>("high");
  const [loudness, setLoudness] = useState<string>("-14");
  const [rangeOnly, setRangeOnly] = useState<boolean>(false);
  const [burnCaptions, setBurnCaptions] = useState<boolean>(true);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const hasRange =
    project.inPoint != null &&
    project.outPoint != null &&
    project.outPoint > project.inPoint;

  const handleExportClick = async () => {
    setError(null);
    const chosen = await save({
      defaultPath: `${project.name || "export"}.mp4`,
      filters: [{ name: "MP4 Video", extensions: ["mp4"] }],
    });
    if (!chosen) return;

    setSubmitting(true);
    try {
      await onStartExport({
        outputPath: chosen,
        shape,
        height,
        codec,
        quality,
        loudnessLufs: loudness === "off" ? null : Number(loudness),
        rangeOnly: hasRange && rangeOnly,
        includeAudio: true,
        burnCaptions,
      });
    } catch (e) {
      setError(String(e));
    } finally {
      setSubmitting(false);
    }
  };

  const isRunning = activeJob?.state === "running";

  return (
    <div className="modal-backdrop" onClick={isRunning ? undefined : onClose}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
            <Rocket size={16} color="var(--accent)" />
            硬件加速导出 (NVENC / Zoom / ASS / Ducking)
          </span>
          {!isRunning && (
            <button className="btn-icon" onClick={onClose}>
              <X size={16} />
            </button>
          )}
        </div>

        <div className="modal-body">
          <div className="field">
            <div className="field-row">
              <span>输出画幅 (Reframe)</span>
            </div>
            <div style={{ display: "grid", gridTemplateColumns: "repeat(4, 1fr)", gap: 6 }}>
              {(
                [
                  { v: "original", l: "原序列" },
                  { v: "vertical", l: "竖屏 9:16" },
                  { v: "square", l: "方形 1:1" },
                  { v: "portrait", l: "小红书 4:5" },
                ] as const
              ).map((o) => (
                <button
                  key={o.v}
                  className={`look-chip ${shape === o.v ? "active" : ""}`}
                  onClick={() => setShape(o.v)}
                  disabled={isRunning}
                >
                  {o.l}
                </button>
              ))}
            </div>
          </div>

          <div className="field">
            <div className="field-row">
              <span>分辨率</span>
            </div>
            <div style={{ display: "grid", gridTemplateColumns: "repeat(4, 1fr)", gap: 6 }}>
              {[720, 1080, 1440, 2160].map((h) => (
                <button
                  key={h}
                  className={`look-chip ${height === h ? "active" : ""}`}
                  onClick={() => setHeight(h)}
                  disabled={isRunning}
                >
                  {h === 2160 ? "4K 2160p" : `${h}p`}
                </button>
              ))}
            </div>
          </div>

          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 10 }}>
            <div className="field">
              <div className="field-row">
                <span>编码器</span>
              </div>
              <select
                value={codec}
                onChange={(e) => setCodec(e.target.value as ExportRequest["codec"])}
                disabled={isRunning}
              >
                {runtime.nvencH264 && (
                  <option value="h264_nvenc">H.264 (NVIDIA NVENC GPU)</option>
                )}
                {runtime.nvencHevc && (
                  <option value="hevc_nvenc">HEVC / H.265 (NVIDIA NVENC GPU)</option>
                )}
                <option value="libx264">H.264 (CPU 软编)</option>
              </select>
            </div>

            <div className="field">
              <div className="field-row">
                <span>画质档位</span>
              </div>
              <select
                value={quality}
                onChange={(e) => setQuality(e.target.value as ExportRequest["quality"])}
                disabled={isRunning}
              >
                <option value="high">高质量 (High · CQ19)</option>
                <option value="web">轻量化分享 (Web · CQ24)</option>
              </select>
            </div>
          </div>

          <div className="field">
            <div className="field-row">
              <span>响度标准化目标 (Loudness Target)</span>
            </div>
            <select
              value={loudness}
              onChange={(e) => setLoudness(e.target.value)}
              disabled={isRunning}
            >
              <option value="off">保持原始音量 (关闭)</option>
              <option value="-14">-14 LUFS (B站 / YouTube / 抖音 / 播客推荐)</option>
              <option value="-16">-16 LUFS (Apple Podcast / 移动端)</option>
              <option value="-23">-23 LUFS (广电标准 EBU R128)</option>
            </select>
          </div>

          {project.captions.length > 0 && (
            <label
              style={{
                display: "flex",
                alignItems: "center",
                gap: 8,
                fontSize: 12,
                color: "var(--text-secondary)",
                marginTop: 6,
                cursor: "pointer",
              }}
            >
              <input
                type="checkbox"
                checked={burnCaptions}
                onChange={(e) => setBurnCaptions(e.target.checked)}
                disabled={isRunning}
              />
              烧录 CC 字幕轨到画面 ({project.captions.length} 条字幕 · ASS 动效)
            </label>
          )}

          {hasRange && (
            <label
              style={{
                display: "flex",
                alignItems: "center",
                gap: 8,
                fontSize: 12,
                color: "var(--text-secondary)",
                marginTop: 6,
                cursor: "pointer",
              }}
            >
              <input
                type="checkbox"
                checked={rangeOnly}
                onChange={(e) => setRangeOnly(e.target.checked)}
                disabled={isRunning}
              />
              仅导出入点到出点区间 ({project.inPoint?.toFixed(1)}s ~ {project.outPoint?.toFixed(1)}s)
            </label>
          )}

          {error && (
            <div
              style={{
                marginTop: 12,
                padding: 10,
                borderRadius: 8,
                background: "rgba(239,68,68,0.14)",
                border: "1px solid rgba(239,68,68,0.4)",
                color: "#fca5a5",
                fontSize: 12,
                display: "flex",
                alignItems: "center",
                gap: 8,
              }}
            >
              <AlertTriangle size={15} />
              <span>{error}</span>
            </div>
          )}

          {activeJob && (
            <div
              style={{
                marginTop: 14,
                padding: 12,
                borderRadius: 8,
                background: "var(--bg-surface)",
                border: "1px solid var(--border)",
              }}
            >
              <div style={{ display: "flex", justifyContent: "space-between", marginBottom: 6 }}>
                <span style={{ fontWeight: 600 }}>
                  {activeJob.state === "running"
                    ? `正在导出 (${activeJob.encoderUsed})...`
                    : activeJob.state === "done"
                    ? `导出完成 · 用时 ${activeJob.elapsedSecs.toFixed(2)}s (${activeJob.encoderUsed})`
                    : "导出失败"}
                </span>
                <span className="tabular" style={{ color: "var(--accent)" }}>
                  {Math.round(activeJob.progress * 100)}%
                </span>
              </div>
              <div
                style={{
                  height: 6,
                  borderRadius: 4,
                  background: "#0d0f14",
                  overflow: "hidden",
                }}
              >
                <div
                  style={{
                    height: "100%",
                    width: `${Math.round(activeJob.progress * 100)}%`,
                    background:
                      activeJob.state === "failed"
                        ? "var(--danger)"
                        : activeJob.state === "done"
                        ? "var(--ok)"
                        : "var(--accent)",
                    transition: "width 0.15s ease",
                  }}
                />
              </div>
              {activeJob.state === "done" && (
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                    marginTop: 10,
                    fontSize: 11.5,
                    color: "#86efac",
                  }}
                >
                  <span style={{ display: "inline-flex", alignItems: "center", gap: 5, overflow: "hidden", textOverflow: "ellipsis" }}>
                    <CheckCircle2 size={14} />
                    {activeJob.outputPath}
                  </span>
                  <button
                    className="btn"
                    onClick={() => onOpenInExplorer(activeJob.outputPath)}
                  >
                    <FolderOpen size={13} /> 打开位置
                  </button>
                </div>
              )}
              {activeJob.state === "failed" && activeJob.message && (
                <div style={{ marginTop: 8, fontSize: 11, color: "#fca5a5" }}>
                  {activeJob.message}
                </div>
              )}
            </div>
          )}
        </div>

        <div className="modal-foot">
          <button className="btn" onClick={onClose} disabled={isRunning}>
            关闭
          </button>
          <button
            className="btn btn-primary"
            onClick={handleExportClick}
            disabled={isRunning || submitting}
          >
            <Rocket size={13} />
            <span>{isRunning ? "导出中..." : "选择路径并开始导出"}</span>
          </button>
        </div>
      </div>
    </div>
  );
};

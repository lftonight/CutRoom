import React, { useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { CheckCircle2, FolderOpen, Rocket, Square, X, AlertTriangle } from "lucide-react";
import { ExportJobStatus, ExportRequest, Project, RuntimeInfo } from "../types";
import { useI18n } from "../i18n";

interface ExportModalProps {
  project: Project;
  runtime: RuntimeInfo;
  activeJob: ExportJobStatus | null;
  onClose: () => void;
  onStartExport: (req: ExportRequest) => Promise<void>;
  onCancelExport: (jobId: string) => Promise<void>;
  onOpenInExplorer: (path: string) => void;
}

export const ExportModal: React.FC<ExportModalProps> = ({
  project,
  runtime,
  activeJob,
  onClose,
  onStartExport,
  onCancelExport,
  onOpenInExplorer,
}) => {
  const { t } = useI18n();
  const native34 = project.width > 0 && project.width * 4 === project.height * 3;
  const [shape, setShape] = useState<ExportRequest["shape"]>(native34 ? "portrait34" : "original");
  // The 3:4 preset takes a short edge. Original size takes the canvas height.
  const [height, setHeight] = useState<number>(native34 ? project.width : project.height || 1080);
  const [format, setFormat] = useState<NonNullable<ExportRequest["format"]>>("mp4");
  const [codec, setCodec] = useState<ExportRequest["codec"]>(
    runtime.nvencH264 ? "h264_nvenc" : "libx264"
  );
  const [quality, setQuality] = useState<ExportRequest["quality"]>("high");
  const [loudness, setLoudness] = useState<string>(project.beats?.length ? "off" : "-14");
  const [rangeOnly, setRangeOnly] = useState<boolean>(false);
  const [burnCaptions, setBurnCaptions] = useState<boolean>(!project.captionsHidden);
  const [submitting, setSubmitting] = useState(false);
  const [cancelling, setCancelling] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const hasRange =
    project.inPoint != null &&
    project.outPoint != null &&
    project.outPoint > project.inPoint;

  const handleFormatChange = (nextFmt: NonNullable<ExportRequest["format"]>) => {
    setFormat(nextFmt);
    if (nextFmt === "webm") {
      setCodec("vp9");
    } else if (nextFmt === "gif") {
      setCodec("gif");
    } else if (nextFmt === "mov" && (codec === "vp9" || codec === "gif")) {
      setCodec("prores");
    } else if ((nextFmt === "mp4" || nextFmt === "mkv") && (codec === "vp9" || codec === "gif" || codec === "prores")) {
      setCodec(runtime.nvencH264 ? "h264_nvenc" : "libx264");
    }
  };

  const handleCodecChange = (nextCodec: ExportRequest["codec"]) => {
    setCodec(nextCodec);
    if (nextCodec === "vp9") setFormat("webm");
    else if (nextCodec === "gif") setFormat("gif");
    else if (nextCodec === "prores") setFormat("mov");
    else if (format === "webm" || format === "gif") setFormat("mp4");
  };

  const handleExportClick = async () => {
    setError(null);
    const ext = format === "auto" ? "mp4" : format;
    const filterName = `${ext.toUpperCase()} Video`;
    const chosen = await save({
      defaultPath: `${project.name || "export"}.${ext}`,
      filters: [{ name: filterName, extensions: [ext] }],
    });
    if (!chosen) return;

    setSubmitting(true);
    try {
      await onStartExport({
        outputPath: chosen,
        shape,
        height,
        format,
        codec,
        quality,
        loudnessLufs: loudness === "off" || format === "gif" ? null : Number(loudness),
        rangeOnly: hasRange && rangeOnly,
        includeAudio: format !== "gif",
        burnCaptions,
      });
    } catch (e) {
      setError(String(e));
    } finally {
      setSubmitting(false);
    }
  };

  const isRunning = activeJob?.state === "running" || activeJob?.state === "queued";

  const handleCancelClick = async () => {
    if (!activeJob || !isRunning || cancelling) return;
    setCancelling(true);
    try {
      await onCancelExport(activeJob.id);
    } catch (e) {
      setError(String(e));
    } finally {
      setCancelling(false);
    }
  };

  return (
    <div className="modal-backdrop" onClick={isRunning ? undefined : onClose}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
            <Rocket size={16} color="var(--accent)" />
            {t.exportModalTitle}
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
              <span>{t.outputShape}</span>
            </div>
            <div style={{ display: "grid", gridTemplateColumns: "repeat(4, 1fr)", gap: 5 }}>
              {(
                [
                  { v: "original", l: t.shapeOriginal },
                  { v: "landscape", l: t.shapeLandscape },
                  { v: "vertical", l: t.shapeVertical },
                  { v: "portrait34", l: t.shapePortrait34 },
                  { v: "classic43", l: t.shapeClassic43 },
                  { v: "portrait", l: t.shapePortrait },
                  { v: "square", l: t.shapeSquare },
                  { v: "cinema", l: t.shapeCinema },
                ] as const
              ).map((o) => (
                <button
                  key={o.v}
                  className={`look-chip ${shape === o.v ? "active" : ""}`}
                  aria-pressed={shape === o.v}
                  onClick={() => {
                    if (native34 && shape === "original" && o.v === "portrait34") setHeight(project.width);
                    if (native34 && shape === "portrait34" && o.v === "original") setHeight(project.height);
                    setShape(o.v);
                  }}
                  disabled={isRunning}
                >
                  {o.l}
                </button>
              ))}
            </div>
          </div>

          <div className="field">
            <div className="field-row">
              <span>{t.resolution}</span>
              {shape === "portrait34" && <span className="tabular">{height} × {2 * Math.round(height * 2 / 3)}</span>}
            </div>
            <div style={{ display: "grid", gridTemplateColumns: "repeat(4, 1fr)", gap: 6 }}>
              {[720, 1080, 1440, 2160].map((h) => (
                <button
                  key={h}
                  className={`look-chip ${height === h ? "active" : ""}`}
                  aria-pressed={height === h}
                  onClick={() => setHeight(h)}
                  disabled={isRunning}
                >
                  {shape === "portrait34" ? `${h} × ${2 * Math.round(h * 2 / 3)}` :
                      h === 2160 ? "4K 2160p" : h === 1440 ? "2K 1440p" : `${h}p`}
                </button>
              ))}
            </div>
          </div>

          <div className="field">
            <div className="field-row">
              <span>{t.containerFormat}</span>
            </div>
            <div style={{ display: "grid", gridTemplateColumns: "repeat(5, 1fr)", gap: 5 }}>
              {(["mp4", "mov", "mkv", "webm", "gif"] as const).map((fmt) => (
                <button
                  key={fmt}
                  className={`look-chip ${format === fmt ? "active" : ""}`}
                  onClick={() => handleFormatChange(fmt)}
                  disabled={isRunning}
                >
                  {fmt.toUpperCase()}
                </button>
              ))}
            </div>
          </div>

          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 10 }}>
            <div className="field">
              <div className="field-row">
                <span>{t.encoder}</span>
              </div>
              <select
                value={codec}
                onChange={(e) => handleCodecChange(e.target.value as ExportRequest["codec"])}
                disabled={isRunning}
              >
                {runtime.nvencH264 && (
                  <option value="h264_nvenc">H.264 (NVIDIA NVENC GPU)</option>
                )}
                {runtime.nvencHevc && (
                  <option value="hevc_nvenc">HEVC / H.265 (NVIDIA NVENC GPU)</option>
                )}
                <option value="libx264">{t.encoderCpu}</option>
                <option value="libx265">{t.encoderHevcCpu}</option>
                <option value="prores">{t.encoderProres}</option>
                <option value="vp9">{t.encoderVp9}</option>
                <option value="gif">{t.encoderGif}</option>
              </select>
            </div>

            <div className="field">
              <div className="field-row">
                <span>{t.qualityLabel}</span>
              </div>
              <select
                value={quality}
                onChange={(e) => setQuality(e.target.value as ExportRequest["quality"])}
                disabled={isRunning}
              >
                <option value="high">{t.qualityHigh}</option>
                <option value="web">{t.qualityWeb}</option>
                <option value="draft">{t.qualityDraft}</option>
              </select>
            </div>
          </div>

          <div className="field">
            <div className="field-row">
              <span>{t.loudnessLabel}</span>
            </div>
            <select
              value={loudness}
              onChange={(e) => setLoudness(e.target.value)}
              disabled={isRunning}
            >
              <option value="off">{t.loudnessOff}</option>
              <option value="-14">{t.loudness14}</option>
              <option value="-16">{t.loudness16}</option>
              <option value="-23">{t.loudness23}</option>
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
              {t.burnCaptionsLabel(project.captions.length)}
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
              {t.rangeOnlyLabel(
                (project.inPoint ?? 0).toFixed(1),
                (project.outPoint ?? 0).toFixed(1)
              )}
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
                  {activeJob.state === "queued"
                    ? t.exportQueuedStatus
                    : activeJob.state === "running"
                    ? t.exportingStatus(activeJob.encoderUsed)
                    : activeJob.state === "done"
                    ? t.exportDoneStatus(activeJob.elapsedSecs.toFixed(2), activeJob.encoderUsed)
                    : activeJob.state === "cancelled"
                    ? t.exportCancelledStatus
                    : t.exportFailedStatus}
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
                        : activeJob.state === "cancelled"
                        ? "var(--text-muted)"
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
                    <span title={activeJob.outputPath} style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{activeJob.outputPath}</span>
                  </span>
                  <button
                    className="btn"
                    style={{ flexShrink: 0, whiteSpace: "nowrap" }}
                    onClick={() => onOpenInExplorer(activeJob.outputPath)}
                  >
                    <FolderOpen size={13} /> {t.openLocation}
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
          {isRunning ? (
            <button
              className="btn"
              style={{ color: "#fca5a5", borderColor: "rgba(239,68,68,0.4)" }}
              onClick={handleCancelClick}
              disabled={cancelling}
            >
              <Square size={11} />
              <span>{t.cancelExport}</span>
            </button>
          ) : (
            <button className="btn" onClick={onClose}>
              {t.close}
            </button>
          )}
          <button
            className="btn btn-primary"
            onClick={handleExportClick}
            disabled={isRunning || submitting}
          >
            <Rocket size={13} />
            <span>{isRunning ? t.exportingBtn : t.startExportBtn}</span>
          </button>
        </div>
      </div>
    </div>
  );
};

import React, { useState } from "react";
import {
  ArrowUpRight,
  Check,
  Copy,
  ExternalLink,
  Film,
  FolderOpen,
  Plus,
  Square,
  X,
} from "lucide-react";
import { SessionSummary, StudioOverview, formatDurationShort } from "../types";
import { useI18n } from "../i18n";

interface StudioWallProps {
  overview: StudioOverview;
  mediaBaseUrl: string;
  onInspectSession: (sessionId: string) => void;
  onPopOutSession: (sessionId: string) => void;
  onCreateSession: () => void;
  onCloseSession: (sessionId: string) => void;
  onCancelSessionExport: (sessionId: string, jobId: string) => void;
  onOpenInExplorer: (path: string) => void;
  onCopySuccess: () => void;
}

export const StudioWall: React.FC<StudioWallProps> = ({
  overview,
  mediaBaseUrl,
  onInspectSession,
  onPopOutSession,
  onCreateSession,
  onCloseSession,
  onCancelSessionExport,
  onOpenInExplorer,
  onCopySuccess,
}) => {
  const { t } = useI18n();
  const [copiedId, setCopiedId] = useState<string | null>(null);

  const exportingCount = overview.sessions.filter(
    (s) => s.status === "exporting" || s.status === "queued"
  ).length;
  const totalClips = overview.sessions.reduce((acc, s) => acc + s.clipCount, 0);
  const baseMcpUrl = `http://127.0.0.1:${overview.serverPort}/mcp`;

  const copyText = (key: string, val: string) => {
    navigator.clipboard.writeText(val).catch(() => {});
    setCopiedId(key);
    onCopySuccess();
    setTimeout(() => setCopiedId((cur) => (cur === key ? null : cur)), 1600);
  };

  const renderStatusLabel = (s: SessionSummary) => {
    switch (s.status) {
      case "exporting":
        return `${t.statusExporting} ${Math.round((s.activeExport?.progress ?? 0) * 100)}%`;
      case "queued":
        return t.statusQueued;
      case "editing":
        return t.statusEditing;
      case "done":
        return t.statusDone;
      case "error":
        return t.statusError;
      default:
        return t.statusIdle;
    }
  };

  const statusDotColor = (s: SessionSummary) => {
    switch (s.status) {
      case "exporting":
        return "#f4f4f5";
      case "queued":
        return "#a1a1aa";
      case "editing":
        return "#38bdf8";
      case "done":
        return "#34d399";
      case "error":
        return "#ef4444";
      default:
        return "#52525b";
    }
  };

  return (
    <div className="studio-wall">
      <div className="studio-wall-head">
        <div>
          <h1 className="studio-wall-title">{t.studioWallTitle}</h1>
          <p className="studio-wall-sub">{t.studioWallSub}</p>
        </div>

        <div className="studio-wall-actions">
          <button
            className="btn"
            onClick={() => copyText("studio-base", baseMcpUrl)}
          >
            {copiedId === "studio-base" ? <Check size={12} color="#34d399" /> : <Copy size={12} />}
            <span>{copiedId === "studio-base" ? t.copiedShort : t.copyStudioMcp}</span>
          </button>
          <button className="btn btn-primary" onClick={onCreateSession}>
            <Plus size={13} />
            <span>{t.newSessionBtn}</span>
          </button>
        </div>
      </div>

      {/* Unified Monochrome Telemetry Strip (Swiss Editorial Grid — zero rainbow cards) */}
      <div className="studio-metrics-bar">
        <div className="studio-metric-cell">
          <span className="studio-metric-label">{t.statSessions}</span>
          <span className="studio-metric-val tabular">{overview.sessions.length}</span>
        </div>
        <div className="studio-metric-cell">
          <span className="studio-metric-label">{t.statExporting}</span>
          <span className="studio-metric-val tabular">{exportingCount}</span>
        </div>
        <div className="studio-metric-cell">
          <span className="studio-metric-label">{t.statTotalClips}</span>
          <span className="studio-metric-val tabular">{totalClips}</span>
        </div>
        <div className="studio-metric-cell">
          <span className="studio-metric-label">{t.statNvencSlots}</span>
          <span className="studio-metric-val tabular">
            {exportingCount} / {overview.maxNvenc}
          </span>
        </div>
        <div className="studio-metric-cell" style={{ flex: 1.5 }}>
          <span className="studio-metric-label">ENDPOINT</span>
          <span className="studio-metric-endpoint tabular">{baseMcpUrl}?session=&lt;id&gt;</span>
        </div>
      </div>

      {/* Strict Equal-Height Concurrent Session Grid */}
      <div className="studio-grid">
        {overview.sessions.map((s) => {
          const isCurrent = s.id === overview.activeSessionId;
          const job = s.activeExport;
          const isExportBusy = job && (job.state === "running" || job.state === "queued");

          return (
            <div
              key={s.id}
              className={`studio-card ${isCurrent ? "is-current" : ""}`}
            >
              {/* Header Strip */}
              <div className="studio-card-head">
                <div className="studio-card-title-wrap">
                  <span
                    className={`studio-dot ${s.status === "editing" || s.status === "exporting" ? "is-pulse" : ""}`}
                    style={{ background: statusDotColor(s) }}
                  />
                  <span className="studio-card-title" title={s.title}>
                    {s.title}
                  </span>
                  <span className="studio-agent-chip">{s.agentName}</span>
                  {s.controlMode === "human" && (
                    <span className="studio-human-chip">{t.badgeHumanControl}</span>
                  )}
                </div>
                <div style={{ display: "inline-flex", alignItems: "center", gap: 2 }}>
                  <button
                    className="btn-icon"
                    style={{ width: 22, height: 22 }}
                    title={t.popOutTitle}
                    onClick={() => onPopOutSession(s.id)}
                  >
                    <ExternalLink size={11.5} />
                  </button>
                  <button
                    className="btn-icon"
                    style={{ width: 22, height: 22 }}
                    title={t.closeSessionTitle}
                    onClick={() => onCloseSession(s.id)}
                  >
                    <X size={12} />
                  </button>
                </div>
              </div>

              {/* 16:9 Live Preview Viewport */}
              <div
                className="studio-card-preview"
                onClick={() => onInspectSession(s.id)}
              >
                {s.previewAssetId ? (
                  <img
                    src={`${mediaBaseUrl}/thumb/${s.previewAssetId}?session=${encodeURIComponent(s.id)}`}
                    alt={s.title}
                  />
                ) : (
                  <div className="studio-card-empty">
                    <Film size={20} style={{ opacity: 0.35 }} />
                    <span>{t.emptySessionPreview}</span>
                  </div>
                )}

                <div className="studio-card-scrim" />

                <span className="studio-preview-badge tabular">
                  <span
                    className="studio-dot"
                    style={{ width: 6, height: 6, background: statusDotColor(s) }}
                  />
                  {renderStatusLabel(s)}
                </span>

                <span className="studio-preview-res tabular">
                  {s.width}×{s.height} · {Math.round(s.fps)}fps · {formatDurationShort(s.duration)}
                </span>
              </div>

              {/* Unified Hairline Telemetry Row */}
              <div className="studio-card-stats">
                <div>
                  <span className="studio-stat-k">{t.clipsMetric}</span>
                  <span className="studio-stat-v tabular">{s.clipCount}</span>
                </div>
                <div>
                  <span className="studio-stat-k">{t.capsMetric}</span>
                  <span className="studio-stat-v tabular">{s.captionCount}</span>
                </div>
                <div style={{ flex: 1.8, minWidth: 0 }}>
                  <span className="studio-stat-k">{t.lastActionMetric}</span>
                  <span className="studio-stat-v studio-stat-trunc tabular" title={s.lastAction}>
                    {s.lastAction}
                  </span>
                </div>
              </div>

              {/* Live Export Bar (if any export job exists in this session) */}
              {job && (
                <div className="studio-card-export">
                  <div className="studio-export-row">
                    <span className="studio-export-label tabular">
                      {job.state === "done"
                        ? `${job.encoderUsed} · ${job.elapsedSecs.toFixed(1)}s`
                        : job.state === "queued"
                        ? t.statusQueued
                        : job.state === "failed"
                        ? t.statusError
                        : job.state === "cancelled"
                        ? t.exportCancelledStatus
                        : `${job.encoderUsed} · ${Math.round(job.progress * 100)}%`}
                    </span>
                    <div style={{ display: "inline-flex", gap: 4 }}>
                      {isExportBusy && (
                        <button
                          className="btn-ghost"
                          style={{ padding: "1px 6px", fontSize: 10.5, color: "#fca5a5" }}
                          onClick={() => onCancelSessionExport(s.id, job.id)}
                        >
                          <Square size={9} />
                          <span>{t.cancelExport}</span>
                        </button>
                      )}
                      {job.state === "done" && (
                        <button
                          className="btn-ghost"
                          style={{ padding: "1px 6px", fontSize: 10.5 }}
                          onClick={() => onOpenInExplorer(job.outputPath)}
                        >
                          <FolderOpen size={10.5} />
                          <span>{t.openLocation}</span>
                        </button>
                      )}
                    </div>
                  </div>
                  <div className="studio-progress-track">
                    <div
                      className="studio-progress-fill"
                      style={{
                        width: `${Math.round(job.progress * 100)}%`,
                        background:
                          job.state === "failed"
                            ? "#ef4444"
                            : job.state === "done"
                            ? "#34d399"
                            : "#f4f4f5",
                      }}
                    />
                  </div>
                </div>
              )}

              {/* Card Footer */}
              <div className="studio-card-foot">
                <button
                  className="btn"
                  style={{ flex: 1, justifyContent: "center", padding: "5px 8px", fontSize: 11 }}
                  onClick={() => copyText(s.id, s.mcpEndpoint)}
                  title={s.mcpEndpoint}
                >
                  {copiedId === s.id ? <Check size={11.5} color="#34d399" /> : <Copy size={11.5} />}
                  <span>{copiedId === s.id ? t.copiedShort : t.copySessionMcp}</span>
                </button>
                <button
                  className="btn"
                  style={{ padding: "5px 9px", fontSize: 11 }}
                  onClick={() => onPopOutSession(s.id)}
                  title={t.popOutTitle}
                >
                  <ExternalLink size={11.5} />
                  <span>{t.popOutWindow}</span>
                </button>
                <button
                  className="btn btn-primary"
                  style={{ flex: 0.9, justifyContent: "center", padding: "5px 8px", fontSize: 11 }}
                  onClick={() => onInspectSession(s.id)}
                >
                  <span>{t.inspectSession}</span>
                  <ArrowUpRight size={12} />
                </button>
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
};

import { useEffect, useMemo, useRef, useState } from "react";
import { ChevronLeft, ChevronRight, Headphones, Plus, Square, Trash2, X } from "lucide-react";
import { BEAT_RATE, type Beat, type Clip, type Project, type Snapshot } from "../types";
import { useI18n } from "../i18n";
import { inspect, motionError, run } from "./MotionWork";
import "./beat.css";

interface Props {
  project: Project;
  sessionId: string;
  clip: Clip | null;
  beatId: string;
  playhead: number;
  isPlaying: boolean;
  onSelect: (id: string) => void;
  onCommit: (s: Snapshot, id: string, at: number) => void;
  onClose: () => void;
  onListen: (at: number) => void;
}

type Op =
  | { op: "put"; beat: Beat }
  | { op: "delete"; id: string }
  | { op: "shift"; id: string; clip_id: string; sample: number }
  | { op: "snap"; id: string; clip_id: string };

type Confirmation = { action: Op; rev: number; from: number; to: number };
const seconds = (n: number) => (n / BEAT_RATE).toFixed(6).replace(/0{1,3}$/, "");
const samples = (time: number) => Math.round(time * BEAT_RATE);

export function BeatEditor(props: Props) {
  const { t } = useI18n();
  const b = t.beat;
  const { project, sessionId, playhead, beatId, clip, onSelect, onCommit } = props;
  const beats = useMemo(() => [...(project.beats ?? [])].sort((a, b) => a.sample - b.sample), [project.beats]);
  const music = useMemo(() => project.clips.filter(c => c.kind === "audio" && c.assetId), [project.clips]);
  const idx = Math.max(0, beats.findIndex(m => m.id === beatId));
  const beat = beats[idx] as Beat | undefined;
  const [clipId, setClipId] = useState(clip?.kind === "audio" ? clip.id : "");
  const active = music.find(c => c.id === clipId) ??
    music.find(c => beat && samples(c.start) <= beat.sample && beat.sample < samples(c.start + c.duration)) ?? music[0];
  const track = project.tracks.find(tr => tr.id === active?.trackId);
  const asset = project.assets.find(a => a.id === active?.assetId);
  const shiftBlocked = !active || active.speed !== 1 || !!active.linkId || track?.locked ||
    !asset?.hasAudio || asset.duration > 300.001;
  const muted = track?.muted || (!track?.solo && project.tracks.some(tr => tr.kind === "audio" && tr.solo));
  const [time, setTime] = useState("");
  const [label, setLabel] = useState("");
  const [strong, setStrong] = useState(false);
  const [locked, setLocked] = useState(false);
  const [pending, setPending] = useState<Confirmation>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const container = useRef<HTMLElement>(null);
  useEffect(() => {
    if (container.current?.parentElement) container.current.parentElement.scrollTop = 0;
  }, []);
  // Only reset on an actual edit, never on background snapshot refreshes.
  useEffect(() => {
    setTime(beat ? seconds(beat.sample) : "");
    setLabel(beat?.label ?? "");
    setStrong(beat?.strong ?? false);
    setLocked(beat?.locked ?? false);
    setPending(undefined);
    setError("");
  }, [beat?.id, beat?.label, beat?.sample, beat?.strong, beat?.locked]);

  const target = samples(Number(time));
  const at = samples(playhead);
  const valid = time !== "" && Number.isSafeInteger(target) && target >= 0;
  const moved = beat && valid && beat.sample !== target;
  const dirty = beat && (label !== beat.label || strong !== beat.strong || locked !== beat.locked);
  const first = Math.max(samples(active?.start ?? 0), beats[idx-1]?.sample ?? 0);
  const last = Math.min(active ? samples(active.start + active.duration) : Infinity, beats[idx+1]?.sample ?? Infinity);
  const current = beat?.sample ?? 0;
  const room = Math.min(target,current) >= first + 480 && Math.max(target,current) <= last - 480 &&
    Math.abs(current - target) <= BEAT_RATE / 2;
  const canShift = beat && active && !shiftBlocked && moved && !dirty && !locked &&
    room;
  const frozen = !!pending || busy;
  const frame = Math.round(target * project.fps / BEAT_RATE);
  const frameDelta = (frame / project.fps - target / BEAT_RATE) * 1000;

  async function submit(action: Op, confirmation?: Confirmation) {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      const rev = confirmation?.rev ?? (await inspect(sessionId, project.id)).projectRev;
      const preview = !confirmation && action.op !== "put";
      const result = await run<{ snapshot?: Snapshot; moves?: { from: number; to: number }[] }>(
        sessionId, "beat_patch", { project_id: project.id, expected_rev: rev, request_id: crypto.randomUUID(),
          dry_run: preview, ops: [action] });
      if (preview) {
        setPending({ action, rev, from: result.moves?.[0]?.from ?? samples(active?.start ?? 0),
          to: result.moves?.[0]?.to ?? beat?.sample ?? 0 });
        return;
      }
      const s = result.snapshot;
      if (!s) throw new Error(t.sceneConflict);
      const list = s.project.beats ?? [];
      const id = action.op === "put" ? action.beat.id : action.id;
      const edited = list.find(m => m.id === id) ?? list[Math.min(idx, list.length - 1)];
      setPending(undefined);
      onCommit(s, edited?.id ?? "", edited ? edited.sample / BEAT_RATE : playhead);
    } catch (e) {
      setPending(undefined);
      const detail = motionError(e, t);
      setError(detail.includes("Duplicate beat") ? b.duplicate :
        detail.includes("Audio clip would overlap") ? b.overlap :
        detail.includes("Beat shift must stay") ? b.limit : detail);
    } finally {
      setBusy(false);
    }
  }

  function add() {
    const hit = beats.find(m => m.sample === at);
    if (hit) return onSelect(hit.id);
    submit({ op: "put", beat: { id: crypto.randomUUID(), sample: at, label: b.open + " " + (beats.length + 1),
      strong: true, locked: false } });
  }

  const msg = pending?.action.op === "delete" ? b.removeHint :
    pending?.action.op === "snap" ? b.warnSnap : b.warnShift;
  return <section className="beat-editor" aria-label={b.title} ref={container} data-agent-target="beat-editor">
    <div className="beat-row">
      <strong>{b.title}</strong>
      <button className="btn-icon" onClick={props.onClose} title={b.close} aria-label={b.close}><X size={14} /></button>
    </div>
    <button className="btn" data-beat="add" onClick={add} disabled={frozen}>
      <Plus size={13} aria-hidden /> {b.add} <span className="tabular">{seconds(at)}</span>
    </button>
    {!beat && <p>{b.empty}</p>}
    {beat && <>
      <div className="beat-row">
        <button className="btn-icon" disabled={idx === 0 || frozen} title={b.previous} aria-label={b.previous}
          onClick={() => onSelect(beats[idx-1].id)}><ChevronLeft size={14} /></button>
        <select data-beat="choose" aria-label={b.choose} value={beat.id} disabled={frozen}
          onChange={e => onSelect(e.target.value)}>
          {beats.map(m => <option key={m.id} value={m.id}>{seconds(m.sample)} s · {m.label || b.open}</option>)}
        </select>
        <button className="btn-icon" disabled={idx === beats.length - 1 || frozen} title={b.next} aria-label={b.next}
          onClick={() => onSelect(beats[idx+1].id)}><ChevronRight size={14} /></button>
      </div>
      <div className="beat-pair">
        <label>{b.label}<input type="text" data-beat="label" maxLength={64} value={label}
          disabled={frozen} onChange={e => setLabel(e.target.value)} /></label>
        <label>{b.time}<input type="number" data-beat="time" min={0} step="0.001" value={time}
          disabled={frozen || beat.locked} onChange={e => setTime(e.target.value)} /></label>
      </div>
      <div className="beat-row">
        <label><input type="checkbox" data-beat="strong" checked={strong} disabled={frozen} onChange={e => setStrong(e.target.checked)} />{b.strong}</label>
        <label><input type="checkbox" data-beat="locked" checked={locked} disabled={frozen} onChange={e => setLocked(e.target.checked)} />{b.locked}</label>
        <button className="btn-icon" title={b.remove} aria-label={b.remove} data-beat="delete" disabled={frozen || beat.locked}
          onClick={() => submit({op:"delete", id:beat.id})}><Trash2 size={13} /></button>
      </div>
      <div className="beat-pair">
        <button className="btn" data-beat="earlier" disabled={frozen || beat.locked || !valid || target < 6000}
          onClick={() => setTime(seconds(target - 6000))}>{b.earlier}</button>
        <button className="btn" data-beat="later" disabled={frozen || beat.locked || !valid}
          onClick={() => setTime(seconds(target + 6000))}>{b.later}</button>
      </div>
      <div className="beat-row">
        <span className="tabular">{valid ? (target - beat.sample > 0 ? "+" : "") + ((target - beat.sample) / 48).toFixed(2) + " ms" : ""}</span>
        <button className="btn" data-beat="save" disabled={frozen || !valid || (!moved && !dirty)}
          onClick={() => submit({op:"put", beat:{...beat, sample:target, label, strong, locked}})}>{b.save}</button>
      </div>
      {valid && project.fps > 0 && <p className="beat-frame">
        {b.frame} <span className="tabular">{frame} ({frameDelta > 0.005 ? "+" : ""}{Math.abs(frameDelta) < 0.005 ? "0" : frameDelta.toFixed(2)} ms)</span>
      </p>}
      <div className="beat-row beat-divider">
        <strong>{b.clip}</strong>
        <button className="btn-ghost" data-beat="listen" disabled={!active || busy || (muted && !props.isPlaying)}
          onClick={() => props.onListen(beat.sample / BEAT_RATE)}>
          {props.isPlaying ? <Square size={11} /> : <Headphones size={13} />}
          {props.isPlaying ? b.pause : b.listen}
        </button>
      </div>
      {active ? <>
        <select data-beat="clip" aria-label={b.clip} disabled={frozen} value={active.id}
          onChange={e => { setClipId(e.target.value); setError(""); }}>
          {music.map(c => <option key={c.id} value={c.id}>{project.tracks.find(tr => tr.id === c.trackId)?.name} · {c.name} · {c.start.toFixed(3)} s</option>)}
        </select>
        {!pending && <div className="beat-pair">
          <button className="btn btn-primary" data-beat="shift" disabled={busy || !canShift}
            onClick={() => submit({op:"shift", id:beat.id, sample:target, clip_id:active.id})}>{b.shift}</button>
          <button className="btn" data-beat="snap" disabled={busy || track?.locked || !!active.linkId || moved || dirty || !valid || beat.sample === samples(active.start)}
            onClick={() => submit({op:"snap", id:beat.id, clip_id:active.id})}>{b.snap}</button>
        </div>}
        {muted && <p>{b.muted}</p>}
        {!pending && !busy && !error && <p>{shiftBlocked ? b.blocked : dirty ? b.unsaved :
          !valid ? b.invalid : locked ? b.unlock : !moved ? b.selectTime : !room ? b.limit : ""}</p>}
      </> : <p>{b.noClip}</p>}
      {pending && <div role="status" className="beat-confirm">
        <strong>{msg}</strong>
        {pending.action.op !== "delete" && <span className="tabular">{seconds(pending.from)} s → {seconds(pending.to)} s</span>}
        <div className="beat-row">
          <button className="btn-ghost" data-beat="cancel" disabled={busy} onClick={() => setPending(undefined)}>{b.cancel}</button>
          <button className="btn btn-primary" data-beat="apply" disabled={busy} onClick={() => submit(pending.action, pending)}>{b.apply}</button>
        </div>
      </div>}
    </>}
    {busy && <p role="status">{b.wait}</p>}
    {error && <p role="alert">{error}</p>}
  </section>;
}

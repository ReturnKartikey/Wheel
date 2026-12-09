import { invoke } from "@tauri-apps/api/core";
import { Camera, Plus, Scissors, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { fileBaseName, type FileFormat } from "../../types/formats";
import type { MediaInfoData, RectNorm, RedactionBox, RedactionStyle, ToolSessionPayload } from "../../types/models";
import {
  CheckboxControl,
  closeToolSession,
  formatTimecode,
  FormRow,
  MediaPlayerShell,
  RangeTrack,
  RectangleEditorCanvas,
  SidebarSection,
  TimecodeField,
  ToolShell,
} from "./ToolShell";

export function VideoSnapshotsTool({ session }: { session: ToolSessionPayload }) {
  const file = session.files[0];
  const [info, setInfo] = useState<MediaInfoData | null>(null);
  const [playhead, setPlayhead] = useState(0);
  const [frames, setFrames] = useState<{ time: number; thumb?: string }[]>([]);
  const [format, setFormat] = useState<FileFormat>("png");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<MediaInfoData>("cmd_probe_media", { path: file })
      .then(setInfo)
      .catch(() => {});
  }, [file]);

  const captureCurrent = async (atTime = playhead) => {
    const t = Math.max(0, Number(atTime.toFixed(2)));
    if (frames.some((f) => Math.abs(f.time - t) < 0.04)) return;
    setFrames((prev) => [...prev, { time: t }].sort((a, b) => a.time - b.time));
    const thumb = await invoke<string>("cmd_video_snapshot_preview", {
      path: file,
      seconds: t,
      maxEdge: 280,
    }).catch(() => undefined);
    if (thumb) {
      setFrames((prev) => prev.map((f) => (Math.abs(f.time - t) < 0.02 ? { ...f, thumb } : f)));
    }
  };

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_video_snapshots", {
      file,
      times: frames.map((f) => f.time),
      format,
    });
    closeToolSession(session.sessionId);
  };

  return (
    <ToolShell
      title="Save video frames"
      subtitle={fileBaseName(file)}
      applyLabel={`Export ${frames.length} frame${frames.length === 1 ? "" : "s"}`}
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      canApply={frames.length > 0}
      sidebar={
        <>
          <SidebarSection title="Capture">
            <button
              type="button"
              onClick={() => void captureCurrent(playhead)}
              className="ot-btn ot-btn-secondary w-full flex items-center justify-center gap-2 py-2 px-3 rounded-lg border border-[var(--ot-control-border)] text-[13px] font-medium"
            >
              <Camera className="w-4 h-4 text-[var(--ot-accent)]" />
              Capture at {formatTimecode(playhead)}
            </button>
            {info && info.duration > 1 && (
              <div className="grid grid-cols-2 gap-1.5">
                {[3, 5].map((count) => (
                  <button
                    key={count}
                    type="button"
                    onClick={() => {
                      for (let i = 0; i < count; i++) {
                        const t = (info.duration * (i + 0.5)) / count;
                        void captureCurrent(t);
                      }
                    }}
                    className="ot-btn ot-btn-secondary py-1.5 rounded-md border border-[var(--ot-control-border)] text-[11.5px]"
                  >
                    + {count} evenly spaced
                  </button>
                ))}
              </div>
            )}
          </SidebarSection>

          <SidebarSection title="Output format">
            <div className="grid grid-cols-3 gap-1.5">
              {(["png", "jpg", "webp"] as const).map((fmt) => (
                <button
                  key={fmt}
                  type="button"
                  onClick={() => setFormat(fmt)}
                  className={`ot-btn py-1.5 rounded-md border text-[12px] uppercase font-medium ${
                    format === fmt
                      ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)] text-[var(--ot-accent)]"
                      : "border-[var(--ot-control-border)] bg-[var(--ot-control)]"
                  }`}
                >
                  {fmt}
                </button>
              ))}
            </div>
          </SidebarSection>

          <SidebarSection title={`Captured (${frames.length})`}>
            {frames.length === 0 ? (
              <p className="text-[12px] text-[var(--ot-ink-muted)]">
                Scrub the video and capture any frames you want to export.
              </p>
            ) : (
              <div className="space-y-1.5 max-h-[240px] overflow-y-auto">
                {frames.map((f) => (
                  <div
                    key={f.time}
                    className="flex items-center justify-between gap-2 p-1.5 rounded-lg border border-[var(--ot-card-border)] bg-[var(--ot-control)]"
                  >
                    <div className="flex items-center gap-2 min-w-0">
                      {f.thumb ? (
                        <img
                          src={f.thumb}
                          alt={formatTimecode(f.time)}
                          className="w-12 h-8 object-cover rounded shrink-0 bg-black"
                        />
                      ) : (
                        <div className="w-12 h-8 rounded bg-black/20 shrink-0" />
                      )}
                      <span className="text-[12px] ot-tabular font-medium">
                        {formatTimecode(f.time)}
                      </span>
                    </div>
                    <button
                      type="button"
                      aria-label={`Remove frame at ${formatTimecode(f.time)}`}
                      onClick={() => setFrames((prev) => prev.filter((x) => x.time !== f.time))}
                      className="text-rose-500 p-1 rounded hover:bg-rose-500/15"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                ))}
              </div>
            )}
          </SidebarSection>
        </>
      }
    >
      <MediaPlayerShell kind="video" filePath={file} fps={info?.frameRate || 30} onTimeUpdate={setPlayhead} />
    </ToolShell>
  );
}

export function SplitVideoTool({ session }: { session: ToolSessionPayload }) {
  const file = session.files[0];
  const playerRef = useRef<HTMLVideoElement | null>(null);
  const [info, setInfo] = useState<MediaInfoData | null>(null);
  const [duration, setDuration] = useState(0);
  const [playhead, setPlayhead] = useState(0);
  const [points, setPoints] = useState<number[]>([]);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<MediaInfoData>("cmd_probe_media", { path: file })
      .then((res) => {
        setInfo(res);
        if (res.duration > 0) setDuration(res.duration);
      })
      .catch(() => {});
  }, [file]);

  const addSplit = (t = playhead) => {
    if (duration <= 0) return;
    const clamped = Math.max(0.2, Math.min(duration - 0.2, Number(t.toFixed(2))));
    if (points.some((p) => Math.abs(p - clamped) < 0.2)) return;
    setPoints((prev) => [...prev, clamped].sort((a, b) => a - b));
  };

  const splitEqual = (parts: number) => {
    if (duration <= 0 || parts < 2) return;
    const pts: number[] = [];
    for (let i = 1; i < parts; i++) {
      pts.push(Number(((duration * i) / parts).toFixed(2)));
    }
    setPoints(pts);
  };

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_split_video", { file, points, duration });
    closeToolSession(session.sessionId);
  };

  return (
    <ToolShell
      title="Split video"
      subtitle={fileBaseName(file)}
      applyLabel={points.length === 0 ? "Add cut points" : `Split into ${points.length + 1} clips`}
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      canApply={points.length > 0 && duration > 0}
      stageFooter={
        <RangeTrack
          duration={Math.max(1, duration)}
          playhead={playhead}
          markers={points}
          onSeek={(sec) => {
            setPlayhead(sec);
            if (playerRef.current) playerRef.current.currentTime = sec;
          }}
        />
      }
      sidebar={
        <>
          <SidebarSection title="Split points">
            <button
              type="button"
              onClick={() => addSplit(playhead)}
              className="ot-btn ot-btn-secondary w-full flex items-center justify-center gap-2 py-2 px-3 rounded-lg border border-[var(--ot-control-border)] text-[13px] font-medium"
            >
              <Scissors className="w-4 h-4 text-[var(--ot-accent)]" />
              Split at {formatTimecode(playhead)}
            </button>

            <div className="grid grid-cols-3 gap-1.5">
              {[2, 3, 4].map((n) => (
                <button
                  key={n}
                  type="button"
                  onClick={() => splitEqual(n)}
                  className="ot-btn ot-btn-secondary py-1.5 rounded-md border border-[var(--ot-control-border)] text-[11.5px]"
                >
                  {n} equal
                </button>
              ))}
            </div>
          </SidebarSection>

          <SidebarSection title={`Cuts (${points.length})`}>
            {points.length === 0 ? (
              <p className="text-[12px] text-[var(--ot-ink-muted)]">
                Add at least one cut marker to split the video into separate MP4 clips.
              </p>
            ) : (
              <div className="space-y-1.5 max-h-[240px] overflow-y-auto">
                {points.map((pt, i) => (
                  <div
                    key={pt}
                    className="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg border border-[var(--ot-card-border)] bg-[var(--ot-control)] text-[12px] ot-tabular"
                  >
                    <span>
                      Cut #{i + 1} · <strong>{formatTimecode(pt)}</strong>
                    </span>
                    <button
                      type="button"
                      aria-label={`Remove cut at ${formatTimecode(pt)}`}
                      onClick={() => setPoints((prev) => prev.filter((x) => x !== pt))}
                      className="text-rose-500 p-0.5 rounded hover:bg-rose-500/15"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                ))}
              </div>
            )}
          </SidebarSection>
        </>
      }
    >
      <MediaPlayerShell
        kind="video"
        filePath={file}
        fps={info?.frameRate || 30}
        playerRef={playerRef as React.RefObject<HTMLVideoElement | HTMLAudioElement | null>}
        onTimeUpdate={setPlayhead}
        onLoadedMetadata={(d) => {
          if (d > 0 && duration <= 0) setDuration(d);
        }}
      />
    </ToolShell>
  );
}

export function RedactVideoTool({ session }: { session: ToolSessionPayload }) {
  const file = session.files[0];
  const [info, setInfo] = useState<MediaInfoData | null>(null);
  const [vidDims, setVidDims] = useState<{ w: number; h: number }>({ w: 1920, h: 1080 });
  const [duration, setDuration] = useState(0);
  const [playhead, setPlayhead] = useState(0);
  const [boxes, setBoxes] = useState<RedactionBox[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [defaultStyle, setDefaultStyle] = useState<RedactionStyle>("blur");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<MediaInfoData>("cmd_probe_media", { path: file })
      .then((res) => {
        setInfo(res);
        if (res.width > 0 && res.height > 0) setVidDims({ w: res.width, h: res.height });
        if (res.duration > 0) setDuration(res.duration);
      })
      .catch(() => {});
  }, [file]);

  const addBox = (rect: RectNorm) => {
    const id = `rv-${Date.now()}-${boxes.length + 1}`;
    const next: RedactionBox = {
      id,
      rect: {
        x: Math.min(0.84, rect.x),
        y: Math.min(0.88, rect.y),
        width: rect.width,
        height: rect.height,
      },
      style: defaultStyle,
      color: "#000000",
      start: 0,
      end: null,
      label: `Mask ${boxes.length + 1}`,
    };
    setBoxes((prev) => [...prev, next]);
    setSelectedId(id);
  };

  const selected = boxes.find((b) => b.id === selectedId) ?? null;
  const updateSelected = (patch: Partial<RedactionBox>) => {
    if (!selectedId) return;
    setBoxes((prev) => prev.map((b) => (b.id === selectedId ? { ...b, ...patch } : b)));
  };

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_redact_video", { file, redactions: boxes });
    closeToolSession(session.sessionId);
  };

  return (
    <ToolShell
      title="Redact video"
      subtitle={`${fileBaseName(file)} · Click video to place mask`}
      applyLabel="Export redacted video"
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      canApply={boxes.length > 0}
      sidebar={
        <>
          <SidebarSection
            title={`Masks (${boxes.length})`}
            action={
              <button
                type="button"
                onClick={() => addBox({ x: 0.25, y: 0.25, width: 0.24, height: 0.14 })}
                className="ot-btn ot-btn-secondary inline-flex items-center gap-1 px-2 py-0.5 rounded border border-[var(--ot-control-border)] text-[11px]"
              >
                <Plus className="w-3 h-3" /> Add mask
              </button>
            }
          >
            <div className="space-y-1.5 max-h-[160px] overflow-y-auto">
              {boxes.map((b) => (
                <div
                  key={b.id}
                  onClick={() => setSelectedId(b.id)}
                  className={`flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-lg border cursor-pointer text-[12px] ${
                    b.id === selectedId
                      ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)]"
                      : "border-[var(--ot-card-border)] bg-[var(--ot-control)]"
                  }`}
                >
                  <span className="truncate font-medium">
                    {b.label} · {b.style}
                  </span>
                  <button
                    type="button"
                    aria-label={`Delete ${b.label}`}
                    onClick={(e) => {
                      e.stopPropagation();
                      setBoxes((prev) => prev.filter((x) => x.id !== b.id));
                      if (selectedId === b.id) setSelectedId(null);
                    }}
                    className="text-rose-500 p-0.5 rounded"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              ))}
            </div>
          </SidebarSection>

          <SidebarSection title="Mask effect">
            <div className="grid grid-cols-3 gap-1.5">
              {(["solid", "blur", "pixelate"] as const).map((style) => {
                const active = (selected ? selected.style : defaultStyle) === style;
                return (
                  <button
                    key={style}
                    type="button"
                    onClick={() => {
                      setDefaultStyle(style);
                      if (selected) updateSelected({ style });
                    }}
                    className={`ot-btn py-1.5 rounded-md border text-[12px] font-medium capitalize ${
                      active
                        ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)] text-[var(--ot-accent)]"
                        : "border-[var(--ot-control-border)] bg-[var(--ot-control)]"
                    }`}
                  >
                    {style}
                  </button>
                );
              })}
            </div>
          </SidebarSection>

          {selected && (
            <SidebarSection title="Time window">
              <CheckboxControl
                id="mask-full-dur"
                label="Apply to entire video"
                checked={selected.end === null && selected.start === 0}
                onChange={(checked) => {
                  if (checked) {
                    updateSelected({ start: 0, end: null });
                  } else {
                    updateSelected({
                      start: Math.max(0, playhead),
                      end: Math.min(duration || 10, playhead + 3),
                    });
                  }
                }}
              />
              {!(selected.end === null && selected.start === 0) && (
                <div className="space-y-2 pt-1">
                  <TimecodeField
                    label="Mask start"
                    seconds={selected.start}
                    maxSeconds={duration || undefined}
                    playheadSeconds={playhead}
                    onChange={(start) => updateSelected({ start })}
                  />
                  <TimecodeField
                    label="Mask end"
                    seconds={selected.end ?? duration}
                    maxSeconds={duration || undefined}
                    playheadSeconds={playhead}
                    onChange={(end) => updateSelected({ end })}
                  />
                </div>
              )}
            </SidebarSection>
          )}

          {selected?.style === "solid" && (
            <FormRow label="Box fill" htmlFor="vredact-col">
              <input
                id="vredact-col"
                type="color"
                value={selected.color}
                onChange={(e) => updateSelected({ color: e.target.value })}
                className="w-10 h-7 rounded cursor-pointer border border-[var(--ot-control-border)] bg-transparent"
              />
            </FormRow>
          )}
        </>
      }
    >
      <MediaPlayerShell
        kind="video"
        filePath={file}
        fps={info?.frameRate || 30}
        onTimeUpdate={setPlayhead}
        onLoadedMetadata={(d, w, h) => {
          if (d > 0) setDuration(d);
          if (w > 0 && h > 0) setVidDims({ w, h });
        }}
        overlay={
          <RectangleEditorCanvas
            mode="redact"
            contentWidth={vidDims.w}
            contentHeight={vidDims.h}
            boxes={boxes}
            selectedId={selectedId}
            onSelect={setSelectedId}
            onChangeBoxes={setBoxes}
            onCreateBox={addBox}
          >
            <div />
          </RectangleEditorCanvas>
        }
      />
    </ToolShell>
  );
}

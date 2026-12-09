import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import { fileBaseName } from "../../types/formats";
import type { MediaInfoData, RectNorm, ToolSessionPayload } from "../../types/models";
import {
  CheckboxControl,
  closeToolSession,
  formatTimecode,
  LabeledSlider,
  MediaPlayerShell,
  OrderedFileList,
  RangeTrack,
  RectangleEditorCanvas,
  SidebarSection,
  TimecodeField,
  ToolShell,
  FormShell,
} from "./ToolShell";

export function TrimVideoTool({ session }: { session: ToolSessionPayload }) {
  const file = session.files[0];
  const playerRef = useRef<HTMLVideoElement | null>(null);
  const [info, setInfo] = useState<MediaInfoData | null>(null);
  const [duration, setDuration] = useState(0);
  const [start, setStart] = useState(0);
  const [end, setEnd] = useState(0);
  const [playhead, setPlayhead] = useState(0);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<MediaInfoData>("cmd_probe_media", { path: file })
      .then((res) => {
        setInfo(res);
        if (res.duration > 0) {
          setDuration(res.duration);
          setEnd(res.duration);
        }
      })
      .catch(() => {});
  }, [file]);

  const seek = (sec: number) => {
    setPlayhead(sec);
    if (playerRef.current) playerRef.current.currentTime = sec;
  };

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_trim_video", { file, start, end });
    closeToolSession(session.sessionId);
  };

  return (
    <ToolShell
      title="Trim video"
      subtitle={`${fileBaseName(file)}${info ? ` · ${info.width}×${info.height}` : ""}`}
      applyLabel={`Trim (${formatTimecode(Math.max(0, end - start))})`}
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      canApply={duration > 0 && end > start + 0.05}
      stageFooter={
        <div className="space-y-1.5">
          <RangeTrack
            duration={Math.max(1, duration)}
            playhead={playhead}
            start={start}
            end={end}
            onSeek={seek}
            onChangeRange={(s, e) => {
              setStart(s);
              setEnd(e);
            }}
          />
          <div className="flex justify-between text-[11px] text-[var(--ot-ink-muted)] ot-tabular">
            <span>Start: {formatTimecode(start)}</span>
            <span>Selection: {formatTimecode(Math.max(0, end - start))}</span>
            <span>End: {formatTimecode(end)}</span>
          </div>
        </div>
      }
      sidebar={
        <>
          <SidebarSection title="Trim range">
            <TimecodeField
              label="Start time"
              seconds={start}
              maxSeconds={Math.max(0, end - 0.1)}
              playheadSeconds={playhead}
              onChange={(s) => {
                setStart(s);
                seek(s);
              }}
            />
            <TimecodeField
              label="End time"
              seconds={end}
              maxSeconds={duration || undefined}
              playheadSeconds={playhead}
              onChange={(e) => {
                setEnd(Math.max(start + 0.1, e));
                seek(e);
              }}
            />
          </SidebarSection>

          <SidebarSection title="Source stream">
            <div className="text-[12px] text-[var(--ot-ink-muted)] ot-tabular space-y-1">
              <div>Duration: {formatTimecode(duration)}</div>
              {info && (
                <>
                  <div>
                    Resolution: {info.width}×{info.height} · {info.frameRate.toFixed(1)} fps
                  </div>
                  <div>Audio track: {info.hasAudio ? "Included" : "Muted / None"}</div>
                </>
              )}
            </div>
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
          if (d > 0 && duration <= 0) {
            setDuration(d);
            setEnd(d);
          }
        }}
      />
    </ToolShell>
  );
}

export function CropVideoTool({ session }: { session: ToolSessionPayload }) {
  const file = session.files[0];
  const [info, setInfo] = useState<MediaInfoData | null>(null);
  const [vidDims, setVidDims] = useState<{ w: number; h: number }>({ w: 1920, h: 1080 });
  const [rect, setRect] = useState<RectNorm>({ x: 0.1, y: 0.1, width: 0.8, height: 0.8 });
  const [aspect, setAspect] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<MediaInfoData>("cmd_probe_media", { path: file })
      .then((res) => {
        setInfo(res);
        if (res.width > 0 && res.height > 0) {
          setVidDims({ w: res.width, h: res.height });
        }
      })
      .catch(() => {});
  }, [file]);

  const xPx = Math.round((rect.x * vidDims.w) / 2) * 2;
  const yPx = Math.round((rect.y * vidDims.h) / 2) * 2;
  const wPx = Math.max(16, Math.round((rect.width * vidDims.w) / 2) * 2);
  const hPx = Math.max(16, Math.round((rect.height * vidDims.h) / 2) * 2);

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_crop_video", {
      file,
      x: xPx,
      y: yPx,
      width: wPx,
      height: hPx,
      outWidth: null,
      outHeight: null,
    });
    closeToolSession(session.sessionId);
  };

  return (
    <ToolShell
      title="Crop video"
      subtitle={`${fileBaseName(file)} · ${vidDims.w}×${vidDims.h}`}
      applyLabel={`Crop to ${wPx}×${hPx}`}
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      sidebar={
        <>
          <SidebarSection title="Aspect ratio">
            <div className="grid grid-cols-3 gap-1.5">
              {[
                { label: "Free", val: null },
                { label: "16:9", val: 16 / 9 },
                { label: "9:16", val: 9 / 16 },
                { label: "1:1", val: 1 },
                { label: "4:3", val: 4 / 3 },
                { label: "4:5", val: 4 / 5 },
              ].map((ar) => {
                const active =
                  (ar.val === null && aspect === null) ||
                  (ar.val !== null && aspect !== null && Math.abs(ar.val - aspect) < 0.01);
                return (
                  <button
                    key={ar.label}
                    type="button"
                    onClick={() => {
                      setAspect(ar.val);
                      if (ar.val) {
                        const vidRatio = vidDims.w / Math.max(1, vidDims.h);
                        const normRatio = ar.val / vidRatio;
                        let nw = Math.min(0.85, rect.width);
                        let nh = nw / normRatio;
                        if (nh > 0.85) {
                          nh = 0.85;
                          nw = nh * normRatio;
                        }
                        setRect({
                          x: Math.max(0, (1 - nw) / 2),
                          y: Math.max(0, (1 - nh) / 2),
                          width: nw,
                          height: nh,
                        });
                      }
                    }}
                    className={`ot-btn py-1.5 rounded-md border text-[12px] ot-tabular ${
                      active
                        ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)] text-[var(--ot-accent)] font-medium"
                        : "border-[var(--ot-control-border)] bg-[var(--ot-control)]"
                    }`}
                  >
                    {ar.label}
                  </button>
                );
              })}
            </div>
          </SidebarSection>

          <SidebarSection title="Output rectangle">
            <div className="ot-card p-3 space-y-1 text-[12px] ot-tabular text-[var(--ot-ink-muted)]">
              <div>Origin: {xPx}, {yPx} px</div>
              <div>Size: {wPx} × {hPx} px</div>
            </div>
            <button
              type="button"
              onClick={() => {
                setAspect(null);
                setRect({ x: 0, y: 0, width: 1, height: 1 });
              }}
              className="ot-btn ot-btn-secondary w-full py-1.5 rounded-lg border border-[var(--ot-control-border)] text-[12px]"
            >
              Reset full frame
            </button>
          </SidebarSection>
        </>
      }
    >
      <MediaPlayerShell
        kind="video"
        filePath={file}
        fps={info?.frameRate || 30}
        onLoadedMetadata={(_, w, h) => {
          if (w > 0 && h > 0) setVidDims({ w, h });
        }}
        overlay={
          <RectangleEditorCanvas
            mode="crop"
            contentWidth={vidDims.w}
            contentHeight={vidDims.h}
            rect={rect}
            aspectRatio={aspect}
            onChange={setRect}
          >
            <div />
          </RectangleEditorCanvas>
        }
      />
    </ToolShell>
  );
}

export function VideoSpeedTool({ session }: { session: ToolSessionPayload }) {
  const file = session.files[0];
  const [info, setInfo] = useState<MediaInfoData | null>(null);
  const [factor, setFactor] = useState(1.5);
  const [preservePitch, setPreservePitch] = useState(true);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<MediaInfoData>("cmd_probe_media", { path: file })
      .then(setInfo)
      .catch(() => {});
  }, [file]);

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_video_speed", { file, factor, preservePitch });
    closeToolSession(session.sessionId);
  };

  return (
    <ToolShell
      title="Change video speed"
      subtitle={fileBaseName(file)}
      applyLabel={`Export at ${factor}×`}
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      sidebar={
        <>
          <SidebarSection title="Speed multiplier">
            <div className="grid grid-cols-3 gap-1.5">
              {[0.25, 0.5, 0.75, 1.25, 1.5, 2, 3, 4].map((p) => (
                <button
                  key={p}
                  type="button"
                  onClick={() => setFactor(p)}
                  className={`ot-btn py-1.5 rounded-md border text-[12px] ot-tabular ${
                    Math.abs(factor - p) < 0.01
                      ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)] text-[var(--ot-accent)] font-medium"
                      : "border-[var(--ot-control-border)] bg-[var(--ot-control)]"
                  }`}
                >
                  {p}×
                </button>
              ))}
            </div>
            <LabeledSlider
              label="Custom speed"
              value={factor}
              min={0.25}
              max={4}
              step={0.05}
              defaultValue={1}
              formatValue={(v) => `${v.toFixed(2)}×`}
              onChange={setFactor}
            />
          </SidebarSection>

          <SidebarSection title="Audio">
            <CheckboxControl
              id="speed-pitch"
              label="Preserve audio pitch"
              checked={preservePitch}
              onChange={setPreservePitch}
            />
          </SidebarSection>

          {info && (
            <SidebarSection title="Estimated duration">
              <div className="text-[12.5px] text-[var(--ot-ink-muted)] ot-tabular">
                {formatTimecode(info.duration)} → {formatTimecode(info.duration / Math.max(0.25, factor))}
              </div>
            </SidebarSection>
          )}
        </>
      }
    >
      <MediaPlayerShell
        kind="video"
        filePath={file}
        fps={info?.frameRate || 30}
        playbackRate={factor}
      />
    </ToolShell>
  );
}

export function JoinVideosTool({ session }: { session: ToolSessionPayload }) {
  const [files, setFiles] = useState<string[]>(session.files);
  const [busy, setBusy] = useState(false);

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_join_videos", { files });
    closeToolSession(session.sessionId);
  };

  return (
    <FormShell
      title="Join videos"
      subtitle="Concatenate clips seamlessly in order"
      applyLabel={`Join ${files.length} videos`}
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      canApply={files.length >= 2}
    >
      <OrderedFileList
        files={files}
        onChange={setFiles}
        minFiles={2}
        extensions={["mp4", "mov", "mkv", "webm", "avi", "wmv", "m4v"]}
        filterName="Videos"
      />
      <p className="text-[12px] text-[var(--ot-ink-muted)]">
        Clips with differing resolutions or frame rates are normalized automatically to match the first clip cleanly without stretching.
      </p>
    </FormShell>
  );
}

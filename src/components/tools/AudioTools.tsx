import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { Plus, Trash2, VolumeX, Wand2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { fileBaseName } from "../../types/formats";
import type { MediaInfoData, ToolSessionPayload } from "../../types/models";
import {
  closeToolSession,
  formatTimecode,
  FormRow,
  FormShell,
  LabeledSlider,
  MediaPlayerShell,
  RangeTrack,
  SidebarSection,
  TimecodeField,
  ToolShell,
} from "./ToolShell";

export function NormalizeAudioTool({ session }: { session: ToolSessionPayload }) {
  const file = session.files[0];
  const [targetLufs, setTargetLufs] = useState(-14);
  const [range, setRange] = useState(11);
  const [truePeak, setTruePeak] = useState(-1);
  const [measured, setMeasured] = useState<{
    integrated: number;
    truePeak: number;
    range: number;
  } | null>(null);
  const [analyzing, setAnalyzing] = useState(true);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<{ integrated: number; truePeak: number; range: number } | null>(
      "cmd_measure_audio_loudness",
      { path: file }
    )
      .then(setMeasured)
      .catch(() => {})
      .finally(() => setAnalyzing(false));
  }, [file]);

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_normalize_audio", {
      files: session.files,
      targetLufs,
      range,
      truePeak,
    });
    closeToolSession(session.sessionId);
  };

  return (
    <FormShell
      title="Normalize volume"
      subtitle={
        session.files.length === 1
          ? fileBaseName(file)
          : `${session.files.length} audio files`
      }
      applyLabel="Normalize audio"
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
    >
      <MediaPlayerShell kind="audio" filePath={file} />

      <div className="ot-card p-4 space-y-2">
        <div className="text-[12px] font-semibold uppercase tracking-wider text-[var(--ot-ink-muted)]">
          Source loudness
        </div>
        {analyzing ? (
          <div className="text-[13px] text-[var(--ot-ink-muted)]">Measuring EBU R128 loudness…</div>
        ) : measured ? (
          <div className="grid grid-cols-3 gap-3 text-[13px] ot-tabular">
            <div>
              <div className="text-[11px] text-[var(--ot-ink-subtle)]">Integrated</div>
              <div className="font-semibold">{measured.integrated.toFixed(1)} LUFS</div>
            </div>
            <div>
              <div className="text-[11px] text-[var(--ot-ink-subtle)]">True peak</div>
              <div className="font-semibold">{measured.truePeak.toFixed(1)} dBTP</div>
            </div>
            <div>
              <div className="text-[11px] text-[var(--ot-ink-subtle)]">Loudness range</div>
              <div className="font-semibold">{measured.range.toFixed(1)} LU</div>
            </div>
          </div>
        ) : (
          <div className="text-[12.5px] text-[var(--ot-ink-muted)]">
            Install or configure FFmpeg in Settings → Formats to measure and normalize loudness.
          </div>
        )}
      </div>

      <div className="ot-card p-4 space-y-3">
        <div className="text-[12px] font-semibold uppercase tracking-wider text-[var(--ot-ink-muted)]">
          Target loudness preset
        </div>
        <div className="grid grid-cols-3 gap-2">
          {[
            { label: "Streaming", lufs: -14, tp: -1, desc: "-14 LUFS" },
            { label: "Podcast", lufs: -16, tp: -1.5, desc: "-16 LUFS" },
            { label: "Broadcast", lufs: -23, tp: -2, desc: "-23 LUFS" },
          ].map((p) => (
            <button
              key={p.label}
              type="button"
              onClick={() => {
                setTargetLufs(p.lufs);
                setTruePeak(p.tp);
              }}
              className={`ot-btn text-left p-2.5 rounded-xl border ${
                targetLufs === p.lufs
                  ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)]"
                  : "border-[var(--ot-control-border)] bg-[var(--ot-control)]"
              }`}
            >
              <div className="text-[13px] font-semibold">{p.label}</div>
              <div className="text-[11.5px] text-[var(--ot-ink-muted)] ot-tabular">{p.desc}</div>
            </button>
          ))}
        </div>

        <LabeledSlider
          label="Target Integrated (LUFS)"
          value={targetLufs}
          min={-30}
          max={-5}
          step={0.5}
          defaultValue={-14}
          formatValue={(v) => `${v.toFixed(1)} LUFS`}
          onChange={setTargetLufs}
        />
        <LabeledSlider
          label="Loudness Range (LRA)"
          value={range}
          min={1}
          max={20}
          step={0.5}
          defaultValue={11}
          formatValue={(v) => `${v.toFixed(1)} LU`}
          onChange={setRange}
        />
        <LabeledSlider
          label="Maximum True Peak"
          value={truePeak}
          min={-6}
          max={0}
          step={0.5}
          defaultValue={-1}
          formatValue={(v) => `${v.toFixed(1)} dBTP`}
          onChange={setTruePeak}
        />
      </div>
    </FormShell>
  );
}

export function AudioVisualizerTool({ session }: { session: ToolSessionPayload }) {
  const file = session.files[0];
  const [style, setStyle] = useState<"waveform" | "bars" | "stillImage">("bars");
  const [orientation, setOrientation] = useState<"landscape" | "portrait" | "square">("landscape");
  const [accentHex, setAccentHex] = useState("#ff5e1a");
  const [bgHex, setBgHex] = useState("#121316");
  const [imagePath, setImagePath] = useState<string | null>(null);
  const [waveform, setWaveform] = useState<number[]>([]);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<number[]>("cmd_get_audio_waveform", { path: file, buckets: 48 })
      .then(setWaveform)
      .catch(() => {});
  }, [file]);

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_audio_visualizer", {
      file,
      style,
      orientation,
      accentHex,
      bgHex,
      imagePath,
    });
    closeToolSession(session.sessionId);
  };

  const aspectClass =
    orientation === "landscape"
      ? "aspect-video w-[92%]"
      : orientation === "portrait"
      ? "aspect-[9/16] h-[88%]"
      : "aspect-square h-[82%]";

  return (
    <ToolShell
      title="Audio visualizer"
      subtitle={fileBaseName(file)}
      applyLabel="Render MP4 video"
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      stageFooter={<MediaPlayerShell kind="audio" filePath={file} />}
      sidebar={
        <>
          <SidebarSection title="Visualizer style">
            <div className="grid grid-cols-3 gap-1.5">
              {[
                { id: "bars" as const, label: "Bars" },
                { id: "waveform" as const, label: "Wave" },
                { id: "stillImage" as const, label: "Artwork" },
              ].map((s) => (
                <button
                  key={s.id}
                  type="button"
                  onClick={() => setStyle(s.id)}
                  className={`ot-btn py-1.5 rounded-lg border text-[12px] font-medium ${
                    style === s.id
                      ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)] text-[var(--ot-accent)]"
                      : "border-[var(--ot-control-border)] bg-[var(--ot-control)]"
                  }`}
                >
                  {s.label}
                </button>
              ))}
            </div>
          </SidebarSection>

          <SidebarSection title="Aspect ratio">
            <div className="grid grid-cols-3 gap-1.5">
              {[
                { id: "landscape" as const, label: "16:9" },
                { id: "square" as const, label: "1:1" },
                { id: "portrait" as const, label: "9:16" },
              ].map((o) => (
                <button
                  key={o.id}
                  type="button"
                  onClick={() => setOrientation(o.id)}
                  className={`ot-btn py-1.5 rounded-lg border text-[12px] font-medium ot-tabular ${
                    orientation === o.id
                      ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)] text-[var(--ot-accent)]"
                      : "border-[var(--ot-control-border)] bg-[var(--ot-control)]"
                  }`}
                >
                  {o.label}
                </button>
              ))}
            </div>
          </SidebarSection>

          <SidebarSection title="Colors & cover">
            <div className="grid grid-cols-2 gap-3">
              <FormRow label="Accent" htmlFor="vis-accent">
                <input
                  id="vis-accent"
                  type="color"
                  value={accentHex}
                  onChange={(e) => setAccentHex(e.target.value)}
                  className="w-full h-8 rounded cursor-pointer border border-[var(--ot-control-border)] bg-transparent"
                />
              </FormRow>
              <FormRow label="Background" htmlFor="vis-bg">
                <input
                  id="vis-bg"
                  type="color"
                  value={bgHex}
                  onChange={(e) => setBgHex(e.target.value)}
                  className="w-full h-8 rounded cursor-pointer border border-[var(--ot-control-border)] bg-transparent"
                />
              </FormRow>
            </div>
            {style === "stillImage" && (
              <button
                type="button"
                onClick={async () => {
                  const picked = await open({
                    filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp"] }],
                  });
                  if (typeof picked === "string") setImagePath(picked);
                }}
                className="ot-btn ot-btn-secondary w-full py-1.5 px-3 rounded-lg border border-[var(--ot-control-border)] text-[12px]"
              >
                {imagePath ? fileBaseName(imagePath) : "Choose cover artwork…"}
              </button>
            )}
          </SidebarSection>
        </>
      }
    >
      <div
        style={{ backgroundColor: bgHex }}
        className={`${aspectClass} rounded-xl shadow-2xl border border-white/10 flex flex-col items-center justify-center p-6 relative overflow-hidden`}
      >
        <div className="flex items-center justify-center gap-1 w-full h-32">
          {(waveform.length > 0 ? waveform : Array.from({ length: 40 }, (_, i) => 0.25 + ((i * 7) % 10) / 15)).map(
            (v, i) => (
              <div
                key={i}
                style={{
                  height: `${Math.max(8, v * 100)}%`,
                  backgroundColor: accentHex,
                  borderRadius: style === "bars" ? "3px" : "9999px",
                  width: style === "bars" ? "10px" : "4px",
                  opacity: style === "stillImage" ? 0.45 : 0.92,
                }}
              />
            )
          )}
        </div>
        <div className="mt-4 text-[13px] font-medium text-white/80 truncate max-w-full">
          {fileBaseName(file)}
        </div>
      </div>
    </ToolShell>
  );
}

export function TrimAudioTool({ session }: { session: ToolSessionPayload }) {
  const file = session.files[0];
  const playerRef = useRef<HTMLAudioElement | null>(null);
  const [duration, setDuration] = useState(0);
  const [start, setStart] = useState(0);
  const [end, setEnd] = useState(0);
  const [playhead, setPlayhead] = useState(0);
  const [waveform, setWaveform] = useState<number[]>([]);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<MediaInfoData>("cmd_probe_media", { path: file })
      .then((res) => {
        if (res.duration > 0) {
          setDuration(res.duration);
          setEnd(res.duration);
        }
      })
      .catch(() => {});
    invoke<number[]>("cmd_get_audio_waveform", { path: file, buckets: 120 })
      .then(setWaveform)
      .catch(() => {});
  }, [file]);

  const seek = (sec: number) => {
    setPlayhead(sec);
    if (playerRef.current) playerRef.current.currentTime = sec;
  };

  const detectSilence = async () => {
    const res = await invoke<[number, number] | null>("cmd_detect_audio_silence", {
      path: file,
    }).catch(() => null);
    if (res) {
      setStart(res[0]);
      setEnd(res[1]);
      seek(res[0]);
    }
  };

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_trim_audio", { file, start, end });
    closeToolSession(session.sessionId);
  };

  return (
    <FormShell
      title="Trim audio"
      subtitle={fileBaseName(file)}
      applyLabel={`Trim (${formatTimecode(Math.max(0, end - start))})`}
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      canApply={duration > 0 && end > start + 0.05}
      headerRight={
        <button
          type="button"
          onClick={() => void detectSilence()}
          className="ot-btn ot-btn-secondary inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-[var(--ot-control-border)] text-[12px] font-medium"
        >
          <Wand2 className="w-3.5 h-3.5 text-[var(--ot-accent)]" />
          Auto-trim silence
        </button>
      }
    >
      <MediaPlayerShell
        kind="audio"
        filePath={file}
        playerRef={playerRef as React.RefObject<HTMLVideoElement | HTMLAudioElement | null>}
        onTimeUpdate={setPlayhead}
        onLoadedMetadata={(d) => {
          if (d > 0 && duration <= 0) {
            setDuration(d);
            setEnd(d);
          }
        }}
      />

      <RangeTrack
        duration={Math.max(1, duration)}
        playhead={playhead}
        start={start}
        end={end}
        waveform={waveform}
        onSeek={seek}
        onChangeRange={(s, e) => {
          setStart(s);
          setEnd(e);
        }}
      />

      <div className="grid grid-cols-2 gap-3">
        <TimecodeField
          label="Start"
          seconds={start}
          maxSeconds={Math.max(0, end - 0.1)}
          playheadSeconds={playhead}
          onChange={(s) => {
            setStart(s);
            seek(s);
          }}
        />
        <TimecodeField
          label="End"
          seconds={end}
          maxSeconds={duration || undefined}
          playheadSeconds={playhead}
          onChange={(e) => {
            setEnd(Math.max(start + 0.1, e));
            seek(e);
          }}
        />
      </div>
    </FormShell>
  );
}

export function AudioChannelsTool({ session }: { session: ToolSessionPayload }) {
  const file = session.files[0];
  const [mode, setMode] = useState<"stereo" | "mono" | "leftOnly" | "rightOnly" | "swap">("mono");
  const [leftGain, setLeftGain] = useState(1);
  const [rightGain, setRightGain] = useState(1);
  const [busy, setBusy] = useState(false);

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_audio_channels", {
      file,
      mode,
      leftGain,
      rightGain,
    });
    closeToolSession(session.sessionId);
  };

  return (
    <FormShell
      title="Audio channels"
      subtitle={fileBaseName(file)}
      applyLabel="Export channel mix"
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
    >
      <MediaPlayerShell kind="audio" filePath={file} />

      <div className="ot-card p-4 space-y-2.5">
        <div className="text-[12px] font-semibold uppercase tracking-wider text-[var(--ot-ink-muted)]">
          Channel routing
        </div>
        <div className="grid grid-cols-2 sm:grid-cols-3 gap-2">
          {[
            { id: "mono" as const, label: "Downmix to Mono" },
            { id: "stereo" as const, label: "Stereo + Gain" },
            { id: "leftOnly" as const, label: "Left channel only" },
            { id: "rightOnly" as const, label: "Right channel only" },
            { id: "swap" as const, label: "Swap Left ↔ Right" },
          ].map((m) => (
            <button
              key={m.id}
              type="button"
              onClick={() => setMode(m.id)}
              className={`ot-btn py-2 px-3 rounded-lg border text-[12.5px] font-medium ${
                mode === m.id
                  ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)] text-[var(--ot-accent)]"
                  : "border-[var(--ot-control-border)] bg-[var(--ot-control)]"
              }`}
            >
              {m.label}
            </button>
          ))}
        </div>
      </div>

      <div className="ot-card p-4 space-y-3">
        <LabeledSlider
          label="Left channel gain"
          value={leftGain}
          min={0}
          max={2}
          step={0.05}
          defaultValue={1}
          formatValue={(v) => `${Math.round(v * 100)}%`}
          onChange={setLeftGain}
        />
        <LabeledSlider
          label="Right channel gain"
          value={rightGain}
          min={0}
          max={2}
          step={0.05}
          defaultValue={1}
          formatValue={(v) => `${Math.round(v * 100)}%`}
          onChange={setRightGain}
        />
      </div>
    </FormShell>
  );
}

export function RedactAudioTool({ session }: { session: ToolSessionPayload }) {
  const file = session.files[0];
  const playerRef = useRef<HTMLAudioElement | null>(null);
  const [duration, setDuration] = useState(0);
  const [playhead, setPlayhead] = useState(0);
  const [waveform, setWaveform] = useState<number[]>([]);
  const [ranges, setRanges] = useState<{ id: string; start: number; end: number }[]>([]);
  const [frequency, setFrequency] = useState(1000);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<MediaInfoData>("cmd_probe_media", { path: file })
      .then((res) => {
        if (res.duration > 0) setDuration(res.duration);
      })
      .catch(() => {});
    invoke<number[]>("cmd_get_audio_waveform", { path: file, buckets: 120 })
      .then(setWaveform)
      .catch(() => {});
  }, [file]);

  const addRange = () => {
    const start = Math.max(0, Number(playhead.toFixed(2)));
    const end = Math.min(Math.max(start + 0.5, duration || start + 2), start + 1.2);
    setRanges((prev) => [
      ...prev,
      { id: `bleep-${Date.now()}-${prev.length + 1}`, start, end },
    ]);
  };

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_bleep_audio", { file, ranges, frequency });
    closeToolSession(session.sessionId);
  };

  return (
    <FormShell
      title="Bleep audio"
      subtitle={fileBaseName(file)}
      applyLabel={`Bleep ${ranges.length} segment${ranges.length === 1 ? "" : "s"}`}
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      canApply={ranges.length > 0}
      headerRight={
        <button
          type="button"
          onClick={addRange}
          className="ot-btn ot-btn-secondary inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg border border-[var(--ot-control-border)] text-[12px] font-medium"
        >
          <Plus className="w-3.5 h-3.5 text-[var(--ot-accent)]" />
          Add bleep at {formatTimecode(playhead)}
        </button>
      }
    >
      <MediaPlayerShell
        kind="audio"
        filePath={file}
        playerRef={playerRef as React.RefObject<HTMLVideoElement | HTMLAudioElement | null>}
        onTimeUpdate={setPlayhead}
        onLoadedMetadata={(d) => {
          if (d > 0 && duration <= 0) setDuration(d);
        }}
      />

      <RangeTrack
        duration={Math.max(1, duration)}
        playhead={playhead}
        waveform={waveform}
        highlightRanges={ranges}
        onSeek={(sec) => {
          setPlayhead(sec);
          if (playerRef.current) playerRef.current.currentTime = sec;
        }}
      />

      <div className="ot-card p-3.5 space-y-2.5">
        <LabeledSlider
          label="Tone frequency"
          value={frequency}
          min={400}
          max={1600}
          step={50}
          defaultValue={1000}
          formatValue={(v) => `${Math.round(v)} Hz`}
          onChange={setFrequency}
        />
      </div>

      <div className="space-y-2">
        {ranges.length === 0 ? (
          <div className="ot-card p-4 text-center text-[12.5px] text-[var(--ot-ink-muted)] flex items-center justify-center gap-2">
            <VolumeX className="w-4 h-4" />
            Scrub to a word or phrase and click “Add bleep” to censor it.
          </div>
        ) : (
          ranges.map((r, i) => (
            <div key={r.id} className="ot-card p-3 space-y-2">
              <div className="flex items-center justify-between text-[12px] font-medium">
                <span>Bleep #{i + 1}</span>
                <button
                  type="button"
                  aria-label={`Remove bleep ${i + 1}`}
                  onClick={() => setRanges((prev) => prev.filter((x) => x.id !== r.id))}
                  className="text-rose-500 p-1 rounded hover:bg-rose-500/15"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
              <div className="grid grid-cols-2 gap-2.5">
                <TimecodeField
                  label="Start"
                  seconds={r.start}
                  maxSeconds={Math.max(0, r.end - 0.1)}
                  playheadSeconds={playhead}
                  onChange={(start) =>
                    setRanges((prev) => prev.map((x) => (x.id === r.id ? { ...x, start } : x)))
                  }
                />
                <TimecodeField
                  label="End"
                  seconds={r.end}
                  maxSeconds={duration || undefined}
                  playheadSeconds={playhead}
                  onChange={(end) =>
                    setRanges((prev) => prev.map((x) => (x.id === r.id ? { ...x, end } : x)))
                  }
                />
              </div>
            </div>
          ))
        )}
      </div>
    </FormShell>
  );
}

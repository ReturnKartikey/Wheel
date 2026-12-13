import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import {
  ArrowDown,
  ArrowUp,
  Check,
  ChevronLeft,
  ChevronRight,
  Pause,
  Play,
  Plus,
  RotateCcw,
  Trash2,
} from "lucide-react";
import React, { useEffect, useId, useRef, useState } from "react";
import { fileBaseName } from "../../types/formats";
import type { RectNorm, RedactionBox } from "../../types/models";

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let val = bytes;
  let idx = 0;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx++;
  }
  return `${val >= 100 || idx === 0 ? val.toFixed(0) : val.toFixed(1)} ${units[idx]}`;
}

export function formatTimecode(seconds: number, tenths = true): string {
  const clamped = Math.max(0, Number.isFinite(seconds) ? seconds : 0);
  const hrs = Math.floor(clamped / 3600);
  const mins = Math.floor((clamped % 3600) / 60);
  const secs = clamped % 60;
  const secStr = tenths
    ? secs.toFixed(1).padStart(4, "0")
    : Math.floor(secs).toString().padStart(2, "0");
  if (hrs > 0) {
    return `${hrs}:${mins.toString().padStart(2, "0")}:${secStr}`;
  }
  return `${mins}:${secStr}`;
}

export function closeToolSession(sessionId: string): void {
  void invoke("cmd_close_tool_window", { sessionId });
}

interface ToolShellProps {
  title: string;
  subtitle?: string;
  applyLabel: string;
  onApply: () => void;
  onCancel: () => void;
  busy?: boolean;
  canApply?: boolean;
  error?: string | null;
  darkStage?: boolean;
  stageFooter?: React.ReactNode;
  sidebarHeader?: React.ReactNode;
  sidebar: React.ReactNode;
  children: React.ReactNode;
}

export function ToolShell({
  title,
  subtitle,
  applyLabel,
  onApply,
  onCancel,
  busy = false,
  canApply = true,
  error,
  darkStage = true,
  stageFooter,
  sidebarHeader,
  sidebar,
  children,
}: ToolShellProps) {
  return (
    <div className="h-full w-full flex-1 min-h-0 flex flex-col md:flex-row overflow-hidden bg-[var(--ot-bg)] text-[var(--ot-ink)] ot-panel-enter">
      {/* Main Interactive Stage */}
      <div className="flex-1 min-w-0 flex flex-col relative">
        <div
          className={`flex-1 min-h-0 relative flex items-center justify-center overflow-hidden p-4 ${
            darkStage ? "bg-[var(--ot-stage-bg,#0d0d0c)] text-[#f2f0ec]" : "bg-[var(--ot-bg)]"
          }`}
        >
          {children}
        </div>
        {stageFooter && (
          <div
            className={`shrink-0 border-t px-4 py-2 ${
              darkStage
                ? "border-[#21201d] bg-[#151513] text-[#9b978e]"
                : "border-[var(--ot-card-border)] bg-[var(--ot-surface-low)] text-[var(--ot-ink-muted)]"
            }`}
          >
            {stageFooter}
          </div>
        )}
      </div>

      {/* Right Parameter Sidebar */}
      <form
        className="w-full md:w-[376px] max-h-[48vh] md:max-h-none shrink-0 flex flex-col border-t md:border-t-0 md:border-l border-[var(--ot-card-border)] bg-[var(--ot-bg)]"
        onSubmit={(e) => {
          e.preventDefault();
          if (!busy && canApply) onApply();
        }}
      >
        <div className="px-4 py-3.5 border-b border-[var(--ot-card-border)] bg-[var(--ot-bg)]">
          <div className="flex items-start justify-between gap-2">
            <div className="min-w-0">
              <h1 className="text-[15px] font-semibold tracking-tight leading-snug truncate">
                {title}
              </h1>
              {subtitle && (
                <p
                  className="text-[12px] ot-mono text-[var(--ot-ink-muted)] truncate mt-0.5"
                  title={subtitle}
                >
                  {subtitle}
                </p>
              )}
            </div>
            {sidebarHeader}
          </div>
        </div>

        <div className="flex-1 min-h-0 overflow-y-auto overflow-x-hidden px-4 py-3.5 space-y-4">
          {sidebar}
        </div>

        <div className="shrink-0 border-t border-[var(--ot-card-border)] p-3.5 space-y-2.5 bg-[var(--ot-card)]">
          {error && (
            <div className="text-[12px] leading-snug text-[var(--ot-error)] bg-rose-500/10 border border-rose-500/25 rounded-[6px] px-2.5 py-2">
              {error}
            </div>
          )}
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={onCancel}
              className="ot-btn ot-btn-secondary px-4 py-2.5 rounded-[7px] text-[13.5px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] text-[var(--ot-ink)]"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={busy || !canApply}
              className="ot-btn ot-btn-accent flex-1 px-5 py-2.5 rounded-[7px] text-[13.5px] font-semibold text-[var(--ot-on-accent)] bg-[var(--ot-accent)] disabled:opacity-45 disabled:cursor-not-allowed"
            >
              {busy ? "Working…" : applyLabel}
            </button>
          </div>
        </div>
      </form>
    </div>
  );
}

interface FormShellProps {
  title: string;
  subtitle?: string;
  applyLabel: string;
  onApply: () => void;
  onCancel: () => void;
  busy?: boolean;
  canApply?: boolean;
  error?: string | null;
  headerRight?: React.ReactNode;
  footerLeft?: React.ReactNode;
  children: React.ReactNode;
}

export function FormShell({
  title,
  subtitle,
  applyLabel,
  onApply,
  onCancel,
  busy = false,
  canApply = true,
  error,
  headerRight,
  footerLeft,
  children,
}: FormShellProps) {
  return (
    <form
      className="h-full w-full flex-1 min-h-0 flex flex-col bg-[var(--ot-bg)] text-[var(--ot-ink)] ot-panel-enter"
      onSubmit={(e) => {
        e.preventDefault();
        if (!busy && canApply) onApply();
      }}
    >
      <div className="shrink-0 px-5 py-4 border-b border-[var(--ot-card-border)] bg-[var(--ot-bg)] flex items-center justify-between gap-3">
        <div className="min-w-0">
          <h1 className="text-[16px] font-semibold tracking-tight leading-snug truncate">
            {title}
          </h1>
          {subtitle && (
            <p
              className="text-[12px] ot-mono text-[var(--ot-ink-muted)] truncate mt-0.5"
              title={subtitle}
            >
              {subtitle}
            </p>
          )}
        </div>
        {headerRight}
      </div>

      <div className="flex-1 min-h-0 overflow-y-auto overflow-x-hidden px-5 py-4 space-y-4">
        {children}
      </div>

      <div className="shrink-0 border-t border-[var(--ot-card-border)] bg-[var(--ot-card)] px-5 py-3 space-y-2.5">
        {error && (
          <div className="text-[12.5px] leading-snug text-[var(--ot-error)] bg-rose-500/10 border border-rose-500/25 rounded-[6px] px-3 py-2">
            {error}
          </div>
        )}
        <div className="flex items-center justify-between gap-3">
          <div className="text-[12px] text-[var(--ot-ink-muted)] min-w-0 truncate">
            {footerLeft}
          </div>
          <div className="flex items-center gap-2 shrink-0">
            <button
              type="button"
              onClick={onCancel}
              className="ot-btn ot-btn-secondary px-3.5 py-1.5 rounded-[6px] text-[12.5px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] text-[var(--ot-ink)]"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={busy || !canApply}
              className="ot-btn ot-btn-accent px-4 py-1.5 rounded-[6px] text-[12.5px] font-semibold text-[var(--ot-on-accent)] bg-[var(--ot-accent)] disabled:opacity-45 disabled:cursor-not-allowed"
            >
              {busy ? "Working…" : applyLabel}
            </button>
          </div>
        </div>
      </div>
    </form>
  );
}

export function SidebarSection({
  title,
  action,
  children,
}: {
  title: string;
  action?: React.ReactNode;
  children: React.ReactNode;
}) {
  return (
    <section className="space-y-2 pt-3 border-t border-[var(--ot-border-subtle)] first:border-t-0 first:pt-0">
      <div className="flex items-center justify-between gap-2">
        <h2 className="text-[10.5px] font-semibold uppercase tracking-[0.06em] text-[var(--ot-accent-text)]">
          {title}
        </h2>
        {action}
      </div>
      <div className="space-y-2">{children}</div>
    </section>
  );
}

export function SwitchControl({
  id: customId,
  label,
  checked,
  onChange,
}: {
  id?: string;
  label: string;
  checked: boolean;
  onChange: (next: boolean) => void;
}) {
  const autoId = useId();
  const id = customId ?? autoId;
  return (
    <div className="flex items-center justify-between gap-3 py-1">
      <label htmlFor={id} className="text-[13px] font-medium text-[var(--ot-ink)] cursor-pointer select-none">
        {label}
      </label>
      <button
        id={id}
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={label}
        onClick={() => onChange(!checked)}
        className={`relative inline-flex h-6 w-11 shrink-0 items-center rounded-full border transition-colors ot-btn ${
          checked
            ? "bg-[var(--ot-accent)] border-[var(--ot-accent)]"
            : "bg-[var(--ot-surface-high)] border-[var(--ot-card-border)]"
        }`}
      >
        <span
          className={`inline-block h-[18px] w-[18px] rounded-full transition-transform duration-150 ${
            checked ? "translate-x-[22px] bg-[#181715]" : "translate-x-[2px] bg-[var(--ot-ink-muted)]"
          }`}
          style={{ transitionTimingFunction: "cubic-bezier(0.2, 0, 0, 1)" }}
        />
      </button>
    </div>
  );
}

export function CheckboxControl({
  id: customId,
  label,
  checked,
  onChange,
}: {
  id?: string;
  label: string;
  checked: boolean;
  onChange: (next: boolean) => void;
}) {
  const autoId = useId();
  const id = customId ?? autoId;
  return (
    <div className="flex items-center justify-between gap-3 py-1">
      <label htmlFor={id} className="text-[13px] font-medium text-[var(--ot-ink)] cursor-pointer select-none">
        {label}
      </label>
      <button
        id={id}
        type="button"
        role="checkbox"
        aria-checked={checked}
        aria-label={label}
        onClick={() => onChange(!checked)}
        className={`w-[18px] h-[18px] rounded-[4px] border flex items-center justify-center shrink-0 ot-btn ${
          checked
            ? "bg-[var(--ot-accent)] border-[var(--ot-accent)] text-[var(--ot-on-accent)]"
            : "bg-[var(--ot-control)] border-[var(--ot-control-border)] text-transparent"
        }`}
      >
        <Check className="w-3.5 h-3.5" strokeWidth={3} />
      </button>
    </div>
  );
}

export function FormRow({
  label,
  htmlFor,
  hint,
  children,
}: {
  label: string;
  htmlFor: string;
  hint?: string;
  children: React.ReactNode;
}) {
  return (
    <div className="space-y-1">
      <div className="flex items-center justify-between gap-2">
        <label
          htmlFor={htmlFor}
          className="text-[12.5px] font-medium text-[var(--ot-ink)] select-none"
        >
          {label}
        </label>
        {hint && (
          <span className="text-[11px] text-[var(--ot-ink-subtle)] ot-tabular">
            {hint}
          </span>
        )}
      </div>
      {children}
    </div>
  );
}

export function NumberField({
  id: customId,
  label,
  value,
  onChange,
  min,
  max,
  step = 1,
  unit,
}: {
  id?: string;
  label: string;
  value: number;
  onChange: (next: number) => void;
  min?: number;
  max?: number;
  step?: number;
  unit?: string;
}) {
  const autoId = useId();
  const id = customId ?? autoId;
  return (
    <FormRow label={label} htmlFor={id}>
      <div className="relative flex items-center">
        <input
          id={id}
          type="number"
          value={Number.isFinite(value) ? value : 0}
          min={min}
          max={max}
          step={step}
          spellCheck={false}
          onChange={(e) => {
            const parsed = Number(e.target.value);
            if (!Number.isNaN(parsed)) onChange(parsed);
          }}
          className="ot-input ot-tabular w-full rounded-lg border border-[var(--ot-control-border)] bg-[var(--ot-control)] px-2.5 py-1.5 text-[13px] pr-10"
        />
        {unit && (
          <span
            onClick={() => document.getElementById(id)?.focus()}
            className="absolute right-2.5 text-[11.5px] text-[var(--ot-ink-muted)] cursor-text select-none"
          >
            {unit}
          </span>
        )}
      </div>
    </FormRow>
  );
}

export function LabeledSlider({
  id: customId,
  label,
  value,
  min,
  max,
  step = 0.01,
  defaultValue,
  formatValue,
  onChange,
}: {
  id?: string;
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  defaultValue?: number;
  formatValue?: (v: number) => string;
  onChange: (next: number) => void;
}) {
  const autoId = useId();
  const id = customId ?? autoId;
  const readout = formatValue
    ? formatValue(value)
    : Number.isInteger(step)
    ? String(Math.round(value))
    : value.toFixed(2);
  const changed = defaultValue !== undefined && Math.abs(value - defaultValue) > 1e-4;
  const span = max - min;
  const pct = span > 0 ? Math.max(0, Math.min(100, ((value - min) / span) * 100)) : 0;

  return (
    <div className="flex items-center gap-2 h-6">
      <label
        htmlFor={id}
        className="w-[88px] shrink-0 text-[12px] text-[var(--ot-ink)] truncate select-none"
        title={label}
      >
        {label}
      </label>
      <input
        id={id}
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        style={{
          background: `linear-gradient(to right, var(--ot-accent) ${pct}%, var(--ot-surface-high) ${pct}%)`,
        }}
        onDoubleClick={() => {
          if (defaultValue !== undefined) onChange(defaultValue);
        }}
        onChange={(e) => onChange(Number(e.target.value))}
        className="ot-range flex-1 min-w-0 cursor-pointer"
      />
      <span className="w-[46px] shrink-0 text-[11px] text-[var(--ot-ink)] ot-mono text-right">
        {readout}
      </span>
      {defaultValue !== undefined && (
        <button
          type="button"
          aria-label={`Reset ${label}`}
          disabled={!changed}
          onClick={() => onChange(defaultValue)}
          className={`w-5 h-5 shrink-0 flex items-center justify-center rounded-[4px] ot-btn ${
            changed
              ? "text-[var(--ot-ink-muted)] hover:text-[var(--ot-ink)] hover:bg-[var(--ot-surface-low)]"
              : "opacity-0 pointer-events-none"
          }`}
        >
          <RotateCcw className="w-3 h-3" />
        </button>
      )}
    </div>
  );
}

export function TimecodeField({
  label,
  seconds,
  maxSeconds,
  onChange,
  playheadSeconds,
}: {
  label: string;
  seconds: number;
  maxSeconds?: number;
  onChange: (next: number) => void;
  playheadSeconds?: number;
}) {
  const id = useId();
  const clamp = (v: number) => {
    const lo = Math.max(0, v);
    return maxSeconds !== undefined ? Math.min(maxSeconds, lo) : lo;
  };
  return (
    <div className="ot-card p-2.5 space-y-1.5">
      <div className="flex items-center justify-between gap-2">
        <label htmlFor={id} className="text-[11.5px] font-medium text-[var(--ot-ink-muted)]">
          {label}
        </label>
        {playheadSeconds !== undefined && (
          <button
            type="button"
            onClick={() => onChange(clamp(playheadSeconds))}
            className="text-[11px] font-medium text-[var(--ot-accent)] hover:underline"
          >
            Set from playhead
          </button>
        )}
      </div>
      <div className="flex items-center gap-1.5">
        <button
          type="button"
          aria-label={`Nudge ${label} backward`}
          onClick={() => onChange(clamp(seconds - 0.5))}
          className="ot-btn ot-btn-secondary px-2 py-1 rounded border border-[var(--ot-control-border)] text-[11px] ot-tabular"
        >
          -0.5s
        </button>
        <input
          id={id}
          type="number"
          step={0.1}
          min={0}
          max={maxSeconds}
          spellCheck={false}
          value={Number(seconds.toFixed(2))}
          onChange={(e) => {
            const v = Number(e.target.value);
            if (!Number.isNaN(v)) onChange(clamp(v));
          }}
          className="ot-input ot-tabular flex-1 min-w-0 text-center rounded border border-[var(--ot-control-border)] bg-[var(--ot-control)] px-2 py-1 text-[13px]"
        />
        <span className="text-[11px] text-[var(--ot-ink-subtle)] ot-tabular shrink-0">
          {formatTimecode(seconds)}
        </span>
        <button
          type="button"
          aria-label={`Nudge ${label} forward`}
          onClick={() => onChange(clamp(seconds + 0.5))}
          className="ot-btn ot-btn-secondary px-2 py-1 rounded border border-[var(--ot-control-border)] text-[11px] ot-tabular"
        >
          +0.5s
        </button>
      </div>
    </div>
  );
}

export function OrderedFileList({
  files,
  onChange,
  extensions,
  filterName = "Files",
  minFiles = 1,
  renderMeta,
}: {
  files: string[];
  onChange: (next: string[]) => void;
  extensions?: string[];
  filterName?: string;
  minFiles?: number;
  renderMeta?: (path: string, index: number) => string;
}) {
  const move = (idx: number, delta: number) => {
    const target = idx + delta;
    if (target < 0 || target >= files.length) return;
    const next = [...files];
    const [item] = next.splice(idx, 1);
    next.splice(target, 0, item);
    onChange(next);
  };

  const addMore = async () => {
    const picked = await open({
      multiple: true,
      filters: extensions ? [{ name: filterName, extensions }] : undefined,
    });
    if (!picked) return;
    const arr = Array.isArray(picked) ? picked : [picked];
    const next = [...files];
    for (const p of arr) {
      if (typeof p === "string" && !next.includes(p)) {
        next.push(p);
      }
    }
    onChange(next);
  };

  return (
    <div className="ot-card overflow-hidden">
      <div className="px-3.5 py-2.5 border-b border-[var(--ot-card-border)] flex items-center justify-between gap-2">
        <span className="text-[12.5px] font-medium ot-tabular">
          {files.length} {files.length === 1 ? "file" : "files"} in order
        </span>
        <button
          type="button"
          onClick={addMore}
          className="ot-btn ot-btn-secondary inline-flex items-center gap-1 px-2.5 py-1 rounded-md border border-[var(--ot-control-border)] text-[12px] font-medium"
        >
          <Plus className="w-3.5 h-3.5" />
          Add files
        </button>
      </div>
      <div className="divide-y divide-[var(--ot-card-border)] max-h-[280px] overflow-y-auto">
        {files.map((p, idx) => (
          <div
            key={`${p}-${idx}`}
            className="px-3.5 py-2 flex items-center justify-between gap-2 text-[13px]"
          >
            <div className="flex items-center gap-2.5 min-w-0">
              <span className="w-5 h-5 rounded-full bg-[var(--ot-accent-soft)] text-[var(--ot-accent)] text-[11px] font-semibold flex items-center justify-center ot-tabular shrink-0">
                {idx + 1}
              </span>
              <div className="min-w-0">
                <div className="truncate font-medium" title={p}>
                  {fileBaseName(p)}
                </div>
                {renderMeta && (
                  <div className="text-[11px] text-[var(--ot-ink-muted)] ot-tabular">
                    {renderMeta(p, idx)}
                  </div>
                )}
              </div>
            </div>
            <div className="flex items-center gap-1 shrink-0">
              <button
                type="button"
                aria-label={`Move ${fileBaseName(p)} up`}
                disabled={idx === 0}
                onClick={() => move(idx, -1)}
                className="ot-btn p-1 rounded border border-transparent hover:border-[var(--ot-control-border)] disabled:opacity-30"
              >
                <ArrowUp className="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                aria-label={`Move ${fileBaseName(p)} down`}
                disabled={idx === files.length - 1}
                onClick={() => move(idx, 1)}
                className="ot-btn p-1 rounded border border-transparent hover:border-[var(--ot-control-border)] disabled:opacity-30"
              >
                <ArrowDown className="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                aria-label={`Remove ${fileBaseName(p)}`}
                disabled={files.length <= minFiles}
                onClick={() => onChange(files.filter((_, i) => i !== idx))}
                className="ot-btn p-1 rounded border border-transparent hover:border-rose-500/40 text-rose-500 disabled:opacity-30"
              >
                <Trash2 className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}

type HandleKind = "move" | "nw" | "ne" | "sw" | "se" | "draw";

interface RectOverlayBase {
  contentWidth: number;
  contentHeight: number;
  children: React.ReactNode;
}

interface CropRectProps extends RectOverlayBase {
  mode: "crop";
  rect: RectNorm;
  aspectRatio?: number | null; // width / height in pixels
  onChange: (next: RectNorm) => void;
}

interface RedactRectProps extends RectOverlayBase {
  mode: "redact";
  boxes: RedactionBox[];
  selectedId: string | null;
  onSelect: (id: string | null) => void;
  onChangeBoxes: (next: RedactionBox[]) => void;
  onCreateBox: (rect: RectNorm) => void;
}

export type RectangleEditorCanvasProps = CropRectProps | RedactRectProps;

export function RectangleEditorCanvas(props: RectangleEditorCanvasProps) {
  const stageRef = useRef<HTMLDivElement>(null);
  const { contentWidth, contentHeight } = props;
  const safeRatio = contentWidth > 0 && contentHeight > 0 ? contentWidth / contentHeight : 16 / 9;

  const [boxSize, setBoxSize] = useState<{ w: number; h: number }>({ w: 640, h: 360 });
  const dragRef = useRef<{
    kind: HandleKind;
    id?: string;
    startClientX: number;
    startClientY: number;
    origRect: RectNorm;
    rectW: number;
    rectH: number;
  } | null>(null);

  useEffect(() => {
    const el = stageRef.current;
    if (!el) return;
    const update = () => {
      const cw = el.clientWidth;
      const ch = el.clientHeight;
      if (cw <= 0 || ch <= 0) return;
      let w = cw;
      let h = cw / safeRatio;
      if (h > ch) {
        h = ch;
        w = ch * safeRatio;
      }
      setBoxSize({ w: Math.max(80, Math.floor(w)), h: Math.max(80, Math.floor(h)) });
    };
    update();
    const ro = new ResizeObserver(update);
    ro.observe(el);
    return () => ro.disconnect();
  }, [safeRatio]);

  useEffect(() => {
    const onMove = (e: MouseEvent) => {
      const d = dragRef.current;
      if (!d) return;
      const dx = (e.clientX - d.startClientX) / d.rectW;
      const dy = (e.clientY - d.startClientY) / d.rectH;
      const minSize = 0.03;

      if (d.kind === "draw" && props.mode === "redact") {
        const x1 = Math.max(0, Math.min(1, d.origRect.x));
        const y1 = Math.max(0, Math.min(1, d.origRect.y));
        const x2 = Math.max(0, Math.min(1, x1 + dx));
        const y2 = Math.max(0, Math.min(1, y1 + dy));
        const rx = Math.min(x1, x2);
        const ry = Math.min(y1, y2);
        const rw = Math.max(0.02, Math.abs(x2 - x1));
        const rh = Math.max(0.02, Math.abs(y2 - y1));
        if (d.id) {
          props.onChangeBoxes(
            props.boxes.map((b) =>
              b.id === d.id ? { ...b, rect: { x: rx, y: ry, width: rw, height: rh } } : b
            )
          );
        }
        return;
      }

      const o = d.origRect;
      let next: RectNorm = { ...o };

      if (d.kind === "move") {
        next.x = Math.max(0, Math.min(1 - o.width, o.x + dx));
        next.y = Math.max(0, Math.min(1 - o.height, o.y + dy));
      } else {
        let left = o.x;
        let top = o.y;
        let right = o.x + o.width;
        let bottom = o.y + o.height;
        if (d.kind.includes("w")) left = Math.min(right - minSize, Math.max(0, o.x + dx));
        if (d.kind.includes("e")) right = Math.max(left + minSize, Math.min(1, o.x + o.width + dx));
        if (d.kind.includes("n")) top = Math.min(bottom - minSize, Math.max(0, o.y + dy));
        if (d.kind.includes("s")) bottom = Math.max(top + minSize, Math.min(1, o.y + o.height + dy));
        next = { x: left, y: top, width: right - left, height: bottom - top };

        if (props.mode === "crop" && props.aspectRatio) {
          // Enforce pixel aspect ratio inside normalized rect
          const normRatio = props.aspectRatio / safeRatio;
          let w = next.width;
          let h = w / normRatio;
          if (h > 1 - next.y) {
            h = 1 - next.y;
            w = h * normRatio;
          }
          if (next.x + w > 1) {
            w = 1 - next.x;
            h = w / normRatio;
          }
          next.width = Math.max(minSize, w);
          next.height = Math.max(minSize, h);
        }
      }

      if (props.mode === "crop") {
        props.onChange(next);
      } else if (d.id) {
        props.onChangeBoxes(
          props.boxes.map((b) => (b.id === d.id ? { ...b, rect: next } : b))
        );
      }
    };

    const onUp = () => {
      dragRef.current = null;
    };

    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  });

  const renderHandles = (rect: RectNorm, id?: string) => {
    const corners: { kind: HandleKind; cls: string; cursor: string }[] = [
      { kind: "nw", cls: "-top-1.5 -left-1.5", cursor: "nwse-resize" },
      { kind: "ne", cls: "-top-1.5 -right-1.5", cursor: "nesw-resize" },
      { kind: "sw", cls: "-bottom-1.5 -left-1.5", cursor: "nesw-resize" },
      { kind: "se", cls: "-bottom-1.5 -right-1.5", cursor: "nwse-resize" },
    ];
    return corners.map((c) => (
      <div
        key={c.kind}
        onMouseDown={(e) => {
          e.stopPropagation();
          dragRef.current = {
            kind: c.kind,
            id,
            startClientX: e.clientX,
            startClientY: e.clientY,
            origRect: rect,
            rectW: boxSize.w,
            rectH: boxSize.h,
          };
        }}
        style={{ cursor: c.cursor }}
        className={`absolute ${c.cls} w-2.5 h-2.5 rounded-[1px] bg-[var(--ot-accent)] border border-[#181715] shadow-sm`}
      />
    ));
  };

  return (
    <div ref={stageRef} className="w-full h-full flex items-center justify-center relative select-none">
      <div
        style={{ width: boxSize.w, height: boxSize.h }}
        className="relative overflow-hidden rounded-md shadow-lg bg-black"
        onMouseDown={(e) => {
          if (props.mode !== "redact") return;
          const bounds = e.currentTarget.getBoundingClientRect();
          const nx = Math.max(0, Math.min(1, (e.clientX - bounds.left) / bounds.width));
          const ny = Math.max(0, Math.min(1, (e.clientY - bounds.top) / bounds.height));
          props.onCreateBox({ x: nx, y: ny, width: 0.14, height: 0.1 });
        }}
      >
        <div className="w-full h-full pointer-events-none flex items-center justify-center">
          {props.children}
        </div>

        {props.mode === "crop" && (
          <>
            {/* Darkened outside bands */}
            <div
              className="absolute inset-0 pointer-events-none"
              style={{
                boxShadow: "inset 0 0 0 9999px rgba(0, 0, 0, 0.56)",
                left: `${props.rect.x * 100}%`,
                top: `${props.rect.y * 100}%`,
                width: `${props.rect.width * 100}%`,
                height: `${props.rect.height * 100}%`,
              }}
            />
            <div
              onMouseDown={(e) => {
                e.stopPropagation();
                dragRef.current = {
                  kind: "move",
                  startClientX: e.clientX,
                  startClientY: e.clientY,
                  origRect: props.rect,
                  rectW: boxSize.w,
                  rectH: boxSize.h,
                };
              }}
              style={{
                left: `${props.rect.x * 100}%`,
                top: `${props.rect.y * 100}%`,
                width: `${props.rect.width * 100}%`,
                height: `${props.rect.height * 100}%`,
                boxShadow: "0 0 0 9999px rgba(0,0,0,0.52)",
              }}
              className="absolute border border-[var(--ot-accent)] cursor-move"
            >
              {/* Rule of thirds grid */}
              <div className="absolute inset-0 grid grid-cols-3 grid-rows-3 pointer-events-none">
                <div className="border-r border-b border-white/20" />
                <div className="border-r border-b border-white/20" />
                <div className="border-b border-white/20" />
                <div className="border-r border-b border-white/20" />
                <div className="border-r border-b border-white/20" />
                <div className="border-b border-white/20" />
                <div className="border-r border-white/20" />
                <div className="border-r border-white/20" />
                <div />
              </div>
              {renderHandles(props.rect)}
            </div>
          </>
        )}

        {props.mode === "redact" &&
          props.boxes.map((box) => {
            const selected = box.id === props.selectedId;
            return (
              <div
                key={box.id}
                onMouseDown={(e) => {
                  e.stopPropagation();
                  props.onSelect(box.id);
                  dragRef.current = {
                    kind: "move",
                    id: box.id,
                    startClientX: e.clientX,
                    startClientY: e.clientY,
                    origRect: box.rect,
                    rectW: boxSize.w,
                    rectH: boxSize.h,
                  };
                }}
                style={{
                  left: `${box.rect.x * 100}%`,
                  top: `${box.rect.y * 100}%`,
                  width: `${box.rect.width * 100}%`,
                  height: `${box.rect.height * 100}%`,
                  backgroundColor:
                    box.style === "solid"
                      ? box.color
                      : box.style === "blur"
                      ? "rgba(255,255,255,0.2)"
                      : "rgba(255,92,15,0.22)",
                  backdropFilter: box.style === "blur" ? "blur(10px)" : undefined,
                }}
                className={`absolute cursor-move border-2 ${
                  selected ? "border-[var(--ot-accent)]" : "border-white/80"
                }`}
              >
                <span className="absolute top-0.5 left-1 text-[10px] font-semibold px-1 rounded bg-black/70 text-white pointer-events-none">
                  {box.label || box.style}
                </span>
                {selected && renderHandles(box.rect, box.id)}
              </div>
            );
          })}
      </div>
    </div>
  );
}

export function RangeTrack({
  duration,
  playhead,
  start,
  end,
  waveform,
  markers,
  highlightRanges,
  onSeek,
  onChangeRange,
}: {
  duration: number;
  playhead: number;
  start?: number;
  end?: number;
  waveform?: number[];
  markers?: number[];
  highlightRanges?: { id: string; start: number; end: number; label?: string }[];
  onSeek: (sec: number) => void;
  onChangeRange?: (nextStart: number, nextEnd: number) => void;
}) {
  const trackRef = useRef<HTMLDivElement>(null);
  const dragging = useRef<"playhead" | "start" | "end" | null>(null);
  const safeDur = Math.max(0.01, duration);

  const timeFromClientX = (clientX: number) => {
    const el = trackRef.current;
    if (!el) return 0;
    const r = el.getBoundingClientRect();
    const frac = Math.max(0, Math.min(1, (clientX - r.left) / Math.max(1, r.width)));
    return frac * safeDur;
  };

  useEffect(() => {
    const onMove = (e: MouseEvent) => {
      const mode = dragging.current;
      if (!mode) return;
      const t = timeFromClientX(e.clientX);
      if (mode === "playhead") {
        onSeek(t);
      } else if (mode === "start" && onChangeRange && end !== undefined) {
        onChangeRange(Math.min(t, end - 0.1), end);
      } else if (mode === "end" && onChangeRange && start !== undefined) {
        onChangeRange(start, Math.max(t, start + 0.1));
      }
    };
    const onUp = () => {
      dragging.current = null;
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  });

  const startPct = start !== undefined ? (start / safeDur) * 100 : 0;
  const endPct = end !== undefined ? (end / safeDur) * 100 : 100;
  const playPct = Math.max(0, Math.min(100, (playhead / safeDur) * 100));

  return (
    <div
      ref={trackRef}
      onMouseDown={(e) => {
        dragging.current = "playhead";
        onSeek(timeFromClientX(e.clientX));
      }}
      className="relative h-16 rounded-[6px] bg-[var(--ot-surface-low)] border border-[var(--ot-card-border)] overflow-hidden cursor-pointer select-none"
    >
      {/* Waveform */}
      {waveform && waveform.length > 0 && (
        <div className="absolute inset-0 flex items-center justify-between gap-[1px] px-1.5 pointer-events-none">
          {waveform.map((v, i) => (
            <div
              key={i}
              style={{ height: `${Math.max(10, Math.min(90, v * 100))}%` }}
              className="flex-1 rounded-full bg-[var(--ot-accent)]/75"
            />
          ))}
        </div>
      )}

      {/* Selected Trim Window */}
      {start !== undefined && end !== undefined && (
        <>
          <div
            style={{ left: 0, width: `${startPct}%` }}
            className="absolute inset-y-0 bg-black/45 pointer-events-none"
          />
          <div
            style={{ left: `${endPct}%`, right: 0 }}
            className="absolute inset-y-0 bg-black/45 pointer-events-none"
          />
          <div
            style={{ left: `${startPct}%`, width: `${Math.max(0, endPct - startPct)}%` }}
            className="absolute inset-y-0 border-y border-[var(--ot-accent)] bg-[var(--ot-accent-soft)]/35 pointer-events-none"
          />
          {onChangeRange && (
            <>
              <div
                onMouseDown={(e) => {
                  e.stopPropagation();
                  dragging.current = "start";
                }}
                style={{ left: `clamp(0px, calc(${startPct}% - 5px), calc(100% - 10px))` }}
                className="absolute inset-y-0 w-2.5 bg-[var(--ot-accent)] rounded-l-[3px] cursor-ew-resize flex items-center justify-center"
              >
                <div className="w-0.5 h-5 bg-[#181715] rounded-full" />
              </div>
              <div
                onMouseDown={(e) => {
                  e.stopPropagation();
                  dragging.current = "end";
                }}
                style={{ left: `clamp(0px, calc(${endPct}% - 5px), calc(100% - 10px))` }}
                className="absolute inset-y-0 w-2.5 bg-[var(--ot-accent)] rounded-r-[3px] cursor-ew-resize flex items-center justify-center"
              >
                <div className="w-0.5 h-5 bg-[#181715] rounded-full" />
              </div>
            </>
          )}
        </>
      )}

      {/* Highlighted Bleep Ranges */}
      {highlightRanges?.map((r) => {
        const lp = (r.start / safeDur) * 100;
        const wp = Math.max(0.6, ((r.end - r.start) / safeDur) * 100);
        return (
          <div
            key={r.id}
            style={{ left: `${lp}%`, width: `${wp}%` }}
            className="absolute inset-y-0 bg-rose-500/35 border-x border-rose-400 pointer-events-none"
          />
        );
      })}

      {/* Split Point Markers */}
      {markers?.map((m, i) => (
        <div
          key={i}
          style={{ left: `${(m / safeDur) * 100}%` }}
          className="absolute inset-y-0 w-0.5 bg-amber-400 pointer-events-none"
        >
          <div className="w-2.5 h-2.5 -ml-[4px] bg-amber-400 rotate-45" />
        </div>
      ))}

      {/* Playhead */}
      <div
        style={{ left: `clamp(1px, ${playPct}%, calc(100% - 2px))` }}
        className="absolute inset-y-0 w-0.5 bg-white shadow-[0_0_4px_rgba(0,0,0,0.8)] pointer-events-none"
      />
    </div>
  );
}

export function MediaPlayerShell({
  kind,
  filePath,
  fps = 30,
  playbackRate = 1,
  onTimeUpdate,
  onLoadedMetadata,
  playerRef,
  overlay,
}: {
  kind: "video" | "audio";
  filePath: string;
  fps?: number;
  playbackRate?: number;
  onTimeUpdate?: (time: number) => void;
  onLoadedMetadata?: (duration: number, width: number, height: number) => void;
  playerRef?: React.RefObject<HTMLVideoElement | HTMLAudioElement | null>;
  overlay?: React.ReactNode;
}) {
  const internalRef = useRef<HTMLVideoElement | HTMLAudioElement | null>(null);
  const elRef = playerRef ?? internalRef;
  const [mediaUrl, setMediaUrl] = useState<string | null>(null);
  const [playing, setPlaying] = useState(false);
  const [currentTime, setCurrentTime] = useState(0);
  const [duration, setDuration] = useState(0);

  useEffect(() => {
    let active = true;
    let registeredUrl: string | null = null;
    invoke<string>("cmd_register_media_url", { path: filePath })
      .then((u) => {
        if (active) {
          registeredUrl = u;
          setMediaUrl(u);
        } else {
          void invoke("cmd_unregister_media_url", { url: u });
        }
      })
      .catch(() => {});
    return () => {
      active = false;
      if (registeredUrl) {
        void invoke("cmd_unregister_media_url", { url: registeredUrl });
      }
    };
  }, [filePath]);

  useEffect(() => {
    if (elRef.current) {
      elRef.current.playbackRate = playbackRate;
    }
  }, [playbackRate, elRef]);

  const togglePlay = () => {
    const el = elRef.current;
    if (!el) return;
    if (el.paused) {
      void el.play();
    } else {
      el.pause();
    }
  };

  const stepFrame = (dir: -1 | 1) => {
    const el = elRef.current;
    if (!el) return;
    el.pause();
    const delta = 1 / Math.max(1, fps);
    const next = Math.max(0, Math.min(el.duration || 0, el.currentTime + dir * delta));
    el.currentTime = next;
    setCurrentTime(next);
    onTimeUpdate?.(next);
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
      if (e.code === "Space") {
        e.preventDefault();
        togglePlay();
      } else if (e.code === "ArrowLeft") {
        e.preventDefault();
        stepFrame(-1);
      } else if (e.code === "ArrowRight") {
        e.preventDefault();
        stepFrame(1);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  if (kind === "video") {
    return (
      <div className="w-full h-full flex flex-col gap-3">
        <div className="flex-1 min-h-0 relative flex items-center justify-center">
          {mediaUrl ? (
            overlay ? (
              <div className="w-full h-full relative flex items-center justify-center">
                {React.cloneElement(overlay as React.ReactElement<{ children?: React.ReactNode }>, {
                  children: (
                    <video
                      ref={elRef as React.RefObject<HTMLVideoElement>}
                      src={mediaUrl}
                      playsInline
                      className="w-full h-full object-contain"
                      onPlay={() => setPlaying(true)}
                      onPause={() => setPlaying(false)}
                      onTimeUpdate={(e) => {
                        const t = e.currentTarget.currentTime;
                        setCurrentTime(t);
                        onTimeUpdate?.(t);
                      }}
                      onLoadedMetadata={(e) => {
                        const v = e.currentTarget;
                        v.playbackRate = playbackRate;
                        setDuration(v.duration || 0);
                        onLoadedMetadata?.(v.duration || 0, v.videoWidth, v.videoHeight);
                      }}
                    />
                  ),
                })}
              </div>
            ) : (
              <video
                ref={elRef as React.RefObject<HTMLVideoElement>}
                src={mediaUrl}
                playsInline
                onClick={togglePlay}
                className="max-w-full max-h-full rounded-lg shadow-md cursor-pointer"
                onPlay={() => setPlaying(true)}
                onPause={() => setPlaying(false)}
                onTimeUpdate={(e) => {
                  const t = e.currentTarget.currentTime;
                  setCurrentTime(t);
                  onTimeUpdate?.(t);
                }}
                onLoadedMetadata={(e) => {
                  const v = e.currentTarget;
                  v.playbackRate = playbackRate;
                  setDuration(v.duration || 0);
                  onLoadedMetadata?.(v.duration || 0, v.videoWidth, v.videoHeight);
                }}
              />
            )
          ) : (
            <div className="text-sm text-white/50">Loading media…</div>
          )}
        </div>

        <div className="shrink-0 flex items-center justify-between gap-3 px-3 py-1.5 rounded-[6px] border border-[#272623] bg-[#151513] text-[#f2f0ec]">
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              aria-label="Previous frame"
              onClick={() => stepFrame(-1)}
              className="ot-btn p-1.5 rounded hover:bg-white/10"
            >
              <ChevronLeft className="w-4 h-4" />
            </button>
            <button
              type="button"
              aria-label={playing ? "Pause" : "Play"}
              onClick={togglePlay}
              className="ot-btn p-1.5 rounded-[5px] bg-[var(--ot-accent)] text-[var(--ot-on-accent)]"
            >
              {playing ? <Pause className="w-4 h-4" /> : <Play className="w-4 h-4" />}
            </button>
            <button
              type="button"
              aria-label="Next frame"
              onClick={() => stepFrame(1)}
              className="ot-btn p-1.5 rounded hover:bg-white/10"
            >
              <ChevronRight className="w-4 h-4" />
            </button>
          </div>
          <div className="text-[11.5px] ot-mono text-[#9b978e]">
            {formatTimecode(currentTime)} / {formatTimecode(duration)}
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="w-full flex items-center gap-3 px-3.5 py-2.5 rounded-[8px] border border-[var(--ot-card-border)] bg-[var(--ot-card)]">
      {mediaUrl && (
        <audio
          ref={elRef as React.RefObject<HTMLAudioElement>}
          src={mediaUrl}
          onPlay={() => setPlaying(true)}
          onPause={() => setPlaying(false)}
          onTimeUpdate={(e) => {
            const t = e.currentTarget.currentTime;
            setCurrentTime(t);
            onTimeUpdate?.(t);
          }}
          onLoadedMetadata={(e) => {
            const a = e.currentTarget;
            setDuration(a.duration || 0);
            onLoadedMetadata?.(a.duration || 0, 0, 0);
          }}
        />
      )}
      <button
        type="button"
        aria-label={playing ? "Pause audio" : "Play audio"}
        onClick={togglePlay}
        className="ot-btn ot-btn-accent p-2 rounded-full bg-[var(--ot-accent)] text-[var(--ot-on-accent)] shrink-0"
      >
        {playing ? <Pause className="w-4 h-4" /> : <Play className="w-4 h-4" />}
      </button>
      <div className="flex-1 min-w-0">
        <div className="text-[13px] font-medium truncate">{fileBaseName(filePath)}</div>
        <div className="text-[11px] text-[var(--ot-ink-muted)] ot-mono">
          {formatTimecode(currentTime)} / {formatTimecode(duration)}
        </div>
      </div>
    </div>
  );
}

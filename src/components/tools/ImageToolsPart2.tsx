import { invoke } from "@tauri-apps/api/core";
import {
  FlipHorizontal2,
  FlipVertical2,
  RotateCcw,
  RotateCw,
} from "lucide-react";
import { useEffect, useState } from "react";
import { fileBaseName } from "../../types/formats";
import type { ToolSessionPayload } from "../../types/models";
import {
  CheckboxControl,
  closeToolSession,
  FormRow,
  FormShell,
  LabeledSlider,
  NumberField,
  OrderedFileList,
  SidebarSection,
  ToolShell,
} from "./ToolShell";

interface ImagePreviewResp {
  dataUrl: string;
  width: number;
  height: number;
}

export function ResizeImageTool({ session }: { session: ToolSessionPayload }) {
  const [imgInfo, setImgInfo] = useState<ImagePreviewResp | null>(null);
  const [mode, setMode] = useState<"longEdge" | "percent" | "exact">("longEdge");
  const [longEdge, setLongEdge] = useState(1920);
  const [percent, setPercent] = useState(50);
  const [width, setWidth] = useState(1280);
  const [height, setHeight] = useState(720);
  const [lockAspect, setLockAspect] = useState(true);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<ImagePreviewResp>("cmd_load_image_preview", {
      path: session.files[0],
      maxEdge: 600,
    })
      .then((res) => {
        setImgInfo(res);
        setWidth(res.width);
        setHeight(res.height);
      })
      .catch(() => {});
  }, [session.files]);

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_resize_image", {
      files: session.files,
      mode,
      longEdge,
      percent,
      width,
      height,
      lockAspect,
    });
    closeToolSession(session.sessionId);
  };

  return (
    <FormShell
      title="Resize images"
      subtitle={
        session.files.length === 1
          ? `${fileBaseName(session.files[0])}${imgInfo ? ` · ${imgInfo.width}×${imgInfo.height}` : ""}`
          : `${session.files.length} images selected`
      }
      applyLabel={`Resize ${session.files.length === 1 ? "image" : `${session.files.length} images`}`}
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
    >
      <div className="ot-card p-4 space-y-3">
        <div className="text-[12px] font-semibold uppercase tracking-wider text-[var(--ot-ink-muted)]">
          Resize mode
        </div>
        <div className="grid grid-cols-3 gap-2">
          {[
            { id: "longEdge" as const, label: "Max long edge" },
            { id: "percent" as const, label: "Percentage" },
            { id: "exact" as const, label: "Exact pixels" },
          ].map((m) => (
            <button
              key={m.id}
              type="button"
              onClick={() => setMode(m.id)}
              className={`ot-btn py-2 px-3 rounded-lg border text-[13px] font-medium ${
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

      {mode === "longEdge" && (
        <div className="ot-card p-4 space-y-3">
          <div className="flex flex-wrap gap-1.5">
            {[3840, 2560, 1920, 1280, 800].map((px) => (
              <button
                key={px}
                type="button"
                onClick={() => setLongEdge(px)}
                className={`ot-btn px-2.5 py-1 rounded-md border text-[12px] ot-tabular ${
                  longEdge === px
                    ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)] text-[var(--ot-accent)] font-medium"
                    : "border-[var(--ot-control-border)] bg-[var(--ot-control)]"
                }`}
              >
                {px} px
              </button>
            ))}
          </div>
          <NumberField
            label="Target long edge"
            value={longEdge}
            min={16}
            max={16000}
            step={16}
            unit="px"
            onChange={(v) => setLongEdge(Math.max(16, Math.round(v)))}
          />
        </div>
      )}

      {mode === "percent" && (
        <div className="ot-card p-4 space-y-3">
          <div className="flex flex-wrap gap-1.5">
            {[25, 50, 75, 150, 200].map((pct) => (
              <button
                key={pct}
                type="button"
                onClick={() => setPercent(pct)}
                className={`ot-btn px-2.5 py-1 rounded-md border text-[12px] ot-tabular ${
                  percent === pct
                    ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)] text-[var(--ot-accent)] font-medium"
                    : "border-[var(--ot-control-border)] bg-[var(--ot-control)]"
                }`}
              >
                {pct}%
              </button>
            ))}
          </div>
          <NumberField
            label="Scale percentage"
            value={percent}
            min={5}
            max={400}
            step={5}
            unit="%"
            onChange={(v) => setPercent(Math.max(5, Math.round(v)))}
          />
        </div>
      )}

      {mode === "exact" && (
        <div className="ot-card p-4 space-y-3">
          <div className="grid grid-cols-2 gap-3">
            <NumberField
              label="Width"
              value={width}
              min={1}
              max={16000}
              unit="px"
              onChange={(w) => {
                const nw = Math.max(1, Math.round(w));
                setWidth(nw);
                if (lockAspect && imgInfo && imgInfo.width > 0) {
                  setHeight(Math.max(1, Math.round((nw * imgInfo.height) / imgInfo.width)));
                }
              }}
            />
            <NumberField
              label="Height"
              value={height}
              min={1}
              max={16000}
              unit="px"
              onChange={(h) => {
                const nh = Math.max(1, Math.round(h));
                setHeight(nh);
                if (lockAspect && imgInfo && imgInfo.height > 0) {
                  setWidth(Math.max(1, Math.round((nh * imgInfo.width) / imgInfo.height)));
                }
              }}
            />
          </div>
          <CheckboxControl
            id="resize-lock-aspect"
            label="Preserve aspect ratio (fit inside box)"
            checked={lockAspect}
            onChange={setLockAspect}
          />
        </div>
      )}
    </FormShell>
  );
}

export function RotateImageTool({ session }: { session: ToolSessionPayload }) {
  const [imgInfo, setImgInfo] = useState<ImagePreviewResp | null>(null);
  const [quarterTurns, setQuarterTurns] = useState(0);
  const [flipH, setFlipH] = useState(false);
  const [flipV, setFlipV] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<ImagePreviewResp>("cmd_load_image_preview", {
      path: session.files[0],
      maxEdge: 900,
    })
      .then(setImgInfo)
      .catch(() => {});
  }, [session.files]);

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_rotate_image", {
      files: session.files,
      quarterTurns,
      flipH,
      flipV,
    });
    closeToolSession(session.sessionId);
  };

  return (
    <ToolShell
      title="Rotate & flip"
      subtitle={
        session.files.length === 1
          ? fileBaseName(session.files[0])
          : `${session.files.length} images selected`
      }
      applyLabel="Save rotated"
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      canApply={quarterTurns % 4 !== 0 || flipH || flipV}
      sidebar={
        <>
          <SidebarSection title="Rotation">
            <div className="grid grid-cols-2 gap-2">
              <button
                type="button"
                onClick={() => setQuarterTurns((q) => (q + 3) % 4)}
                className="ot-btn ot-btn-secondary flex items-center justify-center gap-1.5 py-2 rounded-lg border border-[var(--ot-control-border)] text-[12.5px] font-medium"
              >
                <RotateCcw className="w-4 h-4" /> Left 90°
              </button>
              <button
                type="button"
                onClick={() => setQuarterTurns((q) => (q + 1) % 4)}
                className="ot-btn ot-btn-secondary flex items-center justify-center gap-1.5 py-2 rounded-lg border border-[var(--ot-control-border)] text-[12.5px] font-medium"
              >
                <RotateCw className="w-4 h-4" /> Right 90°
              </button>
            </div>
            <button
              type="button"
              onClick={() => setQuarterTurns((q) => (q + 2) % 4)}
              className="ot-btn ot-btn-secondary w-full py-1.5 rounded-lg border border-[var(--ot-control-border)] text-[12.5px]"
            >
              Rotate 180°
            </button>
          </SidebarSection>

          <SidebarSection title="Flip">
            <div className="grid grid-cols-2 gap-2">
              <button
                type="button"
                onClick={() => setFlipH((v) => !v)}
                className={`ot-btn flex items-center justify-center gap-1.5 py-2 rounded-lg border text-[12.5px] font-medium ${
                  flipH
                    ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)] text-[var(--ot-accent)]"
                    : "border-[var(--ot-control-border)] bg-[var(--ot-control)]"
                }`}
              >
                <FlipHorizontal2 className="w-4 h-4" /> Horizontal
              </button>
              <button
                type="button"
                onClick={() => setFlipV((v) => !v)}
                className={`ot-btn flex items-center justify-center gap-1.5 py-2 rounded-lg border text-[12.5px] font-medium ${
                  flipV
                    ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)] text-[var(--ot-accent)]"
                    : "border-[var(--ot-control-border)] bg-[var(--ot-control)]"
                }`}
              >
                <FlipVertical2 className="w-4 h-4" /> Vertical
              </button>
            </div>
          </SidebarSection>

          <SidebarSection title="Summary">
            <div className="text-[12.5px] text-[var(--ot-ink-muted)] ot-tabular space-y-1">
              <div>Angle: {((quarterTurns % 4) + 4) % 4 * 90}° clockwise</div>
              <div>Flip: {[flipH && "Horizontal", flipV && "Vertical"].filter(Boolean).join(" + ") || "None"}</div>
            </div>
          </SidebarSection>
        </>
      }
    >
      {imgInfo ? (
        <img
          src={imgInfo.dataUrl}
          alt="Rotation preview"
          style={{
            transform: `rotate(${quarterTurns * 90}deg) scaleX(${flipH ? -1 : 1}) scaleY(${flipV ? -1 : 1})`,
            transition: "transform 200ms cubic-bezier(0.16, 1, 0.3, 1)",
          }}
          className="max-w-[78%] max-h-[78%] object-contain rounded-lg shadow-xl"
        />
      ) : (
        <div className="text-sm text-white/50">Loading preview…</div>
      )}
    </ToolShell>
  );
}

export function CreatePdfTool({ session }: { session: ToolSessionPayload }) {
  const [files, setFiles] = useState<string[]>(session.files);
  const [pageMode, setPageMode] = useState<"fitImage" | "letter" | "a4">("fitImage");
  const [busy, setBusy] = useState(false);

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_create_pdf", { files, pageMode });
    closeToolSession(session.sessionId);
  };

  return (
    <FormShell
      title="Create a PDF"
      subtitle="Combine images into a single multi-page PDF document"
      applyLabel="Create PDF"
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      canApply={files.length > 0}
    >
      <OrderedFileList
        files={files}
        onChange={setFiles}
        extensions={["png", "jpg", "jpeg", "webp", "bmp", "tiff", "heic", "avif"]}
        filterName="Images"
      />

      <div className="ot-card p-4 space-y-2.5">
        <div className="text-[12px] font-semibold uppercase tracking-wider text-[var(--ot-ink-muted)]">
          Page size
        </div>
        <div className="grid grid-cols-3 gap-2">
          {[
            { id: "fitImage" as const, label: "Fit each image", desc: "Exact image ratio" },
            { id: "letter" as const, label: "US Letter", desc: "8.5 × 11 in" },
            { id: "a4" as const, label: "A4", desc: "210 × 297 mm" },
          ].map((m) => (
            <button
              key={m.id}
              type="button"
              onClick={() => setPageMode(m.id)}
              className={`ot-btn text-left p-2.5 rounded-xl border ${
                pageMode === m.id
                  ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)]"
                  : "border-[var(--ot-control-border)] bg-[var(--ot-control)]"
              }`}
            >
              <div className="text-[13px] font-medium">{m.label}</div>
              <div className="text-[11px] text-[var(--ot-ink-muted)]">{m.desc}</div>
            </button>
          ))}
        </div>
      </div>
    </FormShell>
  );
}

export function CollageTool({ session }: { session: ToolSessionPayload }) {
  const [files, setFiles] = useState<string[]>(session.files);
  const [options, setOptions] = useState({
    layout: "grid" as "grid" | "row" | "column" | "featured",
    width: 1600,
    height: 1200,
    spacing: 16,
    cornerRadius: 14,
    background: "#ffffff",
  });
  const [previewUrl, setPreviewUrl] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const t = setTimeout(() => {
      if (files.length === 0) return;
      invoke<string>("cmd_render_collage_preview", {
        paths: files,
        options,
      })
        .then(setPreviewUrl)
        .catch(() => {});
    }, 140);
    return () => clearTimeout(t);
  }, [files, options]);

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_create_collage", { files, options });
    closeToolSession(session.sessionId);
  };

  return (
    <ToolShell
      title="Create a collage"
      subtitle={`${files.length} image${files.length === 1 ? "" : "s"}`}
      applyLabel="Export collage"
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      canApply={files.length > 0}
      sidebar={
        <>
          <SidebarSection title="Layout">
            <div className="grid grid-cols-2 gap-1.5">
              {(["grid", "row", "column", "featured"] as const).map((layout) => (
                <button
                  key={layout}
                  type="button"
                  onClick={() => setOptions((o) => ({ ...o, layout }))}
                  className={`ot-btn py-1.5 rounded-lg text-[12px] font-medium capitalize border ${
                    options.layout === layout
                      ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)] text-[var(--ot-accent)]"
                      : "border-[var(--ot-control-border)] bg-[var(--ot-control)]"
                  }`}
                >
                  {layout}
                </button>
              ))}
            </div>
          </SidebarSection>

          <SidebarSection title="Canvas size">
            <div className="grid grid-cols-3 gap-1.5">
              {[
                { label: "4:3", w: 1600, h: 1200 },
                { label: "1:1", w: 1600, h: 1600 },
                { label: "16:9", w: 1920, h: 1080 },
              ].map((p) => (
                <button
                  key={p.label}
                  type="button"
                  onClick={() => setOptions((o) => ({ ...o, width: p.w, height: p.h }))}
                  className={`ot-btn py-1 rounded-md border text-[11.5px] ot-tabular ${
                    options.width === p.w && options.height === p.h
                      ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)] text-[var(--ot-accent)] font-medium"
                      : "border-[var(--ot-control-border)] bg-[var(--ot-control)]"
                  }`}
                >
                  {p.label}
                </button>
              ))}
            </div>
            <div className="grid grid-cols-2 gap-2">
              <NumberField
                label="Width"
                value={options.width}
                min={320}
                max={6000}
                unit="px"
                onChange={(width) => setOptions((o) => ({ ...o, width: Math.max(320, width) }))}
              />
              <NumberField
                label="Height"
                value={options.height}
                min={320}
                max={6000}
                unit="px"
                onChange={(height) => setOptions((o) => ({ ...o, height: Math.max(320, height) }))}
              />
            </div>
          </SidebarSection>

          <SidebarSection title="Style">
            <LabeledSlider
              label="Spacing"
              value={options.spacing}
              min={0}
              max={64}
              step={2}
              formatValue={(v) => `${Math.round(v)} px`}
              onChange={(spacing) => setOptions((o) => ({ ...o, spacing }))}
            />
            <LabeledSlider
              label="Corner radius"
              value={options.cornerRadius}
              min={0}
              max={60}
              step={2}
              formatValue={(v) => `${Math.round(v)} px`}
              onChange={(cornerRadius) => setOptions((o) => ({ ...o, cornerRadius }))}
            />
            <FormRow label="Background" htmlFor="collage-bg">
              <input
                id="collage-bg"
                type="color"
                value={options.background}
                onChange={(e) => setOptions((o) => ({ ...o, background: e.target.value }))}
                className="w-10 h-7 rounded cursor-pointer border border-[var(--ot-control-border)] bg-transparent"
              />
            </FormRow>
          </SidebarSection>

          <SidebarSection title="Images">
            <OrderedFileList
              files={files}
              onChange={setFiles}
              extensions={["png", "jpg", "jpeg", "webp", "bmp", "tiff"]}
              filterName="Images"
            />
          </SidebarSection>
        </>
      }
    >
      {previewUrl ? (
        <img
          src={previewUrl}
          alt="Collage preview"
          className="max-w-full max-h-full object-contain rounded-lg shadow-xl"
        />
      ) : (
        <div className="text-sm text-white/50">Composing preview…</div>
      )}
    </ToolShell>
  );
}

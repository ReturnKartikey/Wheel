import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { Plus, RotateCcw, Trash2 } from "lucide-react";
import { useEffect, useState } from "react";
import { fileBaseName } from "../../types/formats";
import {
  DEFAULT_PHOTO_ADJUSTMENTS,
  type PhotoAdjustments,
  type RectNorm,
  type RedactionBox,
  type RedactionStyle,
  type ToolSessionPayload,
} from "../../types/models";
import {
  closeToolSession,
  FormRow,
  LabeledSlider,
  NumberField,
  RectangleEditorCanvas,
  SidebarSection,
  SwitchControl,
  ToolShell,
} from "./ToolShell";

interface ImagePreviewResp {
  dataUrl: string;
  width: number;
  height: number;
  format: string;
  sizeBytes: number;
}

export function EditPhotoTool({ session }: { session: ToolSessionPayload }) {
  const file = session.files[0];
  const [adj, setAdj] = useState<PhotoAdjustments>(DEFAULT_PHOTO_ADJUSTMENTS);
  const [previewUrl, setPreviewUrl] = useState<string | null>(null);
  const [dims, setDims] = useState<{ w: number; h: number }>({ w: 0, h: 0 });
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<ImagePreviewResp>("cmd_load_image_preview", { path: file, maxEdge: 1200 })
      .then((res) => {
        setDims({ w: res.width, h: res.height });
        setPreviewUrl(res.dataUrl);
      })
      .catch(() => {});
  }, [file]);

  useEffect(() => {
    const t = setTimeout(() => {
      invoke<string>("cmd_render_photo_adjustments_preview", {
        path: file,
        maxEdge: 960,
        adjustments: adj,
      })
        .then(setPreviewUrl)
        .catch(() => {});
    }, 90);
    return () => clearTimeout(t);
  }, [file, adj]);

  const set = <K extends keyof PhotoAdjustments>(key: K, val: PhotoAdjustments[K]) =>
    setAdj((prev) => ({ ...prev, [key]: val }));

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_edit_image", { file, adjustments: adj });
    closeToolSession(session.sessionId);
  };

  return (
    <ToolShell
      title="Edit photo"
      subtitle={`${fileBaseName(file)} · ${dims.w}×${dims.h}`}
      applyLabel="Export edited photo"
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      stageFooter={
        <div className="flex items-center justify-between text-[11px] ot-mono">
          <div className="flex items-center gap-3">
            <span>sRGB IEC61966</span>
            <span className="text-[var(--ot-accent)]">8-BIT · LOCAL</span>
          </div>
          <span>{dims.w > 0 ? `${dims.w} × ${dims.h} px` : "Loading dimensions…"}</span>
        </div>
      }
      sidebarHeader={
        <button
          type="button"
          aria-label="Reset all adjustments"
          onClick={() => setAdj(DEFAULT_PHOTO_ADJUSTMENTS)}
          className="ot-btn p-1.5 rounded-md border border-[var(--ot-control-border)] text-[var(--ot-ink-muted)] hover:text-[var(--ot-ink)]"
        >
          <RotateCcw className="w-3.5 h-3.5" />
        </button>
      }
      sidebar={
        <>
          <SidebarSection title="Presets">
            <div className="grid grid-cols-4 gap-1.5">
              {[
                {
                  name: "Auto",
                  val: { ...DEFAULT_PHOTO_ADJUSTMENTS, contrast: 1.08, clarity: 0.18, vibrance: 0.22 },
                },
                {
                  name: "Warm",
                  val: { ...DEFAULT_PHOTO_ADJUSTMENTS, temperature: 7400, saturation: 1.12, vignette: 0.2 },
                },
                {
                  name: "Vivid",
                  val: { ...DEFAULT_PHOTO_ADJUSTMENTS, contrast: 1.14, saturation: 1.24, vibrance: 0.3 },
                },
                {
                  name: "Noir",
                  val: { ...DEFAULT_PHOTO_ADJUSTMENTS, monochrome: true, contrast: 1.25, grain: 0.15 },
                },
              ].map((p) => (
                <button
                  key={p.name}
                  type="button"
                  onClick={() => setAdj(p.val)}
                  className="ot-btn ot-btn-secondary py-1.5 rounded-md border border-[var(--ot-control-border)] text-[11.5px] font-medium"
                >
                  {p.name}
                </button>
              ))}
            </div>
          </SidebarSection>

          <SidebarSection title="Light">
            <LabeledSlider label="Exposure" value={adj.exposure} min={-2} max={2} step={0.05} defaultValue={0} onChange={(v) => set("exposure", v)} />
            <LabeledSlider label="Brightness" value={adj.brightness} min={-0.5} max={0.5} step={0.02} defaultValue={0} onChange={(v) => set("brightness", v)} />
            <LabeledSlider label="Contrast" value={adj.contrast} min={0.5} max={1.8} step={0.02} defaultValue={1} onChange={(v) => set("contrast", v)} />
            <LabeledSlider label="Highlights" value={adj.highlights} min={0} max={2} step={0.02} defaultValue={1} onChange={(v) => set("highlights", v)} />
            <LabeledSlider label="Shadows" value={adj.shadows} min={-1} max={1} step={0.02} defaultValue={0} onChange={(v) => set("shadows", v)} />
          </SidebarSection>

          <SidebarSection title="Color">
            <LabeledSlider label="Saturation" value={adj.saturation} min={0} max={2} step={0.02} defaultValue={1} onChange={(v) => set("saturation", v)} />
            <LabeledSlider label="Vibrance" value={adj.vibrance} min={-1} max={1} step={0.02} defaultValue={0} onChange={(v) => set("vibrance", v)} />
            <LabeledSlider label="Temperature" value={adj.temperature} min={3000} max={10000} step={50} defaultValue={6500} formatValue={(v) => `${Math.round(v)}K`} onChange={(v) => set("temperature", v)} />
            <LabeledSlider label="Tint" value={adj.tint} min={-50} max={50} step={1} defaultValue={0} formatValue={(v) => `${Math.round(v)}`} onChange={(v) => set("tint", v)} />
          </SidebarSection>

          <SidebarSection title="Detail & Effects">
            <LabeledSlider label="Sharpness" value={adj.sharpness} min={0} max={1.5} step={0.02} defaultValue={0} onChange={(v) => set("sharpness", v)} />
            <LabeledSlider label="Clarity" value={adj.clarity} min={0} max={1.5} step={0.02} defaultValue={0} onChange={(v) => set("clarity", v)} />
            <LabeledSlider label="Dehaze" value={adj.dehaze} min={0} max={1} step={0.02} defaultValue={0} onChange={(v) => set("dehaze", v)} />
            <LabeledSlider label="Noise reduction" value={adj.noiseReduction} min={0} max={1} step={0.02} defaultValue={0} onChange={(v) => set("noiseReduction", v)} />
            <LabeledSlider label="Film grain" value={adj.grain} min={0} max={1} step={0.02} defaultValue={0} onChange={(v) => set("grain", v)} />
            <LabeledSlider label="Vignette" value={adj.vignette} min={0} max={1} step={0.02} defaultValue={0} onChange={(v) => set("vignette", v)} />
            <LabeledSlider label="Sepia" value={adj.sepia} min={0} max={1} step={0.02} defaultValue={0} onChange={(v) => set("sepia", v)} />
            <SwitchControl
              id="edit-mono"
              label="Black & White"
              checked={adj.monochrome}
              onChange={(v) => set("monochrome", v)}
            />
          </SidebarSection>
        </>
      }
    >
      {previewUrl ? (
        <img
          src={previewUrl}
          alt="Edited photo preview"
          className="max-w-full max-h-full object-contain rounded-lg shadow-xl"
        />
      ) : (
        <div className="text-sm text-white/50">Loading photo…</div>
      )}
    </ToolShell>
  );
}

export function FrameImageTool({ session }: { session: ToolSessionPayload }) {
  const file = session.files[0];
  const [options, setOptions] = useState({
    backgroundKind: "gradient" as "color" | "gradient" | "image",
    color: "#ffffff",
    gradientA: "#ff7e47",
    gradientB: "#ffb347",
    gradientAngle: 135,
    backgroundImagePath: null as string | null,
    backgroundBlur: 18,
    aspectRatio: null as number | null,
    padding: 0.1,
    cornerRadius: 24,
    shadow: 28,
  });
  const [previewUrl, setPreviewUrl] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const t = setTimeout(() => {
      invoke<string>("cmd_render_framed_preview", {
        path: file,
        maxEdge: 900,
        options,
      })
        .then(setPreviewUrl)
        .catch(() => {});
    }, 100);
    return () => clearTimeout(t);
  }, [file, options]);

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_frame_image", { file, options });
    closeToolSession(session.sessionId);
  };

  return (
    <ToolShell
      title="Add a background"
      subtitle={fileBaseName(file)}
      applyLabel="Export framed photo"
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      sidebar={
        <>
          <SidebarSection title="Background style">
            <div className="grid grid-cols-3 gap-1.5">
              {(["color", "gradient", "image"] as const).map((kind) => (
                <button
                  key={kind}
                  type="button"
                  onClick={() => setOptions((o) => ({ ...o, backgroundKind: kind }))}
                  className={`ot-btn py-1.5 rounded-lg text-[12px] font-medium capitalize border ${
                    options.backgroundKind === kind
                      ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)] text-[var(--ot-accent)]"
                      : "border-[var(--ot-control-border)] bg-[var(--ot-control)]"
                  }`}
                >
                  {kind}
                </button>
              ))}
            </div>

            {options.backgroundKind === "color" && (
              <div className="space-y-2 pt-1">
                <div className="flex items-center gap-2">
                  {["#ffffff", "#111318", "#f3f4f6", "#fff1e6", "#0f172a"].map((c) => (
                    <button
                      key={c}
                      type="button"
                      aria-label={`Color ${c}`}
                      onClick={() => setOptions((o) => ({ ...o, color: c }))}
                      style={{ backgroundColor: c }}
                      className={`w-6 h-6 rounded-full border ${
                        options.color === c
                          ? "border-[var(--ot-accent)] ring-2 ring-[var(--ot-accent)]"
                          : "border-zinc-400/50"
                      }`}
                    />
                  ))}
                  <input
                    type="color"
                    aria-label="Custom background color"
                    value={options.color}
                    onChange={(e) => setOptions((o) => ({ ...o, color: e.target.value }))}
                    className="w-7 h-6 rounded cursor-pointer border-0 bg-transparent"
                  />
                </div>
              </div>
            )}

            {options.backgroundKind === "gradient" && (
              <div className="space-y-2.5 pt-1">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <input
                      type="color"
                      aria-label="Gradient start color"
                      value={options.gradientA}
                      onChange={(e) => setOptions((o) => ({ ...o, gradientA: e.target.value }))}
                      className="w-8 h-7 rounded cursor-pointer border-0 bg-transparent"
                    />
                    <input
                      type="color"
                      aria-label="Gradient end color"
                      value={options.gradientB}
                      onChange={(e) => setOptions((o) => ({ ...o, gradientB: e.target.value }))}
                      className="w-8 h-7 rounded cursor-pointer border-0 bg-transparent"
                    />
                  </div>
                  <button
                    type="button"
                    onClick={() =>
                      setOptions((o) => ({ ...o, gradientA: "#4f46e5", gradientB: "#ec4899" }))
                    }
                    className="text-[11px] text-[var(--ot-accent)] hover:underline"
                  >
                    Sunset Indigo
                  </button>
                </div>
                <LabeledSlider
                  label="Angle"
                  value={options.gradientAngle}
                  min={0}
                  max={360}
                  step={5}
                  formatValue={(v) => `${Math.round(v)}°`}
                  onChange={(v) => setOptions((o) => ({ ...o, gradientAngle: v }))}
                />
              </div>
            )}

            {options.backgroundKind === "image" && (
              <div className="space-y-2.5 pt-1">
                <button
                  type="button"
                  onClick={async () => {
                    const picked = await open({
                      filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp"] }],
                    });
                    if (typeof picked === "string") {
                      setOptions((o) => ({ ...o, backgroundImagePath: picked }));
                    }
                  }}
                  className="ot-btn ot-btn-secondary w-full py-1.5 px-3 rounded-lg border border-[var(--ot-control-border)] text-[12px]"
                >
                  {options.backgroundImagePath
                    ? `Using: ${fileBaseName(options.backgroundImagePath)}`
                    : "Use blurred original or pick image…"}
                </button>
                <LabeledSlider
                  label="Background blur"
                  value={options.backgroundBlur}
                  min={0}
                  max={60}
                  step={1}
                  formatValue={(v) => `${Math.round(v)}`}
                  onChange={(v) => setOptions((o) => ({ ...o, backgroundBlur: v }))}
                />
              </div>
            )}
          </SidebarSection>

          <SidebarSection title="Aspect ratio">
            <div className="grid grid-cols-3 gap-1.5">
              {[
                { label: "Original", val: null },
                { label: "1:1", val: 1 },
                { label: "4:5", val: 4 / 5 },
                { label: "16:9", val: 16 / 9 },
                { label: "9:16", val: 9 / 16 },
                { label: "3:2", val: 1.5 },
              ].map((ar) => {
                const active =
                  (ar.val === null && options.aspectRatio === null) ||
                  (ar.val !== null &&
                    options.aspectRatio !== null &&
                    Math.abs(ar.val - options.aspectRatio) < 0.01);
                return (
                  <button
                    key={ar.label}
                    type="button"
                    onClick={() => setOptions((o) => ({ ...o, aspectRatio: ar.val }))}
                    className={`ot-btn py-1 rounded-md text-[11.5px] border ot-tabular ${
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

          <SidebarSection title="Frame geometry">
            <LabeledSlider
              label="Padding"
              value={options.padding}
              min={0}
              max={0.35}
              step={0.01}
              formatValue={(v) => `${Math.round(v * 100)}%`}
              onChange={(v) => setOptions((o) => ({ ...o, padding: v }))}
            />
            <LabeledSlider
              label="Corner radius"
              value={options.cornerRadius}
              min={0}
              max={120}
              step={2}
              formatValue={(v) => `${Math.round(v)} px`}
              onChange={(v) => setOptions((o) => ({ ...o, cornerRadius: v }))}
            />
            <LabeledSlider
              label="Shadow"
              value={options.shadow}
              min={0}
              max={80}
              step={2}
              formatValue={(v) => `${Math.round(v)}`}
              onChange={(v) => setOptions((o) => ({ ...o, shadow: v }))}
            />
          </SidebarSection>
        </>
      }
    >
      {previewUrl ? (
        <img
          src={previewUrl}
          alt="Framed image preview"
          className="max-w-full max-h-full object-contain rounded-lg shadow-xl"
        />
      ) : (
        <div className="text-sm text-white/50">Rendering preview…</div>
      )}
    </ToolShell>
  );
}

export function CropImageTool({ session }: { session: ToolSessionPayload }) {
  const file = session.files[0];
  const [imgInfo, setImgInfo] = useState<ImagePreviewResp | null>(null);
  const [rect, setRect] = useState<RectNorm>({ x: 0.1, y: 0.1, width: 0.8, height: 0.8 });
  const [aspect, setAspect] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<ImagePreviewResp>("cmd_load_image_preview", { path: file, maxEdge: 1600 })
      .then(setImgInfo)
      .catch(() => {});
  }, [file]);

  const wPx = Math.max(1, Math.round(rect.width * (imgInfo?.width || 100)));
  const hPx = Math.max(1, Math.round(rect.height * (imgInfo?.height || 100)));
  const xPx = Math.max(0, Math.round(rect.x * (imgInfo?.width || 100)));
  const yPx = Math.max(0, Math.round(rect.y * (imgInfo?.height || 100)));

  const apply = async () => {
    setBusy(true);
    await invoke("cmd_run_crop_image", {
      file,
      x: xPx,
      y: yPx,
      width: wPx,
      height: hPx,
    });
    closeToolSession(session.sessionId);
  };

  return (
    <ToolShell
      title="Crop image"
      subtitle={imgInfo ? `${fileBaseName(file)} · ${imgInfo.width}×${imgInfo.height}` : fileBaseName(file)}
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
                { label: "1:1", val: 1 },
                { label: "4:3", val: 4 / 3 },
                { label: "16:9", val: 16 / 9 },
                { label: "3:2", val: 1.5 },
                { label: "9:16", val: 9 / 16 },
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
                      if (ar.val && imgInfo) {
                        const imgRatio = imgInfo.width / Math.max(1, imgInfo.height);
                        const normRatio = ar.val / imgRatio;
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
                    className={`ot-btn py-1.5 rounded-md text-[12px] border ot-tabular ${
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

          <SidebarSection title="Pixel selection">
            <div className="grid grid-cols-2 gap-2.5">
              <NumberField
                label="Left (X)"
                value={xPx}
                min={0}
                max={Math.max(0, (imgInfo?.width || 100) - 1)}
                unit="px"
                onChange={(v) =>
                  imgInfo &&
                  setRect((r) => ({ ...r, x: Math.min(1 - r.width, Math.max(0, v / imgInfo.width)) }))
                }
              />
              <NumberField
                label="Top (Y)"
                value={yPx}
                min={0}
                max={Math.max(0, (imgInfo?.height || 100) - 1)}
                unit="px"
                onChange={(v) =>
                  imgInfo &&
                  setRect((r) => ({ ...r, y: Math.min(1 - r.height, Math.max(0, v / imgInfo.height)) }))
                }
              />
              <NumberField
                label="Width"
                value={wPx}
                min={1}
                max={imgInfo?.width || 100}
                unit="px"
                onChange={(v) =>
                  imgInfo &&
                  setRect((r) => ({
                    ...r,
                    width: Math.min(1 - r.x, Math.max(0.02, v / imgInfo.width)),
                  }))
                }
              />
              <NumberField
                label="Height"
                value={hPx}
                min={1}
                max={imgInfo?.height || 100}
                unit="px"
                onChange={(v) =>
                  imgInfo &&
                  setRect((r) => ({
                    ...r,
                    height: Math.min(1 - r.y, Math.max(0.02, v / imgInfo.height)),
                  }))
                }
              />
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
      {imgInfo ? (
        <RectangleEditorCanvas
          mode="crop"
          contentWidth={imgInfo.width}
          contentHeight={imgInfo.height}
          rect={rect}
          aspectRatio={aspect}
          onChange={setRect}
        >
          <img src={imgInfo.dataUrl} alt="Crop target" className="w-full h-full object-contain" />
        </RectangleEditorCanvas>
      ) : (
        <div className="text-sm text-white/50">Loading image…</div>
      )}
    </ToolShell>
  );
}

export function RedactImageTool({ session }: { session: ToolSessionPayload }) {
  const file = session.files[0];
  const [imgInfo, setImgInfo] = useState<ImagePreviewResp | null>(null);
  const [boxes, setBoxes] = useState<RedactionBox[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [defaultStyle, setDefaultStyle] = useState<RedactionStyle>("solid");
  const [defaultColor, setDefaultColor] = useState("#000000");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    invoke<ImagePreviewResp>("cmd_load_image_preview", { path: file, maxEdge: 1400 })
      .then(setImgInfo)
      .catch(() => {});
  }, [file]);

  const addBox = (rect: RectNorm) => {
    const id = `r-${Date.now()}-${boxes.length + 1}`;
    const next: RedactionBox = {
      id,
      rect: {
        x: Math.min(0.86, rect.x),
        y: Math.min(0.9, rect.y),
        width: rect.width,
        height: rect.height,
      },
      style: defaultStyle,
      color: defaultColor,
      start: 0,
      end: null,
      label: `Redaction ${boxes.length + 1}`,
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
    await invoke("cmd_run_redact_image", { file, redactions: boxes });
    closeToolSession(session.sessionId);
  };

  return (
    <ToolShell
      title="Redact photo"
      subtitle={`${fileBaseName(file)} · Click image to add box`}
      applyLabel="Export redacted photo"
      onApply={apply}
      onCancel={() => closeToolSession(session.sessionId)}
      busy={busy}
      canApply={boxes.length > 0}
      sidebar={
        <>
          <SidebarSection
            title={`Redaction boxes (${boxes.length})`}
            action={
              <button
                type="button"
                onClick={() => addBox({ x: 0.25, y: 0.35, width: 0.3, height: 0.14 })}
                className="ot-btn ot-btn-secondary inline-flex items-center gap-1 px-2 py-0.5 rounded border border-[var(--ot-control-border)] text-[11px]"
              >
                <Plus className="w-3 h-3" /> Add box
              </button>
            }
          >
            {boxes.length === 0 ? (
              <p className="text-[12px] text-[var(--ot-ink-muted)]">
                Click anywhere on the image canvas or click “Add box” to place a redaction mask.
              </p>
            ) : (
              <div className="space-y-1.5 max-h-[180px] overflow-y-auto">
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
                      {b.label} · <span className="capitalize text-[var(--ot-ink-muted)]">{b.style}</span>
                    </span>
                    <button
                      type="button"
                      aria-label={`Delete ${b.label}`}
                      onClick={(e) => {
                        e.stopPropagation();
                        setBoxes((prev) => prev.filter((x) => x.id !== b.id));
                        if (selectedId === b.id) setSelectedId(null);
                      }}
                      className="text-rose-500 p-0.5 rounded hover:bg-rose-500/15"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                ))}
              </div>
            )}
          </SidebarSection>

          <SidebarSection title={selected ? "Selected redaction" : "Default mask style"}>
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
                    className={`ot-btn py-1.5 rounded-md text-[12px] font-medium capitalize border ${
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
            {(selected ? selected.style : defaultStyle) === "solid" && (
              <FormRow label="Fill color" htmlFor="redact-color">
                <input
                  id="redact-color"
                  type="color"
                  value={selected ? selected.color : defaultColor}
                  onChange={(e) => {
                    setDefaultColor(e.target.value);
                    if (selected) updateSelected({ color: e.target.value });
                  }}
                  className="w-10 h-7 rounded cursor-pointer border border-[var(--ot-control-border)] bg-transparent"
                />
              </FormRow>
            )}
          </SidebarSection>
        </>
      }
    >
      {imgInfo ? (
        <RectangleEditorCanvas
          mode="redact"
          contentWidth={imgInfo.width}
          contentHeight={imgInfo.height}
          boxes={boxes}
          selectedId={selectedId}
          onSelect={setSelectedId}
          onChangeBoxes={setBoxes}
          onCreateBox={addBox}
        >
          <img src={imgInfo.dataUrl} alt="Redaction target" className="w-full h-full object-contain" />
        </RectangleEditorCanvas>
      ) : (
        <div className="text-sm text-white/50">Loading image…</div>
      )}
    </ToolShell>
  );
}

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  ArrowRight,
  CheckCircle2,
  ExternalLink,
  FolderOpen,
  Image as ImageIcon,
  Layers,
  Plus,
  Settings,
  SlidersHorizontal,
  Trash2,
  Upload,
  Video,
  FileText,
  X,
} from "lucide-react";
import { FILE_ACTIONS, FORMAT_META, TOOLS_META, type FileFormat, type ToolID } from "../types/formats";
import type { AppSettings, IslandStatePayload, RadialItem } from "../types/models";
import { BrandLogo } from "./BrandArtwork";
import { SymbolIcon } from "./icons";

interface FileEntryInfo {
  path: string;
  name: string;
  size: number;
  format: FileFormat | null;
  error: string | null;
}

interface BatchInspection {
  entries: FileEntryInfo[];
  conversionItems: RadialItem[];
  toolItems: RadialItem[];
  actionItems: RadialItem[];
}

const DEFAULT_SHOWCASE_FORMATS: { id: FileFormat; label: string; detail: string }[] = [
  { id: "webp", label: "WEBP", detail: "Compact web image" },
  { id: "avif", label: "AVIF", detail: "Modern high efficiency" },
  { id: "png", label: "PNG", detail: "Lossless + alpha" },
  { id: "jpg", label: "JPG", detail: "Universal photo" },
  { id: "pdf", label: "PDF", detail: "Portable document" },
  { id: "mp4", label: "MP4", detail: "H.264 universal video" },
  { id: "mp3", label: "MP3", detail: "Compressed audio" },
  { id: "tiff", label: "TIFF", detail: "Archival print master" },
];

const TOOL_GROUPS: { title: string; ids: ToolID[] }[] = [
  {
    title: "Image",
    ids: [
      "editImage",
      "frameImage",
      "cropImage",
      "redactImage",
      "resizeImage",
      "rotateImage",
      "createPDF",
      "createCollage",
    ],
  },
  {
    title: "Video & Audio",
    ids: [
      "trimVideo",
      "cropVideo",
      "changeVideoSpeed",
      "joinVideos",
      "videoSnapshots",
      "splitVideo",
      "redactVideo",
      "normalizeAudio",
      "audioToVideo",
      "trimAudio",
      "audioChannels",
      "redactAudio",
    ],
  },
  {
    title: "PDF & General",
    ids: ["annotatePDF", "mergePDF", "organizePDF", "splitPDF", "compress", "editMetadata"],
  },
];

function formatSize(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${bytes} B`;
}

function outputLocationLabel(settings: AppSettings | null): string {
  if (!settings) return "Beside original";
  switch (settings.outputLocation) {
    case "downloads":
      return "Downloads";
    case "desktop":
      return "Desktop";
    case "custom":
      return settings.customOutputDir || "Custom folder";
    default:
      return "Beside original";
  }
}

export function BatchWindow() {
  const [paths, setPaths] = useState<string[]>([]);
  const [inspection, setInspection] = useState<BatchInspection>({
    entries: [],
    conversionItems: [],
    toolItems: [],
    actionItems: [],
  });
  const [mode, setMode] = useState<"convert" | "tools" | "actions">("convert");
  const [selectedConvertId, setSelectedConvertId] = useState<string | null>(null);
  const [hoveredDetail, setHoveredDetail] = useState<string | null>(null);
  const [islandState, setIslandState] = useState<IslandStatePayload | null>(null);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [actionToast, setActionToast] = useState<string | null>(null);
  const [draggingOver, setDraggingOver] = useState(false);

  const inspect = useCallback(async (list: string[]) => {
    if (list.length === 0) {
      setInspection({ entries: [], conversionItems: [], toolItems: [], actionItems: [] });
      setSelectedConvertId(null);
      return;
    }
    const res = await invoke<BatchInspection>("cmd_inspect_files", { paths: list });
    setInspection(res);
    setSelectedConvertId((prev) =>
      prev && res.conversionItems.some((it) => it.id === prev)
        ? prev
        : res.conversionItems[0]?.id ?? null
    );
  }, []);

  useEffect(() => {
    invoke<string[]>("cmd_take_batch_initial_files")
      .then((initial) => {
        if (initial.length > 0) {
          setPaths(initial);
          inspect(initial);
        }
      })
      .catch(() => {});

    invoke<IslandStatePayload>("cmd_island_get_state")
      .then(setIslandState)
      .catch(() => {});

    invoke<AppSettings>("get_settings")
      .then(setSettings)
      .catch(() => {});

    const u1 = listen<string[]>("batch:add-files", (e) => {
      setPaths((prev) => {
        const merged = Array.from(new Set([...prev, ...e.payload])).slice(0, 100);
        inspect(merged);
        return merged;
      });
    });
    const u2 = listen<IslandStatePayload>("batch:update", (e) => {
      setIslandState(e.payload);
    });
    const u3 = listen<boolean>("batch:drag-hover", (e) => {
      setDraggingOver(e.payload);
    });
    const u4 = listen<AppSettings>("settings:updated", (e) => {
      setSettings(e.payload);
    });
    return () => {
      u1.then((f) => f());
      u2.then((f) => f());
      u3.then((f) => f());
      u4.then((f) => f());
    };
  }, [inspect]);

  const addFilesViaDialog = async () => {
    const picked = await open({ multiple: true, title: "Select files to convert or edit" });
    if (!picked) return;
    const list = Array.isArray(picked) ? picked : [picked];
    const merged = Array.from(new Set([...paths, ...list])).slice(0, 100);
    setPaths(merged);
    inspect(merged);
  };

  const removeFile = (target: string) => {
    const next = paths.filter((p) => p !== target);
    setPaths(next);
    inspect(next);
  };

  const clearAll = () => {
    setPaths([]);
    inspect([]);
    setActionToast(null);
  };

  const runRadialItem = async (item: RadialItem) => {
    if (paths.length === 0) return;
    setActionToast(null);
    if (item.action.kind === "convert") {
      await invoke("cmd_start_conversion", { paths, target: item.action.target });
    } else if (item.action.kind === "tool") {
      await invoke("cmd_open_tool", { tool: item.action.tool, files: paths });
    } else if (item.action.kind === "fileAction") {
      try {
        const msg = await invoke<string>("cmd_run_file_action", {
          action: item.action.action,
          paths,
        });
        setActionToast(msg);
      } catch (err) {
        setActionToast(String(err));
      }
    }
  };

  const availableToolsMap = useMemo(() => {
    const map = new Map<string, RadialItem>();
    for (const item of inspection.toolItems) {
      if (item.action.kind === "tool") {
        map.set(item.action.tool, item);
      }
    }
    return map;
  }, [inspection.toolItems]);

  const availableActionsMap = useMemo(() => {
    const map = new Map<string, RadialItem>();
    for (const item of inspection.actionItems) {
      if (item.action.kind === "fileAction") {
        map.set(item.action.action, item);
      }
    }
    return map;
  }, [inspection.actionItems]);

  const selectedConvertItem = useMemo(
    () =>
      inspection.conversionItems.find((it) => it.id === selectedConvertId) ??
      inspection.conversionItems[0] ??
      null,
    [inspection.conversionItems, selectedConvertId]
  );

  const totalBytes = useMemo(
    () => inspection.entries.reduce((acc, e) => acc + (e.size || 0), 0),
    [inspection.entries]
  );

  const jobs = islandState?.jobs ?? [];
  const convertCards =
    paths.length > 0 && inspection.conversionItems.length > 0
      ? inspection.conversionItems.map((it) => ({
          id: it.id,
          label: it.label,
          detail: it.detail,
          item: it as RadialItem | null,
          enabled: true,
        }))
      : DEFAULT_SHOWCASE_FORMATS.map((f) => ({
          id: `convert:${f.id}`,
          label: f.label,
          detail: f.detail,
          item: null as RadialItem | null,
          enabled: paths.length === 0,
        }));

  const modeBadge =
    mode === "convert"
      ? `${convertCards.length} FORMATS`
      : mode === "tools"
        ? paths.length > 0
          ? `${inspection.toolItems.length} / 26 READY`
          : "26 TOOLS"
        : `${FILE_ACTIONS.length} ACTIONS`;

  return (
    <div
      className="w-full h-full flex flex-col overflow-hidden bg-[var(--ot-bg)] text-[var(--ot-ink)]"
      onDragOver={(e) => {
        e.preventDefault();
      }}
      onDrop={(e) => {
        e.preventDefault();
      }}
    >
      {/* Top Architectural Header */}
      <header className="h-11 px-4 border-b border-[var(--ot-card-border)] flex items-center justify-between shrink-0 bg-[var(--ot-bg)]">
        <div className="flex items-center gap-2.5 min-w-0">
          <BrandLogo size={20} className="shrink-0" />
          <h1 className="text-[13px] font-semibold tracking-tight">Wheel</h1>
          <span className="text-[var(--ot-card-border)] select-none">/</span>
          <span className="text-[11.5px] text-[var(--ot-ink-muted)] truncate">
            Batch Drop · Hold Shift while dragging from Explorer
          </span>
        </div>
        <div className="flex items-center gap-2 shrink-0">
          <button
            type="button"
            onClick={() => invoke("cmd_open_settings", { tab: null })}
            className="flex items-center gap-1.5 px-2.5 py-1 rounded-[6px] text-[12px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] text-[var(--ot-ink)] ot-btn ot-btn-secondary"
          >
            <Settings size={13} /> Settings
          </button>
        </div>
      </header>

      {/* Main Split Workstation */}
      <div className="flex-1 grid grid-cols-[430px_1fr] overflow-hidden">
        {/* Left: Target / Tool / Action Selector */}
        <aside className="border-r border-[var(--ot-card-border)] bg-[var(--ot-bg)] flex flex-col overflow-hidden">
          {/* Segmented Mode Bar */}
          <div className="px-4 py-3 border-b border-[var(--ot-border-subtle)] flex items-center justify-between gap-2 shrink-0">
            <div className="inline-flex p-0.5 rounded-[7px] border border-[var(--ot-control-border)] bg-[var(--ot-surface-low)]">
              {(
                [
                  ["convert", "Convert"],
                  ["tools", "Tools (26)"],
                  ["actions", "Actions"],
                ] as const
              ).map(([m, label]) => (
                <button
                  key={m}
                  type="button"
                  onClick={() => {
                    setMode(m);
                    setHoveredDetail(null);
                  }}
                  className={`px-3 py-1 rounded-[5px] text-[12px] font-medium ot-btn ${
                    mode === m
                      ? "bg-[var(--ot-accent)] text-[#181715]"
                      : "text-[var(--ot-ink-muted)] hover:text-[var(--ot-ink)]"
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>
            <span className="text-[10.5px] ot-mono font-medium uppercase tracking-wider px-2 py-0.5 rounded bg-[var(--ot-surface-low)] border border-[var(--ot-card-border)] text-[var(--ot-ink-muted)]">
              {modeBadge}
            </span>
          </div>

          {/* Mode Body */}
          <div className="flex-1 overflow-y-auto p-4">
            {mode === "convert" && (
              <div className="flex flex-col gap-3">
                {paths.length > 0 && inspection.conversionItems.length === 0 ? (
                  <div className="ot-card p-5 text-center">
                    <div className="text-[13px] font-medium">No shared conversion target</div>
                    <p className="text-[11.5px] text-[var(--ot-ink-muted)] mt-1">
                      Selected files have mixed incompatible formats. Try Tools (26) or Actions.
                    </p>
                  </div>
                ) : (
                  <div className="grid grid-cols-2 gap-2">
                    {convertCards.map((card) => {
                      const isSelected =
                        paths.length > 0
                          ? selectedConvertItem?.id === card.id
                          : selectedConvertId === card.id;
                      return (
                        <button
                          key={card.id}
                          type="button"
                          onClick={() => {
                            if (paths.length === 0) {
                              setSelectedConvertId(card.id);
                              addFilesViaDialog();
                            } else {
                              setSelectedConvertId(card.id);
                            }
                          }}
                          onDoubleClick={() => {
                            if (card.item) runRadialItem(card.item);
                          }}
                          onMouseEnter={() => setHoveredDetail(card.detail)}
                          onMouseLeave={() => setHoveredDetail(null)}
                          className={`ot-btn text-left p-3 rounded-[8px] border flex items-center justify-between gap-2 ${
                            isSelected
                              ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)]"
                              : "border-[var(--ot-card-border)] bg-[var(--ot-card)] ot-row-hover"
                          }`}
                        >
                          <div className="min-w-0">
                            <div
                              className={`text-[13px] font-semibold tracking-tight ${
                                isSelected ? "text-[var(--ot-accent-text)]" : "text-[var(--ot-ink)]"
                              }`}
                            >
                              {card.label}
                            </div>
                            <div className="text-[11px] text-[var(--ot-ink-muted)] truncate mt-0.5">
                              {card.detail}
                            </div>
                          </div>
                          <span
                            className={`w-3.5 h-3.5 rounded-full border flex items-center justify-center shrink-0 ${
                              isSelected
                                ? "border-[var(--ot-accent)] bg-[var(--ot-accent)]"
                                : "border-[var(--ot-card-border)] bg-[var(--ot-bg)]"
                            }`}
                          >
                            {isSelected && <span className="w-1.5 h-1.5 rounded-full bg-[#181715]" />}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                )}

                {/* Preset summary strip */}
                <div className="rounded-[8px] border border-[var(--ot-card-border)] bg-[var(--ot-surface-low)] px-3 py-2 flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2 min-w-0 text-[11px] text-[var(--ot-ink-muted)]">
                    <SlidersHorizontal size={12} className="shrink-0 text-[var(--ot-accent)]" />
                    <span className="truncate ot-mono">
                      JPEG {Math.round((settings?.jpegQuality ?? 0.85) * 100)}% ·{" "}
                      {settings?.compressionPreset === "strong" ? "Strong" : "Balanced"}
                    </span>
                  </div>
                  <button
                    type="button"
                    onClick={() => invoke("cmd_open_settings", { tab: "conversion" })}
                    className="text-[11px] font-medium text-[var(--ot-accent-text)] hover:underline shrink-0"
                  >
                    Adjust
                  </button>
                </div>
              </div>
            )}

            {mode === "tools" && (
              <div className="flex flex-col gap-4">
                {TOOL_GROUPS.map((group) => (
                  <div key={group.title} className="flex flex-col gap-1.5">
                    <h2 className="text-[10.5px] font-semibold uppercase tracking-[0.06em] text-[var(--ot-ink-muted)]">
                      {group.title}
                    </h2>
                    <div className="grid grid-cols-2 gap-1.5">
                      {group.ids.map((id) => {
                        const meta = TOOLS_META[id];
                        const available = availableToolsMap.get(id);
                        const ready = paths.length > 0 && Boolean(available);
                        const dimmed = paths.length > 0 && !available;
                        return (
                          <button
                            key={id}
                            type="button"
                            disabled={dimmed}
                            onClick={() => {
                              if (available) {
                                runRadialItem(available);
                              } else if (paths.length === 0) {
                                addFilesViaDialog();
                              }
                            }}
                            onMouseEnter={() =>
                              setHoveredDetail(
                                available ? available.detail : `${meta.title} (${meta.categories.join(", ")})`
                              )
                            }
                            onMouseLeave={() => setHoveredDetail(null)}
                            className={`ot-btn text-left px-2.5 py-2 rounded-[7px] border flex items-center gap-2 text-[12px] ${
                              ready
                                ? "border-[var(--ot-card-border)] bg-[var(--ot-card)] text-[var(--ot-ink)] ot-row-hover"
                                : dimmed
                                  ? "border-[var(--ot-border-subtle)] bg-[var(--ot-surface-low)] text-[var(--ot-ink-subtle)] opacity-45 cursor-not-allowed"
                                  : "border-[var(--ot-card-border)] bg-[var(--ot-card)] text-[var(--ot-ink)] ot-row-hover"
                            }`}
                          >
                            <Layers
                              size={12}
                              className={ready ? "text-[var(--ot-accent)] shrink-0" : "text-[var(--ot-ink-muted)] shrink-0"}
                            />
                            <span className="truncate font-medium">{meta.title}</span>
                          </button>
                        );
                      })}
                    </div>
                  </div>
                ))}
              </div>
            )}

            {mode === "actions" && (
              <div className="flex flex-col gap-2">
                {FILE_ACTIONS.map((act) => {
                  const available = availableActionsMap.get(act.id);
                  const dimmed = paths.length > 0 && !available;
                  const hint =
                    act.id === "reveal"
                      ? "Explorer"
                      : act.id === "copy"
                        ? "Clipboard"
                        : act.id === "paths"
                          ? "Text path"
                          : act.id === "duplicate"
                            ? "Copy next to"
                            : "Digest";
                  return (
                    <button
                      key={act.id}
                      type="button"
                      disabled={dimmed}
                      onClick={() => {
                        if (available) {
                          runRadialItem(available);
                        } else if (paths.length === 0) {
                          addFilesViaDialog();
                        }
                      }}
                      onMouseEnter={() => setHoveredDetail(available?.detail ?? act.label)}
                      onMouseLeave={() => setHoveredDetail(null)}
                      className={`ot-btn w-full text-left px-3 py-2.5 rounded-[8px] border flex items-center justify-between gap-2 ${
                        dimmed
                          ? "border-[var(--ot-border-subtle)] bg-[var(--ot-surface-low)] opacity-45 cursor-not-allowed"
                          : "border-[var(--ot-card-border)] bg-[var(--ot-card)] ot-row-hover"
                      }`}
                    >
                      <span className="text-[12.5px] font-medium">{act.label}</span>
                      <span className="text-[11px] ot-mono text-[var(--ot-ink-muted)]">
                        {hint}
                      </span>
                    </button>
                  );
                })}
              </div>
            )}
          </div>

          {/* Left Pane Status Strip */}
          <div className="px-4 py-2.5 border-t border-[var(--ot-border-subtle)] text-[11px] text-[var(--ot-ink-muted)] truncate">
            {hoveredDetail ? (
              <span className="font-medium text-[var(--ot-accent-text)]">{hoveredDetail}</span>
            ) : mode === "convert" ? (
              <span>Select a format, then convert your queue</span>
            ) : (
              <span>Click any matching tool or action to run on the queue</span>
            )}
          </div>
        </aside>

        {/* Right: Queue & Footer Execution */}
        <section className="flex flex-col overflow-hidden bg-[var(--ot-bg)]">
          <div
            className={`flex-1 flex flex-col overflow-hidden bg-[var(--ot-card)] transition-colors ${
              draggingOver ? "ring-2 ring-inset ring-[var(--ot-accent)]" : ""
            }`}
          >
            {/* Queue Header */}
            <div className="px-4 py-2.5 border-b border-[var(--ot-card-border)] flex items-center justify-between gap-3 shrink-0">
              <div className="flex items-center gap-2">
                <span className="text-[13px] font-semibold">Queue</span>
                <span className="px-2 py-0.5 rounded bg-[var(--ot-surface-low)] border border-[var(--ot-card-border)] text-[11px] ot-mono text-[var(--ot-ink-muted)]">
                  {paths.length} / 100
                </span>
              </div>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={addFilesViaDialog}
                  className="flex items-center gap-1 px-2.5 py-1 rounded-[6px] text-[12px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] text-[var(--ot-ink)] ot-btn ot-btn-secondary"
                >
                  <Plus size={13} /> Add files
                </button>
                {paths.length > 0 && (
                  <button
                    type="button"
                    onClick={clearAll}
                    className="flex items-center gap-1 px-2.5 py-1 rounded-[6px] text-[12px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] text-[var(--ot-ink-muted)] ot-btn ot-btn-secondary"
                  >
                    <Trash2 size={13} /> Clear
                  </button>
                )}
              </div>
            </div>

            {/* Empty Drop Well OR Populated List */}
            {paths.length === 0 ? (
              <button
                type="button"
                onClick={addFilesViaDialog}
                className="m-4 flex-1 rounded-[8px] border border-dashed border-[var(--ot-card-border)] bg-[var(--ot-surface-low)]/50 hover:bg-[var(--ot-surface-low)] transition-colors flex flex-col items-center justify-center p-6 text-center gap-3"
              >
                <div className="w-11 h-11 rounded-[8px] bg-[var(--ot-accent-soft)] border border-[var(--ot-accent)]/25 text-[var(--ot-accent)] flex items-center justify-center">
                  <Upload size={20} strokeWidth={2} />
                </div>
                <div>
                  <div className="text-[14px] font-semibold">Drop files anywhere in this window</div>
                  <p className="text-[12px] text-[var(--ot-ink-muted)] mt-1">
                    Up to 100 local files · Runs offline on your PC
                  </p>
                </div>
                <div className="grid grid-cols-3 gap-2.5 mt-2 w-full max-w-[440px]">
                  {[
                    { Icon: ImageIcon, title: "Images", desc: "PNG, JPG, HEIC" },
                    { Icon: FileText, title: "Docs", desc: "PDF, DOCX, SRT" },
                    { Icon: Video, title: "Media", desc: "MP4, MOV, WAV" },
                  ].map(({ Icon, title, desc }) => (
                    <div
                      key={title}
                      className="rounded-[7px] border border-[var(--ot-card-border)] bg-[var(--ot-card)] p-2.5 text-left"
                    >
                      <div className="flex items-center gap-1.5 text-[11.5px] font-semibold">
                        <Icon size={12} className="text-[var(--ot-accent)]" />
                        <span>{title}</span>
                      </div>
                      <div className="text-[10.5px] ot-mono text-[var(--ot-ink-muted)] mt-0.5">{desc}</div>
                    </div>
                  ))}
                </div>
              </button>
            ) : (
              <ul className="flex-1 overflow-y-auto divide-y divide-[var(--ot-border-subtle)] m-0 p-0 list-none">
                {inspection.entries.map((entry) => (
                  <li
                    key={entry.path}
                    className="flex items-center gap-3 px-4 py-2.5 text-[13px] ot-row-hover"
                  >
                    <SymbolIcon
                      name={entry.format ? FORMAT_META[entry.format].category : "file-text"}
                      size={15}
                      className="text-[var(--ot-accent)] shrink-0"
                    />
                    <span className="flex-1 min-w-0 font-medium truncate">{entry.name}</span>
                    {entry.error ? (
                      <span className="text-[11px] text-[var(--ot-error)] shrink-0 truncate max-w-[200px]">
                        {entry.error}
                      </span>
                    ) : (
                      <span className="text-[11.5px] ot-mono text-[var(--ot-ink-muted)] shrink-0">
                        {entry.format?.toUpperCase()} · {formatSize(entry.size)}
                      </span>
                    )}
                    <button
                      type="button"
                      onClick={() => removeFile(entry.path)}
                      className="p-1 rounded text-[var(--ot-ink-muted)] hover:text-[var(--ot-error)] ot-btn"
                      aria-label={`Remove ${entry.name}`}
                    >
                      <X size={14} />
                    </button>
                  </li>
                ))}
              </ul>
            )}

            {/* Inline Action Toast */}
            {actionToast && (
              <div className="px-4 py-2 border-t border-[var(--ot-card-border)] bg-[var(--ot-surface-low)] text-[11.5px] ot-mono flex items-center justify-between gap-2">
                <span className="truncate">{actionToast}</span>
                <button
                  type="button"
                  onClick={() => setActionToast(null)}
                  className="text-[var(--ot-ink-muted)] hover:text-[var(--ot-ink)] ot-btn"
                  aria-label="Dismiss notice"
                >
                  <X size={13} />
                </button>
              </div>
            )}

            {/* Active / Finished Batch Jobs */}
            {jobs.length > 0 && (
              <div className="px-4 py-2.5 border-t border-[var(--ot-card-border)] bg-[var(--ot-surface-low)] flex flex-col gap-1.5 max-h-36 overflow-y-auto shrink-0">
                <div className="flex items-center justify-between text-[11px] font-semibold uppercase tracking-wider text-[var(--ot-ink-muted)]">
                  <span>Jobs</span>
                  <button
                    type="button"
                    onClick={() => invoke("cmd_island_dismiss_all")}
                    className="text-[11px] font-medium normal-case tracking-normal text-[var(--ot-ink-muted)] hover:text-[var(--ot-ink)]"
                  >
                    Clear finished
                  </button>
                </div>
                {jobs.map((job) => (
                  <div key={job.id} className="flex items-center gap-3 text-[12px]">
                    <div className="flex-1 min-w-0 truncate">
                      <span className="font-medium">{job.title}</span>{" "}
                      <span className="text-[var(--ot-ink-muted)]">— {job.detail}</span>
                      {job.status.kind === "failed" && (
                        <span className="ml-2 text-[11px] text-[var(--ot-error)]">
                          {job.status.message}
                        </span>
                      )}
                    </div>
                    {job.status.kind === "done" && job.outputs.length > 0 ? (
                      <div className="flex items-center gap-2.5 shrink-0">
                        <CheckCircle2 size={14} className="text-[var(--ot-success)]" />
                        <button
                          type="button"
                          onClick={() => invoke("cmd_open_output_file", { path: job.outputs[0] })}
                          className="flex items-center gap-1 text-[var(--ot-accent-text)] font-semibold hover:underline"
                        >
                          <ExternalLink size={12} /> Open
                        </button>
                        <button
                          type="button"
                          onClick={() => invoke("cmd_reveal_outputs", { paths: job.outputs })}
                          className="flex items-center gap-1 text-[var(--ot-ink-muted)] hover:text-[var(--ot-ink)]"
                        >
                          <FolderOpen size={12} /> Show
                        </button>
                      </div>
                    ) : job.status.kind === "failed" ? (
                      <AlertTriangle size={14} className="text-[var(--ot-error)] shrink-0" />
                    ) : (
                      <div className="flex items-center gap-2 w-28 shrink-0">
                        <div className="flex-1 h-1.5 rounded-full bg-[var(--ot-surface-high)] overflow-hidden">
                          <div
                            className="h-full bg-[var(--ot-accent)]"
                            style={{ width: `${Math.round(job.progress * 100)}%` }}
                          />
                        </div>
                        <span className="text-[11px] ot-mono">
                          {Math.round(job.progress * 100)}%
                        </span>
                      </div>
                    )}
                  </div>
                ))}
              </div>
            )}
          </div>

          {/* Pinned Footer CTA Bar */}
          <footer className="px-4 py-3 border-t border-[var(--ot-card-border)] bg-[var(--ot-bg)] flex items-center justify-between gap-3 shrink-0">
            <div className="flex items-center gap-2.5 min-w-0 text-[12px] text-[var(--ot-ink-muted)]">
              <FolderOpen size={14} className="shrink-0" />
              <span className="truncate">
                Output: <strong className="font-medium text-[var(--ot-ink)]">{outputLocationLabel(settings)}</strong>
              </span>
              {paths.length > 0 && (
                <span className="ot-mono text-[11px] text-[var(--ot-ink-subtle)] shrink-0">
                  · {formatSize(totalBytes)}
                </span>
              )}
            </div>

            {mode === "convert" ? (
              <button
                type="button"
                disabled={paths.length === 0 || !selectedConvertItem}
                onClick={() => selectedConvertItem && runRadialItem(selectedConvertItem)}
                className="flex items-center gap-2 px-4 py-2 rounded-[7px] text-[12.5px] font-semibold bg-[var(--ot-accent)] text-[#181715] ot-btn ot-btn-accent disabled:opacity-40 shrink-0"
              >
                {paths.length > 0 && selectedConvertItem ? (
                  <>
                    <span>
                      Convert {paths.length} {paths.length === 1 ? "File" : "Files"} to{" "}
                      {selectedConvertItem.label}
                    </span>
                    <ArrowRight size={14} />
                  </>
                ) : (
                  <span>Add files to convert</span>
                )}
              </button>
            ) : (
              <button
                type="button"
                onClick={addFilesViaDialog}
                className="flex items-center gap-1.5 px-3.5 py-2 rounded-[7px] text-[12.5px] font-semibold bg-[var(--ot-accent)] text-[#181715] ot-btn ot-btn-accent shrink-0"
              >
                <Plus size={14} /> Add Files
              </button>
            )}
          </footer>
        </section>
      </div>
    </div>
  );
}

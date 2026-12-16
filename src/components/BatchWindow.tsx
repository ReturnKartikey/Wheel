import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import { CustomSelect } from "./CustomSelect";
import {
  AlertTriangle,
  CheckCircle2,
  Copy,
  Crop,
  Download,
  Droplets,
  Eraser,
  ExternalLink,
  FileCheck,
  FilePlus2,
  FileText,
  Film,
  FolderOpen,
  Frame,
  Gauge,
  Grid,
  Layers,
  Maximize2,
  Minimize2,
  Music,
  Palette,
  PenTool,
  Plus,
  RotateCw,
  Scissors,
  Search,
  Settings,
  Shield,
  SlidersHorizontal,
  Sparkles,
  Split,
  Trash2,
  Upload,
  Volume2,
  VolumeX,
  X,
} from "lucide-react";
import {
  FORMAT_META,
  TOOLS_META,
  type FileActionId,
  type FileFormat,
  type ToolID,
} from "../types/formats";
import {
  type AppSettings,
  type IslandStatePayload,
  type OutputLocation,
  type RadialItem,
  type UpdateCheckResult,
} from "../types/models";
import { SymbolIcon } from "./icons";
import { useWindowMaximized, WindowTitlebar } from "./WindowTitlebar";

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

type ToolCategoryId = "all" | "image" | "video" | "audio" | "pdfBatch";
type ToolGridSection = "IMAGE" | "VIDEO & AUDIO" | "PDF & BATCH";

interface CatalogEntry {
  id: string;
  kind: "tool" | "action";
  toolId?: ToolID;
  actionId?: FileActionId;
  label: string;
  sidebarCategory: Exclude<ToolCategoryId, "all">;
  section: ToolGridSection;
  Icon: typeof Settings;
  keywords: string;
}

const DEFAULT_SHOWCASE_FORMATS: { id: FileFormat; label: string; tag: string; isLossyImage?: boolean }[] = [
  { id: "webp", label: "WEBP", tag: "Image", isLossyImage: true },
  { id: "avif", label: "AVIF", tag: "Image", isLossyImage: true },
  { id: "png", label: "PNG", tag: "Image" },
  { id: "jpg", label: "JPG", tag: "Image", isLossyImage: true },
  { id: "pdf", label: "PDF", tag: "Doc" },
  { id: "mp4", label: "MP4", tag: "Video" },
  { id: "mp3", label: "MP3", tag: "Audio" },
  { id: "tiff", label: "TIFF", tag: "Print" },
];

function formatTag(fmt?: FileFormat): { tag: string; isLossyImage: boolean } {
  if (!fmt) return { tag: "File", isLossyImage: false };
  if (fmt === "tiff") return { tag: "Print", isLossyImage: false };
  const isLossy = fmt === "webp" || fmt === "avif" || fmt === "jpg" || fmt === "heic";
  const cat = FORMAT_META[fmt]?.category;
  const tag =
    cat === "image"
      ? "Image"
      : cat === "video"
        ? "Video"
        : cat === "audio"
          ? "Audio"
          : cat === "document"
            ? "Doc"
            : cat === "subtitle"
              ? "Sub"
              : "File";
  return { tag, isLossyImage: isLossy };
}

const TOOL_CATALOG: CatalogEntry[] = [
  // Image (8)
  { id: "editImage", kind: "tool", toolId: "editImage", label: "Edit photo", sidebarCategory: "image", section: "IMAGE", Icon: SlidersHorizontal, keywords: "photo image color filter adjust" },
  { id: "cropImage", kind: "tool", toolId: "cropImage", label: "Crop image", sidebarCategory: "image", section: "IMAGE", Icon: Crop, keywords: "crop trim aspect ratio image" },
  { id: "resizeImage", kind: "tool", toolId: "resizeImage", label: "Resize images", sidebarCategory: "image", section: "IMAGE", Icon: Maximize2, keywords: "resize scale width height pixels" },
  { id: "compress", kind: "tool", toolId: "compress", label: "Compress", sidebarCategory: "image", section: "IMAGE", Icon: Minimize2, keywords: "compress shrink optimize size" },
  { id: "frameImage", kind: "tool", toolId: "frameImage", label: "Add a background", sidebarCategory: "image", section: "IMAGE", Icon: Frame, keywords: "background frame gradient padding wallpaper" },
  { id: "redactImage", kind: "tool", toolId: "redactImage", label: "Redact photo", sidebarCategory: "image", section: "IMAGE", Icon: Eraser, keywords: "redact blur pixelate censor privacy" },
  { id: "rotateImage", kind: "tool", toolId: "rotateImage", label: "Rotate & flip", sidebarCategory: "image", section: "IMAGE", Icon: RotateCw, keywords: "rotate flip turn orientation" },
  { id: "editMetadata", kind: "tool", toolId: "editMetadata", label: "Edit metadata", sidebarCategory: "image", section: "IMAGE", Icon: Shield, keywords: "exif gps strip metadata tags privacy" },

  // Video & Audio (12: 7 Video + 5 Audio)
  { id: "trimVideo", kind: "tool", toolId: "trimVideo", label: "Trim video", sidebarCategory: "video", section: "VIDEO & AUDIO", Icon: Scissors, keywords: "trim cut clip start end video" },
  { id: "splitVideo", kind: "tool", toolId: "splitVideo", label: "Split video", sidebarCategory: "video", section: "VIDEO & AUDIO", Icon: Split, keywords: "split chapters segments video" },
  { id: "cropVideo", kind: "tool", toolId: "cropVideo", label: "Crop video", sidebarCategory: "video", section: "VIDEO & AUDIO", Icon: Crop, keywords: "crop aspect ratio video frame" },
  { id: "changeVideoSpeed", kind: "tool", toolId: "changeVideoSpeed", label: "Video speed", sidebarCategory: "video", section: "VIDEO & AUDIO", Icon: Gauge, keywords: "speed slow fast motion video" },
  { id: "videoSnapshots", kind: "tool", toolId: "videoSnapshots", label: "Save video frames", sidebarCategory: "video", section: "VIDEO & AUDIO", Icon: Film, keywords: "frames snapshot thumbnail capture video" },
  { id: "joinVideos", kind: "tool", toolId: "joinVideos", label: "Join videos", sidebarCategory: "video", section: "VIDEO & AUDIO", Icon: Plus, keywords: "join merge concat combine videos" },
  { id: "redactVideo", kind: "tool", toolId: "redactVideo", label: "Redact video", sidebarCategory: "video", section: "VIDEO & AUDIO", Icon: Droplets, keywords: "redact blur mask censor video" },
  { id: "trimAudio", kind: "tool", toolId: "trimAudio", label: "Trim audio", sidebarCategory: "audio", section: "VIDEO & AUDIO", Icon: Music, keywords: "trim cut silence audio" },
  { id: "normalizeAudio", kind: "tool", toolId: "normalizeAudio", label: "Normalize volume", sidebarCategory: "audio", section: "VIDEO & AUDIO", Icon: Volume2, keywords: "normalize lufs loudness volume audio" },
  { id: "redactAudio", kind: "tool", toolId: "redactAudio", label: "Bleep audio", sidebarCategory: "audio", section: "VIDEO & AUDIO", Icon: VolumeX, keywords: "bleep censor mute redact audio" },
  { id: "audioToVideo", kind: "tool", toolId: "audioToVideo", label: "Audio visualizer", sidebarCategory: "audio", section: "VIDEO & AUDIO", Icon: Sparkles, keywords: "visualizer waveform mp4 audio video" },
  { id: "audioChannels", kind: "tool", toolId: "audioChannels", label: "Audio channels", sidebarCategory: "audio", section: "VIDEO & AUDIO", Icon: Palette, keywords: "mono stereo channels remix audio" },

  // PDF & Batch (10: 6 PDF/Layout + 4 Useful File Actions)
  { id: "mergePDF", kind: "tool", toolId: "mergePDF", label: "Merge PDFs", sidebarCategory: "pdfBatch", section: "PDF & BATCH", Icon: Layers, keywords: "merge combine pdf documents" },
  { id: "splitPDF", kind: "tool", toolId: "splitPDF", label: "Split PDF", sidebarCategory: "pdfBatch", section: "PDF & BATCH", Icon: Split, keywords: "split extract pages pdf" },
  { id: "annotatePDF", kind: "tool", toolId: "annotatePDF", label: "Edit PDF", sidebarCategory: "pdfBatch", section: "PDF & BATCH", Icon: PenTool, keywords: "annotate sign highlight draw edit pdf" },
  { id: "organizePDF", kind: "tool", toolId: "organizePDF", label: "Organize PDF", sidebarCategory: "pdfBatch", section: "PDF & BATCH", Icon: FileText, keywords: "organize reorder rotate delete pages pdf" },
  { id: "createPDF", kind: "tool", toolId: "createPDF", label: "Images to PDF", sidebarCategory: "pdfBatch", section: "PDF & BATCH", Icon: FilePlus2, keywords: "create pdf images combine" },
  { id: "createCollage", kind: "tool", toolId: "createCollage", label: "Create collage", sidebarCategory: "pdfBatch", section: "PDF & BATCH", Icon: Grid, keywords: "collage grid images layout" },
  { id: "action:reveal", kind: "action", actionId: "reveal", label: "Reveal in Explorer", sidebarCategory: "pdfBatch", section: "PDF & BATCH", Icon: FolderOpen, keywords: "reveal show open explorer folder" },
  { id: "action:duplicate", kind: "action", actionId: "duplicate", label: "Duplicate files", sidebarCategory: "pdfBatch", section: "PDF & BATCH", Icon: Copy, keywords: "duplicate copy files" },
  { id: "action:paths", kind: "action", actionId: "paths", label: "Copy file paths", sidebarCategory: "pdfBatch", section: "PDF & BATCH", Icon: FileText, keywords: "copy path text clipboard" },
  { id: "action:hash", kind: "action", actionId: "hash", label: "SHA-256 Checksum", sidebarCategory: "pdfBatch", section: "PDF & BATCH", Icon: FileCheck, keywords: "sha256 checksum hash digest verify" },
];

const CATEGORIES_NAV: { id: ToolCategoryId; label: string }[] = [
  { id: "all", label: "All Tools" },
  { id: "image", label: "Image" },
  { id: "video", label: "Video" },
  { id: "audio", label: "Audio" },
  { id: "pdfBatch", label: "PDF & Batch" },
];

function formatSize(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${bytes} B`;
}

export function BatchWindow() {
  const [paths, setPaths] = useState<string[]>([]);
  const [inspection, setInspection] = useState<BatchInspection>({
    entries: [],
    conversionItems: [],
    toolItems: [],
    actionItems: [],
  });
  const [mode, setMode] = useState<"convert" | "tools">("convert");
  const [selectedConvertId, setSelectedConvertId] = useState<string | null>("convert:webp");
  const [selectedQueuePath, setSelectedQueuePath] = useState<string | null>(null);
  const [selectedToolEntryId, setSelectedToolEntryId] = useState<string>("editImage");
  const [toolCategory, setToolCategory] = useState<ToolCategoryId>("all");
  const [toolFilter, setToolFilter] = useState("");
  const [islandState, setIslandState] = useState<IslandStatePayload | null>(null);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [ffmpegReady, setFfmpegReady] = useState<boolean>(true);
  const [installingFfmpeg, setInstallingFfmpeg] = useState(false);
  const [ffmpegDlStatus, setFfmpegDlStatus] = useState<{ progress: number; message: string } | null>(null);
  const [ffmpegDlError, setFfmpegDlError] = useState<string | null>(null);
  const [availableUpdate, setAvailableUpdate] = useState<UpdateCheckResult | null>(null);
  const [actionToast, setActionToast] = useState<string | null>(null);
  const [draggingOver, setDraggingOver] = useState(false);
  const [isMaximized, toggleMaximize] = useWindowMaximized();

  const filterInputRef = useRef<HTMLInputElement | null>(null);
  const outputSelectId = useId();

  const inspect = useCallback(async (list: string[]) => {
    if (list.length === 0) {
      setInspection({ entries: [], conversionItems: [], toolItems: [], actionItems: [] });
      setSelectedConvertId("convert:webp");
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
      .then((s) => {
        setSettings(s);
        invoke<{ status: string }>("check_ffmpeg_health", { configured: s.ffmpegPath })
          .then((h) => setFfmpegReady(h.status === "ready"))
          .catch(() => {});
      })
      .catch(() => {});

    invoke<UpdateCheckResult | null>("get_cached_update")
      .then((u) => {
        if (u?.updateAvailable) setAvailableUpdate(u);
      })
      .catch(() => {});

    const u1 = listen<string[]>("batch:add-files", (e) => {
      setPaths((prev) => {
        const merged = Array.from(new Set([...prev, ...e.payload])).slice(0, 5000);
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
      invoke<{ status: string }>("check_ffmpeg_health", { configured: e.payload.ffmpegPath })
        .then((h) => setFfmpegReady(h.status === "ready"))
        .catch(() => {});
    });
    const u5 = listen<UpdateCheckResult>("update:available", (e) => {
      if (e.payload?.updateAvailable) setAvailableUpdate(e.payload);
    });
    const u6 = listen<{ progress: number; message: string }>("ffmpeg:download-progress", (e) => {
      setFfmpegDlStatus(e.payload);
    });
    return () => {
      u1.then((f) => f());
      u2.then((f) => f());
      u3.then((f) => f());
      u4.then((f) => f());
      u5.then((f) => f());
      u6.then((f) => f());
    };
  }, [inspect]);

  const addFilesViaDialog = async (runEntryAfter?: CatalogEntry) => {
    const picked = await open({ multiple: true, title: "Select files to convert or edit" });
    if (!picked) return;
    const list = Array.isArray(picked) ? picked : [picked];
    const merged = Array.from(new Set([...paths, ...list])).slice(0, 5000);
    setPaths(merged);
    await inspect(merged);

    if (runEntryAfter && merged.length > 0) {
      if (runEntryAfter.kind === "tool" && runEntryAfter.toolId) {
        await invoke("cmd_open_tool", { tool: runEntryAfter.toolId, files: merged });
      } else if (runEntryAfter.kind === "action" && runEntryAfter.actionId) {
        try {
          const msg = await invoke<string>("cmd_run_file_action", {
            action: runEntryAfter.actionId,
            paths: merged,
          });
          setActionToast(msg);
        } catch (err) {
          setActionToast(String(err));
        }
      }
    }
  };

  const removeFile = useCallback(
    (target: string) => {
      const idx = paths.indexOf(target);
      const next = paths.filter((p) => p !== target);
      setPaths(next);
      inspect(next);
      if (selectedQueuePath === target) {
        setSelectedQueuePath(next[idx] ?? next[idx - 1] ?? null);
      }
    },
    [paths, selectedQueuePath, inspect]
  );

  const clearAll = () => {
    setPaths([]);
    setSelectedQueuePath(null);
    inspect([]);
    setActionToast(null);
  };

  const runRadialItem = async (item: RadialItem, overridePaths?: string[]) => {
    const targetPaths = overridePaths ?? paths;
    if (targetPaths.length === 0) return;
    setActionToast(null);
    if (item.action.kind === "convert") {
      await invoke("cmd_start_conversion", { paths: targetPaths, target: item.action.target });
    } else if (item.action.kind === "tool") {
      await invoke("cmd_open_tool", { tool: item.action.tool, files: targetPaths });
    } else if (item.action.kind === "fileAction") {
      try {
        const msg = await invoke<string>("cmd_run_file_action", {
          action: item.action.action,
          paths: targetPaths,
        });
        setActionToast(msg);
      } catch (err) {
        setActionToast(String(err));
      }
    }
  };

  const executeCatalogEntry = async (entry: CatalogEntry) => {
    setSelectedToolEntryId(entry.id);
    if (paths.length === 0) {
      await addFilesViaDialog(entry);
      return;
    }
    const radial =
      entry.kind === "tool" && entry.toolId
        ? availableToolsMap.get(entry.toolId)
        : entry.actionId
          ? availableActionsMap.get(entry.actionId)
          : undefined;
    if (radial) {
      await runRadialItem(radial);
    }
  };

  const updateOutputLocation = (nextLoc: OutputLocation) => {
    if (!settings) return;
    if (nextLoc === "custom") {
      open({ directory: true, multiple: false, title: "Choose output folder" }).then((dir) => {
        if (typeof dir === "string") {
          const next = { ...settings, outputLocation: "custom" as OutputLocation, customOutputDir: dir };
          setSettings(next);
          invoke("save_settings", { newSettings: next }).catch(() => {});
        }
      });
      return;
    }
    const next = { ...settings, outputLocation: nextLoc };
    setSettings(next);
    invoke("save_settings", { newSettings: next }).catch(() => {});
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
  const convertCards = useMemo(() => {
    if (paths.length > 0 && inspection.conversionItems.length > 0) {
      return inspection.conversionItems.map((it) => {
        const fmt = it.action.kind === "convert" ? it.action.target : undefined;
        const meta = formatTag(fmt);
        return {
          id: it.id,
          label: it.label,
          detail: it.detail,
          tag: meta.tag,
          isLossyImage: meta.isLossyImage,
          item: it as RadialItem | null,
        };
      });
    }
    return DEFAULT_SHOWCASE_FORMATS.map((f) => ({
      id: `convert:${f.id}`,
      label: f.label,
      detail: f.id.toUpperCase(),
      tag: f.tag,
      isLossyImage: f.isLossyImage ?? false,
      item: null as RadialItem | null,
    }));
  }, [paths.length, inspection.conversionItems]);

  const activeFormatLabel = useMemo(() => {
    if (paths.length > 0 && selectedConvertItem) return selectedConvertItem.label;
    return convertCards.find((c) => c.id === selectedConvertId)?.label ?? convertCards[0]?.label ?? "WEBP";
  }, [paths.length, selectedConvertItem, convertCards, selectedConvertId]);

  const visibleTools = useMemo(() => {
    const q = toolFilter.trim().toLowerCase();
    return TOOL_CATALOG.filter((entry) => {
      if (toolCategory !== "all" && entry.sidebarCategory !== toolCategory) return false;
      if (!q) return true;
      const hay = `${entry.label} ${entry.keywords} ${entry.section}`.toLowerCase();
      return hay.includes(q);
    });
  }, [toolCategory, toolFilter]);

  const groupedTools = useMemo(() => {
    const order: ToolGridSection[] = ["IMAGE", "VIDEO & AUDIO", "PDF & BATCH"];
    return order
      .map((section) => ({
        section,
        items: visibleTools.filter((item) => item.section === section),
      }))
      .filter((g) => g.items.length > 0);
  }, [visibleTools]);

  const selectedToolEntry = useMemo(
    () => TOOL_CATALOG.find((t) => t.id === selectedToolEntryId) ?? TOOL_CATALOG[0],
    [selectedToolEntryId]
  );

  const selectedToolAvailable = useMemo(() => {
    if (paths.length === 0) return true;
    if (selectedToolEntry.kind === "tool" && selectedToolEntry.toolId) {
      return availableToolsMap.has(selectedToolEntry.toolId);
    }
    if (selectedToolEntry.actionId) {
      return availableActionsMap.has(selectedToolEntry.actionId);
    }
    return false;
  }, [paths.length, selectedToolEntry, availableToolsMap, availableActionsMap]);

  const qualityPct = Math.round((settings?.jpegQuality ?? 0.9) * 100);
  const encodingSummary = `${qualityPct}% · ${
    settings?.compressionPreset === "strong" ? "Strong" : "Balanced"
  }${settings?.preserveMetadata ? " · EXIF" : ""}`;

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey;
      if (mod && !e.altKey && e.key.toLowerCase() === "o") {
        e.preventDefault();
        void addFilesViaDialog();
        return;
      }
      if (mod && !e.altKey && e.key === ",") {
        e.preventDefault();
        void invoke("cmd_open_settings", { tab: null });
        return;
      }
      const tag = (e.target as HTMLElement | null)?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;

      if (paths.length > 0 && (e.key === "ArrowDown" || e.key === "ArrowUp")) {
        e.preventDefault();
        const curIdx = selectedQueuePath ? paths.indexOf(selectedQueuePath) : -1;
        const nextIdx =
          e.key === "ArrowDown"
            ? (curIdx + 1) % paths.length
            : (curIdx - 1 + paths.length) % paths.length;
        setSelectedQueuePath(paths[nextIdx]);
        return;
      }

      if (e.key === "Delete" && paths.length > 0) {
        e.preventDefault();
        const target =
          selectedQueuePath && paths.includes(selectedQueuePath)
            ? selectedQueuePath
            : paths[0];
        removeFile(target);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [paths, selectedQueuePath, removeFile]);

  return (
    <div
      className={`w-full h-full flex flex-col overflow-hidden bg-[var(--ot-bg)] text-[var(--ot-ink)] ${
        isMaximized ? "" : "border border-[var(--ot-card-border)]"
      }`}
      onDragOver={(e) => {
        e.preventDefault();
      }}
      onDrop={(e) => {
        e.preventDefault();
      }}
    >
      <WindowTitlebar
        title="Wheel"
        isMaximized={isMaximized}
        onToggleMaximize={toggleMaximize}
        center={
          <div className="inline-flex p-1 rounded-[8px] border border-[var(--ot-control-border)] bg-[var(--ot-card)]">
            <button
              type="button"
              onClick={() => setMode("convert")}
              className={`px-5 py-1.5 rounded-[6px] text-[13.5px] font-medium ot-btn ${
                mode === "convert"
                  ? "bg-[var(--ot-surface-high)] text-[var(--ot-ink)]"
                  : "text-[var(--ot-ink-muted)] hover:text-[var(--ot-ink)]"
              }`}
            >
              Convert
            </button>
            <button
              type="button"
              onClick={() => setMode("tools")}
              className={`px-5 py-1.5 rounded-[6px] text-[13.5px] font-medium ot-btn ${
                mode === "tools"
                  ? "bg-[var(--ot-surface-high)] text-[var(--ot-ink)]"
                  : "text-[var(--ot-ink-muted)] hover:text-[var(--ot-ink)]"
              }`}
            >
              Tools
            </button>
          </div>
        }
        rightActions={
          <div className="flex items-center gap-1.5">
            {availableUpdate?.updateAvailable && (
              <button
                type="button"
                onClick={() => invoke("cmd_open_settings", { tab: "about" })}
                className="hidden sm:inline-flex items-center gap-1 px-3 py-1.5 rounded-[6px] text-[12px] font-semibold bg-[var(--ot-accent)] text-[var(--ot-on-accent)] ot-btn ot-btn-accent"
              >
                Update {availableUpdate.latestVersion}
              </button>
            )}
            <button
              type="button"
              aria-label="Open Settings"
              onClick={() => invoke("cmd_open_settings", { tab: null })}
              className="w-10 h-10 flex items-center justify-center rounded-[7px] text-[var(--ot-ink-muted)] hover:text-[var(--ot-ink)] hover:bg-[var(--ot-surface-high)]/60 ot-btn"
            >
              <Settings size={18} />
            </button>
          </div>
        }
      />

      {/* Main Split Workstation */}
      <div className="flex-1 flex flex-col md:flex-row min-h-0 overflow-hidden">
        {/* Left Sidebar */}
        <aside className="md:w-[244px] shrink-0 max-h-[42vh] md:max-h-none bg-[var(--ot-sidebar)] flex flex-col justify-between overflow-hidden">
          {mode === "convert" ? (
            <>
              <div className="flex-1 min-h-0 overflow-y-auto px-4 pt-3 pb-3">
                <div className="flex items-center justify-between px-2 pb-2.5 text-[11.5px] font-semibold uppercase tracking-[0.07em] text-[var(--ot-ink-muted)]">
                  <span>Target format</span>
                </div>
                {paths.length > 0 && inspection.conversionItems.length === 0 ? (
                  <div className="p-3 rounded-[7px] border border-[var(--ot-border-subtle)] bg-[var(--ot-card)] text-[11.5px] text-[var(--ot-ink-muted)]">
                    Mixed incompatible file formats queued. Switch to Tools ({TOOL_CATALOG.length}).
                  </div>
                ) : (
                  <div className="flex flex-col gap-0.5">
                    {convertCards.map((card) => {
                      const isSelected =
                        paths.length > 0
                          ? selectedConvertItem?.id === card.id
                          : selectedConvertId === card.id;
                      const rightTag =
                        isSelected && card.isLossyImage ? `${qualityPct}%` : card.tag;
                      return (
                        <button
                          key={card.id}
                          type="button"
                          onClick={() => setSelectedConvertId(card.id)}
                          onDoubleClick={() => {
                            if (card.item) runRadialItem(card.item);
                          }}
                          className={`relative w-full px-3 py-2.5 rounded-[7px] text-left flex items-center justify-between gap-2 ot-btn border ${
                            isSelected
                              ? "bg-[var(--ot-card)] border-[var(--ot-card-border)] text-[var(--ot-ink)] shadow-[0_1px_2px_rgba(0,0,0,0.04)]"
                              : "border-transparent text-[var(--ot-ink-muted)] ot-row-hover hover:text-[var(--ot-ink)]"
                          }`}
                        >
                          <span className="flex items-center gap-2.5 min-w-0">
                            <span
                              className={`w-[3px] h-4 rounded-full shrink-0 transition-colors ${
                                isSelected ? "bg-[var(--ot-accent)]" : "bg-transparent"
                              }`}
                            />
                            <span className="text-[14px] font-medium truncate">{card.label}</span>
                          </span>
                          <span
                            className={`text-[12px] ot-mono shrink-0 ${
                              isSelected ? "text-[var(--ot-accent-text)] font-semibold" : "text-[var(--ot-ink-subtle)]"
                            }`}
                          >
                            {rightTag}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                )}
              </div>

              {/* Encoding Status Card */}
              <div className="px-4 pb-4 pt-1 shrink-0">
                <div className="rounded-[8px] border border-[var(--ot-card-border)] bg-[var(--ot-card)] px-3.5 py-3 flex flex-col gap-1">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[13px] font-medium text-[var(--ot-ink)]">Encoding</span>
                    <button
                      type="button"
                      onClick={() => invoke("cmd_open_settings", { tab: "conversion" })}
                      className="text-[12px] font-medium text-[var(--ot-accent-text)] hover:underline"
                    >
                      Adjust
                    </button>
                  </div>
                  <div className="flex items-center gap-1.5 text-[12px] ot-mono text-[var(--ot-ink-muted)] truncate">
                    <SlidersHorizontal size={12} className="shrink-0" />
                    <span className="truncate">{encodingSummary}</span>
                  </div>
                </div>
              </div>
            </>
          ) : (
            <>
              <div className="flex-1 min-h-0 overflow-y-auto px-4 pt-3 pb-3">
                <div className="flex items-center justify-between px-2 pb-2.5 text-[11.5px] font-semibold uppercase tracking-[0.07em] text-[var(--ot-ink-muted)]">
                  <span>Categories</span>
                </div>
                <div className="flex flex-col gap-0.5">
                  {CATEGORIES_NAV.map((cat) => {
                    const active = toolCategory === cat.id;
                    return (
                      <button
                        key={cat.id}
                        type="button"
                        onClick={() => setToolCategory(cat.id)}
                        className={`relative w-full px-3 py-2.5 rounded-[7px] text-left flex items-center justify-between gap-2 ot-btn border ${
                          active
                            ? "bg-[var(--ot-card)] border-[var(--ot-card-border)] text-[var(--ot-ink)] shadow-[0_1px_2px_rgba(0,0,0,0.04)]"
                            : "border-transparent text-[var(--ot-ink-muted)] ot-row-hover hover:text-[var(--ot-ink)]"
                        }`}
                      >
                        <span className="flex items-center gap-2.5 min-w-0">
                          <span
                            className={`w-[3px] h-4 rounded-full shrink-0 transition-colors ${
                              active ? "bg-[var(--ot-accent)]" : "bg-transparent"
                            }`}
                          />
                          <span className="text-[14px] font-medium truncate">{cat.label}</span>
                        </span>
                      </button>
                    );
                  })}
                </div>
              </div>

              {/* Selected Tool Card */}
              <div className="px-4 pb-4 pt-1 shrink-0">
                <div className="rounded-[8px] border border-[var(--ot-card-border)] bg-[var(--ot-card)] px-3.5 py-3 flex flex-col gap-1">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[12px] font-medium text-[var(--ot-ink-muted)]">Selected Tool</span>
                    <span className="text-[10.5px] ot-mono font-semibold uppercase tracking-wider text-[var(--ot-accent-text)]">
                      LOCAL
                    </span>
                  </div>
                  <div className="flex items-center gap-2 text-[13.5px] font-medium text-[var(--ot-ink)] truncate">
                    <selectedToolEntry.Icon size={14} className="text-[var(--ot-accent)] shrink-0" />
                    <span className="truncate">{selectedToolEntry.label}</span>
                  </div>
                </div>
              </div>
            </>
          )}
        </aside>

        {/* Right Main Content Area */}
        <section className="flex-1 flex flex-col min-w-0 overflow-hidden bg-[var(--ot-bg)]">
          {/* Sub-header Bar */}
          <div className="px-6 pt-3 pb-3 flex flex-wrap items-center justify-between gap-3 shrink-0">
            {mode === "convert" ? (
              <>
                <div className="flex items-center gap-2.5">
                  <span className="text-[20px] font-semibold tracking-tight">Queue</span>
                </div>
                <div className="flex items-center gap-2">
                  {paths.length > 0 && (
                    <button
                      type="button"
                      onClick={clearAll}
                      className="flex items-center gap-1.5 px-3.5 py-2 rounded-[6px] text-[13.5px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-card)] text-[var(--ot-ink-muted)] ot-btn ot-btn-secondary"
                    >
                      <Trash2 size={15} /> Clear
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => addFilesViaDialog()}
                    className="flex items-center gap-1.5 px-4 py-2 rounded-[6px] text-[13.5px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-card)] text-[var(--ot-ink)] ot-btn ot-btn-secondary"
                  >
                    <Plus size={15} /> Add files
                  </button>
                </div>
              </>
            ) : (
              <>
                <div className="flex items-center gap-2.5">
                  <span className="text-[20px] font-semibold tracking-tight">Tools</span>
                  {paths.length > 0 && (
                    <span className="px-2 py-0.5 rounded-[5px] bg-[var(--ot-accent-soft)] border border-[var(--ot-accent)]/30 text-[12px] ot-mono text-[var(--ot-accent-text)]">
                      {paths.length} queued
                    </span>
                  )}
                </div>
                <div className="flex items-center gap-2">
                  <div className="relative h-[34px] w-[195px] sm:w-[240px] flex items-center rounded-[6px] border border-[var(--ot-control-border)] bg-[var(--ot-card)] focus-within:border-[var(--ot-accent)] focus-within:ring-1 focus-within:ring-[var(--ot-accent)] transition-colors">
                    <Search
                      size={14}
                      className="ml-2.5 text-[var(--ot-ink-muted)] shrink-0 pointer-events-none"
                    />
                    <input
                      ref={filterInputRef}
                      type="search"
                      spellCheck={false}
                      autoComplete="off"
                      aria-label="Filter tools"
                      placeholder="Filter tools..."
                      value={toolFilter}
                      onChange={(e) => setToolFilter(e.target.value)}
                      className="w-full h-full px-2 bg-transparent text-[16px] sm:text-[13px] text-[var(--ot-ink)] placeholder:text-[var(--ot-ink-muted)] outline-none appearance-none [&::-webkit-search-cancel-button]:hidden"
                    />
                    {toolFilter && (
                      <button
                        type="button"
                        aria-label="Clear filter"
                        onClick={() => {
                          setToolFilter("");
                          filterInputRef.current?.focus();
                        }}
                        className="mr-1.5 text-[var(--ot-ink-muted)] hover:text-[var(--ot-ink)] p-0.5"
                      >
                        <X size={13} />
                      </button>
                    )}
                  </div>
                  {paths.length > 0 && (
                    <button
                      type="button"
                      onClick={clearAll}
                      className="flex items-center gap-1.5 px-3.5 py-2 rounded-[6px] text-[13.5px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-card)] text-[var(--ot-ink-muted)] ot-btn ot-btn-secondary"
                    >
                      <Trash2 size={15} /> Clear
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => addFilesViaDialog()}
                    className="flex items-center gap-1.5 px-4 py-2 rounded-[6px] text-[13.5px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-card)] text-[var(--ot-ink)] ot-btn ot-btn-secondary"
                  >
                    <Plus size={15} /> Add files
                  </button>
                </div>
              </>
            )}
          </div>

          {/* Workspace Body */}
          <div
            className={`flex-1 min-h-0 flex flex-col overflow-hidden transition-colors ${
              draggingOver ? "ring-2 ring-inset ring-[var(--ot-accent)] bg-[var(--ot-accent-soft)]/20" : ""
            }`}
          >
            {mode === "convert" ? (
              paths.length === 0 ? (
                <div className="flex-1 flex flex-col items-center justify-center p-6 text-center gap-4">
                  <div className="w-12 h-12 rounded-[9px] border border-[var(--ot-card-border)] bg-[var(--ot-card)] text-[var(--ot-accent)] flex items-center justify-center shadow-[0_1px_2px_rgba(0,0,0,0.06)]">
                    <Upload size={20} strokeWidth={2} />
                  </div>
                  <h2 className="text-[18px] font-semibold tracking-tight text-[var(--ot-ink)]">
                    Drop files or folders to convert to {activeFormatLabel}
                  </h2>
                  <div className="flex flex-wrap items-center justify-center gap-1.5">
                    {["PNG", "JPG", "HEIC", "PDF", "MP4", "WAV"].map((ext) => (
                      <span
                        key={ext}
                        className="px-2.5 py-0.5 rounded-[5px] border border-[var(--ot-card-border)] bg-[var(--ot-card)] text-[11.5px] ot-mono text-[var(--ot-ink-muted)]"
                      >
                        {ext}
                      </span>
                    ))}
                  </div>
                  <button
                    type="button"
                    onClick={() => addFilesViaDialog()}
                    className="mt-1 inline-flex items-center gap-2 px-5 py-2.5 rounded-[7px] text-[14px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-card)] text-[var(--ot-ink)] ot-btn ot-btn-secondary"
                  >
                    <FolderOpen size={16} className="text-[var(--ot-ink-muted)]" /> Browse files
                  </button>
                </div>
              ) : (
                <ul className="flex-1 overflow-y-auto divide-y divide-[var(--ot-border-subtle)] m-0 p-0 list-none">
                  {inspection.entries.map((entry) => {
                    const rowSelected = selectedQueuePath === entry.path;
                    return (
                      <li
                        key={entry.path}
                        onClick={() => setSelectedQueuePath(entry.path)}
                        aria-selected={rowSelected}
                        className={`flex items-center gap-3 px-5 py-3 text-[14px] cursor-default transition-colors ${
                          rowSelected ? "bg-[var(--ot-accent-soft)]/60" : "ot-row-hover"
                        }`}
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
                          onClick={(e) => {
                            e.stopPropagation();
                            removeFile(entry.path);
                          }}
                          className="p-1 rounded text-[var(--ot-ink-muted)] hover:text-[var(--ot-error)] ot-btn"
                          aria-label={`Remove ${entry.name}`}
                        >
                          <X size={14} />
                        </button>
                      </li>
                    );
                  })}
                </ul>
              )
            ) : (
              /* Tools 3-Column Grid matching Tools (Dark).png */
              <div className="flex-1 overflow-y-auto px-5 py-4 flex flex-col gap-5">
                {paths.length > 0 && (
                  <div className="px-3 py-2 rounded-[7px] border border-[var(--ot-card-border)] bg-[var(--ot-card)] flex items-center justify-between gap-2 text-[12px]">
                    <span className="truncate text-[var(--ot-ink-muted)]">
                      Queued:{" "}
                      <strong className="text-[var(--ot-ink)] font-medium">
                        {inspection.entries.map((e) => e.name).slice(0, 3).join(", ")}
                        {inspection.entries.length > 3 ? ` +${inspection.entries.length - 3} more` : ""}
                      </strong>
                    </span>
                    <button
                      type="button"
                      onClick={clearAll}
                      className="text-[11.5px] text-[var(--ot-ink-muted)] hover:text-[var(--ot-error)] shrink-0"
                    >
                      Clear
                    </button>
                  </div>
                )}

                {groupedTools.length === 0 ? (
                  <div className="ot-card p-6 text-center text-[13px] text-[var(--ot-ink-muted)]">
                    No tools matched &ldquo;{toolFilter}&rdquo;.
                  </div>
                ) : (
                  groupedTools.map(({ section, items }) => (
                    <div key={section} className="flex flex-col gap-2">
                      <div className="flex items-center justify-between px-0.5 text-[10.5px] font-semibold uppercase tracking-[0.07em] text-[var(--ot-ink-muted)]">
                        <span>{section}</span>
                        <span className="ot-mono">{items.length}</span>
                      </div>
                      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-2">
                        {items.map((entry) => {
                          const isSelected = selectedToolEntryId === entry.id;
                          const matchedRadial =
                            entry.kind === "tool" && entry.toolId
                              ? availableToolsMap.get(entry.toolId)
                              : entry.actionId
                                ? availableActionsMap.get(entry.actionId)
                                : undefined;
                          const dimmed = paths.length > 0 && !matchedRadial;
                          const metaCats =
                            entry.kind === "tool" && entry.toolId
                              ? TOOLS_META[entry.toolId]?.categories.join(", ")
                              : "any file";

                          return (
                            <button
                              key={entry.id}
                              type="button"
                              disabled={dimmed}
                              title={
                                dimmed
                                  ? `Not compatible with currently queued files (${metaCats})`
                                  : entry.label
                              }
                              onClick={() => setSelectedToolEntryId(entry.id)}
                              onDoubleClick={() => void executeCatalogEntry(entry)}
                              className={`ot-btn text-left px-3.5 py-3 rounded-[7px] border flex items-center gap-2.5 ${
                                dimmed
                                  ? "border-[var(--ot-border-subtle)] bg-[var(--ot-surface-low)] text-[var(--ot-ink-subtle)] opacity-45 cursor-not-allowed"
                                  : isSelected
                                    ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)]/50 text-[var(--ot-ink)]"
                                    : "border-[var(--ot-card-border)] bg-[var(--ot-card)] text-[var(--ot-ink)] ot-row-hover"
                              }`}
                            >
                              <entry.Icon
                                size={15}
                                strokeWidth={1.85}
                                className={
                                  isSelected && !dimmed
                                    ? "text-[var(--ot-accent)] shrink-0"
                                    : "text-[var(--ot-ink-muted)] shrink-0"
                                }
                              />
                              <span className="text-[13.5px] font-medium truncate">{entry.label}</span>
                            </button>
                          );
                        })}
                      </div>
                    </div>
                  ))
                )}
              </div>
            )}

            {/* Inline Action Toast */}
            {actionToast && (
              <div className="px-5 py-2 border-t border-[var(--ot-card-border)] bg-[var(--ot-surface-low)] text-[11.5px] ot-mono flex items-center justify-between gap-2 shrink-0">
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

            {/* Seamless One-Click FFmpeg Install Banner when media tools/files need FFmpeg */}
            {(!ffmpegReady || installingFfmpeg) &&
              (inspection.entries.some(
                (e) =>
                  e.format &&
                  (FORMAT_META[e.format]?.category === "video" ||
                    FORMAT_META[e.format]?.category === "audio")
              ) ||
                (mode === "tools" && (toolCategory === "video" || toolCategory === "audio"))) && (
                <div className="px-5 py-2.5 border-t border-[var(--ot-card-border)] bg-[var(--ot-surface-low)] flex flex-wrap items-center justify-between gap-3 shrink-0">
                  <div className="min-w-0 flex-1">
                    <div className="text-[12.5px] font-medium text-[var(--ot-ink)]">
                      {installingFfmpeg
                        ? ffmpegDlStatus?.message ?? "Installing FFmpeg locally…"
                        : ffmpegDlError
                          ? ffmpegDlError
                          : "FFmpeg is required for local video & audio processing"}
                    </div>
                    {installingFfmpeg && ffmpegDlStatus && (
                      <div className="mt-1.5 h-1.5 w-full max-w-[320px] rounded-full bg-[var(--ot-surface-high)] overflow-hidden">
                        <div
                          className="h-full bg-[var(--ot-accent)] transition-all duration-150"
                          style={{ width: `${Math.round(ffmpegDlStatus.progress * 100)}%` }}
                        />
                      </div>
                    )}
                  </div>
                  <button
                    type="button"
                    disabled={installingFfmpeg}
                    onClick={async () => {
                      setInstallingFfmpeg(true);
                      setFfmpegDlError(null);
                      setFfmpegDlStatus({ progress: 0.03, message: "Starting FFmpeg download…" });
                      try {
                        const path = await invoke<string>("install_ffmpeg");
                        if (settings) {
                          const next = { ...settings, ffmpegPath: path };
                          setSettings(next);
                          await invoke("save_settings", { newSettings: next });
                        }
                        const health = await invoke<{ status: string }>("check_ffmpeg_health", { configured: path });
                        setFfmpegReady(health.status === "ready");
                      } catch (err) {
                        setFfmpegDlError(String(err));
                      } finally {
                        setInstallingFfmpeg(false);
                      }
                    }}
                    className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-[6px] text-[12.5px] font-semibold bg-[var(--ot-accent)] text-[var(--ot-on-accent)] ot-btn ot-btn-accent disabled:opacity-50 shrink-0"
                  >
                    <Download size={13} />
                    {installingFfmpeg
                      ? ffmpegDlStatus
                        ? `Installing… ${Math.round(ffmpegDlStatus.progress * 100)}%`
                        : "Installing…"
                      : "Download & Install FFmpeg"}
                  </button>
                </div>
              )}

            {/* Active / Finished Batch Jobs */}
            {jobs.length > 0 && (
              <div className="px-5 py-2.5 border-t border-[var(--ot-card-border)] bg-[var(--ot-surface-low)] flex flex-col gap-1.5 max-h-36 overflow-y-auto shrink-0">
                <div className="flex items-center justify-between text-[11px] font-semibold uppercase tracking-wider text-[var(--ot-ink-muted)]">
                  <span>Jobs</span>
                  <button
                    type="button"
                    onClick={() => invoke("cmd_island_dismiss_all")}
                    className="text-[11px] font-medium normal-case tracking-normal text-[var(--ot-ink-muted)] hover:text-[var(--ot-ink)]"
                  >
                    Clear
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

          {/* Pinned Footer CTA Bar (No status dots) */}
          <footer className="px-6 py-4 bg-[var(--ot-bg)] flex items-center justify-between gap-3 shrink-0">
            <div className="flex items-center gap-2 min-w-0">
              <div className="inline-flex items-center gap-2 px-3.5 py-2 rounded-[6px] border border-[var(--ot-control-border)] bg-[var(--ot-card)] text-[13.5px] text-[var(--ot-ink-muted)]">
                <label
                  htmlFor={outputSelectId}
                  className="inline-flex items-center gap-2 cursor-pointer"
                >
                  <FolderOpen size={15} className="shrink-0" />
                  <span>Output:</span>
                </label>
                <CustomSelect
                  id={outputSelectId}
                  variant="inline"
                  placement="top"
                  align="left"
                  ariaLabel="Output location"
                  value={settings?.outputLocation ?? "besideOriginal"}
                  options={[
                    { value: "besideOriginal", label: "Beside original" },
                    { value: "downloads", label: "Downloads" },
                    { value: "desktop", label: "Desktop" },
                    {
                      value: "custom",
                      label: settings?.customOutputDir ? "Custom folder" : "Custom…",
                    },
                  ]}
                  onChange={(val) => updateOutputLocation(val as OutputLocation)}
                />
              </div>
              {paths.length > 0 && (
                <span className="hidden sm:inline ot-mono text-[12px] text-[var(--ot-ink-subtle)] shrink-0">
                  {formatSize(totalBytes)}
                </span>
              )}
            </div>

            {mode === "convert" ? (
              <button
                type="button"
                disabled={paths.length > 0 && !selectedConvertItem}
                onClick={() => {
                  if (paths.length === 0) {
                    void addFilesViaDialog();
                  } else if (selectedConvertItem) {
                    void runRadialItem(selectedConvertItem);
                  }
                }}
                className="px-5 py-2.5 rounded-[7px] text-[14px] font-semibold bg-[var(--ot-accent)] text-[var(--ot-on-accent)] ot-btn ot-btn-accent disabled:opacity-45 shrink-0"
              >
                {paths.length > 0 && selectedConvertItem
                  ? `Convert ${paths.length} ${paths.length === 1 ? "File" : "Files"} to ${selectedConvertItem.label}`
                  : "Convert"}
              </button>
            ) : (
              <button
                type="button"
                disabled={paths.length > 0 && !selectedToolAvailable}
                onClick={() => void executeCatalogEntry(selectedToolEntry)}
                className="px-5 py-2.5 rounded-[7px] text-[14px] font-semibold bg-[var(--ot-accent)] text-[var(--ot-on-accent)] ot-btn ot-btn-accent disabled:opacity-45 shrink-0"
              >
                Open {selectedToolEntry.label}
              </button>
            )}
          </footer>
        </section>
      </div>
    </div>
  );
}

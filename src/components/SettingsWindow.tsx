import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useEffect, useId, useMemo, useRef, useState, type ReactNode } from "react";
import {
  AlertTriangle,
  ArrowLeftRight,
  ArrowRight,
  Check,
  CheckCircle2,
  CircleDashed,
  Command,
  Copy,
  Cpu,
  Download,
  ExternalLink,
  FileText,
  Folder,
  Gauge,
  Info,
  Layers,
  Mail,
  Maximize2,
  Megaphone,
  MessageSquare,
  Minus,
  MinusCircle,
  MousePointerClick,
  Package,
  Paintbrush,
  PanelBottom,
  PlusCircle,
  Power,
  RefreshCw,
  RotateCcw,
  Save,
  Scale,
  Scan,
  Search,
  Send,
  Settings as SettingsIcon,
  Shield,
  SlidersHorizontal,
  Sparkles,
  Terminal,
  Trash2,
  Volume2,
  ZapOff,
  X,
  XCircle,
} from "lucide-react";
import {
  DEFAULT_DRAG_HOTKEYS,
  formatDragBinding,
  type AppSettings,
  type DragKeyBinding,
  type FFmpegHealth,
  type UpdateCheckResult,
} from "../types/models";
import { FILE_ACTIONS, FORMAT_META, TOOLS_META } from "../types/formats";
import { BrandHeroTile, BrandLogo, type SettingsTab } from "./BrandArtwork";
import { CustomSelect } from "./CustomSelect";
import { useWindowMaximized, WindowTitlebar } from "./WindowTitlebar";
import { syncThemeAndAccent } from "../utils/accent";

const REPO_URL = "https://github.com/ReturnKartikey/PowerWheel";
const DOCS_URL = `${REPO_URL}#readme`;
const FEEDBACK_EMAIL = "kartikeynegi2000@gmail.com";

const TABS: { id: SettingsTab; title: string; subtitle: string; Icon: typeof SettingsIcon }[] = [
  { id: "general", title: "General", subtitle: "A few thoughtful defaults. A smoother day.", Icon: SettingsIcon },
  { id: "appearance", title: "Appearance", subtitle: "Make your workspace feel like yours.", Icon: Paintbrush },
  { id: "conversion", title: "Formats", subtitle: "Find the balance between detail and size.", Icon: RefreshCw },
  { id: "about", title: "About", subtitle: "Updates, diagnostics, and open-source info.", Icon: Info },
];

type HotkeySlot = "convert" | "tools" | "actions";
type ModalKind = "welcome" | "whats-new" | "changelog" | "privacy" | "licenses" | "feedback" | null;

interface SearchEntry {
  id: string;
  tab: SettingsTab;
  tabLabel: string;
  title: string;
  description: string;
  keywords: string;
}

const SEARCH_INDEX: SearchEntry[] = [
  { id: "output-loc", tab: "general", tabLabel: "General", title: "Save converted files", description: "Choose where converted files are written (original folder, Downloads, Desktop, or custom).", keywords: "output folder save directory custom downloads desktop path" },
  { id: "reveal-explorer", tab: "general", tabLabel: "General", title: "Reveal results in File Explorer", description: "Automatically highlight finished files in Windows Explorer.", keywords: "reveal explorer highlight open folder" },
  { id: "delete-original", tab: "general", tabLabel: "General", title: "Delete original after conversion", description: "Move the source file to the Windows Recycle Bin once conversion succeeds.", keywords: "delete original source recycle bin trash cleanup after conversion" },
  { id: "launch-login", tab: "general", tabLabel: "General", title: "Start automatically at login", description: "Launches silently in the Windows background system tray when you sign in.", keywords: "startup autostart login boot windows tray" },
  { id: "start-tray", tab: "general", tabLabel: "General", title: "Start minimized to system tray", description: "Keep the main window hidden on launch so only the tray icon appears.", keywords: "minimized tray background hide boot launch" },
  { id: "close-tray", tab: "general", tabLabel: "General", title: "Close window to system tray", description: "Clicking the close button keeps Wheel active in the background tray instead of quitting.", keywords: "close hide tray background exit quit" },
  { id: "drag-wheels", tab: "general", tabLabel: "General", title: "Enable Explorer / Desktop drag wheels", description: "Drag selected files while holding your modifier shortcut to pop open the radial wheel.", keywords: "drag wheel radial explorer desktop modifier" },
  { id: "explorer-ctx", tab: "general", tabLabel: "General", title: "Windows Explorer right-click menu", description: "Add Wheel Convert, Tools, and Actions options when right-clicking files or folders.", keywords: "context menu right click shell explorer menu" },
  { id: "keybindings", tab: "general", tabLabel: "General", title: "Drag modifiers & keybindings", description: "Customize modifier keys for Conversion wheel, Tools wheel, and File actions.", keywords: "hotkey shortcut keybind shift ctrl alt conversion tools actions reset" },
  { id: "excluded-apps", tab: "general", tabLabel: "General", title: "Excluded applications", description: "Disable drag wheels when drags begin inside specific .exe applications.", keywords: "exclude ignore blacklist photoshop exe running app" },
  { id: "theme", tab: "appearance", tabLabel: "Appearance", title: "Theme", description: "Switch between System, Light, and Dark color schemes.", keywords: "theme dark light system appearance color" },
  { id: "windows-accent", tab: "appearance", tabLabel: "Appearance", title: "Sync with Windows accent color", description: "Match buttons, switches, radial wheels, and highlights to your Windows accent color.", keywords: "accent color windows sync orange theme highlight" },
  { id: "floating-hud", tab: "appearance", tabLabel: "Appearance", title: "Floating progress island", description: "Show or turn off the floating overlay HUD during conversions and tasks.", keywords: "island hud progress off hide disable floating" },
  { id: "progress-style", tab: "appearance", tabLabel: "Appearance", title: "Progress indicator", description: "Choose Corner status card or Top-center animated pill.", keywords: "progress island pill card corner top hud floating" },
  { id: "island-surface", tab: "appearance", tabLabel: "Appearance", title: "Island surface", description: "Pure black or translucent Glass surface for the notch pill.", keywords: "notch island glass black surface backdrop" },
  { id: "wheel-style", tab: "appearance", tabLabel: "Appearance", title: "Wheel style", description: "Choose Precision dial or Rounded petals geometry for Explorer radial wheels.", keywords: "wheel style precision dial rounded petals geometry" },
  { id: "wheel-size", tab: "appearance", tabLabel: "Appearance", title: "Wheel size", description: "Resize the radial wheel diameter (280px to 560px).", keywords: "wheel size resize scale diameter bigger smaller" },
  { id: "wheel-customize", tab: "appearance", tabLabel: "Appearance", title: "Customize wheel items", description: "Choose which formats, tools, and file actions stay visible in your radial wheels.", keywords: "customize wheel items choose formats tools actions hide show" },
  { id: "wheel-hints", tab: "appearance", tabLabel: "Appearance", title: "Show hub hints & file count", description: "Display active selection pill and release prompt inside the wheel.", keywords: "wheel hub hints file count pill label" },
  { id: "wheel-sound", tab: "appearance", tabLabel: "Appearance", title: "Wheel hover sound", description: "Play a subtle click sound when moving across wheel options.", keywords: "sound audio hover tick click wheel" },
  { id: "reduce-motion", tab: "appearance", tabLabel: "Appearance", title: "Reduce motion", description: "Minimize spring transitions on the radial wheel and progress island.", keywords: "reduce motion animation transitions accessibility" },
  { id: "jpeg-quality", tab: "conversion", tabLabel: "Formats", title: "JPEG / HEIC / WebP quality", description: "Adjust image encoding quality percentage from 30% to 100%.", keywords: "quality jpeg jpg heic webp slider percent" },
  { id: "compression-preset", tab: "conversion", tabLabel: "Formats", title: "Compression profile", description: "Balanced detail vs Strong smallest-size compression preset.", keywords: "compression preset balanced strong image" },
  { id: "resize-edge", tab: "conversion", tabLabel: "Formats", title: "Resize long edge to", description: "Downscale images above a maximum pixel edge during compression.", keywords: "resize max width height px pixels compression" },
  { id: "preserve-metadata", tab: "conversion", tabLabel: "Formats", title: "Preserve EXIF & GPS metadata", description: "Keep camera, date, and location tags when converting or compressing images.", keywords: "exif gps metadata preserve strip camera privacy" },
  { id: "pdf-preset", tab: "conversion", tabLabel: "Formats", title: "PDF compression preset", description: "Target DPI used by Compress PDF.", keywords: "pdf compression dpi 72 150 300 balanced print screen" },
  { id: "ffmpeg-engine", tab: "conversion", tabLabel: "Formats", title: "FFmpeg engine (Video & Audio)", description: "Auto-detect, browse, or one-click download FFmpeg for video/audio pipelines.", keywords: "ffmpeg video audio mp4 mp3 download path encoders" },
  { id: "hw-accel", tab: "conversion", tabLabel: "Formats", title: "Hardware acceleration", description: "Use GPU video encoding when supported by your graphics driver.", keywords: "hardware acceleration gpu nvenc quicksync amf cpu x264" },
  { id: "about-updates", tab: "about", tabLabel: "About", title: "Check for Updates & Logs", description: "Check releases for new Wheel versions, toggle auto-check, install updates, or view logs.", keywords: "version update release logs batch window auto check changelog" },
  { id: "privacy-license", tab: "about", tabLabel: "About", title: "Privacy Policy & License", description: "100% local privacy policy and GNU GPL-3.0-only open-source license notices.", keywords: "privacy policy telemetry local offline license gpl open source" },
];

function extractExtraKey(e: KeyboardEvent): { key: string; vk: number } | null {
  const k = e.key;
  if (
    k === "Control" ||
    k === "Shift" ||
    k === "Alt" ||
    k === "Meta" ||
    k === "Escape" ||
    k === "Process"
  ) {
    return null;
  }
  const code = e.keyCode || e.which;
  if (!code || code === 16 || code === 17 || code === 18) return null;
  let label = k.length === 1 ? k.toUpperCase() : k;
  if (k === " ") label = "Space";
  return { key: label, vk: code };
}

function sameBinding(a: DragKeyBinding, b: DragKeyBinding): boolean {
  return (
    a.ctrl === b.ctrl &&
    a.shift === b.shift &&
    a.alt === b.alt &&
    (a.vk ?? null) === (b.vk ?? null)
  );
}

function SwitchToggle({
  id,
  checked,
  label,
  showStateLabel = true,
  onChange,
}: {
  id: string;
  checked: boolean;
  label: string;
  showStateLabel?: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <div className="inline-flex items-center gap-2.5 shrink-0">
      {showStateLabel && (
        <span className="text-[12.5px] text-[var(--ot-ink-muted)] min-w-[24px] text-right select-none">
          {checked ? "On" : "Off"}
        </span>
      )}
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
            checked
              ? "translate-x-[22px] bg-[#181715]"
              : "translate-x-[2px] bg-[var(--ot-ink-muted)]"
          }`}
          style={{ transitionTimingFunction: "cubic-bezier(0.2, 0, 0, 1)" }}
        />
      </button>
    </div>
  );
}

function SegmentedControl<T extends string>({
  value,
  options,
  onChange,
}: {
  value: T;
  options: readonly (readonly [T, string])[];
  onChange: (val: T) => void;
}) {
  return (
    <div className="inline-flex p-1 rounded-[8px] border border-[var(--ot-control-border)] bg-[var(--ot-surface-low)] shrink-0">
      {options.map(([val, lbl]) => {
        const active = value === val;
        return (
          <button
            key={val}
            type="button"
            onClick={() => onChange(val)}
            className={`px-3.5 py-1.5 rounded-[6px] text-[13px] font-medium ot-btn ${
              active
                ? "bg-[var(--ot-accent)] text-[var(--ot-on-accent)]"
                : "text-[var(--ot-ink-muted)] hover:text-[var(--ot-ink)]"
            }`}
          >
            {lbl}
          </button>
        );
      })}
    </div>
  );
}

function SettingRow({
  icon,
  title,
  description,
  htmlFor,
  children,
}: {
  icon: ReactNode;
  title: string;
  description?: string;
  htmlFor?: string;
  children: ReactNode;
}) {
  const labelContent = (
    <>
      <div className="text-[14.5px] font-medium text-[var(--ot-ink)] leading-snug">{title}</div>
      {description && (
        <div className="text-[12.5px] text-[var(--ot-ink-muted)] leading-snug mt-0.5">
          {description}
        </div>
      )}
    </>
  );

  return (
    <div className="px-4 py-4 flex items-center justify-between gap-4">
      <div className="flex items-center gap-4 min-w-0 flex-1">
        <span className="text-[var(--ot-ink-muted)] shrink-0 flex items-center justify-center w-5 h-5">
          {icon}
        </span>
        {htmlFor ? (
          <label htmlFor={htmlFor} className="min-w-0 flex-1 cursor-pointer">
            {labelContent}
          </label>
        ) : (
          <div className="min-w-0 flex-1">{labelContent}</div>
        )}
      </div>
      <div className="shrink-0">{children}</div>
    </div>
  );
}

export function SettingsWindow({ initialTab = "general" }: { initialTab?: SettingsTab }) {
  const [tab, setTab] = useState<SettingsTab>(initialTab);
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [ffmpegHealth, setFfmpegHealth] = useState<FFmpegHealth | null>(null);
  const [downloadingFfmpeg, setDownloadingFfmpeg] = useState(false);
  const [ffmpegDlStatus, setFfmpegDlStatus] = useState<{ progress: number; message: string } | null>(null);
  const [ffmpegDlError, setFfmpegDlError] = useState<string | null>(null);
  const [runningApps, setRunningApps] = useState<[string, string][]>([]);
  const [showRunningPicker, setShowRunningPicker] = useState(false);

  const [updateInfo, setUpdateInfo] = useState<UpdateCheckResult | null>(null);
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [updateDlStatus, setUpdateDlStatus] = useState<{ progress: number; message: string } | null>(null);
  const [updateDlError, setUpdateDlError] = useState<string | null>(null);

  const [recordingSlot, setRecordingSlot] = useState<HotkeySlot | null>(null);
  const [hotkeyError, setHotkeyError] = useState<string | null>(null);
  const peakModsRef = useRef<{ ctrl: boolean; shift: boolean; alt: boolean }>({
    ctrl: false,
    shift: false,
    alt: false,
  });

  const [searchQuery, setSearchQuery] = useState("");
  const searchInputRef = useRef<HTMLInputElement | null>(null);
  const [isMaximized, toggleMaximize] = useWindowMaximized();
  const [activeModal, setActiveModal] = useState<ModalKind>(null);

  const [wheelCustomTab, setWheelCustomTab] = useState<"formats" | "tools" | "actions">("formats");
  const [fbCategory, setFbCategory] = useState<"suggestion" | "bug" | "question">("suggestion");
  const [fbSubject, setFbSubject] = useState("");
  const [fbMessage, setFbMessage] = useState("");
  const [fbIncludeMeta, setFbIncludeMeta] = useState(true);
  const [fbCopied, setFbCopied] = useState(false);
  const [installedVersion, setInstalledVersion] = useState("1.1.0");
  const [debugInfoText, setDebugInfoText] = useState("");

  const searchInputId = useId();
  const outputLocId = useId();
  const revealSwitchId = useId();
  const deleteOrigSwitchId = useId();
  const launchSwitchId = useId();
  const startTraySwitchId = useId();
  const closeTraySwitchId = useId();
  const wheelSwitchId = useId();
  const explorerCtxSwitchId = useId();
  const syncAccentSwitchId = useId();
  const floatingIslandSwitchId = useId();
  const aboutAutoUpdateSwitchId = useId();
  const updateChannelId = useId();
  const wheelHintsSwitchId = useId();
  const wheelSoundSwitchId = useId();
  const reduceMotionSwitchId = useId();
  const preserveMetaSwitchId = useId();
  const pdfDpiId = useId();
  const hwAccelId = useId();

  useEffect(() => {
    invoke<AppSettings>("get_settings").then((s) => {
      setSettings(s);
      void syncThemeAndAccent(s);
      invoke<FFmpegHealth>("check_ffmpeg_health", { configured: s.ffmpegPath })
        .then(setFfmpegHealth)
        .catch(() => {});
    });

    getVersion()
      .then((v) => setInstalledVersion(v))
      .catch(() => {});

    invoke<string>("cmd_get_feedback_debug_info")
      .then(setDebugInfoText)
      .catch(() => {});

    invoke<UpdateCheckResult | null>("get_cached_update")
      .then((cached) => {
        if (cached) setUpdateInfo(cached);
      })
      .catch(() => {});

    const u1 = listen<AppSettings>("settings:updated", (e) => {
      setSettings(e.payload);
      void syncThemeAndAccent(e.payload);
    });
    const u2 = listen<string>("settings:tab", (e) => {
      if (e.payload === "general" || e.payload === "appearance" || e.payload === "conversion" || e.payload === "about") {
        setTab(e.payload);
        setSearchQuery("");
      }
    });
    const u3 = listen<{ progress: number; message: string }>("ffmpeg:download-progress", (e) => {
      setFfmpegDlStatus(e.payload);
    });
    const u4 = listen<UpdateCheckResult>("update:available", (e) => {
      setUpdateInfo(e.payload);
    });
    const u5 = listen<{ progress: number; message: string }>("update:download-progress", (e) => {
      setUpdateDlStatus(e.payload);
    });
    return () => {
      u1.then((f) => f());
      u2.then((f) => f());
      u3.then((f) => f());
      u4.then((f) => f());
      u5.then((f) => f());
    };
  }, []);

  useEffect(() => {
    const onEsc = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (recordingSlot) return;
      if (activeModal) {
        e.preventDefault();
        setActiveModal(null);
        return;
      }
      if (searchQuery) {
        e.preventDefault();
        setSearchQuery("");
        return;
      }
      e.preventDefault();
      getCurrentWindow().hide().catch(() => {});
    };
    window.addEventListener("keydown", onEsc);
    return () => window.removeEventListener("keydown", onEsc);
  }, [activeModal, recordingSlot, searchQuery]);

  const updateSettings = (patch: Partial<AppSettings>) => {
    if (!settings) return;
    const next = { ...settings, ...patch };
    setSettings(next);
    void syncThemeAndAccent(next);
    invoke("save_settings", { newSettings: next }).catch(() => {});
    if ("ffmpegPath" in patch) {
      invoke<FFmpegHealth>("check_ffmpeg_health", { configured: next.ffmpegPath })
        .then(setFfmpegHealth)
        .catch(() => {});
    }
  };

  useEffect(() => {
    if (!recordingSlot || !settings) return;
    peakModsRef.current = { ctrl: false, shift: false, alt: false };

    const commitBinding = (binding: DragKeyBinding) => {
      const current = settings.dragHotkeys ?? DEFAULT_DRAG_HOTKEYS;
      const otherSlots: HotkeySlot[] = (["convert", "tools", "actions"] as const).filter(
        (s) => s !== recordingSlot
      );
      if (otherSlots.some((s) => sameBinding(current[s], binding))) {
        setHotkeyError(`${formatDragBinding(binding)} is already assigned to another wheel.`);
        setRecordingSlot(null);
        return;
      }
      setHotkeyError(null);
      updateSettings({
        dragHotkeys: {
          ...current,
          [recordingSlot]: binding,
        },
      });
      setRecordingSlot(null);
    };

    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") {
        setRecordingSlot(null);
        setHotkeyError(null);
        return;
      }
      peakModsRef.current = {
        ctrl: peakModsRef.current.ctrl || e.ctrlKey,
        shift: peakModsRef.current.shift || e.shiftKey,
        alt: peakModsRef.current.alt || e.altKey,
      };
      const extra = extractExtraKey(e);
      if (extra) {
        commitBinding({
          ctrl: e.ctrlKey || peakModsRef.current.ctrl,
          shift: e.shiftKey || peakModsRef.current.shift,
          alt: e.altKey || peakModsRef.current.alt,
          key: extra.key,
          vk: extra.vk,
        });
      }
    };

    const onKeyUp = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      const anyHeld = e.ctrlKey || e.shiftKey || e.altKey;
      const peak = peakModsRef.current;
      if (!anyHeld && (peak.ctrl || peak.shift || peak.alt)) {
        commitBinding({
          ctrl: peak.ctrl,
          shift: peak.shift,
          alt: peak.alt,
          key: null,
          vk: null,
        });
      }
    };

    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("keyup", onKeyUp, true);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("keyup", onKeyUp, true);
    };
  }, [recordingSlot, settings]);

  const searchResults = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return [];
    const tokens = q.split(/\s+/).filter(Boolean);
    return SEARCH_INDEX.filter((item) => {
      const hay = `${item.title} ${item.description} ${item.keywords} ${item.tabLabel}`.toLowerCase();
      return tokens.every((tok) => hay.includes(tok));
    });
  }, [searchQuery]);

  const chooseCustomOutputDir = async () => {
    const dir = await open({ directory: true, multiple: false, title: "Choose default output folder" });
    if (typeof dir === "string") {
      updateSettings({ outputLocation: "custom", customOutputDir: dir });
    }
  };

  const browseExcludedExe = async () => {
    const picked = await open({
      multiple: true,
      title: "Disable drag shortcuts in applications",
      filters: [{ name: "Applications", extensions: ["exe"] }],
    });
    if (!picked || !settings) return;
    const list = Array.isArray(picked) ? picked : [picked];
    const next = { ...settings.excludedApplications };
    for (const fullPath of list) {
      const name = fullPath.split(/[/\\]/).pop() || fullPath;
      next[name.toLowerCase()] = name.replace(/\.exe$/i, "");
    }
    updateSettings({ excludedApplications: next });
  };

  const openRunningAppsPicker = async () => {
    const apps = await invoke<[string, string][]>("list_running_apps");
    setRunningApps(apps);
    setShowRunningPicker((v) => !v);
  };

  const chooseFfmpeg = async () => {
    const picked = await open({
      multiple: false,
      title: "Select ffmpeg.exe",
      filters: [{ name: "FFmpeg executable", extensions: ["exe"] }],
    });
    if (typeof picked === "string") {
      updateSettings({ ffmpegPath: picked });
    }
  };

  const downloadFfmpeg = async () => {
    setDownloadingFfmpeg(true);
    setFfmpegDlError(null);
    setFfmpegDlStatus({ progress: 0.02, message: "Starting download…" });
    try {
      const path = await invoke<string>("install_ffmpeg");
      updateSettings({ ffmpegPath: path });
      const health = await invoke<FFmpegHealth>("check_ffmpeg_health", { configured: path });
      setFfmpegHealth(health);
    } catch (err) {
      setFfmpegDlError(String(err));
    } finally {
      setDownloadingFfmpeg(false);
    }
  };

  const handleCheckUpdates = async () => {
    setCheckingUpdates(true);
    setUpdateDlError(null);
    try {
      const res = await invoke<UpdateCheckResult>("check_for_updates");
      setUpdateInfo(res);
    } catch (err) {
      setUpdateDlError(String(err));
    } finally {
      setCheckingUpdates(false);
    }
  };

  const handleInstallUpdate = async () => {
    if (!updateInfo?.downloadUrl || !updateInfo.assetName) return;
    setInstallingUpdate(true);
    setUpdateDlError(null);
    setUpdateDlStatus({ progress: 0.03, message: "Starting update download…" });
    try {
      await invoke("install_update", {
        downloadUrl: updateInfo.downloadUrl,
        assetName: updateInfo.assetName,
      });
    } catch (err) {
      setUpdateDlError(String(err));
      setInstallingUpdate(false);
    }
  };

  if (!settings) {
    return (
      <div className="w-full h-full flex items-center justify-center text-sm text-[var(--ot-ink-muted)] bg-[var(--ot-bg)]">
        Loading settings…
      </div>
    );
  }

  const hotkeys = settings.dragHotkeys ?? DEFAULT_DRAG_HOTKEYS;
  const activeTabMeta = TABS.find((t) => t.id === tab) ?? TABS[0];
  const isSearching = searchQuery.trim().length > 0;

  return (
    <div
      className={`flex flex-col w-full h-full overflow-hidden bg-[var(--ot-bg)] text-[var(--ot-ink)] ${
        isMaximized ? "" : "border border-[var(--ot-card-border)]"
      }`}
    >
      <WindowTitlebar
        title="Wheel Settings"
        isMaximized={isMaximized}
        onToggleMaximize={toggleMaximize}
        center={
          <form
            className="w-full max-w-[450px]"
            onSubmit={(e) => {
              e.preventDefault();
              if (searchResults.length > 0) {
                setTab(searchResults[0].tab);
                setSearchQuery("");
              }
            }}
          >
            <div className="relative h-[34px] flex items-center rounded-[6px] border border-[var(--ot-control-border)] bg-[var(--ot-card)] transition-[border-color,box-shadow] duration-150 focus-within:border-[var(--ot-accent)] focus-within:shadow-[0_0_0_1px_var(--ot-accent)]">
              <input
                ref={searchInputRef}
                id={searchInputId}
                type="search"
                spellCheck={false}
                autoComplete="off"
                aria-label="Search for settings"
                placeholder="Search for settings"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Escape" && searchQuery) {
                    e.stopPropagation();
                    setSearchQuery("");
                  }
                }}
                className="w-full h-full pl-3.5 pr-8 bg-transparent text-[16px] sm:text-[13.5px] text-[var(--ot-ink)] placeholder:text-[var(--ot-ink-muted)] outline-none appearance-none [&::-webkit-search-cancel-button]:hidden"
              />
              {searchQuery ? (
                <button
                  type="button"
                  aria-label="Clear search"
                  onClick={() => {
                    setSearchQuery("");
                    searchInputRef.current?.focus();
                  }}
                  className="absolute right-2 text-[var(--ot-ink-muted)] hover:text-[var(--ot-ink)] p-0.5 rounded"
                >
                  <X size={13} />
                </button>
              ) : (
                <button
                  type="button"
                  tabIndex={-1}
                  aria-label="Focus settings search"
                  onClick={() => searchInputRef.current?.focus()}
                  className="absolute right-2.5 text-[var(--ot-ink-muted)] pointer-events-auto"
                >
                  <Search size={13} />
                </button>
              )}
            </div>
          </form>
        }
      />

      {/* Body: Sidebar + Scrollable Content */}
      <div className="flex-1 flex flex-col md:flex-row min-h-0 overflow-hidden">
        {/* Left Navigation Sidebar */}
        <aside className="md:w-[244px] shrink-0 flex flex-row md:flex-col justify-between px-4 py-2 md:py-4 bg-[var(--ot-sidebar)] gap-2 overflow-x-auto md:overflow-visible">
          <nav className="flex flex-row md:flex-col gap-1 shrink-0 md:shrink" aria-label="Settings sections">
            {TABS.map(({ id, title, Icon }) => {
              const active = !isSearching && tab === id;
              const badge = id === "about" && updateInfo?.updateAvailable;
              return (
                <button
                  key={id}
                  type="button"
                  onClick={() => {
                    setTab(id);
                    setSearchQuery("");
                  }}
                  className={`relative flex items-center gap-3 px-3.5 py-2.5 rounded-[7px] text-[14px] font-medium ot-btn text-left border shrink-0 ${
                    active
                      ? "bg-[var(--ot-card)] border-[var(--ot-card-border)] text-[var(--ot-ink)] shadow-[0_1px_2px_rgba(0,0,0,0.04)]"
                      : "border-transparent text-[var(--ot-ink-muted)] ot-row-hover hover:text-[var(--ot-ink)]"
                  }`}
                  aria-current={active ? "page" : undefined}
                >
                  <span
                    className={`hidden md:inline-block w-[3px] h-4 rounded-full transition-colors ${
                      active ? "bg-[var(--ot-accent)]" : "bg-transparent"
                    }`}
                  />
                  <Icon
                    size={15}
                    strokeWidth={1.9}
                    className={active ? "text-[var(--ot-ink)]" : "text-[var(--ot-ink-muted)]"}
                  />
                  <span>{title}</span>
                  {badge && (
                    <span
                      className="ml-auto w-2 h-2 rounded-full bg-[var(--ot-accent)]"
                      aria-label="Update available"
                    />
                  )}
                </button>
              );
            })}
          </nav>

          {/* Bottom Sidebar Footer Links (Desktop) */}
          <div className="hidden md:flex flex-col gap-0.5 pt-2">
            <button
              type="button"
              onClick={() => setActiveModal("welcome")}
              className="flex items-center gap-2.5 px-3 py-2 rounded-[7px] text-[12.5px] font-medium text-[var(--ot-ink-muted)] ot-row-hover hover:text-[var(--ot-ink)] text-left ot-btn"
            >
              <Sparkles size={14} strokeWidth={1.85} />
              <span>Welcome to Wheel</span>
            </button>
            <button
              type="button"
              onClick={() => setActiveModal("whats-new")}
              className="flex items-center gap-2.5 px-3 py-2 rounded-[7px] text-[12.5px] font-medium text-[var(--ot-ink-muted)] ot-row-hover hover:text-[var(--ot-ink)] text-left ot-btn"
            >
              <Megaphone size={14} strokeWidth={1.85} />
              <span>What&apos;s new</span>
            </button>
            <button
              type="button"
              onClick={() => setActiveModal("feedback")}
              className="flex items-center gap-2.5 px-3 py-2 rounded-[7px] text-[12.5px] font-medium text-[var(--ot-ink-muted)] ot-row-hover hover:text-[var(--ot-ink)] text-left ot-btn"
            >
              <MessageSquare size={14} strokeWidth={1.85} />
              <span>Give feedback</span>
            </button>
          </div>
        </aside>

        {/* Scrollable Content Surface */}
        <main className="flex-1 overflow-y-auto px-6 md:px-7 py-5 bg-[var(--ot-bg)]">
          <div key={isSearching ? `search-${searchQuery}` : tab} className="w-full flex flex-col gap-5 ot-panel-enter">
            {isSearching ? (
              <>
                <div className="flex items-baseline justify-between gap-4">
                  <div>
                    <h1 className="text-[24px] font-semibold tracking-tight leading-tight">
                      Search results
                    </h1>
                    <p className="text-[12.5px] text-[var(--ot-ink-muted)] mt-1">
                      Showing matches for &ldquo;{searchQuery.trim()}&rdquo;
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => setSearchQuery("")}
                    className="px-3 py-1.5 rounded-[6px] text-[12.5px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary"
                  >
                    Clear search
                  </button>
                </div>

                {searchResults.length === 0 ? (
                  <section className="ot-card p-6 text-center text-[13px] text-[var(--ot-ink-muted)]">
                    No settings matched &ldquo;{searchQuery.trim()}&rdquo;. Try searching for{" "}
                    <span className="text-[var(--ot-ink)] font-medium">tray</span>,{" "}
                    <span className="text-[var(--ot-ink)] font-medium">hotkey</span>,{" "}
                    <span className="text-[var(--ot-ink)] font-medium">ffmpeg</span>, or{" "}
                    <span className="text-[var(--ot-ink)] font-medium">theme</span>.
                  </section>
                ) : (
                  <section className="ot-card divide-y divide-[var(--ot-border-subtle)]">
                    {searchResults.map((entry) => (
                      <button
                        key={entry.id}
                        type="button"
                        onClick={() => {
                          setTab(entry.tab);
                          setSearchQuery("");
                        }}
                        className="w-full px-4 py-3 flex items-center justify-between gap-4 text-left ot-row-hover ot-btn"
                      >
                        <div className="min-w-0 flex-1">
                          <div className="flex items-center gap-2">
                            <span className="text-[13px] font-medium text-[var(--ot-ink)]">
                              {entry.title}
                            </span>
                            <span className="px-2 py-0.5 rounded text-[10.5px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-surface-low)] text-[var(--ot-ink-muted)]">
                              {entry.tabLabel}
                            </span>
                          </div>
                          <div className="text-[11.5px] text-[var(--ot-ink-muted)] mt-0.5">
                            {entry.description}
                          </div>
                        </div>
                        <ArrowRight size={14} className="text-[var(--ot-ink-muted)] shrink-0" />
                      </button>
                    ))}
                  </section>
                )}
              </>
            ) : (
              <>
                {/* Page Header */}
                <div>
                  <h1 className="text-[28px] font-semibold tracking-tight leading-tight">
                    {activeTabMeta.title}
                  </h1>
                  <p className="text-[13.5px] text-[var(--ot-ink-muted)] mt-1">
                    {activeTabMeta.subtitle}
                  </p>
                </div>

                {tab === "general" && (
                  <>
                    {/* Hero Card matching Settings2 */}
                    <div className="flex flex-col sm:flex-row sm:items-center gap-4">
                      <BrandHeroTile />
                      <div className="flex flex-col gap-1.5 min-w-0">
                        <p className="text-[14px] text-[var(--ot-ink)] leading-snug">
                          PowerWheel is a 100% local Windows 11 utility for instant file conversion,
                          Explorer drag wheels, and 30 built-in media &amp; PDF tools.
                        </p>
                        <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-[12.5px] font-medium text-[var(--ot-accent-text)]">
                          <button type="button" onClick={() => openUrl(DOCS_URL)} className="hover:underline">
                            Documentation
                          </button>
                          <button type="button" onClick={() => openUrl(REPO_URL)} className="hover:underline">
                            GitHub repository
                          </button>
                          <button
                            type="button"
                            onClick={() => {
                              setFbCategory("bug");
                              setActiveModal("feedback");
                            }}
                            className="hover:underline"
                          >
                            Report a bug
                          </button>
                        </div>
                      </div>
                    </div>

                    {/* Output */}
                    <div className="flex flex-col gap-2">
                      <h2 className="text-[13px] font-semibold text-[var(--ot-ink)] px-0.5">
                        Output
                      </h2>
                      <section className="ot-card divide-y divide-[var(--ot-border-subtle)]">
                        <SettingRow
                          icon={<Folder size={17} strokeWidth={1.75} />}
                          title="Save converted files"
                          htmlFor={outputLocId}
                        >
                          <div className="flex items-center gap-2">
                            <CustomSelect
                              id={outputLocId}
                              value={settings.outputLocation}
                              ariaLabel="Save converted files"
                              options={[
                                { value: "besideOriginal", label: "Next to the original" },
                                { value: "downloads", label: "Downloads" },
                                { value: "desktop", label: "Desktop" },
                                { value: "custom", label: "Custom folder…" },
                              ]}
                              onChange={(val) =>
                                updateSettings({
                                  outputLocation: val as AppSettings["outputLocation"],
                                })
                              }
                            />
                            {settings.outputLocation === "custom" && (
                              <button
                                type="button"
                                onClick={chooseCustomOutputDir}
                                className="px-3.5 py-2 rounded-[6px] text-[13px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary"
                              >
                                Browse…
                              </button>
                            )}
                          </div>
                        </SettingRow>

                        {settings.outputLocation === "custom" && settings.customOutputDir && (
                          <div className="px-4 py-2 text-[11px] ot-mono text-[var(--ot-ink-muted)] break-all bg-[var(--ot-surface-low)]">
                            {settings.customOutputDir}
                          </div>
                        )}

                        <SettingRow
                          icon={<ExternalLink size={17} strokeWidth={1.75} />}
                          title="Reveal results in File Explorer"
                          htmlFor={revealSwitchId}
                        >
                          <SwitchToggle
                            id={revealSwitchId}
                            checked={settings.revealInExplorer}
                            label="Reveal results in File Explorer"
                            onChange={(checked) => updateSettings({ revealInExplorer: checked })}
                          />
                        </SettingRow>

                        <SettingRow
                          icon={<Trash2 size={17} strokeWidth={1.75} />}
                          title="Delete original after conversion"
                          description="Move the source file to the Windows Recycle Bin once conversion succeeds."
                          htmlFor={deleteOrigSwitchId}
                        >
                          <SwitchToggle
                            id={deleteOrigSwitchId}
                            checked={settings.deleteOriginalAfterConversion}
                            label="Delete original after conversion"
                            onChange={(checked) =>
                              updateSettings({ deleteOriginalAfterConversion: checked })
                            }
                          />
                        </SettingRow>
                      </section>
                    </div>

                    {/* Startup & system tray behavior */}
                    <div className="flex flex-col gap-2">
                      <h2 className="text-[13px] font-semibold text-[var(--ot-ink)] px-0.5">
                        Startup &amp; system tray behavior
                      </h2>
                      <section className="ot-card divide-y divide-[var(--ot-border-subtle)]">
                        <SettingRow
                          icon={<Power size={17} strokeWidth={1.75} />}
                          title="Start automatically at login"
                          description="Launches silently in the Windows background system tray when you sign in."
                          htmlFor={launchSwitchId}
                        >
                          <SwitchToggle
                            id={launchSwitchId}
                            checked={settings.launchAtLogin}
                            label="Start automatically at login"
                            onChange={(checked) => updateSettings({ launchAtLogin: checked })}
                          />
                        </SettingRow>

                        <SettingRow
                          icon={<Minus size={17} strokeWidth={1.75} />}
                          title="Start minimized to system tray"
                          description="Keep the main window hidden on launch so only the tray icon appears."
                          htmlFor={startTraySwitchId}
                        >
                          <SwitchToggle
                            id={startTraySwitchId}
                            checked={settings.startMinimizedToTray}
                            label="Start minimized to system tray"
                            onChange={(checked) => updateSettings({ startMinimizedToTray: checked })}
                          />
                        </SettingRow>

                        <SettingRow
                          icon={<PanelBottom size={17} strokeWidth={1.75} />}
                          title="Close window to system tray"
                          description="Clicking the close button keeps Wheel active in the background tray instead of quitting."
                          htmlFor={closeTraySwitchId}
                        >
                          <SwitchToggle
                            id={closeTraySwitchId}
                            checked={settings.minimizeToTrayOnClose}
                            label="Close window to system tray"
                            onChange={(checked) => updateSettings({ minimizeToTrayOnClose: checked })}
                          />
                        </SettingRow>

                        <SettingRow
                          icon={<CircleDashed size={17} strokeWidth={1.75} />}
                          title="Enable Explorer / Desktop drag wheels"
                          description="Drag selected files while holding your modifier shortcut to pop open the radial wheel."
                          htmlFor={wheelSwitchId}
                        >
                          <SwitchToggle
                            id={wheelSwitchId}
                            checked={settings.enableDragWheels}
                            label="Enable Explorer or Desktop drag wheels"
                            onChange={(checked) => updateSettings({ enableDragWheels: checked })}
                          />
                        </SettingRow>

                        <SettingRow
                          icon={<MousePointerClick size={17} strokeWidth={1.75} />}
                          title="Windows Explorer right-click menu"
                          description="Add Wheel Convert, Tools, and Actions options when right-clicking files or folders."
                          htmlFor={explorerCtxSwitchId}
                        >
                          <SwitchToggle
                            id={explorerCtxSwitchId}
                            checked={settings.explorerContextMenu ?? true}
                            label="Windows Explorer right-click menu"
                            onChange={(checked) => updateSettings({ explorerContextMenu: checked })}
                          />
                        </SettingRow>
                      </section>
                    </div>

                    {/* Drag modifiers & keybindings */}
                    <div className="flex flex-col gap-2">
                      <div className="flex items-center justify-between px-0.5">
                        <h2 className="text-[13px] font-semibold text-[var(--ot-ink)]">
                          Drag modifiers &amp; keybindings
                        </h2>
                        <button
                          type="button"
                          onClick={() => {
                            setRecordingSlot(null);
                            setHotkeyError(null);
                            updateSettings({ dragHotkeys: DEFAULT_DRAG_HOTKEYS });
                          }}
                          className="inline-flex items-center gap-1.5 text-[11.5px] font-medium text-[var(--ot-accent-text)] hover:underline"
                        >
                          <RotateCcw size={12} /> Reset defaults
                        </button>
                      </div>
                      <section className="ot-card divide-y divide-[var(--ot-border-subtle)]">
                        {(
                          [
                            ["convert", "Conversion wheel", "Quick format targets while dragging", ArrowLeftRight],
                            ["tools", "Tools wheel (26 editors)", "Media & PDF editors while dragging", SlidersHorizontal],
                            ["actions", "File actions", "Reveal, copy, paths, duplicate, SHA-256", Command],
                          ] as const
                        ).map(([slot, title, desc, SlotIcon]) => {
                          const recording = recordingSlot === slot;
                          const label = formatDragBinding(hotkeys[slot]);
                          return (
                            <SettingRow
                              key={slot}
                              icon={<SlotIcon size={17} strokeWidth={1.75} />}
                              title={title}
                              description={desc}
                            >
                              <div className="flex items-center gap-2">
                                <kbd
                                  className={`px-3 py-1.5 rounded-[6px] border text-[12px] ot-mono ${
                                    recording
                                      ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)] text-[var(--ot-accent-text)] animate-pulse"
                                      : "border-[var(--ot-control-border)] bg-[var(--ot-surface-low)] text-[var(--ot-ink)]"
                                  }`}
                                >
                                  {recording ? "Press keys… (Esc cancels)" : label}
                                </kbd>
                                <button
                                  type="button"
                                  onClick={() => {
                                    setHotkeyError(null);
                                    setRecordingSlot(recording ? null : slot);
                                  }}
                                  className="px-3.5 py-1.5 rounded-[6px] text-[12.5px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary"
                                >
                                  {recording ? "Cancel" : "Change"}
                                </button>
                              </div>
                            </SettingRow>
                          );
                        })}
                        {hotkeyError && (
                          <div className="px-4 py-2 text-[11.5px] text-[var(--ot-error)] bg-rose-500/5">
                            {hotkeyError}
                          </div>
                        )}
                        <div className="px-4 py-2.5 text-[11.5px] text-[var(--ot-ink-muted)] bg-[var(--ot-surface-low)]/50">
                          Click Change and press a modifier (Ctrl, Alt, Shift) or modifier + key combo (e.g. Alt + Space). Hold it while dragging files in Explorer or on the Desktop.
                        </div>
                      </section>
                    </div>

                    {/* Excluded applications */}
                    <div className="flex flex-col gap-2">
                      <h2 className="text-[13px] font-semibold text-[var(--ot-ink)] px-0.5">
                        Excluded applications
                      </h2>
                      <section className="ot-card p-4 flex flex-col gap-3">
                        <div className="flex items-center gap-3">
                          <Shield size={17} strokeWidth={1.75} className="text-[var(--ot-ink-muted)] shrink-0" />
                          <p className="text-[12px] text-[var(--ot-ink-muted)]">
                            Drag shortcuts stay off when a drag starts in these apps (e.g. CorelDRAW, Photoshop).
                          </p>
                        </div>
                        {Object.keys(settings.excludedApplications).length > 0 && (
                          <div className="rounded-[6px] border border-[var(--ot-border-subtle)] divide-y divide-[var(--ot-border-subtle)]">
                            {Object.entries(settings.excludedApplications).map(([key, label]) => (
                              <div key={key} className="flex items-center justify-between text-[12.5px] px-3 py-2">
                                <div className="truncate">
                                  <span className="font-medium">{label}</span>
                                  <span className="ml-2 text-[11px] text-[var(--ot-ink-muted)] ot-mono">{key}</span>
                                </div>
                                <button
                                  type="button"
                                  onClick={() => {
                                    const copy = { ...settings.excludedApplications };
                                    delete copy[key];
                                    updateSettings({ excludedApplications: copy });
                                  }}
                                  className="flex items-center gap-1 text-[11.5px] text-[var(--ot-error)] hover:underline ot-btn shrink-0"
                                >
                                  <MinusCircle size={13} /> Remove
                                </button>
                              </div>
                            ))}
                          </div>
                        )}
                        <div className="flex flex-wrap items-center gap-2">
                          <button
                            type="button"
                            onClick={browseExcludedExe}
                            className="flex items-center gap-1.5 px-3.5 py-2 rounded-[6px] text-[13px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary"
                          >
                            <PlusCircle size={14} /> Browse .exe…
                          </button>
                          <button
                            type="button"
                            onClick={openRunningAppsPicker}
                            className="flex items-center gap-1.5 px-3.5 py-2 rounded-[6px] text-[13px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary"
                          >
                            Pick running app…
                          </button>
                        </div>
                        {showRunningPicker && runningApps.length > 0 && (
                          <div className="p-2.5 rounded-[6px] border border-[var(--ot-card-border)] bg-[var(--ot-surface-low)] max-h-32 overflow-y-auto flex flex-wrap gap-1.5">
                            {runningApps.map(([exe, title]) => (
                              <button
                                key={exe}
                                type="button"
                                onClick={() => {
                                  updateSettings({
                                    excludedApplications: { ...settings.excludedApplications, [exe]: title },
                                  });
                                  setShowRunningPicker(false);
                                }}
                                className="px-2 py-1 rounded-[5px] text-[11px] border border-[var(--ot-control-border)] bg-[var(--ot-card)] hover:border-[var(--ot-accent)] ot-btn"
                              >
                                {title} ({exe})
                              </button>
                            ))}
                          </div>
                        )}
                      </section>
                    </div>
                  </>
                )}

                {tab === "appearance" && (
                  <>
                    <div className="flex flex-col gap-2">
                      <h2 className="text-[13px] font-semibold text-[var(--ot-ink)] px-0.5">
                        Theme &amp; floating HUD
                      </h2>
                      <section className="ot-card divide-y divide-[var(--ot-border-subtle)]">
                        <SettingRow
                          icon={<Paintbrush size={17} strokeWidth={1.75} />}
                          title="Theme"
                          description="Follow Windows Light/Dark mode automatically or choose a fixed theme."
                        >
                          <SegmentedControl
                            value={settings.appearanceMode}
                            options={[
                              ["system", "System"],
                              ["light", "Light"],
                              ["dark", "Dark"],
                            ]}
                            onChange={(appearanceMode) => updateSettings({ appearanceMode })}
                          />
                        </SettingRow>

                        <SettingRow
                          icon={<Sparkles size={17} strokeWidth={1.75} />}
                          title="Sync with Windows accent color"
                          description="Match buttons, toggles, wheels, and highlights to your Windows personalization color."
                          htmlFor={syncAccentSwitchId}
                        >
                          <SwitchToggle
                            id={syncAccentSwitchId}
                            checked={settings.syncWindowsAccent ?? false}
                            label="Sync with Windows accent color"
                            onChange={(checked) => updateSettings({ syncWindowsAccent: checked })}
                          />
                        </SettingRow>

                        <SettingRow
                          icon={<PanelBottom size={17} strokeWidth={1.75} />}
                          title="Floating progress island"
                          description="Show a compact floating overlay HUD while conversions and tools run."
                          htmlFor={floatingIslandSwitchId}
                        >
                          <SwitchToggle
                            id={floatingIslandSwitchId}
                            checked={settings.showProgressIsland ?? true}
                            label="Floating progress island"
                            onChange={(checked) => updateSettings({ showProgressIsland: checked })}
                          />
                        </SettingRow>

                        {(settings.showProgressIsland ?? true) && (
                          <>
                            <SettingRow
                              icon={<Sparkles size={17} strokeWidth={1.75} />}
                              title="Progress indicator"
                              description={
                                settings.progressStyle === "card"
                                  ? "Compact corner status card with progress and actions."
                                  : "Top-center companion notch pill with live file progress."
                              }
                            >
                              <SegmentedControl
                                value={settings.progressStyle}
                                options={[
                                  ["card", "Corner"],
                                  ["pill", "Top"],
                                ]}
                                onChange={(progressStyle) => updateSettings({ progressStyle })}
                              />
                            </SettingRow>

                            <SettingRow
                              icon={<Layers size={17} strokeWidth={1.75} />}
                              title="Island surface"
                              description="Solid matte obsidian or translucent acrylic glass notch material."
                            >
                              <SegmentedControl
                                value={settings.notchSurface}
                                options={[
                                  ["black", "Pure black"],
                                  ["glass", "Glass"],
                                ]}
                                onChange={(notchSurface) => updateSettings({ notchSurface })}
                              />
                            </SettingRow>
                          </>
                        )}
                      </section>
                    </div>

                    <div className="flex flex-col gap-2">
                      <h2 className="text-[13px] font-semibold text-[var(--ot-ink)] px-0.5">
                        Radial wheel HUD
                      </h2>
                      <section className="ot-card divide-y divide-[var(--ot-border-subtle)]">
                        <SettingRow
                          icon={<CircleDashed size={17} strokeWidth={1.75} />}
                          title="Wheel style"
                          description={`Choose the ${formatDragBinding(hotkeys.convert)} + Drag overlay geometry shown over Explorer.`}
                        >
                          <SegmentedControl
                            value={settings.wheelStyle ?? "precisionDial"}
                            options={[
                              ["precisionDial", "Precision dial"],
                              ["roundedPetals", "Rounded petals"],
                            ]}
                            onChange={(wheelStyle) => updateSettings({ wheelStyle })}
                          />
                        </SettingRow>

                        <div className="px-4 py-3.5 flex flex-wrap items-center gap-4">
                          <span className="text-[var(--ot-ink-muted)] shrink-0 flex items-center justify-center w-5 h-5">
                            <Maximize2 size={17} strokeWidth={1.75} />
                          </span>
                          <label htmlFor="wheel-size-slider" className="text-[13.5px] font-medium shrink-0">
                            Wheel size
                          </label>
                          <input
                            id="wheel-size-slider"
                            type="range"
                            min={280}
                            max={560}
                            step={10}
                            value={settings.wheelSize ?? 380}
                            onChange={(e) => updateSettings({ wheelSize: parseInt(e.target.value, 10) || 380 })}
                            style={{
                              background: `linear-gradient(to right, var(--ot-accent) ${Math.round(
                                (((settings.wheelSize ?? 380) - 280) / 280) * 100
                              )}%, var(--ot-surface-high) ${Math.round(
                                (((settings.wheelSize ?? 380) - 280) / 280) * 100
                              )}%)`,
                            }}
                            className="ot-range flex-1 min-w-[140px]"
                          />
                          <span className="w-14 text-right text-[13px] ot-mono font-semibold shrink-0">
                            {settings.wheelSize ?? 380}px
                          </span>
                        </div>

                        <SettingRow
                          icon={<Scan size={17} strokeWidth={1.75} />}
                          title="Show hub hints & file count"
                          description="Display active selection pill and release prompt inside the wheel."
                          htmlFor={wheelHintsSwitchId}
                        >
                          <SwitchToggle
                            id={wheelHintsSwitchId}
                            checked={settings.showWheelHints ?? true}
                            label="Show hub hints and file count"
                            onChange={(checked) => updateSettings({ showWheelHints: checked })}
                          />
                        </SettingRow>

                        <SettingRow
                          icon={<Volume2 size={17} strokeWidth={1.75} />}
                          title="Wheel hover sound"
                          description="Play a subtle click sound when hovering over options inside the wheel."
                          htmlFor={wheelSoundSwitchId}
                        >
                          <SwitchToggle
                            id={wheelSoundSwitchId}
                            checked={settings.wheelHoverSound ?? false}
                            label="Wheel hover sound"
                            onChange={(checked) => updateSettings({ wheelHoverSound: checked })}
                          />
                        </SettingRow>

                        <SettingRow
                          icon={<ZapOff size={17} strokeWidth={1.75} />}
                          title="Reduce motion"
                          description="Minimize spring transitions on the radial wheel and progress island."
                          htmlFor={reduceMotionSwitchId}
                        >
                          <SwitchToggle
                            id={reduceMotionSwitchId}
                            checked={settings.reduceMotion ?? false}
                            label="Reduce motion"
                            onChange={(checked) => updateSettings({ reduceMotion: checked })}
                          />
                        </SettingRow>
                      </section>
                    </div>

                    {/* Customize Radial Wheel Items */}
                    <div className="flex flex-col gap-2">
                      <div className="flex items-center justify-between px-0.5">
                        <h2 className="text-[13px] font-semibold text-[var(--ot-ink)]">
                          Customize wheel options
                        </h2>
                        <button
                          type="button"
                          onClick={() =>
                            updateSettings({
                              hiddenWheelFormats: [],
                              hiddenWheelTools: [],
                              hiddenWheelActions: [],
                            })
                          }
                          className="inline-flex items-center gap-1.5 text-[11.5px] font-medium text-[var(--ot-accent-text)] hover:underline"
                        >
                          <RotateCcw size={12} /> Restore defaults
                        </button>
                      </div>
                      <section className="ot-card p-4 flex flex-col gap-3.5">
                        <div className="flex flex-wrap items-center justify-between gap-2">
                          <div className="inline-flex p-1 rounded-[8px] border border-[var(--ot-control-border)] bg-[var(--ot-surface-low)]">
                            {(
                              [
                                ["formats", "Convert formats"],
                                ["tools", "Tools (26)"],
                                ["actions", "File actions"],
                              ] as const
                            ).map(([k, lbl]) => (
                              <button
                                key={k}
                                type="button"
                                onClick={() => setWheelCustomTab(k)}
                                className={`px-3.5 py-1.5 rounded-[6px] text-[12.5px] font-medium ot-btn ${
                                  wheelCustomTab === k
                                    ? "bg-[var(--ot-accent)] text-[var(--ot-on-accent)]"
                                    : "text-[var(--ot-ink-muted)] hover:text-[var(--ot-ink)]"
                                }`}
                              >
                                {lbl}
                              </button>
                            ))}
                          </div>
                          <span className="text-[11.5px] text-[var(--ot-ink-muted)]">
                            Click to show or hide items in Explorer drag wheels
                          </span>
                        </div>

                        {wheelCustomTab === "formats" && (
                          <div className="flex flex-wrap gap-1.5">
                            {Object.values(FORMAT_META)
                              .filter((m) => m.id !== "rar")
                              .map((m) => {
                                const hidden = (settings.hiddenWheelFormats ?? []).includes(m.id);
                                return (
                                  <button
                                    key={m.id}
                                    type="button"
                                    onClick={() => {
                                      const cur = settings.hiddenWheelFormats ?? [];
                                      const next = hidden
                                        ? cur.filter((x) => x !== m.id)
                                        : [...cur, m.id];
                                      updateSettings({ hiddenWheelFormats: next });
                                    }}
                                    className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-[6px] text-[12px] font-medium ot-mono border ot-btn ${
                                      !hidden
                                        ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)] text-[var(--ot-accent-text)]"
                                        : "border-[var(--ot-control-border)] bg-[var(--ot-surface-low)] text-[var(--ot-ink-subtle)] opacity-65"
                                    }`}
                                  >
                                    {!hidden && <Check size={12} strokeWidth={2.5} />}
                                    <span>{m.displayName}</span>
                                  </button>
                                );
                              })}
                          </div>
                        )}

                        {wheelCustomTab === "tools" && (
                          <div className="flex flex-wrap gap-1.5">
                            {Object.values(TOOLS_META).map((t) => {
                              const hidden = (settings.hiddenWheelTools ?? []).includes(t.id);
                              return (
                                <button
                                  key={t.id}
                                  type="button"
                                  onClick={() => {
                                    const cur = settings.hiddenWheelTools ?? [];
                                    const next = hidden
                                      ? cur.filter((x) => x !== t.id)
                                      : [...cur, t.id];
                                    updateSettings({ hiddenWheelTools: next });
                                  }}
                                  className={`inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-[6px] text-[12px] font-medium border ot-btn ${
                                    !hidden
                                      ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)] text-[var(--ot-accent-text)]"
                                      : "border-[var(--ot-control-border)] bg-[var(--ot-surface-low)] text-[var(--ot-ink-subtle)] opacity-65"
                                  }`}
                                >
                                  {!hidden && <Check size={12} strokeWidth={2.5} />}
                                  <span>{t.title}</span>
                                </button>
                              );
                            })}
                          </div>
                        )}

                        {wheelCustomTab === "actions" && (
                          <div className="flex flex-wrap gap-1.5">
                            {FILE_ACTIONS.map((a) => {
                              const hidden = (settings.hiddenWheelActions ?? []).includes(a.id);
                              return (
                                <button
                                  key={a.id}
                                  type="button"
                                  onClick={() => {
                                    const cur = settings.hiddenWheelActions ?? [];
                                    const next = hidden
                                      ? cur.filter((x) => x !== a.id)
                                      : [...cur, a.id];
                                    updateSettings({ hiddenWheelActions: next });
                                  }}
                                  className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-[6px] text-[12.5px] font-medium border ot-btn ${
                                    !hidden
                                      ? "border-[var(--ot-accent)] bg-[var(--ot-accent-soft)] text-[var(--ot-accent-text)]"
                                      : "border-[var(--ot-control-border)] bg-[var(--ot-surface-low)] text-[var(--ot-ink-subtle)] opacity-65"
                                  }`}
                                >
                                  {!hidden && <Check size={12} strokeWidth={2.5} />}
                                  <span>{a.label}</span>
                                </button>
                              );
                            })}
                          </div>
                        )}
                      </section>
                    </div>
                  </>
                )}

                {tab === "conversion" && (
                  <>
                    <div className="flex flex-col gap-2">
                      <h2 className="text-[13px] font-semibold text-[var(--ot-ink)] px-0.5">
                        Image encoding &amp; compression
                      </h2>
                      <section className="ot-card divide-y divide-[var(--ot-border-subtle)]">
                        <div className="px-4 py-3.5 flex flex-wrap items-center gap-4">
                          <span className="text-[var(--ot-ink-muted)] shrink-0 flex items-center justify-center w-5 h-5">
                            <SlidersHorizontal size={17} strokeWidth={1.75} />
                          </span>
                          <label htmlFor="jpeg-quality" className="text-[13.5px] font-medium shrink-0">
                            JPEG / HEIC / WebP quality
                          </label>
                          <input
                            id="jpeg-quality"
                            type="range"
                            min={0.3}
                            max={1.0}
                            step={0.01}
                            value={settings.jpegQuality}
                            onChange={(e) => updateSettings({ jpegQuality: parseFloat(e.target.value) })}
                            style={{
                              background: `linear-gradient(to right, var(--ot-accent) ${Math.round(
                                ((settings.jpegQuality - 0.3) / 0.7) * 100
                              )}%, var(--ot-surface-high) ${Math.round(
                                ((settings.jpegQuality - 0.3) / 0.7) * 100
                              )}%)`,
                            }}
                            className="ot-range flex-1 min-w-[140px]"
                          />
                          <span className="w-12 text-right text-[13px] ot-mono font-semibold shrink-0">
                            {Math.round(settings.jpegQuality * 100)}%
                          </span>
                        </div>

                        <SettingRow
                          icon={<Gauge size={17} strokeWidth={1.75} />}
                          title="Compression profile"
                          description={
                            settings.compressionPreset === "balanced"
                              ? "Balanced keeps crisp detail while trimming file size noticeably."
                              : "Strong prioritizes smallest output size with subtle visual trade-offs."
                          }
                        >
                          <SegmentedControl
                            value={settings.compressionPreset}
                            options={[
                              ["balanced", "Balanced"],
                              ["strong", "Strong"],
                            ]}
                            onChange={(compressionPreset) => updateSettings({ compressionPreset })}
                          />
                        </SettingRow>

                        <SettingRow
                          icon={<Maximize2 size={17} strokeWidth={1.75} />}
                          title="Resize long edge to"
                          description="Constrain maximum edge resolution during compression (0 = keep original)."
                          htmlFor="resize-edge"
                        >
                          <div className="flex items-center gap-2">
                            <input
                              id="resize-edge"
                              type="number"
                              min={0}
                              max={16384}
                              value={settings.compressionResizeLongEdge}
                              onChange={(e) =>
                                updateSettings({
                                  compressionResizeLongEdge: Math.max(0, parseInt(e.target.value || "0", 10)),
                                })
                              }
                              className="w-24 px-2.5 py-1 rounded-[6px] text-[12.5px] text-right ot-mono border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-input"
                            />
                            <span className="text-[11.5px] ot-mono text-[var(--ot-ink-muted)]">px</span>
                          </div>
                        </SettingRow>
                      </section>
                    </div>

                    <div className="flex flex-col gap-2">
                      <h2 className="text-[13px] font-semibold text-[var(--ot-ink)] px-0.5">
                        Metadata &amp; PDF defaults
                      </h2>
                      <section className="ot-card divide-y divide-[var(--ot-border-subtle)]">
                        <SettingRow
                          icon={<Shield size={17} strokeWidth={1.75} />}
                          title="Preserve EXIF & GPS metadata"
                          description="Keep camera, date, and location tags when converting or compressing images."
                          htmlFor={preserveMetaSwitchId}
                        >
                          <SwitchToggle
                            id={preserveMetaSwitchId}
                            checked={settings.preserveMetadata ?? false}
                            label="Preserve EXIF and GPS metadata"
                            onChange={(checked) => updateSettings({ preserveMetadata: checked })}
                          />
                        </SettingRow>

                        <SettingRow
                          icon={<Save size={17} strokeWidth={1.75} />}
                          title="PDF compression preset"
                          description="Target DPI used by Compress PDF."
                          htmlFor={pdfDpiId}
                        >
                          <CustomSelect
                            id={pdfDpiId}
                            value={String(settings.pdfCompressionDpi ?? 150)}
                            ariaLabel="PDF compression preset"
                            options={[
                              { value: "72", label: "Screen (72 dpi)" },
                              { value: "150", label: "Balanced (150 dpi)" },
                              { value: "300", label: "Print (300 dpi)" },
                            ]}
                            onChange={(val) =>
                              updateSettings({
                                pdfCompressionDpi: parseInt(val, 10) || 150,
                              })
                            }
                          />
                        </SettingRow>
                      </section>
                    </div>

                    <div className="flex flex-col gap-2">
                      <h2 className="text-[13px] font-semibold text-[var(--ot-ink)] px-0.5">
                        FFmpeg engine (Video &amp; Audio)
                      </h2>
                      <section className="ot-card divide-y divide-[var(--ot-border-subtle)]">
                        <div className="p-4 flex flex-col gap-3">
                          <div className="flex flex-wrap items-center gap-2.5">
                            <Terminal size={17} strokeWidth={1.75} className="text-[var(--ot-ink-muted)] shrink-0 mr-1" />
                            <input
                              type="text"
                              aria-label="FFmpeg binary path"
                              spellCheck={false}
                              placeholder="Auto-detect (PATH, AppData, or custom)"
                              value={settings.ffmpegPath}
                              onChange={(e) => updateSettings({ ffmpegPath: e.target.value })}
                              className="flex-1 min-w-[180px] px-3 py-2 rounded-[6px] text-[12.5px] ot-mono border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-input"
                            />
                            <button
                              type="button"
                              onClick={chooseFfmpeg}
                              className="px-3.5 py-2 rounded-[6px] text-[13px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary"
                            >
                              Choose…
                            </button>
                            <button
                              type="button"
                              disabled={downloadingFfmpeg}
                              onClick={downloadFfmpeg}
                              className="flex items-center gap-1.5 px-4 py-2 rounded-[6px] text-[13px] font-semibold bg-[var(--ot-accent)] text-[var(--ot-on-accent)] ot-btn ot-btn-accent disabled:opacity-50"
                            >
                              <Download size={14} />
                              {downloadingFfmpeg
                                ? ffmpegDlStatus
                                  ? `Installing… ${Math.round(ffmpegDlStatus.progress * 100)}%`
                                  : "Installing…"
                                : "Download & Install FFmpeg"}
                            </button>
                          </div>

                          {downloadingFfmpeg && ffmpegDlStatus && (
                            <div className="md:pl-8 flex flex-col gap-1">
                              <div className="h-1.5 w-full rounded-full bg-[var(--ot-surface-high)] overflow-hidden">
                                <div
                                  className="h-full bg-[var(--ot-accent)] transition-all duration-150"
                                  style={{ width: `${Math.round(ffmpegDlStatus.progress * 100)}%` }}
                                />
                              </div>
                              <span className="text-[11px] ot-mono text-[var(--ot-ink-muted)]">{ffmpegDlStatus.message}</span>
                            </div>
                          )}
                          {ffmpegDlError && (
                            <div className="md:pl-8 text-[11.5px] text-[var(--ot-error)]">{ffmpegDlError}</div>
                          )}

                          {ffmpegHealth && (
                            <div className="md:ml-8 rounded-[6px] border border-[var(--ot-border-subtle)] bg-[var(--ot-surface-low)] px-3.5 py-2.5 flex items-start gap-2.5 text-[12px]">
                              {ffmpegHealth.status === "ready" ? (
                                <CheckCircle2 size={15} className="text-[var(--ot-success)] shrink-0 mt-0.5" />
                              ) : ffmpegHealth.status === "broken" ? (
                                <XCircle size={15} className="text-[var(--ot-error)] shrink-0 mt-0.5" />
                              ) : (
                                <AlertTriangle size={15} className="text-amber-500 shrink-0 mt-0.5" />
                              )}
                              <div className="min-w-0 flex-1">
                                <div className="font-semibold text-[var(--ot-ink)]">
                                  {ffmpegHealth.status === "ready"
                                    ? `FFmpeg Ready · ${ffmpegHealth.version?.split("-")[0] ?? ""}`
                                    : ffmpegHealth.status === "broken"
                                      ? "FFmpeg Binary Error"
                                      : "FFmpeg Not Found"}
                                </div>
                                <div className="text-[11px] ot-mono text-[var(--ot-ink-muted)] break-all mt-0.5">
                                  {ffmpegHealth.status === "ready"
                                    ? `${ffmpegHealth.path} (${ffmpegHealth.encoders.length} encoders)`
                                    : ffmpegHealth.status === "broken"
                                      ? `${ffmpegHealth.path}: ${ffmpegHealth.reason}`
                                      : "Click Download FFmpeg or choose an existing ffmpeg.exe."}
                                </div>
                              </div>
                            </div>
                          )}
                        </div>

                        <SettingRow
                          icon={<Cpu size={17} strokeWidth={1.75} />}
                          title="Hardware acceleration"
                          description="Use GPU video encoding when supported by your graphics driver."
                          htmlFor={hwAccelId}
                        >
                          <CustomSelect
                            id={hwAccelId}
                            value={settings.hwAccel ?? "auto"}
                            ariaLabel="Hardware acceleration"
                            options={[
                              { value: "auto", label: "Auto (NVENC / QuickSync)" },
                              { value: "nvenc", label: "NVIDIA NVENC" },
                              { value: "qsv", label: "Intel QuickSync" },
                              { value: "amf", label: "AMD AMF" },
                              { value: "cpu", label: "CPU only (x264)" },
                            ]}
                            onChange={(val) =>
                              updateSettings({
                                hwAccel: val as AppSettings["hwAccel"],
                              })
                            }
                          />
                        </SettingRow>
                      </section>
                    </div>
                  </>
                )}

                {tab === "about" && (
                  <>
                    {/* Hero Card matching update.png */}
                    <div className="flex flex-col sm:flex-row sm:items-center gap-4">
                      <BrandHeroTile />
                      <div className="flex flex-col gap-1 min-w-0">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="text-[15px] font-semibold tracking-tight text-[var(--ot-ink)]">
                            PowerWheel for Windows
                          </span>
                          <span className="px-2 py-0.5 rounded-[5px] text-[11px] ot-mono bg-[var(--ot-surface-low)] border border-[var(--ot-control-border)] text-[var(--ot-ink)]">
                            v{installedVersion}
                          </span>
                          <span className="px-2 py-0.5 rounded-[5px] text-[11px] bg-[var(--ot-surface-low)] border border-[var(--ot-control-border)] text-[var(--ot-ink-muted)]">
                            Windows 11 x64
                          </span>
                        </div>
                        <p className="text-[12.5px] text-[var(--ot-ink-muted)] leading-snug">
                          100% local file conversion, Explorer drag wheels, and 30 built-in media &amp; PDF editors.
                        </p>
                        <div className="flex flex-wrap items-center gap-x-4 gap-y-1 pt-0.5 text-[12px] font-medium text-[var(--ot-accent-text)]">
                          <button type="button" onClick={() => openUrl(DOCS_URL)} className="hover:underline">
                            Documentation
                          </button>
                          <button type="button" onClick={() => openUrl(REPO_URL)} className="hover:underline">
                            GitHub repository
                          </button>
                          <button
                            type="button"
                            onClick={() => {
                              setFbCategory("bug");
                              setActiveModal("feedback");
                            }}
                            className="hover:underline"
                          >
                            Report a bug
                          </button>
                        </div>
                      </div>
                    </div>

                    {/* Updates */}
                    <div className="flex flex-col gap-2">
                      <h2 className="text-[13px] font-semibold text-[var(--ot-ink)] px-0.5">
                        Updates
                      </h2>
                      <section className="ot-card divide-y divide-[var(--ot-border-subtle)]">
                        <div className="px-4 py-3 flex flex-wrap items-center justify-between gap-4">
                          <div className="flex items-center gap-3.5 min-w-0 flex-1">
                            <span className="shrink-0 flex items-center justify-center w-5 h-5">
                              {checkingUpdates ? (
                                <RefreshCw size={17} strokeWidth={1.85} className="animate-spin text-[var(--ot-accent)]" />
                              ) : updateInfo?.updateAvailable ? (
                                <Download size={17} strokeWidth={1.85} className="text-[var(--ot-accent)]" />
                              ) : updateInfo?.error ? (
                                <AlertTriangle size={17} strokeWidth={1.85} className="text-amber-500" />
                              ) : (
                                <CheckCircle2 size={17} strokeWidth={1.85} className="text-emerald-500" />
                              )}
                            </span>
                            <div className="min-w-0 flex-1">
                              <div className="flex flex-wrap items-center gap-2">
                                <span className="text-[13px] font-medium text-[var(--ot-ink)]">
                                  {checkingUpdates
                                    ? "Checking for updates…"
                                    : updateInfo?.updateAvailable
                                      ? `Update ${updateInfo.latestVersion} available`
                                      : updateInfo?.error
                                        ? "Couldn't check for updates"
                                        : "You're up to date"}
                                </span>
                                <span className="px-2 py-0.5 rounded-[5px] text-[10.5px] font-medium uppercase tracking-wider bg-[var(--ot-surface-low)] border border-[var(--ot-control-border)] text-[var(--ot-ink-muted)]">
                                  {installedVersion.includes("-") ? "Beta" : "Stable"}
                                </span>
                                {updateInfo?.updateAvailable && updateInfo.assetSize && (
                                  <span className="text-[11.5px] ot-mono text-[var(--ot-ink-muted)]">
                                    {`${(updateInfo.assetSize / (1024 * 1024)).toFixed(1)} MB`}
                                  </span>
                                )}
                              </div>
                              <div className="text-[11.5px] text-[var(--ot-ink-muted)] mt-0.5 flex flex-wrap items-center gap-2">
                                <span>
                                  {updateInfo?.error
                                    ? updateInfo.error
                                    : updateInfo?.checkedAtMs
                                      ? `Last checked at ${new Date(updateInfo.checkedAtMs).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}`
                                      : "Not checked yet"}
                                </span>
                              </div>
                            </div>
                          </div>

                          <div className="flex flex-wrap items-center gap-2 shrink-0">
                            {updateInfo?.updateAvailable && updateInfo.downloadUrl && updateInfo.assetName ? (
                              <>
                                <button
                                  type="button"
                                  disabled={installingUpdate}
                                  onClick={handleInstallUpdate}
                                  className="flex items-center gap-1.5 px-4 py-2 rounded-[6px] text-[13px] font-semibold bg-[var(--ot-accent)] text-[var(--ot-on-accent)] ot-btn ot-btn-accent disabled:opacity-50"
                                >
                                  <Download size={14} />
                                  {installingUpdate ? "Updating…" : `Install ${updateInfo.latestVersion}`}
                                </button>
                                <button
                                  type="button"
                                  disabled={checkingUpdates || installingUpdate}
                                  onClick={handleCheckUpdates}
                                  className="px-3.5 py-2 rounded-[6px] text-[13px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary disabled:opacity-50"
                                >
                                  Check again
                                </button>
                              </>
                            ) : (
                              <button
                                type="button"
                                disabled={checkingUpdates || installingUpdate}
                                onClick={handleCheckUpdates}
                                className="px-4 py-2 rounded-[6px] text-[13px] font-semibold bg-[var(--ot-accent)] text-[var(--ot-on-accent)] ot-btn ot-btn-accent disabled:opacity-50"
                              >
                                {checkingUpdates ? "Checking…" : "Check for updates"}
                              </button>
                            )}
                          </div>
                        </div>

                        {updateInfo?.updateAvailable && updateInfo.releaseNotes && (
                          <div className="px-4 py-3 bg-[var(--ot-surface-low)]/60 flex flex-col gap-1.5">
                            <div className="flex items-center justify-between gap-2">
                              <span className="text-[11.5px] font-semibold text-[var(--ot-ink)]">
                                Release notes · {updateInfo.latestVersion}
                              </span>
                              <button
                                type="button"
                                onClick={() => setActiveModal("changelog")}
                                className="text-[11.5px] font-medium text-[var(--ot-accent-text)] hover:underline"
                              >
                                Full notes
                              </button>
                            </div>
                            <div className="text-[12px] text-[var(--ot-ink-muted)] whitespace-pre-line line-clamp-4 leading-relaxed">
                              {updateInfo.releaseNotes}
                            </div>
                          </div>
                        )}

                        {(installingUpdate && updateDlStatus) || updateDlError ? (
                          <div className="px-4 py-2.5 flex flex-col gap-1 bg-[var(--ot-surface-low)]/50">
                            {installingUpdate && updateDlStatus && (
                              <>
                                <div className="h-1.5 w-full rounded-full bg-[var(--ot-surface-high)] overflow-hidden">
                                  <div
                                    className="h-full bg-[var(--ot-accent)] transition-all duration-150"
                                    style={{ width: `${Math.round(updateDlStatus.progress * 100)}%` }}
                                  />
                                </div>
                                <span className="text-[11px] ot-mono text-[var(--ot-ink-muted)]">
                                  {updateDlStatus.message}
                                </span>
                              </>
                            )}
                            {updateDlError && (
                              <div className="text-[11.5px] text-[var(--ot-error)]">{updateDlError}</div>
                            )}
                          </div>
                        ) : null}

                        <SettingRow
                          icon={<Package size={17} strokeWidth={1.75} />}
                          title="Update channel"
                          description="Choose whether to receive stable releases or early beta builds."
                          htmlFor={updateChannelId}
                        >
                          <CustomSelect
                            id={updateChannelId}
                            value={settings.updateChannel ?? "stable"}
                            ariaLabel="Update channel"
                            options={[
                              { value: "stable", label: "Stable" },
                              { value: "beta", label: "Beta" },
                            ]}
                            onChange={(val) =>
                              updateSettings({
                                updateChannel: val as AppSettings["updateChannel"],
                              })
                            }
                          />
                        </SettingRow>

                        <SettingRow
                          icon={<RefreshCw size={17} strokeWidth={1.75} />}
                          title="Check for updates automatically"
                          description="Check GitHub Releases on startup and notify when a new version is published."
                          htmlFor={aboutAutoUpdateSwitchId}
                        >
                          <SwitchToggle
                            id={aboutAutoUpdateSwitchId}
                            checked={settings.autoCheckUpdates}
                            label="Check for updates automatically"
                            onChange={(checked) => updateSettings({ autoCheckUpdates: checked })}
                          />
                        </SettingRow>

                        <SettingRow
                          icon={<FileText size={17} strokeWidth={1.75} />}
                          title={`Release notes · ${updateInfo?.latestVersion ?? `v${installedVersion}`}`}
                          description={
                            updateInfo?.releaseNotes
                              ? "Synced with GitHub Releases · Click to read full detailed release notes."
                              : `Explorer ${formatDragBinding(hotkeys.convert)} drag wheel, 26 media & PDF editors${
                                  ffmpegHealth?.status === "ready" && ffmpegHealth.version
                                    ? `, FFmpeg ${ffmpegHealth.version.split("-")[0]} engine`
                                    : ""
                                }.`
                          }
                        >
                          <button
                            type="button"
                            onClick={() => setActiveModal("changelog")}
                            className="px-3.5 py-2 rounded-[6px] text-[13px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary"
                          >
                            View changelog
                          </button>
                        </SettingRow>
                      </section>
                    </div>

                    {/* Runtime & engine */}
                    <div className="flex flex-col gap-2">
                      <h2 className="text-[13px] font-semibold text-[var(--ot-ink)] px-0.5">
                        Runtime &amp; engine
                      </h2>
                      <section className="ot-card divide-y divide-[var(--ot-border-subtle)]">
                        <SettingRow
                          icon={<Cpu size={17} strokeWidth={1.75} />}
                          title="FFmpeg local engine"
                          description={
                            downloadingFfmpeg && ffmpegDlStatus
                              ? ffmpegDlStatus.message
                              : ffmpegDlError
                                ? ffmpegDlError
                                : ffmpegHealth?.status === "ready"
                                  ? `Static local binary · Zero cloud uploads (${ffmpegHealth.encoders.length} encoders)`
                                  : "Required for video & audio tools — one-click local install"
                          }
                        >
                          {ffmpegHealth?.status === "ready" && ffmpegHealth.version ? (
                            <span className="text-[12px] ot-mono text-[var(--ot-ink-muted)]">
                              {ffmpegHealth.version.split("-")[0]}-x64
                            </span>
                          ) : (
                            <div className="flex items-center gap-2">
                              <button
                                type="button"
                                onClick={() => setTab("conversion")}
                                className="px-2.5 py-1.5 rounded-[6px] text-[12px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary"
                              >
                                Browse…
                              </button>
                              <button
                                type="button"
                                disabled={downloadingFfmpeg}
                                onClick={downloadFfmpeg}
                                className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-[6px] text-[12.5px] font-semibold bg-[var(--ot-accent)] text-[var(--ot-on-accent)] ot-btn ot-btn-accent disabled:opacity-50"
                              >
                                <Download size={13} />
                                {downloadingFfmpeg
                                  ? ffmpegDlStatus
                                    ? `${Math.round(ffmpegDlStatus.progress * 100)}%`
                                    : "Installing…"
                                  : "Download & Install"}
                              </button>
                            </div>
                          )}
                        </SettingRow>

                        <SettingRow
                          icon={<Layers size={17} strokeWidth={1.75} />}
                          title="Windows Shell integration"
                          description="Explorer & Desktop drag-hook listener"
                        >
                          <span
                            className={`text-[12px] font-medium ${
                              settings.enableDragWheels
                                ? "text-emerald-500"
                                : "text-[var(--ot-ink-muted)]"
                            }`}
                          >
                            {settings.enableDragWheels ? "Active" : "Paused"}
                          </span>
                        </SettingRow>

                        <SettingRow
                          icon={<Folder size={17} strokeWidth={1.75} />}
                          title="App data & logs"
                          description="%TEMP%\Wheel-Diagnostics"
                        >
                          <button
                            type="button"
                            onClick={() => invoke("open_logs_folder")}
                            className="px-3.5 py-2 rounded-[6px] text-[13px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary"
                          >
                            Open folder
                          </button>
                        </SettingRow>
                      </section>
                    </div>

                    {/* Privacy & License */}
                    <div className="flex flex-col gap-2">
                      <h2 className="text-[13px] font-semibold text-[var(--ot-ink)] px-0.5">
                        Privacy &amp; License
                      </h2>
                      <section className="ot-card divide-y divide-[var(--ot-border-subtle)]">
                        <SettingRow
                          icon={<Shield size={17} strokeWidth={1.75} />}
                          title="Privacy Policy"
                          description="100% local processing. Zero file uploads, zero telemetry, and zero tracking."
                        >
                          <button
                            type="button"
                            onClick={() => setActiveModal("privacy")}
                            className="px-3.5 py-2 rounded-[6px] text-[13px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary"
                          >
                            View policy
                          </button>
                        </SettingRow>

                        <SettingRow
                          icon={<Scale size={17} strokeWidth={1.75} />}
                          title="Open-source license"
                          description="GNU GPL-3.0-only · Wheel for Windows. Includes FFmpeg & Mozilla PDF.js notices."
                        >
                          <button
                            type="button"
                            onClick={() => setActiveModal("licenses")}
                            className="px-3.5 py-2 rounded-[6px] text-[13px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary"
                          >
                            View license
                          </button>
                        </SettingRow>
                      </section>
                    </div>

                    {/* Footer Attribution */}
                    <div className="pt-4 pb-2 flex items-center justify-center select-none">
                      <span className="inline-flex items-center gap-2.5 text-[20px] sm:text-[22px] font-bold tracking-[0.04em] uppercase text-[var(--ot-ink-subtle)]/80">
                        <span>MADE WITH</span>
                        <svg
                          width="22"
                          height="20"
                          viewBox="0 0 24 22"
                          aria-label="love"
                          className="shrink-0 drop-shadow-[0_2px_6px_rgba(244,63,94,0.35)]"
                        >
                          <defs>
                            <linearGradient id="kartikey-heart-grad" x1="0" y1="0" x2="1" y2="1">
                              <stop offset="0%" stopColor="#ff6b9d" />
                              <stop offset="100%" stopColor="#ec2c73" />
                            </linearGradient>
                          </defs>
                          <path
                            d="M12 20.6C12 20.6 2 14.1 2 7.2C2 3.9 4.6 1.4 7.7 1.4C9.6 1.4 11.2 2.4 12 3.8C12.8 2.4 14.4 1.4 16.3 1.4C19.4 1.4 22 3.9 22 7.2C22 14.1 12 20.6 12 20.6Z"
                            fill="url(#kartikey-heart-grad)"
                          />
                        </svg>
                        <span>BY KARTIKEY</span>
                      </span>
                    </div>
                  </>
                )}
              </>
            )}
          </div>
        </main>
      </div>

      {/* Footer Quick Modal (Welcome to Wheel / What's new) */}
      {activeModal && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/50 backdrop-blur-[2px]"
          onClick={() => setActiveModal(null)}
        >
          <div
            role="dialog"
            aria-modal="true"
            aria-labelledby="modal-title"
            onClick={(e) => e.stopPropagation()}
            className="ot-card ot-modal-enter w-full max-w-[520px] p-5 flex flex-col gap-4 bg-[var(--ot-card)] border border-[var(--ot-card-border)] shadow-2xl"
          >
            <div className="flex items-start justify-between gap-3">
              <div className="flex items-center gap-3">
                <BrandLogo size={34} />
                <div>
                  <h2 id="modal-title" className="text-[16px] font-semibold leading-tight">
                    {activeModal === "welcome"
                      ? "Welcome to Wheel"
                      : activeModal === "privacy"
                        ? "Privacy Policy"
                        : activeModal === "licenses"
                          ? "Open-source license"
                          : activeModal === "changelog"
                            ? `Changelog · ${updateInfo?.latestVersion ?? `v${installedVersion}`}`
                            : activeModal === "feedback"
                              ? "Send Feedback"
                              : "What's new in Wheel"}
                  </h2>
                  <p className="text-[11.5px] text-[var(--ot-ink-muted)] mt-0.5">
                    {activeModal === "welcome"
                      ? "Fast local conversions & 26 media tools right from Explorer."
                      : activeModal === "privacy"
                        ? "Your files stay on your PC — always."
                        : activeModal === "licenses"
                          ? "GNU GPL-3.0-only & third-party component notices"
                          : activeModal === "changelog"
                            ? "Synced with GitHub Releases · ReturnKartikey/PowerWheel"
                            : activeModal === "feedback"
                              ? "Share ideas, bug reports, or questions directly with Kartikey"
                              : "Key highlights in this release"}
                  </p>
                </div>
              </div>
              <button
                type="button"
                aria-label="Close dialog"
                onClick={() => setActiveModal(null)}
                className="p-1 rounded-[5px] text-[var(--ot-ink-muted)] hover:text-[var(--ot-ink)] ot-row-hover"
              >
                <X size={15} />
              </button>
            </div>

            {activeModal === "welcome" ? (
              <div className="flex flex-col gap-2.5 text-[12.5px] text-[var(--ot-ink-muted)]">
                <div className="p-3 rounded-[7px] border border-[var(--ot-border-subtle)] bg-[var(--ot-surface-low)] flex items-center justify-between gap-3">
                  <span className="text-[var(--ot-ink)] font-medium">Drag &amp; Convert Wheel</span>
                  <kbd className="px-2 py-0.5 rounded border border-[var(--ot-control-border)] bg-[var(--ot-card)] text-[11px] ot-mono text-[var(--ot-ink)]">
                    {formatDragBinding(hotkeys.convert)}
                  </kbd>
                </div>
                <div className="p-3 rounded-[7px] border border-[var(--ot-border-subtle)] bg-[var(--ot-surface-low)] flex items-center justify-between gap-3">
                  <span className="text-[var(--ot-ink)] font-medium">26 Editors &amp; Media Tools</span>
                  <kbd className="px-2 py-0.5 rounded border border-[var(--ot-control-border)] bg-[var(--ot-card)] text-[11px] ot-mono text-[var(--ot-ink)]">
                    {formatDragBinding(hotkeys.tools)}
                  </kbd>
                </div>
                <div className="p-3 rounded-[7px] border border-[var(--ot-border-subtle)] bg-[var(--ot-surface-low)] flex items-center justify-between gap-3">
                  <span className="text-[var(--ot-ink)] font-medium">File Actions Wheel</span>
                  <kbd className="px-2 py-0.5 rounded border border-[var(--ot-control-border)] bg-[var(--ot-card)] text-[11px] ot-mono text-[var(--ot-ink)]">
                    {formatDragBinding(hotkeys.actions)}
                  </kbd>
                </div>
                <p className="text-[11.5px] leading-relaxed pt-1">
                  Start dragging any file(s) in Windows Explorer or on your Desktop, then hold your
                  assigned shortcut to pop open a radial wheel around the cursor.
                </p>
              </div>
            ) : activeModal === "privacy" ? (
              <div className="flex flex-col gap-2.5 text-[12.5px] text-[var(--ot-ink-muted)] leading-relaxed">
                <div className="p-3 rounded-[7px] border border-[var(--ot-border-subtle)] bg-[var(--ot-surface-low)]">
                  <div className="font-medium text-[var(--ot-ink)]">100% Local Processing</div>
                  <div>
                    All file conversions, PDF edits, audio/video jobs, and metadata inspections run locally on your Windows device. Files never leave your computer.
                  </div>
                </div>
                <div className="p-3 rounded-[7px] border border-[var(--ot-border-subtle)] bg-[var(--ot-surface-low)]">
                  <div className="font-medium text-[var(--ot-ink)]">Zero Telemetry or Tracking</div>
                  <div>
                    Wheel collects no analytics, usage metrics, crash uploads, or personal identifiers. Settings live strictly in <span className="ot-mono text-[var(--ot-ink)]">%APPDATA%\Wheel</span>.
                  </div>
                </div>
                <div className="p-3 rounded-[7px] border border-[var(--ot-border-subtle)] bg-[var(--ot-surface-low)]">
                  <div className="font-medium text-[var(--ot-ink)]">Optional Network Requests</div>
                  <div>
                    Network access is only used when checking GitHub Releases for updates or downloading the optional local FFmpeg engine.
                  </div>
                </div>
              </div>
            ) : activeModal === "licenses" ? (
              <div className="flex flex-col gap-2 text-[12px] text-[var(--ot-ink-muted)] leading-relaxed">
                <div className="p-3 rounded-[7px] border border-[var(--ot-border-subtle)] bg-[var(--ot-surface-low)]">
                  <div className="font-medium text-[var(--ot-ink)]">Wheel for Windows</div>
                  <div>Released under the GNU General Public License v3.0 only (GPL-3.0-only).</div>
                </div>
                <div className="p-3 rounded-[7px] border border-[var(--ot-border-subtle)] bg-[var(--ot-surface-low)]">
                  <div className="font-medium text-[var(--ot-ink)]">Core Engines &amp; Frameworks</div>
                  <div>
                    Tauri v2 (Apache-2.0 / MIT), Rust ecosystem crates, FFmpeg static binary (LGPL/GPL), Mozilla PDF.js 6.5.438 (Apache-2.0), Lucide Icons (ISC).
                  </div>
                </div>
              </div>
            ) : activeModal === "changelog" ? (
              <div className="flex flex-col gap-2.5 text-[12.5px] text-[var(--ot-ink-muted)] leading-relaxed">
                {updateInfo?.releaseNotes ? (
                  <div className="p-3.5 rounded-[7px] border border-[var(--ot-border-subtle)] bg-[var(--ot-surface-low)] text-[12.5px] text-[var(--ot-ink-muted)] max-h-[300px] overflow-y-auto leading-relaxed space-y-2">
                    {updateInfo.releaseNotes.split(/\r?\n/).map((rawLine, idx) => {
                      const line = rawLine.trim();
                      if (!line) return null;
                      const renderInline = (txt: string) =>
                        txt.split(/(\*\*[^*]+\*\*|`[^`]+`)/g).map((part, pIdx) => {
                          if (part.startsWith("**") && part.endsWith("**")) {
                            return (
                              <strong key={pIdx} className="font-semibold text-[var(--ot-ink)]">
                                {part.slice(2, -2)}
                              </strong>
                            );
                          }
                          if (part.startsWith("`") && part.endsWith("`")) {
                            return (
                              <code
                                key={pIdx}
                                className="px-1 py-0.5 rounded bg-[var(--ot-card)] border border-[var(--ot-border-subtle)] text-[11.5px] text-[var(--ot-ink)]"
                              >
                                {part.slice(1, -1)}
                              </code>
                            );
                          }
                          return <span key={pIdx}>{part}</span>;
                        });
                      if (/^#{1,4}\s+/.test(line)) {
                        return (
                          <div key={idx} className="text-[13.5px] font-semibold text-[var(--ot-ink)] pt-1 first:pt-0">
                            {renderInline(line.replace(/^#{1,4}\s+/, ""))}
                          </div>
                        );
                      }
                      if (/^[-*]\s+/.test(line)) {
                        return (
                          <div key={idx} className="flex items-start gap-2 pl-1">
                            <span className="mt-[7px] w-1.5 h-1.5 rounded-full bg-[var(--ot-accent)] shrink-0" />
                            <span>{renderInline(line.replace(/^[-*]\s+/, ""))}</span>
                          </div>
                        );
                      }
                      return <p key={idx}>{renderInline(line)}</p>;
                    })}
                  </div>
                ) : (
                  <div className="p-3.5 rounded-[7px] border border-[var(--ot-border-subtle)] bg-[var(--ot-surface-low)] space-y-2 max-h-[300px] overflow-y-auto text-[12px]">
                    <div className="font-semibold text-[var(--ot-ink)]">Wheel v{installedVersion} — Release Notes</div>
                    <ul className="list-disc pl-4 space-y-1">
                      <li>Windows Explorer right-click menu and recursive folder drag-and-drop (up to 5,000 files).</li>
                      <li>Liquid Glass radial wheel optimization with custom hover sound toggle.</li>
                      <li>Expanded format support: .7z, .md, .html/.htm, .csv/.tsv/.json, .ico, .epub, .ass, .aac, .m4v, and .ts.</li>
                      <li>Fast single-pass Organize PDF page thumbnails with pointer drag-to-reorder.</li>
                      <li>Seamless in-app Stable &amp; Beta GitHub Releases updater and in-app Feedback composer.</li>
                    </ul>
                  </div>
                )}
              </div>
            ) : activeModal === "feedback" ? (
              <div className="flex flex-col gap-3">
                <div className="inline-flex p-1 rounded-[8px] border border-[var(--ot-control-border)] bg-[var(--ot-surface-low)] self-start">
                  {(
                    [
                      ["suggestion", "Suggestion"],
                      ["bug", "Bug report"],
                      ["question", "Question"],
                    ] as const
                  ).map(([cat, lbl]) => (
                    <button
                      key={cat}
                      type="button"
                      onClick={() => setFbCategory(cat)}
                      className={`px-3 py-1 rounded-[6px] text-[12.5px] font-medium ot-btn ${
                        fbCategory === cat
                          ? "bg-[var(--ot-accent)] text-[var(--ot-on-accent)]"
                          : "text-[var(--ot-ink-muted)] hover:text-[var(--ot-ink)]"
                      }`}
                    >
                      {lbl}
                    </button>
                  ))}
                </div>

                <div className="flex flex-col gap-1">
                  <label htmlFor="fb-subject" className="text-[12px] font-medium text-[var(--ot-ink)]">
                    Subject
                  </label>
                  <input
                    id="fb-subject"
                    type="text"
                    value={fbSubject}
                    onChange={(e) => setFbSubject(e.target.value)}
                    placeholder={
                      fbCategory === "bug"
                        ? "What went wrong?"
                        : fbCategory === "suggestion"
                          ? "What would make Wheel better?"
                          : "How can we help?"
                    }
                    className="w-full px-3 py-2 rounded-[6px] text-[13px] border border-[var(--ot-control-border)] bg-[var(--ot-control)] text-[var(--ot-ink)] ot-input"
                  />
                </div>

                <div className="flex flex-col gap-1">
                  <label htmlFor="fb-message" className="text-[12px] font-medium text-[var(--ot-ink)]">
                    Message
                  </label>
                  <textarea
                    id="fb-message"
                    rows={4}
                    value={fbMessage}
                    onChange={(e) => setFbMessage(e.target.value)}
                    placeholder="Write your feedback or steps to reproduce…"
                    className="w-full px-3 py-2 rounded-[6px] text-[13px] border border-[var(--ot-control-border)] bg-[var(--ot-control)] text-[var(--ot-ink)] ot-input resize-y"
                  />
                </div>

                <label className="inline-flex items-center gap-2 text-[12px] text-[var(--ot-ink-muted)] cursor-pointer select-none">
                  <input
                    type="checkbox"
                    checked={fbIncludeMeta}
                    onChange={(e) => setFbIncludeMeta(e.target.checked)}
                    className="w-4 h-4 accent-[var(--ot-accent)] rounded"
                  />
                  <span>Include debug info (Wheel v{installedVersion}, PC specs, FFmpeg &amp; recent logs)</span>
                </label>
              </div>
            ) : (
              <ul className="list-disc pl-5 space-y-2 text-[13px] text-[var(--ot-ink-muted)] leading-relaxed">
                <li>
                  <span className="text-[var(--ot-ink)] font-medium">Expanded Formats:</span>{" "}
                  Convert .7z archives, Markdown, HTML, CSV, multi-size ICO icons, EPUB, ASS subtitles, and AAC/M4V/TS media locally.
                </li>
                <li>
                  <span className="text-[var(--ot-ink)] font-medium">Custom &amp; Resizable Wheel:</span>{" "}
                  Resize the Explorer wheel (280–560px) and choose which formats, tools, and actions appear.
                </li>
                <li>
                  <span className="text-[var(--ot-ink)] font-medium">Faster Organize PDF:</span>{" "}
                  Instant thumbnail rendering with direct drag-and-drop page reordering and PDF file drops.
                </li>
                <li>
                  <span className="text-[var(--ot-ink)] font-medium">Windows Accent &amp; Auto-Updates:</span>{" "}
                  Optional Windows accent color sync and seamless Stable/Beta GitHub updates.
                </li>
              </ul>
            )}

            <div className="flex flex-wrap items-center justify-end gap-2 pt-1">
              {activeModal === "feedback" ? (
                <>
                  <button
                    type="button"
                    disabled={!fbMessage.trim() && !fbSubject.trim()}
                    onClick={() => {
                      const tag = fbCategory === "bug" ? "[Bug]" : fbCategory === "suggestion" ? "[Feedback]" : "[Question]";
                      const subj = `${tag} ${fbSubject.trim() || "Wheel Feedback"}`;
                      const debugBlock = debugInfoText.trim() || `Wheel v${installedVersion} · Windows x64`;
                      const meta = fbIncludeMeta ? `\n\n---\n${debugBlock}` : "";
                      const fullBody = `${fbMessage.trim()}${meta}`;
                      void navigator.clipboard?.writeText(`${subj}\n\n${fullBody}`);
                      setFbCopied(true);
                      setTimeout(() => setFbCopied(false), 1800);
                    }}
                    className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-[6px] text-[13px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary disabled:opacity-45"
                  >
                    {fbCopied ? <Check size={14} className="text-emerald-500" /> : <Copy size={14} />}
                    {fbCopied ? "Copied" : "Copy"}
                  </button>
                  <button
                    type="button"
                    disabled={!fbMessage.trim() && !fbSubject.trim()}
                    onClick={() => {
                      const tag = fbCategory === "bug" ? "[Bug]" : fbCategory === "suggestion" ? "[Feedback]" : "[Question]";
                      const subj = encodeURIComponent(`${tag} ${fbSubject.trim() || "Wheel Feedback"}`);
                      const debugBlock = (debugInfoText.trim() || `Wheel v${installedVersion} · Windows x64`).slice(0, 1200);
                      const meta = fbIncludeMeta ? `\n\n---\n${debugBlock}` : "";
                      const body = encodeURIComponent(`${fbMessage.trim()}${meta}`);
                      void openUrl(
                        `https://mail.google.com/mail/?view=cm&fs=1&to=${encodeURIComponent(FEEDBACK_EMAIL)}&su=${subj}&body=${body}`
                      );
                    }}
                    className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-[6px] text-[13px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary disabled:opacity-45"
                  >
                    <Mail size={14} /> Send Email
                  </button>
                  <button
                    type="button"
                    disabled={!fbMessage.trim() && !fbSubject.trim()}
                    onClick={() => {
                      const label = fbCategory === "bug" ? "bug" : fbCategory === "suggestion" ? "enhancement" : "question";
                      const title = encodeURIComponent(fbSubject.trim() || "Wheel Feedback");
                      const debugBlock = debugInfoText.trim() || `Wheel v${installedVersion} · Windows x64`;
                      const meta = fbIncludeMeta ? `\n\n---\n\`\`\`\n${debugBlock}\n\`\`\`` : "";
                      const body = encodeURIComponent(`${fbMessage.trim()}${meta}`);
                      void openUrl(`${REPO_URL}/issues/new?title=${title}&body=${body}&labels=${label}`);
                    }}
                    className="inline-flex items-center gap-1.5 px-4 py-2 rounded-[6px] text-[13px] font-semibold bg-[var(--ot-accent)] text-[var(--ot-on-accent)] ot-btn ot-btn-accent disabled:opacity-45"
                  >
                    <Send size={14} /> Open GitHub Issue
                  </button>
                </>
              ) : activeModal === "welcome" ? (
                <button
                  type="button"
                  onClick={() => {
                    setActiveModal(null);
                    invoke("cmd_open_batch", { files: [] });
                  }}
                  className="px-4 py-2 rounded-[6px] text-[13px] font-semibold bg-[var(--ot-accent)] text-[var(--ot-on-accent)] ot-btn ot-btn-accent"
                >
                  Open Batch Drop Window
                </button>
              ) : activeModal === "whats-new" || activeModal === "changelog" ? (
                <button
                  type="button"
                  onClick={() => {
                    setActiveModal(null);
                    setTab("about");
                    handleCheckUpdates();
                  }}
                  className="px-4 py-2 rounded-[6px] text-[13px] font-semibold bg-[var(--ot-accent)] text-[var(--ot-on-accent)] ot-btn ot-btn-accent"
                >
                  Check for Updates
                </button>
              ) : (
                <button
                  type="button"
                  onClick={() => openUrl(REPO_URL)}
                  className="px-4 py-2 rounded-[6px] text-[13px] font-semibold bg-[var(--ot-accent)] text-[var(--ot-on-accent)] ot-btn ot-btn-accent"
                >
                  Open Repository
                </button>
              )}
              {activeModal !== "feedback" && (
                <button
                  type="button"
                  onClick={() => setActiveModal(null)}
                  className="px-4 py-2 rounded-[6px] text-[13px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary"
                >
                  Close
                </button>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

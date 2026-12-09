import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useEffect, useId, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  FolderOpen,
  Info,
  MinusCircle,
  Paintbrush,
  PlusCircle,
  RefreshCw,
  Settings as SettingsIcon,
  ShieldCheck,
  XCircle,
} from "lucide-react";
import type { AppSettings, FFmpegHealth, UpdateCheckResult } from "../types/models";
import { BrandLogo, FileOrbitGraphic, type SettingsTab } from "./BrandArtwork";

const TABS: { id: SettingsTab; title: string; Icon: typeof SettingsIcon }[] = [
  { id: "general", title: "General", Icon: SettingsIcon },
  { id: "appearance", title: "Appearance", Icon: Paintbrush },
  { id: "conversion", title: "Formats", Icon: RefreshCw },
  { id: "about", title: "About", Icon: Info },
];

function SwitchToggle({
  id,
  checked,
  label,
  onChange,
}: {
  id: string;
  checked: boolean;
  label: string;
  onChange: (checked: boolean) => void;
}) {
  return (
    <button
      id={id}
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      onClick={() => onChange(!checked)}
      className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border transition-colors ot-btn ${
        checked
          ? "bg-[var(--ot-accent)] border-[var(--ot-accent)]"
          : "bg-[var(--ot-surface-high)] border-[var(--ot-card-border)]"
      }`}
    >
      <span
        className={`inline-block h-3.5 w-3.5 rounded-full transition-transform duration-150 ${
          checked
            ? "translate-x-[18px] bg-[#181715]"
            : "translate-x-[2px] bg-[var(--ot-ink-muted)]"
        }`}
        style={{ transitionTimingFunction: "cubic-bezier(0.2, 0, 0, 1)" }}
      />
    </button>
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
    <div className="inline-flex p-0.5 rounded-[7px] border border-[var(--ot-control-border)] bg-[var(--ot-surface-low)]">
      {options.map(([val, lbl]) => {
        const active = value === val;
        return (
          <button
            key={val}
            type="button"
            onClick={() => onChange(val)}
            className={`px-3 py-1 rounded-[5px] text-[12px] font-medium ot-btn ${
              active
                ? "bg-[var(--ot-accent)] text-[#181715]"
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

  const revealSwitchId = useId();
  const launchSwitchId = useId();
  const wheelSwitchId = useId();

  useEffect(() => {
    invoke<AppSettings>("get_settings").then((s) => {
      setSettings(s);
      applyThemeAttribute(s.appearanceMode);
      invoke<FFmpegHealth>("check_ffmpeg_health", { configured: s.ffmpegPath })
        .then(setFfmpegHealth)
        .catch(() => {});
    });

    const u1 = listen<AppSettings>("settings:updated", (e) => {
      setSettings(e.payload);
      applyThemeAttribute(e.payload.appearanceMode);
    });
    const u2 = listen<string>("settings:tab", (e) => {
      if (e.payload === "general" || e.payload === "appearance" || e.payload === "conversion" || e.payload === "about") {
        setTab(e.payload);
      }
    });
    const u3 = listen<{ progress: number; message: string }>("ffmpeg:download-progress", (e) => {
      setFfmpegDlStatus(e.payload);
    });
    return () => {
      u1.then((f) => f());
      u2.then((f) => f());
      u3.then((f) => f());
    };
  }, []);

  const updateSettings = (patch: Partial<AppSettings>) => {
    if (!settings) return;
    const next = { ...settings, ...patch };
    setSettings(next);
    applyThemeAttribute(next.appearanceMode);
    invoke("save_settings", { newSettings: next }).catch(() => {});
    if ("ffmpegPath" in patch) {
      invoke<FFmpegHealth>("check_ffmpeg_health", { configured: next.ffmpegPath })
        .then(setFfmpegHealth)
        .catch(() => {});
    }
  };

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

  if (!settings) {
    return (
      <div className="w-full h-full flex items-center justify-center text-sm text-[var(--ot-ink-muted)] bg-[var(--ot-bg)]">
        Loading settings…
      </div>
    );
  }

  const tabDescription =
    tab === "general"
      ? "A few thoughtful defaults. A smoother day."
      : tab === "appearance"
        ? "Make your workspace feel like yours."
        : tab === "conversion"
          ? "Find the balance between detail and size."
          : "Small utility. Open possibilities.";

  const activeTitle = TABS.find((t) => t.id === tab)?.title ?? "Settings";

  return (
    <div className="flex w-full h-full overflow-hidden bg-[var(--ot-bg)] text-[var(--ot-ink)]">
      {/* Persistent Architectural Sidebar */}
      <aside className="w-[220px] shrink-0 flex flex-col justify-between p-4 border-r border-[var(--ot-card-border)] bg-[var(--ot-sidebar)]">
        <div className="flex flex-col gap-5">
          <div className="flex items-center gap-2.5 px-2 pt-1">
            <BrandLogo size={28} />
            <div className="leading-tight">
              <div className="text-[14px] font-semibold tracking-tight">Wheel</div>
              <div className="text-[11px] text-[var(--ot-ink-muted)]">Windows Edition</div>
            </div>
          </div>

          <nav className="flex flex-col gap-1" aria-label="Settings sections">
            {TABS.map(({ id, title, Icon }) => {
              const active = tab === id;
              return (
                <button
                  key={id}
                  type="button"
                  onClick={() => setTab(id)}
                  className={`flex items-center gap-2.5 px-2.5 py-2 rounded-[7px] text-[13px] ot-btn text-left border ${
                    active
                      ? "bg-[var(--ot-card)] border-[var(--ot-card-border)] text-[var(--ot-ink)] font-semibold shadow-[0_1px_2px_rgba(0,0,0,0.04)]"
                      : "border-transparent text-[var(--ot-ink-muted)] font-medium ot-row-hover hover:text-[var(--ot-ink)]"
                  }`}
                  aria-current={active ? "page" : undefined}
                >
                  <span
                    className={`w-1 h-3.5 rounded-full transition-colors ${
                      active ? "bg-[var(--ot-accent)]" : "bg-transparent"
                    }`}
                  />
                  <Icon
                    size={15}
                    strokeWidth={2}
                    className={active ? "text-[var(--ot-accent)]" : "text-[var(--ot-ink-muted)]"}
                  />
                  <span>{title}</span>
                </button>
              );
            })}
          </nav>
        </div>

        <div className="rounded-[8px] border border-[var(--ot-card-border)] bg-[var(--ot-card)] p-3 flex flex-col gap-1">
          <div className="flex items-center gap-1.5 text-[11.5px] font-semibold">
            <ShieldCheck size={13} className="text-[var(--ot-accent)]" />
            <span>On your PC</span>
          </div>
          <p className="text-[11px] text-[var(--ot-ink-muted)] leading-snug">
            All conversions run locally on your machine.
          </p>
          <div className="text-[9.5px] font-semibold tracking-[0.08em] uppercase text-[var(--ot-ink-subtle)] ot-mono pt-1">
            OPEN SOURCE · v1.0.0
          </div>
        </div>
      </aside>

      {/* Main Content */}
      <main className="flex-1 flex flex-col overflow-hidden bg-[var(--ot-bg)]">
        {/* Header */}
        <header className="flex items-center justify-between px-7 pt-5 pb-4 border-b border-[var(--ot-border-subtle)] shrink-0">
          <div className="flex flex-col gap-1">
            <span className="text-[10.5px] font-semibold tracking-[0.12em] uppercase text-[var(--ot-accent-text)] ot-mono">
              PREFERENCES · {activeTitle.toUpperCase()}
            </span>
            <h1 className="text-[24px] font-semibold tracking-tight leading-tight">
              {activeTitle}
            </h1>
            <p className="text-[12.5px] text-[var(--ot-ink-muted)]">{tabDescription}</p>
          </div>
          <FileOrbitGraphic tab={tab} />
        </header>

        {/* Scrollable Tab Body */}
        <div key={tab} className="flex-1 overflow-y-auto px-7 py-5 flex flex-col gap-5 ot-panel-enter">
          {tab === "general" && (
            <>
              <div className="flex flex-col gap-1.5">
                <h2 className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ot-ink-muted)] px-1">
                  Output
                </h2>
                <section className="ot-card divide-y divide-[var(--ot-border-subtle)]">
                  <div className="px-4 py-3 flex items-center justify-between gap-4">
                    <label htmlFor="output-loc" className="text-[13px] font-medium">
                      Save converted files
                    </label>
                    <div className="flex items-center gap-2">
                      <select
                        id="output-loc"
                        value={settings.outputLocation}
                        onChange={(e) =>
                          updateSettings({ outputLocation: e.target.value as AppSettings["outputLocation"] })
                        }
                        className="px-2.5 py-1.5 rounded-[6px] text-[12.5px] border border-[var(--ot-control-border)] bg-[var(--ot-control)] text-[var(--ot-ink)]"
                      >
                        <option value="besideOriginal">Next to the original</option>
                        <option value="downloads">Downloads</option>
                        <option value="desktop">Desktop</option>
                        <option value="custom">Custom folder…</option>
                      </select>
                      {settings.outputLocation === "custom" && (
                        <button
                          type="button"
                          onClick={chooseCustomOutputDir}
                          className="px-2.5 py-1.5 rounded-[6px] text-[12px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary"
                        >
                          Browse…
                        </button>
                      )}
                    </div>
                  </div>
                  {settings.outputLocation === "custom" && settings.customOutputDir && (
                    <div className="px-4 py-2 text-[11px] ot-mono text-[var(--ot-ink-muted)] break-all bg-[var(--ot-surface-low)]">
                      {settings.customOutputDir}
                    </div>
                  )}

                  <div className="px-4 py-3 flex items-center justify-between gap-4">
                    <label htmlFor={revealSwitchId} className="text-[13px] font-medium cursor-pointer">
                      Reveal results in File Explorer
                    </label>
                    <SwitchToggle
                      id={revealSwitchId}
                      checked={settings.revealInExplorer}
                      label="Reveal results in File Explorer"
                      onChange={(checked) => updateSettings({ revealInExplorer: checked })}
                    />
                  </div>
                </section>
              </div>

              <div className="flex flex-col gap-1.5">
                <h2 className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ot-ink-muted)] px-1">
                  Startup & Drag Wheels
                </h2>
                <section className="ot-card divide-y divide-[var(--ot-border-subtle)]">
                  <div className="px-4 py-3 flex items-center justify-between gap-4">
                    <label htmlFor={launchSwitchId} className="cursor-pointer">
                      <div className="text-[13px] font-medium">Start automatically at login</div>
                      <div className="text-[11.5px] text-[var(--ot-ink-muted)]">
                        Keep Wheel ready quietly in the Windows system tray.
                      </div>
                    </label>
                    <SwitchToggle
                      id={launchSwitchId}
                      checked={settings.launchAtLogin}
                      label="Start automatically at login"
                      onChange={(checked) => updateSettings({ launchAtLogin: checked })}
                    />
                  </div>

                  <div className="px-4 py-3 flex items-center justify-between gap-4">
                    <label htmlFor={wheelSwitchId} className="cursor-pointer">
                      <div className="text-[13px] font-medium">Enable Explorer / Desktop drag wheels</div>
                      <div className="text-[11.5px] text-[var(--ot-ink-muted)]">
                        Drag selected files while holding a modifier key to pop open the radial wheel.
                      </div>
                    </label>
                    <SwitchToggle
                      id={wheelSwitchId}
                      checked={settings.enableDragWheels}
                      label="Enable Explorer or Desktop drag wheels"
                      onChange={(checked) => updateSettings({ enableDragWheels: checked })}
                    />
                  </div>
                </section>
              </div>

              <div className="flex flex-col gap-1.5">
                <h2 className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ot-ink-muted)] px-1">
                  Drag Modifiers
                </h2>
                <section className="ot-card divide-y divide-[var(--ot-border-subtle)]">
                  {[
                    ["Conversion wheel", "Shift"],
                    ["Tools wheel (26 editors)", "Alt + Shift / Ctrl + Shift"],
                    ["File actions", "Ctrl + Alt"],
                  ].map(([title, shortcut]) => (
                    <div key={title} className="px-4 py-2.5 flex items-center justify-between text-[13px]">
                      <span>{title}</span>
                      <kbd className="px-2 py-0.5 rounded-[5px] border border-[var(--ot-control-border)] bg-[var(--ot-surface-low)] text-[11px] ot-mono text-[var(--ot-ink)]">
                        {shortcut}
                      </kbd>
                    </div>
                  ))}
                  <div className="px-4 py-2.5 text-[11.5px] text-[var(--ot-ink-muted)] bg-[var(--ot-surface-low)]/50">
                    Hold the modifier while dragging files in File Explorer or on the Desktop. Drop on a segment to run.
                  </div>
                </section>
              </div>

              <div className="flex flex-col gap-1.5">
                <h2 className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ot-ink-muted)] px-1">
                  Excluded Applications
                </h2>
                <section className="ot-card p-4 flex flex-col gap-3">
                  <p className="text-[11.5px] text-[var(--ot-ink-muted)]">
                    Drag shortcuts stay off when a drag starts in these apps (e.g. CorelDRAW, Photoshop).
                  </p>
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
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      onClick={browseExcludedExe}
                      className="flex items-center gap-1.5 px-3 py-1.5 rounded-[6px] text-[12px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary"
                    >
                      <PlusCircle size={13} /> Browse .exe…
                    </button>
                    <button
                      type="button"
                      onClick={openRunningAppsPicker}
                      className="flex items-center gap-1.5 px-3 py-1.5 rounded-[6px] text-[12px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary"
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
            <div className="flex flex-col gap-1.5">
              <h2 className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ot-ink-muted)] px-1">
                Workspace & Floating HUD
              </h2>
              <section className="ot-card divide-y divide-[var(--ot-border-subtle)]">
                <div className="px-4 py-3 flex items-center justify-between gap-4">
                  <span className="text-[13px] font-medium">Theme</span>
                  <SegmentedControl
                    value={settings.appearanceMode}
                    options={[
                      ["system", "System"],
                      ["light", "Light"],
                      ["dark", "Dark"],
                    ]}
                    onChange={(appearanceMode) => updateSettings({ appearanceMode })}
                  />
                </div>

                <div className="px-4 py-3 flex items-center justify-between gap-4">
                  <span className="text-[13px] font-medium">Progress indicator</span>
                  <SegmentedControl
                    value={settings.progressStyle}
                    options={[
                      ["card", "Card"],
                      ["pill", "Notch pill"],
                    ]}
                    onChange={(progressStyle) => updateSettings({ progressStyle })}
                  />
                </div>

                {settings.progressStyle === "pill" && (
                  <div className="px-4 py-3 flex items-center justify-between gap-4">
                    <span className="text-[13px] font-medium">Island surface</span>
                    <SegmentedControl
                      value={settings.notchSurface}
                      options={[
                        ["black", "Pure black"],
                        ["glass", "Glass"],
                      ]}
                      onChange={(notchSurface) => updateSettings({ notchSurface })}
                    />
                  </div>
                )}

                <div className="px-4 py-2.5 text-[11.5px] text-[var(--ot-ink-muted)] bg-[var(--ot-surface-low)]/50">
                  {settings.progressStyle === "card"
                    ? "A compact status card in the top-right corner with file progress and quick actions."
                    : "An animated companion pill at the top center of your screen with file progress and results."}
                </div>
              </section>
            </div>
          )}

          {tab === "conversion" && (
            <>
              <div className="flex flex-col gap-1.5">
                <h2 className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ot-ink-muted)] px-1">
                  Image Encoding & Compression
                </h2>
                <section className="ot-card divide-y divide-[var(--ot-border-subtle)]">
                  <div className="px-4 py-3.5 flex items-center gap-4">
                    <label htmlFor="jpeg-quality" className="text-[13px] font-medium shrink-0">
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
                      className="ot-range flex-1"
                    />
                    <span className="w-12 text-right text-[13px] ot-mono font-semibold">
                      {Math.round(settings.jpegQuality * 100)}%
                    </span>
                  </div>

                  <div className="px-4 py-3 flex items-center justify-between gap-4">
                    <span className="text-[13px] font-medium">Compression profile</span>
                    <SegmentedControl
                      value={settings.compressionPreset}
                      options={[
                        ["balanced", "Balanced"],
                        ["strong", "Strong"],
                      ]}
                      onChange={(compressionPreset) => updateSettings({ compressionPreset })}
                    />
                  </div>

                  <div className="px-4 py-3 flex items-center justify-between gap-4">
                    <label htmlFor="resize-edge" className="text-[13px] font-medium">
                      Resize long edge to
                    </label>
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
                      <span className="text-[11.5px] ot-mono text-[var(--ot-ink-muted)]">
                        px (0 = keep size)
                      </span>
                    </div>
                  </div>

                  <div className="px-4 py-2.5 text-[11.5px] text-[var(--ot-ink-muted)] bg-[var(--ot-surface-low)]/50">
                    {settings.compressionPreset === "balanced"
                      ? "Balanced keeps crisp detail while trimming file size noticeably."
                      : "Strong prioritizes the smallest output file, allowing minor visual loss."}
                  </div>
                </section>
              </div>

              <div className="flex flex-col gap-1.5">
                <h2 className="text-[11px] font-semibold uppercase tracking-[0.06em] text-[var(--ot-ink-muted)] px-1">
                  FFmpeg Engine (Video & Audio)
                </h2>
                <section className="ot-card p-4 flex flex-col gap-3">
                  <div className="flex items-center gap-2">
                    <input
                      type="text"
                      aria-label="FFmpeg binary path"
                      spellCheck={false}
                      placeholder="Auto-detect (PATH, AppData, or custom)"
                      value={settings.ffmpegPath}
                      onChange={(e) => updateSettings({ ffmpegPath: e.target.value })}
                      className="flex-1 px-2.5 py-1.5 rounded-[6px] text-[12px] ot-mono border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-input"
                    />
                    <button
                      type="button"
                      onClick={chooseFfmpeg}
                      className="px-3 py-1.5 rounded-[6px] text-[12px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary"
                    >
                      Choose…
                    </button>
                    <button
                      type="button"
                      disabled={downloadingFfmpeg}
                      onClick={downloadFfmpeg}
                      className="flex items-center gap-1.5 px-3 py-1.5 rounded-[6px] text-[12px] font-semibold bg-[var(--ot-accent)] text-[#181715] ot-btn ot-btn-accent disabled:opacity-50"
                    >
                      <Download size={13} />
                      {downloadingFfmpeg ? "Installing…" : "Download FFmpeg"}
                    </button>
                  </div>

                  {downloadingFfmpeg && ffmpegDlStatus && (
                    <div className="flex flex-col gap-1">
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
                    <div className="text-[11.5px] text-[var(--ot-error)]">{ffmpegDlError}</div>
                  )}

                  {ffmpegHealth && (
                    <div className="rounded-[6px] border border-[var(--ot-border-subtle)] bg-[var(--ot-surface-low)] px-3 py-2.5 flex items-start gap-2.5 text-[12px]">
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
                            ? `FFmpeg Ready · ${ffmpegHealth.version}`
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
                </section>
              </div>
            </>
          )}

          {tab === "about" && (
            <section className="ot-card p-6 flex flex-col items-center text-center gap-3">
              <BrandLogo size={64} />
              <div>
                <h2 className="text-[22px] font-semibold tracking-tight">Wheel</h2>
                <p className="text-[12.5px] text-[var(--ot-ink-muted)] mt-0.5">
                  Fast, local file conversion and 26 media editors for Windows.
                </p>
              </div>
              <div className="px-2.5 py-1 rounded-[5px] bg-[var(--ot-surface-low)] border border-[var(--ot-card-border)] text-[10.5px] ot-mono font-semibold tracking-[0.08em] uppercase text-[var(--ot-ink-muted)]">
                VERSION 1.0.0 · WINDOWS X64 · GPL-3.0-ONLY
              </div>
              <p className="text-[11.5px] text-[var(--ot-ink-muted)] max-w-md leading-relaxed">
                Built natively with Rust, Tauri v2, FFmpeg, and Mozilla PDF.js 6.5.438. Zero cloud uploads.
              </p>

              <div className="flex flex-wrap items-center justify-center gap-2 pt-2">
                <button
                  type="button"
                  onClick={() => invoke("cmd_open_batch", { files: [] })}
                  className="px-3.5 py-1.5 rounded-[6px] text-[12px] font-semibold bg-[var(--ot-accent)] text-[#181715] ot-btn ot-btn-accent"
                >
                  Open Batch Drop Window
                </button>
                <button
                  type="button"
                  onClick={async () => {
                    const res = await invoke<UpdateCheckResult>("check_for_updates");
                    setUpdateInfo(res);
                  }}
                  className="px-3.5 py-1.5 rounded-[6px] text-[12px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary"
                >
                  Check for Updates
                </button>
                <button
                  type="button"
                  onClick={() => invoke("open_logs_folder")}
                  className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-[6px] text-[12px] font-medium border border-[var(--ot-control-border)] bg-[var(--ot-control)] ot-btn ot-btn-secondary"
                >
                  <FolderOpen size={13} /> Show Logs
                </button>
              </div>
              {updateInfo && (
                <div className="text-[12px] text-[var(--ot-ink-muted)] pt-1">
                  {updateInfo.updateAvailable && updateInfo.releaseUrl ? (
                    <button
                      type="button"
                      onClick={() => openUrl(updateInfo.releaseUrl)}
                      className="text-[var(--ot-accent-text)] font-semibold hover:underline"
                    >
                      Release {updateInfo.latestVersion} available — open downloads
                    </button>
                  ) : !updateInfo.checked && updateInfo.error ? (
                    <span>{updateInfo.error}</span>
                  ) : (
                    <span>You are running Wheel Windows v{updateInfo.currentVersion}.</span>
                  )}
                </div>
              )}
            </section>
          )}
        </div>
      </main>
    </div>
  );
}

export function applyThemeAttribute(mode: AppSettings["appearanceMode"]) {
  document.documentElement.setAttribute("data-theme", mode);
}

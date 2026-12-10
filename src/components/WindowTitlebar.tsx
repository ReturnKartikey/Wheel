import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState, type ReactNode } from "react";
import { BrandLogo } from "./BrandArtwork";

export function useWindowMaximized(): [boolean, () => Promise<void>] {
  const [isMaximized, setIsMaximized] = useState(false);

  useEffect(() => {
    const appWin = getCurrentWindow();
    appWin.isMaximized().then(setIsMaximized).catch(() => {});
    const unlisten = appWin.onResized(() => {
      appWin.isMaximized().then(setIsMaximized).catch(() => {});
    });
    return () => {
      unlisten.then((f) => f()).catch(() => {});
    };
  }, []);

  const toggleMaximize = async () => {
    const appWin = getCurrentWindow();
    try {
      await appWin.toggleMaximize();
      setIsMaximized(await appWin.isMaximized());
    } catch {
      // ignore if unsupported
    }
  };

  return [isMaximized, toggleMaximize];
}

interface WindowTitlebarProps {
  title: string;
  subtitle?: ReactNode;
  center?: ReactNode;
  rightActions?: ReactNode;
  isMaximized?: boolean;
  onToggleMaximize?: () => void;
  onClose?: () => void;
}

export function WindowTitlebar({
  title,
  subtitle,
  center,
  rightActions,
  isMaximized = false,
  onToggleMaximize,
  onClose,
}: WindowTitlebarProps) {
  const handleMinimize = () => {
    getCurrentWindow().minimize().catch(() => {});
  };

  const handleToggleMaximize = () => {
    if (onToggleMaximize) {
      onToggleMaximize();
    } else {
      getCurrentWindow().toggleMaximize().catch(() => {});
    }
  };

  const handleClose = () => {
    if (onClose) {
      onClose();
    } else {
      getCurrentWindow().close().catch(() => {});
    }
  };

  return (
    <header className="h-[46px] shrink-0 flex items-center justify-between border-b border-[var(--ot-border-subtle)] bg-[var(--ot-sidebar)] select-none">
      {/* Left: Brand Icon + Title + Optional Subtitle */}
      <div
        data-tauri-drag-region
        className={`h-full pl-3.5 pr-3 flex items-center gap-2.5 cursor-default min-w-0 ${
          center ? "flex-1" : "flex-1"
        }`}
      >
        <span className="pointer-events-none flex items-center shrink-0">
          <BrandLogo size={20} />
        </span>
        <span
          data-tauri-drag-region
          className="text-[13px] font-medium tracking-[-0.01em] text-[var(--ot-ink)] shrink-0"
        >
          {title}
        </span>
        {subtitle && (
          <>
            <span
              data-tauri-drag-region
              className="hidden sm:inline text-[var(--ot-card-border)] shrink-0"
            >
              /
            </span>
            <span
              data-tauri-drag-region
              className="hidden sm:inline text-[11.5px] text-[var(--ot-ink-muted)] truncate"
            >
              {subtitle}
            </span>
          </>
        )}
      </div>

      {/* Center: Optional Slot (e.g. Settings Search or Batch Mode Switcher) */}
      {center && (
        <div
          data-tauri-drag-region
          className="h-full flex items-center justify-center px-2 shrink-0 max-w-[440px]"
        >
          {center}
        </div>
      )}

      {/* Right: Optional Actions + Draggable Spacer + Win11 Caption Controls */}
      <div className={`flex items-center justify-end h-full min-w-0 ${center ? "flex-1" : "shrink-0"}`}>
        <div data-tauri-drag-region className="flex-1 h-full min-w-[8px]" />
        {rightActions && (
          <div className="flex items-center gap-2 pr-2 shrink-0">{rightActions}</div>
        )}
        <button
          type="button"
          aria-label="Minimize window"
          onClick={handleMinimize}
          className="w-[42px] h-full flex items-center justify-center text-[var(--ot-ink-muted)] transition-colors duration-150 win-caption-btn"
        >
          <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
            <path d="M1 5h8" stroke="currentColor" strokeWidth="1.15" strokeLinecap="round" />
          </svg>
        </button>
        <button
          type="button"
          aria-label={isMaximized ? "Restore window" : "Maximize window"}
          onClick={handleToggleMaximize}
          className="w-[42px] h-full flex items-center justify-center text-[var(--ot-ink-muted)] transition-colors duration-150 win-caption-btn"
        >
          {isMaximized ? (
            <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
              <rect
                x="1.5"
                y="3"
                width="5.5"
                height="5.5"
                rx="0.6"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.1"
              />
              <path
                d="M3 3V1.8c0-.2.2-.3.4-.3h4.8c.2 0 .3.1.3.3v4.8c0 .2-.1.4-.3.4H7"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.1"
              />
            </svg>
          ) : (
            <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
              <rect
                x="1.5"
                y="1.5"
                width="7"
                height="7"
                rx="0.8"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.15"
              />
            </svg>
          )}
        </button>
        <button
          type="button"
          aria-label="Close window"
          onClick={handleClose}
          className="w-[44px] h-full flex items-center justify-center text-[var(--ot-ink-muted)] transition-colors duration-150 win-close-btn"
        >
          <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
            <path
              d="M1.5 1.5l7 7M8.5 1.5l-7 7"
              stroke="currentColor"
              strokeWidth="1.15"
              strokeLinecap="round"
            />
          </svg>
        </button>
      </div>
    </header>
  );
}

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect } from "react";
import type { AppSettings } from "./types/models";
import type { SettingsTab } from "./components/BrandArtwork";
import { BatchWindow } from "./components/BatchWindow";
import { ProgressIslandWindow } from "./components/ProgressIsland";
import { SettingsWindow } from "./components/SettingsWindow";
import { WheelOverlayWindow } from "./components/WheelOverlayWindow";
import { ToolRoot } from "./components/tools/ToolRoot";

function resolveSettingsTab(raw: string | null): SettingsTab {
  if (raw === "appearance" || raw === "conversion" || raw === "about") return raw;
  return "general";
}

export function App() {
  const params = new URLSearchParams(window.location.search);
  const windowKind = params.get("window") ?? "settings";
  const tab = resolveSettingsTab(params.get("tab"));
  const sessionId = params.get("session") ?? "";

  useEffect(() => {
    const isOverlay = windowKind === "wheel" || windowKind === "island";
    document.body.classList.toggle("ot-transparent", isOverlay);
    document.body.classList.toggle("ot-window", !isOverlay);
  }, [windowKind]);

  useEffect(() => {
    const syncAttrs = (s: AppSettings) => {
      document.documentElement.setAttribute("data-theme", s.appearanceMode);
      document.documentElement.setAttribute("data-reduce-motion", s.reduceMotion ? "true" : "false");
      document.documentElement.setAttribute("data-backdrop", s.windowBackdrop ?? "mica");
    };

    invoke<AppSettings>("get_settings").then(syncAttrs).catch(() => {});

    const unlisten = listen<AppSettings>("settings:updated", (e) => {
      syncAttrs(e.payload);
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  switch (windowKind) {
    case "wheel":
      return <WheelOverlayWindow />;
    case "island":
      return <ProgressIslandWindow />;
    case "batch":
      return <BatchWindow />;
    case "tool":
      return <ToolRoot sessionId={sessionId} />;
    default:
      return <SettingsWindow initialTab={tab} />;
  }
}

export default App;

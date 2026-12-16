import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";
import type { AppSettings, WheelPresentationPayload } from "../types/models";
import { GlassWheel } from "./GlassWheel";

export function WheelOverlayWindow() {
  const [state, setState] = useState<WheelPresentationPayload | null>(null);
  const [wheelSettings, setWheelSettings] = useState<{
    wheelStyle: NonNullable<AppSettings["wheelStyle"]>;
    showWheelHints: boolean;
    wheelSize: number;
    wheelHoverSound: boolean;
    appearanceMode: NonNullable<AppSettings["appearanceMode"]>;
  }>({
    wheelStyle: "precisionDial",
    showWheelHints: true,
    wheelSize: 380,
    wheelHoverSound: false,
    appearanceMode: "system",
  });
  const [systemLight, setSystemLight] = useState(
    () => typeof window !== "undefined" && window.matchMedia?.("(prefers-color-scheme: light)").matches
  );

  const hoverAudioRef = useRef<HTMLAudioElement | null>(null);
  const lastSoundIndexRef = useRef<number | null>(null);

  const playHoverTick = () => {
    try {
      if (!hoverAudioRef.current) {
        const audio = new Audio("/wheel-hover.mp3");
        audio.preload = "auto";
        audio.volume = 0.65;
        hoverAudioRef.current = audio;
      }
      const audio = hoverAudioRef.current;
      audio.currentTime = 0;
      void audio.play().catch(() => {});
    } catch {
      // Ignore audio playback errors
    }
  };

  useEffect(() => {
    invoke<WheelPresentationPayload>("cmd_wheel_get_state")
      .then(setState)
      .catch(() => {});
    invoke<AppSettings>("get_settings")
      .then((s) =>
        setWheelSettings({
          wheelStyle: s.wheelStyle ?? "precisionDial",
          showWheelHints: s.showWheelHints ?? true,
          wheelSize: s.wheelSize ?? 380,
          wheelHoverSound: s.wheelHoverSound ?? false,
          appearanceMode: s.appearanceMode ?? "system",
        })
      )
      .catch(() => {});
    const unlisten = listen<WheelPresentationPayload>("wheel:update", (e) => {
      setState(e.payload);
    });
    const unlistenSettings = listen<AppSettings>("settings:updated", (e) => {
      setWheelSettings({
        wheelStyle: e.payload.wheelStyle ?? "precisionDial",
        showWheelHints: e.payload.showWheelHints ?? true,
        wheelSize: e.payload.wheelSize ?? 380,
        wheelHoverSound: e.payload.wheelHoverSound ?? false,
        appearanceMode: e.payload.appearanceMode ?? "system",
      });
    });
    const mq = window.matchMedia?.("(prefers-color-scheme: light)");
    const onMq = (ev: MediaQueryListEvent) => setSystemLight(ev.matches);
    mq?.addEventListener("change", onMq);
    return () => {
      unlisten.then((fn) => fn());
      unlistenSettings.then((fn) => fn());
      mq?.removeEventListener("change", onMq);
    };
  }, []);

  useEffect(() => {
    if (!state?.visible) {
      lastSoundIndexRef.current = null;
      return;
    }
    const idx = state.highlighted;
    if (wheelSettings.wheelHoverSound && idx !== null && idx !== lastSoundIndexRef.current) {
      playHoverTick();
    }
    lastSoundIndexRef.current = idx;
  }, [state?.visible, state?.highlighted, wheelSettings.wheelHoverSound]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        void invoke("cmd_wheel_hide");
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  if (!state || !state.visible || state.items.length === 0) {
    return null;
  }

  const activeSize = state.wheelSize || wheelSettings.wheelSize || 380;
  const isLight =
    wheelSettings.appearanceMode === "light" ||
    (wheelSettings.appearanceMode === "system" && systemLight);

  return (
    <div
      className="w-screen h-screen flex items-center justify-center bg-transparent ot-wheel-enter"
      onContextMenu={(e) => {
        e.preventDefault();
        void invoke("cmd_wheel_hide");
      }}
    >
      <GlassWheel
        items={state.items}
        highlighted={state.highlighted}
        title={state.title}
        emptyMessage={state.emptyMessage}
        emptyDetail={state.emptyDetail}
        interactive={state.interactive}
        size={activeSize}
        wheelStyle={wheelSettings.wheelStyle}
        showHubHints={wheelSettings.showWheelHints}
        isLight={isLight}
        onHover={(index) => {
          void invoke("cmd_wheel_hover", { index });
        }}
        onSelect={(index) => {
          void invoke("cmd_wheel_select", { index });
        }}
        onCancel={() => {
          void invoke("cmd_wheel_hide");
        }}
      />
    </div>
  );
}

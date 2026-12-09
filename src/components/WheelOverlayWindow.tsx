import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import type { WheelPresentationPayload } from "../types/models";
import { GlassWheel } from "./GlassWheel";

export function WheelOverlayWindow() {
  const [state, setState] = useState<WheelPresentationPayload | null>(null);

  useEffect(() => {
    invoke<WheelPresentationPayload>("cmd_wheel_get_state")
      .then(setState)
      .catch(() => {});
    const unlisten = listen<WheelPresentationPayload>("wheel:update", (e) => {
      setState(e.payload);
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        void invoke("cmd_wheel_hide");
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  if (!state || !state.visible) {
    return <div className="w-screen h-screen bg-transparent" />;
  }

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
        size={380}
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

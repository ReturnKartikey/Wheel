import { invoke } from "@tauri-apps/api/core";
import type { AppSettings } from "../types/models";

function hexToRgb(hex: string): [number, number, number] | null {
  const clean = hex.trim().replace(/^#/, "");
  if (clean.length !== 6) return null;
  const r = parseInt(clean.slice(0, 2), 16);
  const g = parseInt(clean.slice(2, 4), 16);
  const b = parseInt(clean.slice(4, 6), 16);
  if ([r, g, b].some((n) => Number.isNaN(n))) return null;
  return [r, g, b];
}

function rgbToHex(r: number, g: number, b: number): string {
  const clamp = (n: number) => Math.max(0, Math.min(255, Math.round(n)));
  return `#${clamp(r).toString(16).padStart(2, "0")}${clamp(g).toString(16).padStart(2, "0")}${clamp(b).toString(16).padStart(2, "0")}`;
}

function mixRgb(a: [number, number, number], b: [number, number, number], t: number): [number, number, number] {
  return [
    a[0] + (b[0] - a[0]) * t,
    a[1] + (b[1] - a[1]) * t,
    a[2] + (b[2] - a[2]) * t,
  ];
}

function relativeLuminance([r, g, b]: [number, number, number]): number {
  const chan = [r, g, b].map((v) => {
    const c = v / 255;
    return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * chan[0] + 0.7152 * chan[1] + 0.0722 * chan[2];
}

export function clearAccentOverrides() {
  const s = document.documentElement.style;
  s.removeProperty("--ot-accent");
  s.removeProperty("--ot-accent-hover");
  s.removeProperty("--ot-accent-soft");
  s.removeProperty("--ot-accent-text");
  s.removeProperty("--ot-on-accent");
  s.removeProperty("--ot-accent-glow");
}

export function applyCustomAccentHex(hex: string, mode: AppSettings["appearanceMode"]) {
  const rgb = hexToRgb(hex);
  if (!rgb) {
    clearAccentOverrides();
    return;
  }
  const prefersDark = window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? true;
  const isDark = mode === "dark" || (mode === "system" && prefersDark);

  const hoverRgb = mixRgb(rgb, [255, 255, 255], 0.14);
  const softRgb = isDark ? mixRgb(rgb, [18, 18, 17], 0.84) : mixRgb(rgb, [255, 255, 255], 0.88);
  const textRgb = isDark ? mixRgb(rgb, [255, 255, 255], 0.26) : mixRgb(rgb, [24, 23, 21], 0.34);
  const onAccent = relativeLuminance(rgb) > 0.36 ? "#181715" : "#ffffff";

  const s = document.documentElement.style;
  s.setProperty("--ot-accent", rgbToHex(...rgb));
  s.setProperty("--ot-accent-hover", rgbToHex(...hoverRgb));
  s.setProperty("--ot-accent-soft", rgbToHex(...softRgb));
  s.setProperty("--ot-accent-text", rgbToHex(...textRgb));
  s.setProperty("--ot-on-accent", onAccent);
  s.setProperty("--ot-accent-glow", `rgba(${rgb[0]}, ${rgb[1]}, ${rgb[2]}, 0.24)`);
}

export async function syncThemeAndAccent(settings: AppSettings) {
  document.documentElement.setAttribute("data-theme", settings.appearanceMode);
  document.documentElement.setAttribute(
    "data-reduce-motion",
    settings.reduceMotion ? "true" : "false"
  );
  if (settings.syncWindowsAccent) {
    const winHex = await invoke<string | null>("get_windows_accent_color").catch(() => null);
    if (winHex) {
      applyCustomAccentHex(winHex, settings.appearanceMode);
      return;
    }
  }
  clearAccentOverrides();
}

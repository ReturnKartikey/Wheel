import type { FileActionId, FileFormat, ToolID } from "./formats";

export type CompressionPreset = "balanced" | "strong";
export type OutputLocation = "besideOriginal" | "downloads" | "desktop" | "custom";
export type AppearanceMode = "system" | "light" | "dark";
export type ProgressStyle = "card" | "pill";
export type NotchSurface = "black" | "glass";

export interface AppSettings {
  excludedApplications: Record<string, string>;
  compressionPreset: CompressionPreset;
  compressionResizeLongEdge: number;
  outputLocation: OutputLocation;
  customOutputDir: string;
  revealInExplorer: boolean;
  notchSurface: NotchSurface;
  progressStyle: ProgressStyle;
  ffmpegPath: string;
  launchAtLogin: boolean;
  enableDragWheels: boolean;
  jpegQuality: number;
  appearanceMode: AppearanceMode;
}

export interface FFmpegHealth {
  status: "missing" | "broken" | "ready";
  path?: string;
  version?: string;
  reason?: string;
  encoders: string[];
}

export type JobStatus =
  | { kind: "waiting" }
  | { kind: "running" }
  | { kind: "done" }
  | { kind: "cancelled" }
  | { kind: "failed"; message: string };

export interface JobInfo {
  id: string;
  title: string;
  detail: string;
  symbol: string;
  progress: number;
  status: JobStatus;
  outputs: string[];
}

export type CompanionPhase =
  | "watching"
  | "received"
  | "processing"
  | "delivering"
  | "success"
  | "failed"
  | "cancelled";

export interface CompanionStatePayload {
  phase: CompanionPhase;
  gaze: number;
  caption: string;
}

export interface IslandStatePayload {
  expanded: boolean;
  style: ProgressStyle;
  surface: NotchSurface;
  companion: CompanionStatePayload;
  jobs: JobInfo[];
}

export type RadialAction =
  | { kind: "convert"; target: FileFormat }
  | { kind: "tool"; tool: ToolID }
  | { kind: "fileAction"; action: FileActionId };

export interface RadialItem {
  id: string;
  action: RadialAction;
  label: string;
  detail: string;
  symbol: string;
}

export interface WheelPresentationPayload {
  visible: boolean;
  interactive: boolean;
  advanced: boolean;
  actionsMode: boolean;
  files: string[];
  items: RadialItem[];
  highlighted: number | null;
  title: string;
  emptyMessage: string;
  emptyDetail: string;
  centerX: number;
  centerY: number;
}

export interface ToolSessionPayload {
  sessionId: string;
  tool: ToolID;
  files: string[];
}

export interface MetadataField {
  id: string;
  group: string;
  key: string;
  value: string;
  editable: boolean;
  sensitive: boolean;
}

export interface MediaInfoData {
  duration: number;
  width: number;
  height: number;
  frameRate: number;
  hasAudio: boolean;
  hasVideo: boolean;
  estimatedBitrate: number;
  channelCount: number;
  sampleRate: number;
}

export interface PhotoAdjustments {
  exposure: number;
  brightness: number;
  contrast: number;
  highlights: number;
  shadows: number;
  saturation: number;
  vibrance: number;
  temperature: number;
  tint: number;
  sharpness: number;
  clarity: number;
  dehaze: number;
  noiseReduction: number;
  grain: number;
  vignette: number;
  sepia: number;
  monochrome: boolean;
}

export const DEFAULT_PHOTO_ADJUSTMENTS: PhotoAdjustments = {
  exposure: 0,
  brightness: 0,
  contrast: 1,
  highlights: 1,
  shadows: 0,
  saturation: 1,
  vibrance: 0,
  temperature: 6500,
  tint: 0,
  sharpness: 0,
  clarity: 0,
  dehaze: 0,
  noiseReduction: 0,
  grain: 0,
  vignette: 0,
  sepia: 0,
  monochrome: false,
};

export interface RectNorm {
  x: number;
  y: number;
  width: number;
  height: number;
}

export type RedactionStyle = "solid" | "blur" | "pixelate";

export interface RedactionBox {
  id: string;
  rect: RectNorm;
  style: RedactionStyle;
  color: string;
  start: number;
  end: number | null;
  label: string;
}

export interface UpdateCheckResult {
  currentVersion: string;
  latestVersion: string | null;
  updateAvailable: boolean;
  checked: boolean;
  error?: string | null;
  releaseUrl: string;
}

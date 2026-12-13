export type FormatCategory =
  | "image"
  | "audio"
  | "video"
  | "document"
  | "subtitle"
  | "archive";

export type FileFormat =
  | "jpg"
  | "png"
  | "webp"
  | "heic"
  | "tiff"
  | "svg"
  | "avif"
  | "bmp"
  | "ico"
  | "gif"
  | "mp3"
  | "m4a"
  | "aac"
  | "wav"
  | "flac"
  | "ogg"
  | "opus"
  | "aiff"
  | "wma"
  | "mp4"
  | "m4v"
  | "mov"
  | "mkv"
  | "webm"
  | "avi"
  | "wmv"
  | "ts"
  | "pdf"
  | "docx"
  | "txt"
  | "md"
  | "html"
  | "csv"
  | "tsv"
  | "json"
  | "epub"
  | "srt"
  | "vtt"
  | "ass"
  | "zip"
  | "7z"
  | "tar"
  | "gz"
  | "rar";

export interface FormatMeta {
  id: FileFormat;
  displayName: string;
  extension: string;
  category: FormatCategory;
  aliases: string[];
}

export const FORMAT_META: Record<FileFormat, FormatMeta> = {
  jpg: { id: "jpg", displayName: "JPG", extension: "jpg", category: "image", aliases: ["jpg", "jpeg", "jpe", "jfif"] },
  png: { id: "png", displayName: "PNG", extension: "png", category: "image", aliases: ["png"] },
  webp: { id: "webp", displayName: "WEBP", extension: "webp", category: "image", aliases: ["webp"] },
  heic: { id: "heic", displayName: "HEIC", extension: "heic", category: "image", aliases: ["heic", "heif"] },
  tiff: { id: "tiff", displayName: "TIFF", extension: "tiff", category: "image", aliases: ["tiff", "tif"] },
  svg: { id: "svg", displayName: "SVG", extension: "svg", category: "image", aliases: ["svg"] },
  avif: { id: "avif", displayName: "AVIF", extension: "avif", category: "image", aliases: ["avif"] },
  bmp: { id: "bmp", displayName: "BMP", extension: "bmp", category: "image", aliases: ["bmp"] },
  ico: { id: "ico", displayName: "ICO", extension: "ico", category: "image", aliases: ["ico"] },
  gif: { id: "gif", displayName: "GIF", extension: "gif", category: "video", aliases: ["gif"] },
  mp3: { id: "mp3", displayName: "MP3", extension: "mp3", category: "audio", aliases: ["mp3"] },
  m4a: { id: "m4a", displayName: "M4A", extension: "m4a", category: "audio", aliases: ["m4a", "m4b"] },
  aac: { id: "aac", displayName: "AAC", extension: "aac", category: "audio", aliases: ["aac"] },
  wav: { id: "wav", displayName: "WAV", extension: "wav", category: "audio", aliases: ["wav"] },
  flac: { id: "flac", displayName: "FLAC", extension: "flac", category: "audio", aliases: ["flac"] },
  ogg: { id: "ogg", displayName: "OGG", extension: "ogg", category: "audio", aliases: ["ogg"] },
  opus: { id: "opus", displayName: "OPUS", extension: "opus", category: "audio", aliases: ["opus"] },
  aiff: { id: "aiff", displayName: "AIFF", extension: "aiff", category: "audio", aliases: ["aiff", "aif"] },
  wma: { id: "wma", displayName: "WMA", extension: "wma", category: "audio", aliases: ["wma"] },
  mp4: { id: "mp4", displayName: "MP4", extension: "mp4", category: "video", aliases: ["mp4"] },
  m4v: { id: "m4v", displayName: "M4V", extension: "m4v", category: "video", aliases: ["m4v"] },
  mov: { id: "mov", displayName: "MOV", extension: "mov", category: "video", aliases: ["mov", "qt"] },
  mkv: { id: "mkv", displayName: "MKV", extension: "mkv", category: "video", aliases: ["mkv"] },
  webm: { id: "webm", displayName: "WEBM", extension: "webm", category: "video", aliases: ["webm"] },
  avi: { id: "avi", displayName: "AVI", extension: "avi", category: "video", aliases: ["avi"] },
  wmv: { id: "wmv", displayName: "WMV", extension: "wmv", category: "video", aliases: ["wmv"] },
  ts: { id: "ts", displayName: "TS", extension: "ts", category: "video", aliases: ["ts", "mts", "m2ts"] },
  pdf: { id: "pdf", displayName: "PDF", extension: "pdf", category: "document", aliases: ["pdf"] },
  docx: { id: "docx", displayName: "DOCX", extension: "docx", category: "document", aliases: ["docx"] },
  txt: { id: "txt", displayName: "TXT", extension: "txt", category: "document", aliases: ["txt", "text", "log"] },
  md: { id: "md", displayName: "MD", extension: "md", category: "document", aliases: ["md", "markdown"] },
  html: { id: "html", displayName: "HTML", extension: "html", category: "document", aliases: ["html", "htm"] },
  csv: { id: "csv", displayName: "CSV", extension: "csv", category: "document", aliases: ["csv"] },
  tsv: { id: "tsv", displayName: "TSV", extension: "tsv", category: "document", aliases: ["tsv"] },
  json: { id: "json", displayName: "JSON", extension: "json", category: "document", aliases: ["json"] },
  epub: { id: "epub", displayName: "EPUB", extension: "epub", category: "document", aliases: ["epub"] },
  srt: { id: "srt", displayName: "SRT", extension: "srt", category: "subtitle", aliases: ["srt"] },
  vtt: { id: "vtt", displayName: "VTT", extension: "vtt", category: "subtitle", aliases: ["vtt"] },
  ass: { id: "ass", displayName: "ASS", extension: "ass", category: "subtitle", aliases: ["ass", "ssa"] },
  zip: { id: "zip", displayName: "ZIP", extension: "zip", category: "archive", aliases: ["zip"] },
  "7z": { id: "7z", displayName: "7Z", extension: "7z", category: "archive", aliases: ["7z"] },
  tar: { id: "tar", displayName: "TAR", extension: "tar", category: "archive", aliases: ["tar"] },
  gz: { id: "gz", displayName: "GZIP", extension: "tar.gz", category: "archive", aliases: ["gz", "tgz"] },
  rar: { id: "rar", displayName: "RAR", extension: "rar", category: "archive", aliases: ["rar"] },
};

export type ToolID =
  | "compress"
  | "editMetadata"
  | "editImage"
  | "frameImage"
  | "cropImage"
  | "redactImage"
  | "resizeImage"
  | "rotateImage"
  | "createPDF"
  | "createCollage"
  | "trimVideo"
  | "cropVideo"
  | "changeVideoSpeed"
  | "joinVideos"
  | "videoSnapshots"
  | "splitVideo"
  | "redactVideo"
  | "normalizeAudio"
  | "audioToVideo"
  | "trimAudio"
  | "audioChannels"
  | "redactAudio"
  | "annotatePDF"
  | "mergePDF"
  | "organizePDF"
  | "splitPDF";

export interface ToolMeta {
  id: ToolID;
  title: string;
  progressTitle: string;
  radialLabel: string;
  categories: FormatCategory[];
  arity: "single" | "multiple" | "any";
}

export const TOOLS_META: Record<ToolID, ToolMeta> = {
  compress: { id: "compress", title: "Compress", progressTitle: "Compressing", radialLabel: "COMPRESS", categories: ["image", "video", "audio", "document"], arity: "any" },
  editMetadata: { id: "editMetadata", title: "Edit metadata", progressTitle: "Editing metadata", radialLabel: "METADATA", categories: ["image", "video", "audio", "document"], arity: "any" },
  editImage: { id: "editImage", title: "Edit photo", progressTitle: "Editing photo", radialLabel: "EDIT", categories: ["image"], arity: "single" },
  frameImage: { id: "frameImage", title: "Add a background", progressTitle: "Adding background", radialLabel: "ADD BG", categories: ["image"], arity: "single" },
  cropImage: { id: "cropImage", title: "Crop image", progressTitle: "Cropping", radialLabel: "CROP", categories: ["image"], arity: "single" },
  redactImage: { id: "redactImage", title: "Redact photo", progressTitle: "Redacting", radialLabel: "REDACT", categories: ["image"], arity: "single" },
  resizeImage: { id: "resizeImage", title: "Resize images", progressTitle: "Resizing", radialLabel: "RESIZE", categories: ["image"], arity: "any" },
  rotateImage: { id: "rotateImage", title: "Rotate & flip", progressTitle: "Rotating", radialLabel: "ROTATE", categories: ["image"], arity: "any" },
  createPDF: { id: "createPDF", title: "Create a PDF", progressTitle: "Creating PDF", radialLabel: "PDF", categories: ["image"], arity: "any" },
  createCollage: { id: "createCollage", title: "Create a collage", progressTitle: "Creating collage", radialLabel: "COLLAGE", categories: ["image"], arity: "multiple" },
  trimVideo: { id: "trimVideo", title: "Trim video", progressTitle: "Trimming", radialLabel: "TRIM", categories: ["video"], arity: "single" },
  cropVideo: { id: "cropVideo", title: "Crop video", progressTitle: "Cropping", radialLabel: "CROP", categories: ["video"], arity: "single" },
  changeVideoSpeed: { id: "changeVideoSpeed", title: "Change video speed", progressTitle: "Changing speed", radialLabel: "SPEED", categories: ["video"], arity: "single" },
  joinVideos: { id: "joinVideos", title: "Join videos", progressTitle: "Joining", radialLabel: "JOIN", categories: ["video"], arity: "multiple" },
  videoSnapshots: { id: "videoSnapshots", title: "Save video frames", progressTitle: "Saving frames", radialLabel: "FRAMES", categories: ["video"], arity: "single" },
  splitVideo: { id: "splitVideo", title: "Split video", progressTitle: "Splitting", radialLabel: "SPLIT", categories: ["video"], arity: "single" },
  redactVideo: { id: "redactVideo", title: "Redact video", progressTitle: "Redacting", radialLabel: "REDACT", categories: ["video"], arity: "single" },
  normalizeAudio: { id: "normalizeAudio", title: "Normalize volume", progressTitle: "Normalizing", radialLabel: "NORMALIZE", categories: ["audio"], arity: "single" },
  audioToVideo: { id: "audioToVideo", title: "Audio visualizer", progressTitle: "Creating visualizer", radialLabel: "VISUALIZE", categories: ["audio"], arity: "single" },
  trimAudio: { id: "trimAudio", title: "Trim audio", progressTitle: "Trimming", radialLabel: "TRIM", categories: ["audio"], arity: "single" },
  audioChannels: { id: "audioChannels", title: "Audio channels", progressTitle: "Converting channels", radialLabel: "CHANNELS", categories: ["audio"], arity: "single" },
  redactAudio: { id: "redactAudio", title: "Bleep audio", progressTitle: "Bleeping", radialLabel: "BLEEP", categories: ["audio"], arity: "single" },
  annotatePDF: { id: "annotatePDF", title: "Edit PDF", progressTitle: "Editing PDF", radialLabel: "EDIT PDF", categories: ["document"], arity: "single" },
  mergePDF: { id: "mergePDF", title: "Merge PDFs", progressTitle: "Merging", radialLabel: "MERGE", categories: ["document"], arity: "any" },
  organizePDF: { id: "organizePDF", title: "Organize PDF pages", progressTitle: "Organizing", radialLabel: "ORGANIZE", categories: ["document"], arity: "any" },
  splitPDF: { id: "splitPDF", title: "Split PDF", progressTitle: "Splitting", radialLabel: "SPLIT", categories: ["document"], arity: "single" },
};

export type FileActionId = "reveal" | "copy" | "paths" | "duplicate" | "hash";

export interface FileActionMeta {
  id: FileActionId;
  label: string;
}

export const FILE_ACTIONS: FileActionMeta[] = [
  { id: "reveal", label: "Reveal" },
  { id: "copy", label: "Copy Files" },
  { id: "paths", label: "Copy Paths" },
  { id: "duplicate", label: "Duplicate" },
  { id: "hash", label: "SHA-256" },
];

export function detectFormat(filePath: string): FileFormat | null {
  const lower = filePath.toLowerCase();
  if (lower.endsWith(".tar.gz") || lower.endsWith(".tgz")) return "gz";
  const lastSlash = Math.max(lower.lastIndexOf("/"), lower.lastIndexOf("\\"));
  const fileName = lastSlash >= 0 ? lower.slice(lastSlash + 1) : lower;
  const dot = fileName.lastIndexOf(".");
  if (dot <= 0) return null;
  const ext = fileName.slice(dot + 1);
  for (const meta of Object.values(FORMAT_META)) {
    if (meta.aliases.includes(ext)) return meta.id;
  }
  return null;
}

export function fileBaseName(filePath: string): string {
  const lastSlash = Math.max(filePath.lastIndexOf("/"), filePath.lastIndexOf("\\"));
  return lastSlash >= 0 ? filePath.slice(lastSlash + 1) : filePath;
}

import {
  Camera,
  Copy,
  Crop,
  EyeOff,
  FilePlus,
  FileText,
  Files,
  Folder,
  Frame,
  Gauge,
  Hash,
  Headphones,
  Image as ImageIcon,
  Layers,
  LayoutGrid,
  Link,
  Maximize2,
  Music,
  PenTool,
  RefreshCw,
  RotateCw,
  Scissors,
  SlidersHorizontal,
  Sparkles,
  Split,
  Subtitles,
  Tag,
  Video,
  VideoOff,
  VolumeX,
  AudioLines,
  Archive,
  Minimize2,
} from "lucide-react";

export function SymbolIcon({
  name,
  size = 18,
  className = "",
}: {
  name: string;
  size?: number;
  className?: string;
}) {
  const props = { size, strokeWidth: 2, className };
  switch (name) {
    case "image":
      return <ImageIcon {...props} />;
    case "audio":
      return <Music {...props} />;
    case "video":
      return <Video {...props} />;
    case "document":
      return <FileText {...props} />;
    case "subtitle":
      return <Subtitles {...props} />;
    case "archive":
      return <Archive {...props} />;
    case "compress":
      return <Minimize2 {...props} />;
    case "tag":
      return <Tag {...props} />;
    case "sliders":
      return <SlidersHorizontal {...props} />;
    case "frame":
      return <Frame {...props} />;
    case "crop":
      return <Crop {...props} />;
    case "eye-off":
      return <EyeOff {...props} />;
    case "video-off":
      return <VideoOff {...props} />;
    case "maximize":
      return <Maximize2 {...props} />;
    case "rotate-cw":
      return <RotateCw {...props} />;
    case "file-text":
      return <FileText {...props} />;
    case "layout-grid":
      return <LayoutGrid {...props} />;
    case "scissors":
      return <Scissors {...props} />;
    case "gauge":
      return <Gauge {...props} />;
    case "link":
      return <Link {...props} />;
    case "camera":
      return <Camera {...props} />;
    case "split":
      return <Split {...props} />;
    case "waveform":
      return <AudioLines {...props} />;
    case "sparkles":
      return <Sparkles {...props} />;
    case "headphones":
      return <Headphones {...props} />;
    case "volume-x":
      return <VolumeX {...props} />;
    case "pen-tool":
      return <PenTool {...props} />;
    case "files":
      return <Files {...props} />;
    case "layers":
      return <Layers {...props} />;
    case "folder":
      return <Folder {...props} />;
    case "copy":
      return <Copy {...props} />;
    case "file-plus":
      return <FilePlus {...props} />;
    case "hash":
      return <Hash {...props} />;
    default:
      return <RefreshCw {...props} />;
  }
}

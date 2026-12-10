import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { fileBaseName, TOOLS_META } from "../../types/formats";
import type { ToolSessionPayload } from "../../types/models";
import { useWindowMaximized, WindowTitlebar } from "../WindowTitlebar";
import { CompressTool, MetadataEditorTool } from "./AnyFileTools";
import {
  AudioChannelsTool,
  AudioVisualizerTool,
  NormalizeAudioTool,
  RedactAudioTool,
  TrimAudioTool,
} from "./AudioTools";
import {
  CropImageTool,
  EditPhotoTool,
  FrameImageTool,
  RedactImageTool,
} from "./ImageToolsPart1";
import {
  CollageTool,
  CreatePdfTool,
  ResizeImageTool,
  RotateImageTool,
} from "./ImageToolsPart2";
import {
  AnnotatePdfTool,
  MergePdfTool,
  OrganizePdfTool,
  SplitPdfTool,
} from "./PdfTools";
import {
  CropVideoTool,
  JoinVideosTool,
  TrimVideoTool,
  VideoSpeedTool,
} from "./VideoToolsPart1";
import {
  RedactVideoTool,
  SplitVideoTool,
  VideoSnapshotsTool,
} from "./VideoToolsPart2";

export function ToolRoot({ sessionId }: { sessionId: string }) {
  const [session, setSession] = useState<ToolSessionPayload | null>(null);
  const [failed, setFailed] = useState(false);
  const [isMaximized, toggleMaximize] = useWindowMaximized();

  useEffect(() => {
    invoke<ToolSessionPayload | null>("cmd_get_tool_session", { sessionId })
      .then((res) => {
        if (res) setSession(res);
        else setFailed(true);
      })
      .catch(() => setFailed(true));
  }, [sessionId]);

  const handleClose = () => {
    void invoke("cmd_close_tool_window", { sessionId });
  };

  if (failed || !session) {
    return (
      <div
        className={`h-screen w-screen flex flex-col overflow-hidden bg-[var(--ot-bg)] text-[var(--ot-ink)] ${
          isMaximized ? "" : "border border-[var(--ot-card-border)]"
        }`}
      >
        <WindowTitlebar
          title="Wheel"
          isMaximized={isMaximized}
          onToggleMaximize={toggleMaximize}
          onClose={handleClose}
        />
        <div className="flex-1 flex items-center justify-center text-sm text-[var(--ot-ink-muted)]">
          {failed ? "Tool session expired or unavailable." : "Opening tool…"}
        </div>
      </div>
    );
  }

  const toolTitle = TOOLS_META[session.tool]?.title ?? "Wheel";
  const subtitle =
    session.files.length === 1
      ? fileBaseName(session.files[0])
      : `${session.files.length} files`;

  const renderTool = () => {
    switch (session.tool) {
      case "compress":
        return <CompressTool session={session} />;
      case "editMetadata":
        return <MetadataEditorTool session={session} />;
      case "editImage":
        return <EditPhotoTool session={session} />;
      case "frameImage":
        return <FrameImageTool session={session} />;
      case "cropImage":
        return <CropImageTool session={session} />;
      case "redactImage":
        return <RedactImageTool session={session} />;
      case "resizeImage":
        return <ResizeImageTool session={session} />;
      case "rotateImage":
        return <RotateImageTool session={session} />;
      case "createPDF":
        return <CreatePdfTool session={session} />;
      case "createCollage":
        return <CollageTool session={session} />;
      case "trimVideo":
        return <TrimVideoTool session={session} />;
      case "cropVideo":
        return <CropVideoTool session={session} />;
      case "changeVideoSpeed":
        return <VideoSpeedTool session={session} />;
      case "joinVideos":
        return <JoinVideosTool session={session} />;
      case "videoSnapshots":
        return <VideoSnapshotsTool session={session} />;
      case "splitVideo":
        return <SplitVideoTool session={session} />;
      case "redactVideo":
        return <RedactVideoTool session={session} />;
      case "normalizeAudio":
        return <NormalizeAudioTool session={session} />;
      case "audioToVideo":
        return <AudioVisualizerTool session={session} />;
      case "trimAudio":
        return <TrimAudioTool session={session} />;
      case "audioChannels":
        return <AudioChannelsTool session={session} />;
      case "redactAudio":
        return <RedactAudioTool session={session} />;
      case "annotatePDF":
        return <AnnotatePdfTool session={session} />;
      case "mergePDF":
        return <MergePdfTool session={session} />;
      case "organizePDF":
        return <OrganizePdfTool session={session} />;
      case "splitPDF":
        return <SplitPdfTool session={session} />;
    }
  };

  return (
    <div
      className={`h-screen w-screen flex flex-col overflow-hidden bg-[var(--ot-bg)] text-[var(--ot-ink)] ${
        isMaximized ? "" : "border border-[var(--ot-card-border)]"
      }`}
    >
      <WindowTitlebar
        title={toolTitle}
        subtitle={subtitle}
        isMaximized={isMaximized}
        onToggleMaximize={toggleMaximize}
        onClose={handleClose}
      />
      <div className="flex-1 min-h-0 flex flex-col overflow-hidden">{renderTool()}</div>
    </div>
  );
}

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FormatCategory {
    Image,
    Audio,
    Video,
    Document,
    Subtitle,
    Archive,
}

impl FormatCategory {
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Audio => "audio",
            Self::Video => "video",
            Self::Document => "document",
            Self::Subtitle => "subtitle",
            Self::Archive => "archive",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileFormat {
    Jpg,
    Png,
    Webp,
    Heic,
    Tiff,
    Svg,
    Avif,
    Bmp,
    Ico,
    Gif,
    Mp3,
    M4a,
    Aac,
    Wav,
    Flac,
    Ogg,
    Opus,
    Aiff,
    Wma,
    Mp4,
    M4v,
    Mov,
    Mkv,
    Webm,
    Avi,
    Wmv,
    Ts,
    Pdf,
    Docx,
    Txt,
    Md,
    Html,
    Csv,
    Tsv,
    Json,
    Epub,
    Srt,
    Vtt,
    Ass,
    Zip,
    #[serde(rename = "7z")]
    SevenZ,
    Tar,
    Gz,
    Rar,
}

impl FileFormat {
    pub const ALL: &'static [FileFormat] = &[
        Self::Jpg, Self::Png, Self::Webp, Self::Heic, Self::Tiff, Self::Svg, Self::Avif, Self::Bmp, Self::Ico, Self::Gif,
        Self::Mp3, Self::M4a, Self::Aac, Self::Wav, Self::Flac, Self::Ogg, Self::Opus, Self::Aiff, Self::Wma,
        Self::Mp4, Self::M4v, Self::Mov, Self::Mkv, Self::Webm, Self::Avi, Self::Wmv, Self::Ts,
        Self::Pdf, Self::Docx, Self::Txt, Self::Md, Self::Html, Self::Csv, Self::Tsv, Self::Json, Self::Epub,
        Self::Srt, Self::Vtt, Self::Ass,
        Self::Zip, Self::SevenZ, Self::Tar, Self::Gz, Self::Rar,
    ];

    pub const IMAGE_TARGETS: &'static [FileFormat] = &[
        Self::Jpg, Self::Png, Self::Webp, Self::Heic, Self::Tiff, Self::Avif, Self::Bmp, Self::Ico, Self::Pdf,
    ];

    pub const AUDIO: &'static [FileFormat] = &[
        Self::Mp3, Self::M4a, Self::Aac, Self::Wav, Self::Flac, Self::Ogg, Self::Opus, Self::Aiff, Self::Wma,
    ];

    pub const VIDEO: &'static [FileFormat] = &[
        Self::Mp4, Self::Mov, Self::Mkv, Self::Webm, Self::Avi, Self::Wmv,
    ];

    pub const SUBTITLES: &'static [FileFormat] = &[Self::Srt, Self::Vtt, Self::Ass];

    pub const ARCHIVE_TARGETS: &'static [FileFormat] = &[
        Self::Zip, Self::SevenZ, Self::Tar, Self::Gz,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Jpg => "jpg",
            Self::Png => "png",
            Self::Webp => "webp",
            Self::Heic => "heic",
            Self::Tiff => "tiff",
            Self::Svg => "svg",
            Self::Avif => "avif",
            Self::Bmp => "bmp",
            Self::Ico => "ico",
            Self::Gif => "gif",
            Self::Mp3 => "mp3",
            Self::M4a => "m4a",
            Self::Aac => "aac",
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Ogg => "ogg",
            Self::Opus => "opus",
            Self::Aiff => "aiff",
            Self::Wma => "wma",
            Self::Mp4 => "mp4",
            Self::M4v => "m4v",
            Self::Mov => "mov",
            Self::Mkv => "mkv",
            Self::Webm => "webm",
            Self::Avi => "avi",
            Self::Wmv => "wmv",
            Self::Ts => "ts",
            Self::Pdf => "pdf",
            Self::Docx => "docx",
            Self::Txt => "txt",
            Self::Md => "md",
            Self::Html => "html",
            Self::Csv => "csv",
            Self::Tsv => "tsv",
            Self::Json => "json",
            Self::Epub => "epub",
            Self::Srt => "srt",
            Self::Vtt => "vtt",
            Self::Ass => "ass",
            Self::Zip => "zip",
            Self::SevenZ => "7z",
            Self::Tar => "tar",
            Self::Gz => "gz",
            Self::Rar => "rar",
        }
    }

    pub fn category(self) -> FormatCategory {
        match self {
            Self::Jpg | Self::Png | Self::Webp | Self::Heic | Self::Tiff | Self::Svg | Self::Avif | Self::Bmp | Self::Ico => FormatCategory::Image,
            Self::Gif | Self::Mp4 | Self::M4v | Self::Mov | Self::Mkv | Self::Webm | Self::Avi | Self::Wmv | Self::Ts => FormatCategory::Video,
            Self::Mp3 | Self::M4a | Self::Aac | Self::Wav | Self::Flac | Self::Ogg | Self::Opus | Self::Aiff | Self::Wma => FormatCategory::Audio,
            Self::Pdf | Self::Docx | Self::Txt | Self::Md | Self::Html | Self::Csv | Self::Tsv | Self::Json | Self::Epub => FormatCategory::Document,
            Self::Srt | Self::Vtt | Self::Ass => FormatCategory::Subtitle,
            Self::Zip | Self::SevenZ | Self::Tar | Self::Gz | Self::Rar => FormatCategory::Archive,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Jpg => "JPG",
            Self::Png => "PNG",
            Self::Webp => "WEBP",
            Self::Heic => "HEIC",
            Self::Tiff => "TIFF",
            Self::Svg => "SVG",
            Self::Avif => "AVIF",
            Self::Bmp => "BMP",
            Self::Ico => "ICO",
            Self::Gif => "GIF",
            Self::Mp3 => "MP3",
            Self::M4a => "M4A",
            Self::Aac => "AAC",
            Self::Wav => "WAV",
            Self::Flac => "FLAC",
            Self::Ogg => "OGG",
            Self::Opus => "OPUS",
            Self::Aiff => "AIFF",
            Self::Wma => "WMA",
            Self::Mp4 => "MP4",
            Self::M4v => "M4V",
            Self::Mov => "MOV",
            Self::Mkv => "MKV",
            Self::Webm => "WEBM",
            Self::Avi => "AVI",
            Self::Wmv => "WMV",
            Self::Ts => "TS",
            Self::Pdf => "PDF",
            Self::Docx => "DOCX",
            Self::Txt => "TXT",
            Self::Md => "MD",
            Self::Html => "HTML",
            Self::Csv => "CSV",
            Self::Tsv => "TSV",
            Self::Json => "JSON",
            Self::Epub => "EPUB",
            Self::Srt => "SRT",
            Self::Vtt => "VTT",
            Self::Ass => "ASS",
            Self::Zip => "ZIP",
            Self::SevenZ => "7Z",
            Self::Tar => "TAR",
            Self::Gz => "GZIP",
            Self::Rar => "RAR",
        }
    }

    pub fn file_extension(self) -> &'static str {
        match self {
            Self::Jpg => "jpg",
            Self::Png => "png",
            Self::Webp => "webp",
            Self::Heic => "heic",
            Self::Tiff => "tiff",
            Self::Svg => "svg",
            Self::Avif => "avif",
            Self::Bmp => "bmp",
            Self::Ico => "ico",
            Self::Gif => "gif",
            Self::Mp3 => "mp3",
            Self::M4a => "m4a",
            Self::Aac => "aac",
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Ogg => "ogg",
            Self::Opus => "opus",
            Self::Aiff => "aiff",
            Self::Wma => "wma",
            Self::Mp4 => "mp4",
            Self::M4v => "m4v",
            Self::Mov => "mov",
            Self::Mkv => "mkv",
            Self::Webm => "webm",
            Self::Avi => "avi",
            Self::Wmv => "wmv",
            Self::Ts => "ts",
            Self::Pdf => "pdf",
            Self::Docx => "docx",
            Self::Txt => "txt",
            Self::Md => "md",
            Self::Html => "html",
            Self::Csv => "csv",
            Self::Tsv => "tsv",
            Self::Json => "json",
            Self::Epub => "epub",
            Self::Srt => "srt",
            Self::Vtt => "vtt",
            Self::Ass => "ass",
            Self::Zip => "zip",
            Self::SevenZ => "7z",
            Self::Tar => "tar",
            Self::Gz => "tar.gz",
            Self::Rar => "rar",
        }
    }

    pub fn aliases(self) -> &'static [&'static str] {
        match self {
            Self::Jpg => &["jpg", "jpeg", "jpe", "jfif"],
            Self::Png => &["png"],
            Self::Webp => &["webp"],
            Self::Heic => &["heic", "heif"],
            Self::Tiff => &["tiff", "tif"],
            Self::Svg => &["svg"],
            Self::Avif => &["avif"],
            Self::Bmp => &["bmp"],
            Self::Ico => &["ico"],
            Self::Gif => &["gif"],
            Self::Mp3 => &["mp3"],
            Self::M4a => &["m4a", "m4b"],
            Self::Aac => &["aac"],
            Self::Wav => &["wav"],
            Self::Flac => &["flac"],
            Self::Ogg => &["ogg"],
            Self::Opus => &["opus"],
            Self::Aiff => &["aiff", "aif"],
            Self::Wma => &["wma"],
            Self::Mp4 => &["mp4"],
            Self::M4v => &["m4v"],
            Self::Mov => &["mov", "qt"],
            Self::Mkv => &["mkv"],
            Self::Webm => &["webm"],
            Self::Avi => &["avi"],
            Self::Wmv => &["wmv"],
            Self::Ts => &["ts", "mts", "m2ts"],
            Self::Pdf => &["pdf"],
            Self::Docx => &["docx"],
            Self::Txt => &["txt", "text", "log"],
            Self::Md => &["md", "markdown"],
            Self::Html => &["html", "htm"],
            Self::Csv => &["csv"],
            Self::Tsv => &["tsv"],
            Self::Json => &["json"],
            Self::Epub => &["epub"],
            Self::Srt => &["srt"],
            Self::Vtt => &["vtt"],
            Self::Ass => &["ass", "ssa"],
            Self::Zip => &["zip"],
            Self::SevenZ => &["7z"],
            Self::Tar => &["tar"],
            Self::Gz => &["gz", "tgz"],
            Self::Rar => &["rar"],
        }
    }

    pub fn detect(path: &Path) -> Option<FileFormat> {
        let name = path.file_name()?.to_string_lossy().to_lowercase();
        if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
            return Some(Self::Gz);
        }
        let ext = path.extension()?.to_string_lossy().to_lowercase();
        if ext.is_empty() {
            return None;
        }
        Self::ALL.iter().copied().find(|f| f.aliases().contains(&ext.as_str()))
    }
}

pub enum ConversionMatrix {}

impl ConversionMatrix {
    pub fn targets_for(source: FileFormat) -> Vec<FileFormat> {
        let mut list: Vec<FileFormat> = match source {
            FileFormat::Jpg | FileFormat::Png => {
                let mut v = FileFormat::IMAGE_TARGETS.to_vec();
                v.push(FileFormat::Docx);
                v
            }
            FileFormat::Webp | FileFormat::Heic | FileFormat::Tiff | FileFormat::Svg | FileFormat::Avif | FileFormat::Bmp | FileFormat::Ico => {
                FileFormat::IMAGE_TARGETS.to_vec()
            }
            FileFormat::Mp3 | FileFormat::M4a | FileFormat::Aac | FileFormat::Wav | FileFormat::Flac | FileFormat::Ogg | FileFormat::Opus | FileFormat::Aiff | FileFormat::Wma => {
                FileFormat::AUDIO.to_vec()
            }
            FileFormat::Mp4 | FileFormat::M4v | FileFormat::Mov | FileFormat::Mkv | FileFormat::Webm | FileFormat::Avi | FileFormat::Wmv | FileFormat::Ts => {
                let mut v = FileFormat::VIDEO.to_vec();
                v.push(FileFormat::Gif);
                v.push(FileFormat::Mp3);
                v
            }
            FileFormat::Gif => FileFormat::VIDEO.to_vec(),
            FileFormat::Pdf => vec![FileFormat::Docx, FileFormat::Jpg, FileFormat::Png, FileFormat::Txt],
            FileFormat::Txt => vec![FileFormat::Pdf, FileFormat::Jpg, FileFormat::Png, FileFormat::Srt, FileFormat::Vtt, FileFormat::Ass],
            FileFormat::Md => vec![FileFormat::Pdf, FileFormat::Html, FileFormat::Txt, FileFormat::Docx],
            FileFormat::Html => vec![FileFormat::Pdf, FileFormat::Txt, FileFormat::Md],
            FileFormat::Csv => vec![FileFormat::Pdf, FileFormat::Json, FileFormat::Tsv, FileFormat::Txt],
            FileFormat::Tsv => vec![FileFormat::Pdf, FileFormat::Csv, FileFormat::Json],
            FileFormat::Json => vec![FileFormat::Csv, FileFormat::Txt, FileFormat::Pdf],
            FileFormat::Epub => vec![FileFormat::Pdf, FileFormat::Txt],
            FileFormat::Srt | FileFormat::Vtt | FileFormat::Ass => {
                let mut v = FileFormat::SUBTITLES.to_vec();
                v.push(FileFormat::Txt);
                v
            }
            FileFormat::Docx => vec![FileFormat::Txt, FileFormat::Pdf],
            FileFormat::Zip | FileFormat::SevenZ | FileFormat::Tar | FileFormat::Gz => {
                FileFormat::ARCHIVE_TARGETS.to_vec()
            }
            FileFormat::Rar => vec![],
        };
        list.retain(|f| *f != source);
        list
    }

    pub fn common_targets(sources: &[FileFormat]) -> Vec<FileFormat> {
        let Some(&first) = sources.first() else {
            return Vec::new();
        };
        let mut common = Self::targets_for(first);
        for &src in &sources[1..] {
            let next: HashSet<FileFormat> = Self::targets_for(src).into_iter().collect();
            common.retain(|f| next.contains(f));
        }
        common
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolID {
    Compress,
    EditMetadata,
    EditImage,
    FrameImage,
    CropImage,
    RedactImage,
    ResizeImage,
    RotateImage,
    CreatePDF,
    CreateCollage,
    TrimVideo,
    CropVideo,
    ChangeVideoSpeed,
    JoinVideos,
    VideoSnapshots,
    SplitVideo,
    RedactVideo,
    NormalizeAudio,
    AudioToVideo,
    TrimAudio,
    AudioChannels,
    RedactAudio,
    AnnotatePDF,
    MergePDF,
    OrganizePDF,
    SplitPDF,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolArity {
    Single,
    Multiple,
    Any,
}

impl ToolID {
    pub const ALL: &'static [ToolID] = &[
        Self::Compress,
        Self::EditMetadata,
        Self::EditImage,
        Self::FrameImage,
        Self::CropImage,
        Self::RedactImage,
        Self::ResizeImage,
        Self::RotateImage,
        Self::CreatePDF,
        Self::CreateCollage,
        Self::TrimVideo,
        Self::CropVideo,
        Self::ChangeVideoSpeed,
        Self::JoinVideos,
        Self::VideoSnapshots,
        Self::SplitVideo,
        Self::RedactVideo,
        Self::NormalizeAudio,
        Self::AudioToVideo,
        Self::TrimAudio,
        Self::AudioChannels,
        Self::RedactAudio,
        Self::AnnotatePDF,
        Self::MergePDF,
        Self::OrganizePDF,
        Self::SplitPDF,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Compress => "compress",
            Self::EditMetadata => "editMetadata",
            Self::EditImage => "editImage",
            Self::FrameImage => "frameImage",
            Self::CropImage => "cropImage",
            Self::RedactImage => "redactImage",
            Self::ResizeImage => "resizeImage",
            Self::RotateImage => "rotateImage",
            Self::CreatePDF => "createPDF",
            Self::CreateCollage => "createCollage",
            Self::TrimVideo => "trimVideo",
            Self::CropVideo => "cropVideo",
            Self::ChangeVideoSpeed => "changeVideoSpeed",
            Self::JoinVideos => "joinVideos",
            Self::VideoSnapshots => "videoSnapshots",
            Self::SplitVideo => "splitVideo",
            Self::RedactVideo => "redactVideo",
            Self::NormalizeAudio => "normalizeAudio",
            Self::AudioToVideo => "audioToVideo",
            Self::TrimAudio => "trimAudio",
            Self::AudioChannels => "audioChannels",
            Self::RedactAudio => "redactAudio",
            Self::AnnotatePDF => "annotatePDF",
            Self::MergePDF => "mergePDF",
            Self::OrganizePDF => "organizePDF",
            Self::SplitPDF => "splitPDF",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Compress => "Compress",
            Self::EditMetadata => "Edit metadata",
            Self::EditImage => "Edit photo",
            Self::FrameImage => "Add a background",
            Self::CropImage => "Crop image",
            Self::RedactImage => "Redact photo",
            Self::ResizeImage => "Resize images",
            Self::RotateImage => "Rotate & flip",
            Self::CreatePDF => "Create a PDF",
            Self::CreateCollage => "Create a collage",
            Self::TrimVideo => "Trim video",
            Self::CropVideo => "Crop video",
            Self::ChangeVideoSpeed => "Change video speed",
            Self::JoinVideos => "Join videos",
            Self::VideoSnapshots => "Save video frames",
            Self::SplitVideo => "Split video",
            Self::RedactVideo => "Redact video",
            Self::NormalizeAudio => "Normalize volume",
            Self::AudioToVideo => "Audio visualizer",
            Self::TrimAudio => "Trim audio",
            Self::AudioChannels => "Audio channels",
            Self::RedactAudio => "Bleep audio",
            Self::AnnotatePDF => "Edit PDF",
            Self::MergePDF => "Merge PDFs",
            Self::OrganizePDF => "Organize PDF pages",
            Self::SplitPDF => "Split PDF",
        }
    }

    pub fn radial_label(self) -> &'static str {
        match self {
            Self::Compress => "COMPRESS",
            Self::EditMetadata => "METADATA",
            Self::EditImage => "EDIT",
            Self::FrameImage => "ADD BG",
            Self::CropImage | Self::CropVideo => "CROP",
            Self::RedactImage | Self::RedactVideo => "REDACT",
            Self::ResizeImage => "RESIZE",
            Self::RotateImage => "ROTATE",
            Self::CreatePDF => "PDF",
            Self::CreateCollage => "COLLAGE",
            Self::TrimVideo | Self::TrimAudio => "TRIM",
            Self::ChangeVideoSpeed => "SPEED",
            Self::JoinVideos => "JOIN",
            Self::VideoSnapshots => "FRAMES",
            Self::SplitVideo | Self::SplitPDF => "SPLIT",
            Self::NormalizeAudio => "NORMALIZE",
            Self::AudioToVideo => "VISUALIZE",
            Self::AudioChannels => "CHANNELS",
            Self::RedactAudio => "BLEEP",
            Self::AnnotatePDF => "EDIT PDF",
            Self::MergePDF => "MERGE",
            Self::OrganizePDF => "ORGANIZE",
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::Compress => "compress",
            Self::EditMetadata => "tag",
            Self::EditImage => "sliders",
            Self::FrameImage => "frame",
            Self::CropImage | Self::CropVideo => "crop",
            Self::RedactImage => "eye-off",
            Self::RedactVideo => "video-off",
            Self::ResizeImage => "maximize",
            Self::RotateImage => "rotate-cw",
            Self::CreatePDF => "file-text",
            Self::CreateCollage => "layout-grid",
            Self::TrimVideo | Self::TrimAudio => "scissors",
            Self::ChangeVideoSpeed => "gauge",
            Self::JoinVideos => "link",
            Self::VideoSnapshots => "camera",
            Self::SplitVideo | Self::SplitPDF => "split",
            Self::NormalizeAudio => "waveform",
            Self::AudioToVideo => "sparkles",
            Self::AudioChannels => "headphones",
            Self::RedactAudio => "volume-x",
            Self::AnnotatePDF => "pen-tool",
            Self::MergePDF => "files",
            Self::OrganizePDF => "layers",
        }
    }

    pub fn supports_category(self, cat: FormatCategory) -> bool {
        match self {
            Self::Compress | Self::EditMetadata => {
                matches!(cat, FormatCategory::Image | FormatCategory::Video | FormatCategory::Audio | FormatCategory::Document)
            }
            Self::EditImage | Self::FrameImage | Self::CropImage | Self::RedactImage | Self::ResizeImage | Self::RotateImage | Self::CreatePDF | Self::CreateCollage => {
                cat == FormatCategory::Image
            }
            Self::TrimVideo | Self::CropVideo | Self::ChangeVideoSpeed | Self::JoinVideos | Self::VideoSnapshots | Self::SplitVideo | Self::RedactVideo => {
                cat == FormatCategory::Video
            }
            Self::NormalizeAudio | Self::AudioToVideo | Self::TrimAudio | Self::AudioChannels | Self::RedactAudio => {
                cat == FormatCategory::Audio
            }
            Self::AnnotatePDF | Self::MergePDF | Self::OrganizePDF | Self::SplitPDF => {
                cat == FormatCategory::Document
            }
        }
    }

    pub fn arity(self) -> ToolArity {
        match self {
            Self::Compress | Self::EditMetadata | Self::ResizeImage | Self::RotateImage | Self::CreatePDF | Self::MergePDF | Self::OrganizePDF => {
                ToolArity::Any
            }
            Self::CreateCollage | Self::JoinVideos => ToolArity::Multiple,
            _ => ToolArity::Single,
        }
    }

    pub fn applies_to(self, formats: &[FileFormat]) -> bool {
        if formats.is_empty() {
            return false;
        }
        let categories: HashSet<FormatCategory> = formats.iter().map(|f| f.category()).collect();
        if categories.len() != 1 {
            return false;
        }
        let category = *categories.iter().next().unwrap();
        if !self.supports_category(category) {
            return false;
        }
        if category == FormatCategory::Document {
            if !formats.iter().all(|f| *f == FileFormat::Pdf) {
                return false;
            }
        }
        if category == FormatCategory::Video && formats.contains(&FileFormat::Gif) && self != Self::Compress && self != Self::EditMetadata {
            return false;
        }
        match self.arity() {
            ToolArity::Single => formats.len() == 1,
            ToolArity::Multiple => formats.len() >= 2,
            ToolArity::Any => true,
        }
    }

    pub fn available_for(formats: &[FileFormat]) -> Vec<ToolID> {
        Self::ALL.iter().copied().filter(|t| t.applies_to(formats)).collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FileActionId {
    Reveal,
    Copy,
    Paths,
    Duplicate,
    Hash,
}

impl FileActionId {
    pub const ALL: &'static [FileActionId] = &[
        Self::Reveal,
        Self::Copy,
        Self::Paths,
        Self::Duplicate,
        Self::Hash,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Reveal => "reveal",
            Self::Copy => "copy",
            Self::Paths => "paths",
            Self::Duplicate => "duplicate",
            Self::Hash => "hash",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Reveal => "Reveal",
            Self::Copy => "Copy Files",
            Self::Paths => "Copy Paths",
            Self::Duplicate => "Duplicate",
            Self::Hash => "SHA-256",
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::Reveal => "folder",
            Self::Copy => "copy",
            Self::Paths => "link",
            Self::Duplicate => "file-plus",
            Self::Hash => "hash",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RadialAction {
    Convert { target: FileFormat },
    Tool { tool: ToolID },
    FileAction { action: FileActionId },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RadialItem {
    pub id: String,
    pub action: RadialAction,
    pub label: String,
    pub detail: String,
    pub symbol: String,
}

impl RadialItem {
    pub fn from_format(fmt: FileFormat) -> Self {
        Self {
            id: format!("convert:{}", fmt.file_extension()),
            action: RadialAction::Convert { target: fmt },
            label: fmt.display_name().to_string(),
            detail: format!("Convert to {}", fmt.display_name()),
            symbol: fmt.category().symbol().to_string(),
        }
    }

    pub fn from_tool(tool: ToolID) -> Self {
        Self {
            id: format!("tool:{}", tool.title()),
            action: RadialAction::Tool { tool },
            label: tool.radial_label().to_string(),
            detail: tool.title().to_string(),
            symbol: tool.symbol().to_string(),
        }
    }

    pub fn from_file_action(action: FileActionId) -> Self {
        Self {
            id: format!("action:{}", action.label()),
            action: RadialAction::FileAction { action },
            label: action.label().to_string(),
            detail: action.label().to_string(),
            symbol: action.symbol().to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum JobStatus {
    Waiting,
    Running,
    Done,
    Cancelled,
    Failed { message: String },
}

impl JobStatus {
    pub fn is_finished(&self) -> bool {
        matches!(self, Self::Done | Self::Cancelled | Self::Failed { .. })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobInfo {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub symbol: String,
    pub progress: f64,
    pub status: JobStatus,
    pub outputs: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CompanionPhase {
    Watching,
    Received,
    Processing,
    Delivering,
    Success,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompanionStatePayload {
    pub phase: CompanionPhase,
    pub gaze: f64,
    pub caption: String,
}

impl CompanionStatePayload {
    pub fn caption_for(phase: CompanionPhase) -> &'static str {
        match phase {
            CompanionPhase::Watching => "Choose a format — I’m ready",
            CompanionPhase::Received => "Got it!",
            CompanionPhase::Processing => "Making it happen…",
            CompanionPhase::Delivering => "Here you go…",
            CompanionPhase::Success => "Done. Your file is ready.",
            CompanionPhase::Failed => "Something needs a look.",
            CompanionPhase::Cancelled => "Stopped. Your original is safe.",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WheelPresentationPayload {
    pub visible: bool,
    pub interactive: bool,
    pub advanced: bool,
    pub actions_mode: bool,
    pub files: Vec<String>,
    pub items: Vec<RadialItem>,
    pub highlighted: Option<usize>,
    pub title: String,
    pub empty_message: String,
    pub empty_detail: String,
    pub center_x: f64,
    pub center_y: f64,
    pub wheel_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetadataField {
    pub id: String,
    pub group: String,
    pub key: String,
    pub value: String,
    pub editable: bool,
    pub sensitive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfoData {
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub frame_rate: f64,
    pub has_audio: bool,
    pub has_video: bool,
    pub estimated_bitrate: f64,
    pub channel_count: u32,
    pub sample_rate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoAdjustments {
    pub exposure: f64,
    pub brightness: f64,
    pub contrast: f64,
    pub highlights: f64,
    pub shadows: f64,
    pub saturation: f64,
    pub vibrance: f64,
    pub temperature: f64,
    pub tint: f64,
    pub sharpness: f64,
    pub clarity: f64,
    pub dehaze: f64,
    pub noise_reduction: f64,
    pub grain: f64,
    pub vignette: f64,
    pub sepia: f64,
    pub monochrome: bool,
}

impl Default for PhotoAdjustments {
    fn default() -> Self {
        Self {
            exposure: 0.0,
            brightness: 0.0,
            contrast: 1.0,
            highlights: 1.0,
            shadows: 0.0,
            saturation: 1.0,
            vibrance: 0.0,
            temperature: 6500.0,
            tint: 0.0,
            sharpness: 0.0,
            clarity: 0.0,
            dehaze: 0.0,
            noise_reduction: 0.0,
            grain: 0.0,
            vignette: 0.0,
            sepia: 0.0,
            monochrome: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RectNorm {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RedactionStyle {
    Solid,
    Blur,
    Pixelate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RedactionBox {
    pub id: String,
    pub rect: RectNorm,
    pub style: RedactionStyle,
    pub color: String,
    pub start: f64,
    pub end: Option<f64>,
    pub label: String,
}

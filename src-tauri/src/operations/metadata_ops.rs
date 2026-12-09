use crate::engines::{ffmpeg, image_engine};
use crate::models::{FileFormat, FormatCategory, MetadataField};
use crate::operations::{pdf_ops, video_ops};
use crate::paths::file_name;
use little_exif::exif_tag::ExifTag;
use little_exif::metadata::Metadata as LittleExifMetadata;
use lopdf::{Object, StringFormat};
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;

const SENSITIVE_GROUPS: &[&str] = &["GPS", "Exif", "MakerApple", "TIFF", "IPTC", "XMP"];
const EDITABLE_IMAGE_KEYS: &[&str] = &[
    "Artist",
    "Copyright",
    "ImageDescription",
    "Software",
    "Make",
    "Model",
    "UserComment",
    "DateTimeOriginal",
    "DateTimeDigitized",
    "DateTime",
    "LensModel",
];

fn format_bytes_human(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub fn file_fields(path: &Path) -> Vec<MetadataField> {
    let mut fields = vec![MetadataField {
        id: "file.name".into(),
        group: "File".into(),
        key: "Name".into(),
        value: file_name(path),
        editable: false,
        sensitive: false,
    }];
    if let Ok(meta) = fs::metadata(path) {
        fields.push(MetadataField {
            id: "file.size".into(),
            group: "File".into(),
            key: "Size".into(),
            value: format_bytes_human(meta.len()),
            editable: false,
            sensitive: false,
        });
    }
    fields
}

pub fn read_metadata(path: &Path, ffmpeg_path: &str) -> Vec<MetadataField> {
    let Some(fmt) = FileFormat::detect(path) else {
        return file_fields(path);
    };
    match fmt.category() {
        FormatCategory::Image => read_image_metadata(path),
        FormatCategory::Audio | FormatCategory::Video => read_av_metadata(path, ffmpeg_path),
        FormatCategory::Document if fmt == FileFormat::Pdf => read_pdf_metadata(path),
        _ => file_fields(path),
    }
}

fn read_image_metadata(path: &Path) -> Vec<MetadataField> {
    let mut fields = file_fields(path);
    if let Ok(dims) = image::image_dimensions(path) {
        fields.push(MetadataField {
            id: "Image.PixelWidth".into(),
            group: "Image".into(),
            key: "PixelWidth".into(),
            value: dims.0.to_string(),
            editable: false,
            sensitive: false,
        });
        fields.push(MetadataField {
            id: "Image.PixelHeight".into(),
            group: "Image".into(),
            key: "PixelHeight".into(),
            value: dims.1.to_string(),
            editable: false,
            sensitive: false,
        });
    }

    if let Ok(file) = fs::File::open(path) {
        let mut br = std::io::BufReader::new(file);
        if let Ok(exif_data) = exif::Reader::new().read_from_container(&mut br) {
            for field in exif_data.fields() {
                let key = field.tag.to_string();
                let group = if key.starts_with("GPS") {
                    "GPS".to_string()
                } else if matches!(key.as_str(), "Make" | "Model" | "Software" | "Artist" | "Copyright" | "ImageDescription" | "DateTime" | "Orientation") {
                    "TIFF".to_string()
                } else {
                    "Exif".to_string()
                };
                let val = field.display_value().with_unit(field).to_string();
                let id = format!("{group}.{key}");
                if fields.iter().any(|f| f.id == id) {
                    continue;
                }
                fields.push(MetadataField {
                    id,
                    group: group.clone(),
                    key: key.clone(),
                    value: val,
                    editable: EDITABLE_IMAGE_KEYS.contains(&key.as_str()),
                    sensitive: SENSITIVE_GROUPS.contains(&group.as_str()),
                });
            }
        }
    }

    // Ensure common editable EXIF fields exist or can be read via little_exif
    if let Ok(meta) = LittleExifMetadata::new_from_path(path) {
        for tag in &meta {
            let (group, key, val) = match tag {
                ExifTag::Artist(v) => ("TIFF", "Artist", v.clone()),
                ExifTag::Copyright(v) => ("TIFF", "Copyright", v.clone()),
                ExifTag::ImageDescription(v) => ("TIFF", "ImageDescription", v.clone()),
                ExifTag::Software(v) => ("TIFF", "Software", v.clone()),
                ExifTag::Make(v) => ("TIFF", "Make", v.clone()),
                ExifTag::Model(v) => ("TIFF", "Model", v.clone()),
                ExifTag::DateTimeOriginal(v) => ("Exif", "DateTimeOriginal", v.clone()),
                ExifTag::LensModel(v) => ("Exif", "LensModel", v.clone()),
                _ => continue,
            };
            let id = format!("{group}.{key}");
            if !fields.iter().any(|f| f.id == id) {
                fields.push(MetadataField {
                    id,
                    group: group.into(),
                    key: key.into(),
                    value: val,
                    editable: true,
                    sensitive: true,
                });
            }
        }
    }
    fields
}

fn read_av_metadata(path: &Path, ffmpeg_path: &str) -> Vec<MetadataField> {
    let mut fields = file_fields(path);
    let info = video_ops::probe_media_info(path, ffmpeg_path);
    if info.duration > 0.0 {
        fields.push(MetadataField {
            id: "media.duration".into(),
            group: "Media".into(),
            key: "Duration".into(),
            value: format_clock(info.duration),
            editable: false,
            sensitive: false,
        });
    }
    if info.has_video {
        fields.push(MetadataField {
            id: "media.size".into(),
            group: "Media".into(),
            key: "Dimensions".into(),
            value: format!("{} × {}", info.width, info.height),
            editable: false,
            sensitive: false,
        });
    }
    if info.frame_rate > 0.0 {
        fields.push(MetadataField {
            id: "media.fps".into(),
            group: "Media".into(),
            key: "Frame rate".into(),
            value: format!("{:.2} fps", info.frame_rate),
            editable: false,
            sensitive: false,
        });
    }
    if info.channel_count > 0 {
        fields.push(MetadataField {
            id: "media.channels".into(),
            group: "Media".into(),
            key: "Channels".into(),
            value: info.channel_count.to_string(),
            editable: false,
            sensitive: false,
        });
    }
    if info.sample_rate > 0.0 {
        fields.push(MetadataField {
            id: "media.rate".into(),
            group: "Media".into(),
            key: "Sample rate".into(),
            value: format!("{} Hz", info.sample_rate as u32),
            editable: false,
            sensitive: false,
        });
    }

    if let Some(probe) = ffmpeg::resolve_ffprobe(ffmpeg_path) {
        let mut cmd = std::process::Command::new(probe);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        if let Ok(out) = cmd
            .args(["-v", "error", "-show_entries", "format_tags:stream_tags:chapters", "-of", "json"])
            .arg(path)
            .output()
        {
            if out.status.success() {
                if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                    if let Some(tags) = json.get("format").and_then(|f| f.get("tags")).and_then(|t| t.as_object()) {
                        for (k, v) in tags {
                            let val = v.as_str().map(String::from).unwrap_or_else(|| v.to_string());
                            fields.push(MetadataField {
                                id: format!("ff.format.{k}"),
                                group: "Tags".into(),
                                key: k.clone(),
                                value: val,
                                editable: true,
                                sensitive: k.to_lowercase().contains("location"),
                            });
                        }
                    }
                    if let Some(streams) = json.get("streams").and_then(|s| s.as_array()) {
                        for (idx, st) in streams.iter().enumerate() {
                            if let Some(tags) = st.get("tags").and_then(|t| t.as_object()) {
                                for (k, v) in tags {
                                    let val = v.as_str().map(String::from).unwrap_or_else(|| v.to_string());
                                    fields.push(MetadataField {
                                        id: format!("ff.stream{idx}.{k}"),
                                        group: format!("Track {}", idx + 1),
                                        key: k.clone(),
                                        value: val,
                                        editable: false,
                                        sensitive: false,
                                    });
                                }
                            }
                        }
                    }
                    if let Some(chapters) = json.get("chapters").and_then(|c| c.as_array()) {
                        for (idx, ch) in chapters.iter().enumerate() {
                            let title = ch
                                .get("tags")
                                .and_then(|t| t.get("title"))
                                .and_then(|v| v.as_str())
                                .unwrap_or("Chapter")
                                .to_string();
                            let start = ch.get("start_time").and_then(|v| v.as_str()).unwrap_or("").to_string();
                            fields.push(MetadataField {
                                id: format!("ff.chapter{idx}"),
                                group: "Chapters".into(),
                                key: title,
                                value: start,
                                editable: false,
                                sensitive: false,
                            });
                        }
                    }
                }
            }
        }
    }
    fields
}

fn read_pdf_metadata(path: &Path) -> Vec<MetadataField> {
    let mut fields = file_fields(path);
    let Ok(doc) = pdf_ops::load_lopdf(path) else {
        return fields;
    };
    fields.push(MetadataField {
        id: "pdf.pages".into(),
        group: "Document".into(),
        key: "Pages".into(),
        value: doc.get_pages().len().to_string(),
        editable: false,
        sensitive: false,
    });
    if let Ok(info_ref) = doc.trailer.get(b"Info").and_then(|o| o.as_reference()) {
        if let Ok(dict) = doc.get_dictionary(info_ref) {
            for (k_bytes, val) in dict.iter() {
                let k = String::from_utf8_lossy(k_bytes).to_string();
                let v_str = match val {
                    Object::String(bytes, _) => String::from_utf8_lossy(bytes).to_string(),
                    Object::Name(bytes) => String::from_utf8_lossy(bytes).to_string(),
                    _ => format!("{val:?}"),
                };
                fields.push(MetadataField {
                    id: format!("pdf.{k}"),
                    group: "Document".into(),
                    key: k.clone(),
                    value: v_str,
                    editable: true,
                    sensitive: matches!(k.as_str(), "Author" | "Creator" | "Producer"),
                });
            }
        }
    }
    fields
}

pub fn write_metadata(
    source: &Path,
    edits: &[MetadataField],
    remove_all: bool,
    remove_sensitive: bool,
    destination: &Path,
    ffmpeg_path: &str,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    let fmt = FileFormat::detect(source).ok_or_else(|| format!("Could not detect format of {}.", file_name(source)))?;
    match fmt.category() {
        FormatCategory::Image => write_image_metadata(source, fmt, edits, remove_all, remove_sensitive, destination, ffmpeg_path)?,
        FormatCategory::Audio | FormatCategory::Video => write_av_metadata(source, edits, remove_all || remove_sensitive, destination, ffmpeg_path, cancel, on_progress)?,
        FormatCategory::Document if fmt == FileFormat::Pdf => write_pdf_metadata(source, edits, remove_all, remove_sensitive, destination)?,
        _ => return Err(format!("Metadata editing is not supported for {}.", fmt.display_name())),
    }
    on_progress(1.0);
    Ok(())
}

fn write_image_metadata(
    source: &Path,
    fmt: FileFormat,
    edits: &[MetadataField],
    remove_all: bool,
    remove_sensitive: bool,
    destination: &Path,
    ffmpeg_path: &str,
) -> Result<(), String> {
    if remove_all {
        // Re-encode clean pixel buffer without any EXIF/IPTC/GPS/XMP chunks
        let img = image_engine::load_image(source, None, ffmpeg_path)?;
        let out_fmt = if matches!(fmt, FileFormat::Svg | FileFormat::Heic) {
            FileFormat::Png
        } else {
            fmt
        };
        return image_engine::write_image(&img, destination, out_fmt, 0.95, ffmpeg_path);
    }

    fs::copy(source, destination).map_err(|e| format!("Failed copying image for metadata edit: {e}"))?;
    let mut meta = LittleExifMetadata::new_from_path(destination).unwrap_or_else(|_| LittleExifMetadata::new());

    if remove_sensitive {
        let sensitive_tags = [
            ExifTag::GPSLatitude(vec![]),
            ExifTag::GPSLatitudeRef(String::new()),
            ExifTag::GPSLongitude(vec![]),
            ExifTag::GPSLongitudeRef(String::new()),
            ExifTag::GPSAltitude(vec![]),
            ExifTag::GPSTimeStamp(vec![]),
            ExifTag::GPSDateStamp(String::new()),
            ExifTag::Make(String::new()),
            ExifTag::Model(String::new()),
            ExifTag::Software(String::new()),
            ExifTag::Artist(String::new()),
            ExifTag::LensModel(String::new()),
            ExifTag::UserComment(vec![]),
        ];
        for tag in sensitive_tags {
            meta.remove_tag(tag);
        }
    }

    for edit in edits {
        if !edit.editable || (remove_sensitive && edit.sensitive) {
            continue;
        }
        let val = edit.value.clone();
        match edit.key.as_str() {
            "Artist" => if val.is_empty() { meta.remove_tag(ExifTag::Artist(String::new())); } else { meta.set_tag(ExifTag::Artist(val)); },
            "Copyright" => if val.is_empty() { meta.remove_tag(ExifTag::Copyright(String::new())); } else { meta.set_tag(ExifTag::Copyright(val)); },
            "ImageDescription" => if val.is_empty() { meta.remove_tag(ExifTag::ImageDescription(String::new())); } else { meta.set_tag(ExifTag::ImageDescription(val)); },
            "Software" => if val.is_empty() { meta.remove_tag(ExifTag::Software(String::new())); } else { meta.set_tag(ExifTag::Software(val)); },
            "Make" => if val.is_empty() { meta.remove_tag(ExifTag::Make(String::new())); } else { meta.set_tag(ExifTag::Make(val)); },
            "Model" => if val.is_empty() { meta.remove_tag(ExifTag::Model(String::new())); } else { meta.set_tag(ExifTag::Model(val)); },
            "DateTimeOriginal" => if val.is_empty() { meta.remove_tag(ExifTag::DateTimeOriginal(String::new())); } else { meta.set_tag(ExifTag::DateTimeOriginal(val)); },
            "LensModel" => if val.is_empty() { meta.remove_tag(ExifTag::LensModel(String::new())); } else { meta.set_tag(ExifTag::LensModel(val)); },
            _ => {}
        }
    }

    meta.write_to_file(destination)
        .map_err(|e| format!("Could not update image EXIF metadata: {e}"))?;
    Ok(())
}

fn write_av_metadata(
    source: &Path,
    edits: &[MetadataField],
    remove_all: bool,
    destination: &Path,
    ffmpeg_path: &str,
    cancel: &AtomicBool,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    let mut args = vec![
        "-i".to_string(),
        source.to_string_lossy().to_string(),
        "-map".to_string(),
        "0".to_string(),
        "-c".to_string(),
        "copy".to_string(),
    ];
    if remove_all {
        args.extend(["-map_metadata".into(), "-1".into(), "-map_chapters".into(), "-1".into()]);
    } else {
        args.extend(["-map_metadata".into(), "0".into()]);
        for edit in edits {
            if edit.editable && edit.id.starts_with("ff.format.") {
                args.push("-metadata".into());
                args.push(format!("{}={}", edit.key, edit.value));
            }
        }
    }
    args.push(destination.to_string_lossy().to_string());
    let duration = ffmpeg::probe_duration(ffmpeg_path, source);
    ffmpeg::run_streaming(ffmpeg_path, &args, "Writing metadata", duration, cancel, on_progress)
}

fn write_pdf_metadata(
    source: &Path,
    edits: &[MetadataField],
    remove_all: bool,
    remove_sensitive: bool,
    destination: &Path,
) -> Result<(), String> {
    let mut doc = pdf_ops::load_lopdf(source)?;
    if remove_all {
        if let Ok(info_ref) = doc.trailer.get(b"Info").and_then(|o| o.as_reference()) {
            doc.objects.remove(&info_ref);
        }
        doc.trailer.remove(b"Info");
    } else {
        let info_id = if let Ok(r) = doc.trailer.get(b"Info").and_then(|o| o.as_reference()) {
            r
        } else {
            let new_id = doc.add_object(lopdf::dictionary! {});
            doc.trailer.set("Info", new_id);
            new_id
        };
        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(info_id) {
            if remove_sensitive {
                dict.remove(b"Author");
                dict.remove(b"Creator");
                dict.remove(b"Producer");
            }
            for edit in edits {
                if !edit.editable || !edit.id.starts_with("pdf.") || (remove_sensitive && edit.sensitive) {
                    continue;
                }
                let key = &edit.id[4..];
                if edit.value.is_empty() {
                    dict.remove(key.as_bytes());
                } else {
                    dict.set(
                        key.as_bytes(),
                        Object::String(edit.value.as_bytes().to_vec(), StringFormat::Literal),
                    );
                }
            }
        }
    }
    doc.save(destination).map_err(|e| format!("Failed writing PDF metadata: {e}"))?;
    Ok(())
}

fn format_clock(seconds: f64) -> String {
    let clamped = seconds.max(0.0);
    let mins = (clamped as u64) / 60;
    let secs = clamped - (mins * 60) as f64;
    format!("{mins}:{secs:05.2}")
}

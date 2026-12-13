use crate::engines::image_engine;
use crate::paths::{file_name, stripped_base_name, unique_url};
use image::codecs::png::PngEncoder;
use image::{DynamicImage, ImageEncoder, RgbaImage};
use lopdf::{Bookmark, Document, Object, ObjectId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfPageRef {
    pub id: String,
    pub source_index: usize, // 0-based
    pub rotation: i32,       // 0, 90, 180, 270
    pub source_path: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PdfSplitMode {
    EveryPage,
    EveryN,
    Ranges,
}

pub fn load_lopdf(path: &Path) -> Result<Document, String> {
    let doc = Document::load(path).map_err(|_| format!("Could not read {}.", file_name(path)))?;
    if doc.is_encrypted() {
        return Err(format!("{} is password protected.", file_name(path)));
    }
    if doc.get_pages().is_empty() {
        return Err("The PDF has no pages.".into());
    }
    Ok(doc)
}

pub fn pdf_page_count(path: &Path) -> Result<usize, String> {
    let doc = load_lopdf(path)?;
    Ok(doc.get_pages().len())
}

pub fn extract_all_text(path: &Path) -> Result<String, String> {
    let _ = load_lopdf(path)?;
    if let Ok(text) = pdf_extract::extract_text(path) {
        if !text.trim().is_empty() {
            return Ok(text);
        }
    }
    let doc = load_lopdf(path)?;
    let pages: Vec<u32> = (1..=doc.get_pages().len() as u32).collect();
    doc.extract_text(&pages)
        .map_err(|e| format!("Could not extract PDF text: {e}"))
}

pub fn render_pdf_page(path: &Path, page_index: usize, dpi: f64) -> Result<DynamicImage, String> {
    use hayro::hayro_interpret::InterpreterSettings;
    use hayro::hayro_syntax::{LoadPdfError, Pdf};
    use hayro::vello_cpu::color::palette::css::WHITE;
    use hayro::vello_cpu::peniko::ImageAlphaType;
    use hayro::{render, PixmapSettings, RenderCache, RenderSettings};

    let pdf_raw = fs::read(path).map_err(|_| format!("Could not read {}.", file_name(path)))?;
    if pdf_raw.is_empty() || pdf_raw.len() as u64 > crate::paths::MAX_PDF_EDITOR_BYTES {
        return Err(format!("{} is empty or exceeds size limit.", file_name(path)));
    }
    let pdf = Pdf::new(pdf_raw).map_err(|e| match e {
        LoadPdfError::Decryption(_) => format!("{} is password protected.", file_name(path)),
        LoadPdfError::Invalid => format!("Could not parse PDF {}.", file_name(path)),
    })?;

    let pages = pdf.pages();
    let page = pages
        .get(page_index)
        .ok_or_else(|| format!("PDF page {} is out of range.", page_index + 1))?;

    let scale = (dpi / 72.0).clamp(0.2, 6.0) as f32;
    let (rw, rh) = page.render_dimensions();
    let pw = ((rw * scale).round().max(1.0) as u32).min(16_384);
    let ph = ((rh * scale).round().max(1.0) as u32).min(16_384);
    image_engine::validate_dimensions(pw, ph)?;

    let cache = RenderCache::new();
    let interp = InterpreterSettings::default();
    let r_set = RenderSettings::default();
    let p_set = PixmapSettings {
        x_scale: scale,
        y_scale: scale,
        bg_color: WHITE,
    };
    let pixmap = render(page, &cache, &interp, &r_set, &p_set);
    let w = pixmap.width() as u32;
    let h = pixmap.height() as u32;
    let rgba_bytes = pixmap.take_rgba8(ImageAlphaType::Alpha);
    let rgba = RgbaImage::from_raw(w, h, rgba_bytes)
        .ok_or_else(|| "Decoded PDF page buffer invalid.".to_string())?;
    Ok(DynamicImage::ImageRgba8(rgba))
}

pub fn render_pdf_thumbnail_data_url(path: &Path, page_index: usize, max_px: u32) -> Result<String, String> {
    let img = render_pdf_page(path, page_index, 96.0)?;
    let thumb = if img.width().max(img.height()) > max_px {
        img.resize(max_px, max_px, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba: RgbaImage = thumb.to_rgba8();
    let mut png_bytes = Vec::new();
    PngEncoder::new(&mut png_bytes)
        .write_image(
            rgba.as_raw(),
            rgba.width(),
            rgba.height(),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| e.to_string())?;
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(png_bytes);
    Ok(format!("data:image/png;base64,{b64}"))
}

pub fn get_page_rotations(path: &Path) -> Result<Vec<i32>, String> {
    let doc = load_lopdf(path)?;
    Ok(extract_rotations_from_doc(&doc))
}

fn extract_rotations_from_doc(doc: &Document) -> Vec<i32> {
    let pages = doc.get_pages();
    let mut result = Vec::with_capacity(pages.len());
    for (_, page_id) in pages {
        let mut rot = 0i32;
        if let Ok(dict) = doc.get_dictionary(page_id) {
            if let Ok(obj) = dict.get(b"Rotate") {
                if let Ok(v) = obj.as_i64() {
                    rot = (v as i32).rem_euclid(360);
                }
            }
        }
        result.push(rot);
    }
    result
}

/// Reads and parses the PDF once, returning page rotations and fast JPEG thumbnail data URLs.
pub fn inspect_pdf_with_thumbnails(path: &Path, max_px: u32) -> Result<(Vec<i32>, Vec<String>), String> {
    use base64::Engine;
    use hayro::hayro_interpret::InterpreterSettings;
    use hayro::hayro_syntax::{LoadPdfError, Pdf};
    use hayro::vello_cpu::color::palette::css::WHITE;
    use hayro::vello_cpu::peniko::ImageAlphaType;
    use hayro::{render, PixmapSettings, RenderCache, RenderSettings};
    use image::codecs::jpeg::JpegEncoder;

    let pdf_raw = fs::read(path).map_err(|_| format!("Could not read {}.", file_name(path)))?;
    if pdf_raw.is_empty() || pdf_raw.len() as u64 > crate::paths::MAX_PDF_EDITOR_BYTES {
        return Err(format!("{} is empty or exceeds size limit.", file_name(path)));
    }
    let doc = Document::load_mem(&pdf_raw).map_err(|_| format!("Could not read {}.", file_name(path)))?;
    if doc.is_encrypted() {
        return Err(format!("{} is password protected.", file_name(path)));
    }
    let rotations = extract_rotations_from_doc(&doc);
    let count = rotations.len();
    if count == 0 {
        return Err("The PDF has no pages.".into());
    }
    if max_px <= 48 {
        return Ok((rotations, vec![String::new(); count]));
    }

    let pdf = Pdf::new(pdf_raw).map_err(|e| match e {
        LoadPdfError::Decryption(_) => format!("{} is password protected.", file_name(path)),
        LoadPdfError::Invalid => format!("Could not parse PDF {}.", file_name(path)),
    })?;

    let cache = RenderCache::new();
    let interp = InterpreterSettings::default();
    let r_set = RenderSettings::default();
    let pages = pdf.pages();
    let mut thumbs = Vec::with_capacity(count);

    for page in pages.iter() {
        let (rw, rh) = page.render_dimensions();
        let max_dim = rw.max(rh).max(1.0);
        let scale = ((max_px as f32) / max_dim).clamp(0.15, 2.5);
        let p_set = PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        };
        let pixmap = render(page, &cache, &interp, &r_set, &p_set);
        let w = pixmap.width() as u32;
        let h = pixmap.height() as u32;
        let rgba_bytes = pixmap.take_rgba8(ImageAlphaType::Alpha);
        let mut rgb_bytes = Vec::with_capacity((w as usize) * (h as usize) * 3);
        for px in rgba_bytes.chunks_exact(4) {
            rgb_bytes.push(px[0]);
            rgb_bytes.push(px[1]);
            rgb_bytes.push(px[2]);
        }
        let mut jpg = Vec::new();
        if JpegEncoder::new_with_quality(&mut jpg, 80)
            .write_image(&rgb_bytes, w, h, image::ExtendedColorType::Rgb8)
            .is_ok()
        {
            let b64 = base64::engine::general_purpose::STANDARD.encode(&jpg);
            thumbs.push(format!("data:image/jpeg;base64,{b64}"));
        } else {
            thumbs.push(String::new());
        }
    }

    while thumbs.len() < count {
        thumbs.push(String::new());
    }
    Ok((rotations, thumbs))
}

pub fn merge_pdfs(sources: &[PathBuf], destination: &Path) -> Result<(), String> {
    if sources.is_empty() {
        return Err("Choose at least one PDF to merge.".into());
    }
    let mut docs = Vec::with_capacity(sources.len());
    for p in sources {
        docs.push(load_lopdf(p)?);
    }
    merge_lopdf_docs(docs, destination)
}

fn merge_lopdf_docs(documents: Vec<Document>, destination: &Path) -> Result<(), String> {
    let mut max_id = 1u32;
    let mut pagenum = 1u32;
    let mut documents_pages: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut documents_objects: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let mut merged = Document::with_version("1.5");

    for mut doc in documents {
        let mut first = false;
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;
        for (_, object_id) in doc.get_pages() {
            if !first {
                let bookmark = Bookmark::new(format!("Document {pagenum}"), [0.0, 0.0, 1.0], 0, object_id);
                merged.add_bookmark(bookmark, None);
                first = true;
                pagenum += 1;
            }
            if let Ok(obj) = doc.get_object(object_id) {
                documents_pages.insert(object_id, obj.clone());
            }
        }
        documents_objects.extend(doc.objects);
    }

    let mut catalog_object: Option<(ObjectId, Object)> = None;
    let mut pages_object: Option<(ObjectId, Object)> = None;

    for (object_id, object) in documents_objects.iter() {
        match object.type_name().unwrap_or(b"") {
            b"Catalog" => {
                catalog_object = Some((
                    if let Some((id, _)) = catalog_object { id } else { *object_id },
                    object.clone(),
                ));
            }
            b"Pages" => {
                if let Ok(dict) = object.as_dict() {
                    let mut dict = dict.clone();
                    if let Some((_, ref obj)) = pages_object {
                        if let Ok(old_dict) = obj.as_dict() {
                            dict.extend(old_dict);
                        }
                    }
                    pages_object = Some((
                        if let Some((id, _)) = pages_object { id } else { *object_id },
                        Object::Dictionary(dict),
                    ));
                }
            }
            b"Page" | b"Outlines" | b"Outline" => {}
            _ => {
                merged.objects.insert(*object_id, object.clone());
            }
        }
    }

    let Some((pages_id, pages_obj)) = pages_object else {
        return Err("Pages root not found in PDF.".into());
    };
    let Some((catalog_id, catalog_obj)) = catalog_object else {
        return Err("Catalog root not found in PDF.".into());
    };

    for (object_id, object) in documents_pages.iter() {
        if let Ok(dict) = object.as_dict() {
            let mut dict = dict.clone();
            dict.set("Parent", pages_id);
            merged.objects.insert(*object_id, Object::Dictionary(dict));
        }
    }

    if let Ok(dict) = pages_obj.as_dict() {
        let mut dict = dict.clone();
        dict.set("Count", documents_pages.len() as u32);
        dict.set(
            "Kids",
            documents_pages
                .keys()
                .map(|id| Object::Reference(*id))
                .collect::<Vec<_>>(),
        );
        merged.objects.insert(pages_id, Object::Dictionary(dict));
    }

    if let Ok(dict) = catalog_obj.as_dict() {
        let mut dict = dict.clone();
        dict.set("Pages", pages_id);
        dict.remove(b"Outlines");
        merged.objects.insert(catalog_id, Object::Dictionary(dict));
    }

    merged.trailer.set("Root", catalog_id);
    merged.max_id = merged.objects.len() as u32;
    merged.renumber_objects();
    merged.adjust_zero_pages();
    if let Some(n) = merged.build_outline() {
        if let Ok(Object::Dictionary(dict)) = merged.get_object_mut(catalog_id) {
            dict.set("Outlines", Object::Reference(n));
        }
    }
    merged.compress();
    merged
        .save(destination)
        .map_err(|e| format!("Failed saving merged PDF: {e}"))?;
    Ok(())
}

pub fn assemble_pages(pages: &[PdfPageRef], destination: &Path) -> Result<(), String> {
    if pages.is_empty() {
        return Err("The document would have no pages.".into());
    }
    let mut single_docs = Vec::with_capacity(pages.len());
    let mut cache: std::collections::HashMap<String, Document> = std::collections::HashMap::new();

    for pref in pages {
        let src = if let Some(cached) = cache.get(&pref.source_path) {
            cached
        } else {
            let loaded = load_lopdf(Path::new(&pref.source_path))?;
            cache.insert(pref.source_path.clone(), loaded);
            cache.get(&pref.source_path).unwrap()
        };
        let total = src.get_pages().len();
        if pref.source_index >= total {
            return Err("A selected PDF page is unavailable.".into());
        }
        let mut single = src.clone();
        let to_delete: Vec<u32> = (1..=total as u32)
            .filter(|&p| p != (pref.source_index as u32 + 1))
            .collect();
        if !to_delete.is_empty() {
            single.delete_pages(&to_delete);
        }
        if let Some((_, page_id)) = single.get_pages().into_iter().next() {
            if let Ok(Object::Dictionary(dict)) = single.get_object_mut(page_id) {
                let rot = pref.rotation.rem_euclid(360);
                dict.set("Rotate", Object::Integer(rot as i64));
            }
        }
        single.prune_objects();
        single_docs.push(single);
    }

    merge_lopdf_docs(single_docs, destination)
}

pub fn parse_ranges(text: &str, page_count: usize) -> Vec<(usize, usize)> {
    text.split(',')
        .filter_map(|token| {
            let part = token.trim();
            if part.is_empty() {
                return None;
            }
            if let Some((a_raw, b_raw)) = part.split_once('-') {
                let a = a_raw.trim().parse::<usize>().unwrap_or(1);
                let b = b_raw.trim().parse::<usize>().unwrap_or(page_count);
                let lower = a.min(b).max(1);
                let upper = a.max(b).min(page_count);
                if lower <= upper {
                    Some((lower, upper))
                } else {
                    None
                }
            } else if let Ok(single) = part.parse::<usize>() {
                if single >= 1 && single <= page_count {
                    Some((single, single))
                } else {
                    None
                }
            } else {
                None
            }
        })
        .collect()
}

pub fn split_pdf(
    source: &Path,
    mode: PdfSplitMode,
    every: usize,
    ranges_text: &str,
    folder: &Path,
) -> Result<Vec<PathBuf>, String> {
    let doc = load_lopdf(source)?;
    let count = doc.get_pages().len();
    let base = stripped_base_name(&file_name(source));

    let groups: Vec<(usize, usize)> = match mode {
        PdfSplitMode::EveryPage => (1..=count.max(1)).map(|p| (p, p)).collect(),
        PdfSplitMode::EveryN => {
            let n = every.max(1);
            let mut g = Vec::new();
            let mut start = 1;
            while start <= count {
                g.push((start, (start + n - 1).min(count)));
                start += n;
            }
            g
        }
        PdfSplitMode::Ranges => parse_ranges(ranges_text, count),
    };
    if groups.is_empty() {
        return Err("No valid page ranges.".into());
    }

    fs::create_dir_all(folder).map_err(|e| format!("Could not create split folder: {e}"))?;
    let mut outputs = Vec::with_capacity(groups.len());

    for (low, high) in groups {
        let mut part = doc.clone();
        let to_delete: Vec<u32> = (1..=count as u32)
            .filter(|&p| (p as usize) < low || (p as usize) > high)
            .collect();
        if !to_delete.is_empty() {
            part.delete_pages(&to_delete);
        }
        part.prune_objects();
        part.compress();

        let suffix = if low == high {
            format!("page {low}")
        } else {
            format!("pages {low}-{high}")
        };
        let out_path = unique_url(folder, &base, &suffix, "pdf", &HashSet::new());
        part.save(&out_path)
            .map_err(|e| format!("Failed saving {}: {e}", file_name(&out_path)))?;
        outputs.push(out_path);
    }

    Ok(outputs)
}

pub fn compress_pdf(source: &Path, strong: bool, destination: &Path) -> Result<(), String> {
    compress_pdf_with_dpi(source, strong, 110.0, destination)
}

pub fn compress_pdf_with_dpi(
    source: &Path,
    strong: bool,
    dpi: f32,
    destination: &Path,
) -> Result<(), String> {
    let mut doc = load_lopdf(source)?;
    if strong {
        let count = doc.get_pages().len();
        let mut rendered = Vec::with_capacity(count);
        for idx in 0..count {
            let img = render_pdf_page(source, idx, f64::from(dpi.clamp(72.0, 300.0)))?;
            rendered.push(img);
        }
        image_engine::write_images_pdf(&rendered, None, 0.0, destination, &|_| {})?;
        return Ok(());
    }
    doc.prune_objects();
    doc.compress();
    doc.save(destination)
        .map_err(|e| format!("Failed compressing PDF: {e}"))?;
    Ok(())
}

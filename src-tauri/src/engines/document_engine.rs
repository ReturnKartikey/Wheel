use crate::engines::docx_reader::{extract_docx_lines, PAGE_BREAK};
use crate::engines::docx_writer::{write_docx, DocxBlock};
use crate::engines::{image_engine, subtitle_engine, ConversionRequest};
use crate::models::FileFormat;
use crate::operations::pdf_ops;
use crate::paths::{file_name, stripped_base_name};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use image::{Rgb, RgbImage};
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, Stream};
use std::fs;
use std::path::Path;

const PAGE_W: f64 = 612.0;
const PAGE_H: f64 = 792.0;
const MARGIN: f64 = 54.0;
const FONT_SIZE: f64 = 11.0;
const LEADING: f64 = 14.5;

fn fold_winansi_char(c: char) -> char {
    match c {
        '\u{2018}' | '\u{2019}' => '\'',
        '\u{201C}' | '\u{201D}' => '"',
        '\u{2013}' | '\u{2014}' | '\u{2010}' | '\u{2011}' | '\u{2212}' => '-',
        '\u{2026}' => '.',
        '\u{00A0}' => ' ',
        c if (c as u32) >= 32 && (c as u32) <= 255 => c,
        _ => '?',
    }
}

fn encode_winansi(s: &str) -> Vec<u8> {
    s.chars().map(|c| fold_winansi_char(c) as u8).collect()
}

fn wrap_text_lines(text: &str, max_chars: usize) -> Vec<String> {
    let mut out = Vec::new();
    for raw_line in text.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
        if raw_line.is_empty() {
            out.push(String::new());
            continue;
        }
        let expanded = raw_line.replace('\t', "    ");
        let mut current = String::new();
        for word in expanded.split_inclusive(' ') {
            if current.len() + word.len() <= max_chars {
                current.push_str(word);
            } else {
                if !current.is_empty() {
                    out.push(current.trim_end().to_string());
                    current.clear();
                }
                let mut rest = word;
                while rest.len() > max_chars {
                    let split_at = rest.char_indices().nth(max_chars).map(|(i, _)| i).unwrap_or(rest.len());
                    out.push(rest[..split_at].to_string());
                    rest = &rest[split_at..];
                }
                current.push_str(rest);
            }
        }
        if !current.is_empty() {
            out.push(current.trim_end().to_string());
        }
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

pub fn write_text_pdf(text: &str, destination: &Path) -> Result<(), String> {
    let usable_h = PAGE_H - MARGIN * 2.0;
    let lines_per_page = ((usable_h / LEADING).floor() as usize).max(1);
    let max_chars = ((PAGE_W - MARGIN * 2.0) / (FONT_SIZE * 0.54)).floor() as usize;

    let mut pages: Vec<Vec<String>> = vec![Vec::new()];
    for section in text.split(PAGE_BREAK) {
        if !pages.last().unwrap().is_empty() {
            pages.push(Vec::new());
        }
        for line in wrap_text_lines(section, max_chars) {
            if pages.last().unwrap().len() >= lines_per_page {
                pages.push(Vec::new());
            }
            pages.last_mut().unwrap().push(line);
        }
    }
    if pages.len() > 200 {
        return Err("The text needs more than 200 PDF pages.".into());
    }

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! {
            "F1" => font_id,
        }
    });

    let mut page_ids = Vec::new();
    for page_lines in pages {
        let mut ops = Vec::new();
        let mut y = PAGE_H - MARGIN - FONT_SIZE;
        for line in page_lines {
            ops.push(Operation::new("BT", vec![]));
            ops.push(Operation::new("F1", vec![Object::Name(b"F1".to_vec()), (FONT_SIZE as f32).into()]));
            // Note: Tf expects font name then size
            ops.pop();
            ops.push(Operation::new("Tf", vec![Object::Name(b"F1".to_vec()), (FONT_SIZE as f32).into()]));
            ops.push(Operation::new("Td", vec![(MARGIN as f32).into(), (y as f32).into()]));
            ops.push(Operation::new("Tj", vec![Object::String(encode_winansi(&line), lopdf::StringFormat::Literal)]));
            ops.push(Operation::new("ET", vec![]));
            y -= LEADING;
        }
        let content = Content { operations: ops };
        let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode().map_err(|e| e.to_string())?));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), (PAGE_W as f32).into(), (PAGE_H as f32).into()],
            "Resources" => resources_id,
            "Contents" => content_id,
        });
        page_ids.push(Object::Reference(page_id));
    }

    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Count" => page_ids.len() as i64,
            "Kids" => page_ids,
        }),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    doc.compress();
    doc.save(destination).map_err(|e| format!("Failed writing PDF: {e}"))?;
    Ok(())
}

fn load_system_ttf() -> Result<Vec<u8>, String> {
    for candidate in [
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\calibri.ttf",
        r"C:\Windows\Fonts\consola.ttf",
    ] {
        if let Ok(bytes) = fs::read(candidate) {
            return Ok(bytes);
        }
    }
    Err("No system TrueType font found in C:\\Windows\\Fonts.".into())
}

pub fn render_text_to_image(text: &str) -> Result<image::DynamicImage, String> {
    let font_bytes = load_system_ttf()?;
    let font = FontRef::try_from_slice(&font_bytes).map_err(|e| format!("Font load error: {e}"))?;
    let dpi = 150.0_f32;
    let scale_factor = dpi / 72.0;
    let page_w = (PAGE_W as f32 * scale_factor).round() as u32; // 1275
    let page_h = (PAGE_H as f32 * scale_factor).round() as u32; // 1650
    let margin_px = MARGIN as f32 * scale_factor;
    let font_px = FONT_SIZE as f32 * scale_factor;
    let leading_px = LEADING as f32 * scale_factor;
    let px_scale = PxScale::from(font_px);
    let scaled_font = font.as_scaled(px_scale);

    let max_chars = ((PAGE_W - MARGIN * 2.0) / (FONT_SIZE * 0.52)).floor() as usize;
    let lines = wrap_text_lines(text, max_chars);
    let lines_per_page = (((page_h as f32 - margin_px * 2.0) / leading_px).floor() as usize).max(1);
    let page_count = ((lines.len() + lines_per_page - 1) / lines_per_page).max(1).min(20);

    let total_h = page_h * page_count as u32;
    image_engine::validate_dimensions(page_w, total_h)?;

    let mut canvas = RgbImage::from_pixel(page_w, total_h, Rgb([255, 255, 255]));
    for (idx, line) in lines.iter().take(page_count * lines_per_page).enumerate() {
        let page_idx = idx / lines_per_page;
        let row_idx = idx % lines_per_page;
        let baseline_y = page_idx as f32 * page_h as f32 + margin_px + font_px + row_idx as f32 * leading_px;
        let mut cursor_x = margin_px;
        for ch in line.chars() {
            let glyph_id = scaled_font.glyph_id(ch);
            let adv = scaled_font.h_advance(glyph_id);
            let glyph = glyph_id.with_scale_and_position(px_scale, ab_glyph::point(cursor_x, baseline_y));
            if let Some(outlined) = font.outline_glyph(glyph) {
                let bounds = outlined.px_bounds();
                outlined.draw(|gx, gy, cov| {
                    let px = bounds.min.x as i32 + gx as i32;
                    let py = bounds.min.y as i32 + gy as i32;
                    if px >= 0 && py >= 0 && (px as u32) < page_w && (py as u32) < total_h && cov > 0.02 {
                        let existing = canvas.get_pixel(px as u32, py as u32);
                        let inv = 1.0 - cov;
                        let v = (existing.0[0] as f32 * inv + 17.0 * cov).round() as u8;
                        canvas.put_pixel(px as u32, py as u32, Rgb([v, v, v]));
                    }
                });
            }
            cursor_x += adv;
        }
    }
    Ok(image::DynamicImage::ImageRgb8(canvas))
}

pub fn convert(req: &ConversionRequest<'_>, stage_path: &Path) -> Result<(), String> {
    match req.source_format {
        FileFormat::Pdf => convert_pdf(req, stage_path),
        FileFormat::Txt => convert_txt(req, stage_path),
        FileFormat::Docx => convert_docx(req, stage_path),
        _ => Err(format!(
            "Unsupported conversion: {} -> {}",
            req.source_format.display_name(),
            req.target.display_name()
        )),
    }
}

fn convert_pdf(req: &ConversionRequest<'_>, stage_path: &Path) -> Result<(), String> {
    let page_count = pdf_ops::pdf_page_count(req.source)?;
    match req.target {
        FileFormat::Txt => {
            let text = pdf_ops::extract_all_text(req.source)?;
            if text.trim().is_empty() {
                return Err("This PDF has no selectable text. Scanned pages require OCR, which is not supported yet.".into());
            }
            fs::write(stage_path, text.as_bytes()).map_err(|e| format!("Failed writing text: {e}"))?;
            (req.on_progress)(1.0);
        }
        FileFormat::Jpg | FileFormat::Png => {
            if page_count == 1 {
                let img = pdf_ops::render_pdf_page(req.source, 0, 300.0)?;
                image_engine::write_image(&img, stage_path, req.target, 0.92, &req.settings.ffmpeg_path)?;
                (req.on_progress)(1.0);
            } else {
                fs::create_dir_all(stage_path).map_err(|e| format!("Failed creating output folder: {e}"))?;
                let base = stripped_base_name(&file_name(req.source));
                for idx in 0..page_count {
                    crate::engines::check_cancel(req.cancel)?;
                    let img = pdf_ops::render_pdf_page(req.source, idx, 300.0)?;
                    let page_path = stage_path.join(format!("{base} - page {}.{}", idx + 1, req.target.file_extension()));
                    image_engine::write_image(&img, &page_path, req.target, 0.92, &req.settings.ffmpeg_path)?;
                    (req.on_progress)((idx + 1) as f64 / page_count as f64);
                }
            }
        }
        FileFormat::Docx => {
            let doc = Document::load(req.source).map_err(|_| format!("Could not read {}.", file_name(req.source)))?;
            let mut blocks: Vec<DocxBlock> = Vec::new();
            let mut temp_imgs = Vec::new();
            for idx in 0..page_count {
                crate::engines::check_cancel(req.cancel)?;
                if idx > 0 {
                    blocks.push(DocxBlock::PageBreak);
                }
                let page_text = doc.extract_text(&[(idx + 1) as u32]).unwrap_or_default();
                let trimmed = page_text.trim();
                if !trimmed.is_empty() {
                    for line in trimmed.lines() {
                        blocks.push(DocxBlock::Paragraph(line.trim().to_string()));
                    }
                } else {
                    let rendered = pdf_ops::render_pdf_page(req.source, idx, 150.0)?;
                    let tmp = std::env::temp_dir().join(format!("ot-pdfdocx-{}-{}.png", uuid::Uuid::new_v4(), idx));
                    image_engine::write_image(&rendered, &tmp, FileFormat::Png, 1.0, "")?;
                    blocks.push(DocxBlock::Image(tmp.clone(), rendered.width(), rendered.height()));
                    temp_imgs.push(tmp);
                }
                (req.on_progress)((idx + 1) as f64 / page_count as f64 * 0.85);
            }
            let res = write_docx(&blocks, stage_path);
            for t in temp_imgs {
                let _ = fs::remove_file(t);
            }
            res?;
            (req.on_progress)(1.0);
        }
        _ => return Err(format!("Unsupported PDF conversion to {}.", req.target.display_name())),
    }
    Ok(())
}

fn convert_txt(req: &ConversionRequest<'_>, stage_path: &Path) -> Result<(), String> {
    let text = subtitle_engine::read_text_lossy(req.source)?;
    match req.target {
        FileFormat::Pdf => write_text_pdf(&text, stage_path)?,
        FileFormat::Jpg | FileFormat::Png => {
            let img = render_text_to_image(&text)?;
            image_engine::write_image(&img, stage_path, req.target, 0.92, &req.settings.ffmpeg_path)?;
        }
        FileFormat::Srt | FileFormat::Vtt => {
            let cues = subtitle_engine::parse(&text, FileFormat::Txt);
            let out = subtitle_engine::serialize(&cues, req.target);
            fs::write(stage_path, out.as_bytes()).map_err(|e| format!("Failed writing subtitles: {e}"))?;
        }
        _ => return Err(format!("Unsupported TXT conversion to {}.", req.target.display_name())),
    }
    (req.on_progress)(1.0);
    Ok(())
}

fn convert_docx(req: &ConversionRequest<'_>, stage_path: &Path) -> Result<(), String> {
    let lines = extract_docx_lines(req.source)?;
    let has_content = lines.iter().any(|l| !l.trim().is_empty() && l != PAGE_BREAK);
    if !has_content {
        return Err("No body or table text found; images, text boxes, headers and footers are not extracted.".into());
    }
    match req.target {
        FileFormat::Txt => {
            let text = lines
                .iter()
                .map(|l| if l == PAGE_BREAK { "" } else { l.as_str() })
                .collect::<Vec<&str>>()
                .join("\n")
                + "\n";
            fs::write(stage_path, text.as_bytes()).map_err(|e| format!("Failed writing text: {e}"))?;
        }
        FileFormat::Pdf => {
            let joined = lines.join("\n");
            write_text_pdf(&joined, stage_path)?;
        }
        _ => return Err(format!("Unsupported DOCX conversion to {}.", req.target.display_name())),
    }
    (req.on_progress)(1.0);
    Ok(())
}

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
use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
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
        FileFormat::Md => convert_md(req, stage_path),
        FileFormat::Html => convert_html(req, stage_path),
        FileFormat::Csv => convert_delimited(req, b',', stage_path),
        FileFormat::Tsv => convert_delimited(req, b'\t', stage_path),
        FileFormat::Json => convert_json(req, stage_path),
        FileFormat::Epub => convert_epub(req, stage_path),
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
        FileFormat::Srt | FileFormat::Vtt | FileFormat::Ass => {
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

#[derive(Clone, Copy)]
enum StyledLineKind {
    Heading(u8),
    Body,
    Bullet,
    Quote,
    Code,
    Blank,
}

struct StyledLine {
    kind: StyledLineKind,
    text: String,
}

fn write_styled_pdf(styled: &[StyledLine], destination: &Path) -> Result<(), String> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let f_regular = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding",
    });
    let f_bold = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica-Bold", "Encoding" => "WinAnsiEncoding",
    });
    let f_mono = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Courier", "Encoding" => "WinAnsiEncoding",
    });
    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! {
            "F1" => f_regular,
            "F2" => f_bold,
            "F3" => f_mono,
        }
    });

    let mut page_contents: Vec<Vec<Operation>> = vec![Vec::new()];
    let mut y = PAGE_H - MARGIN;

    for entry in styled {
        let (font_name, font_sz, leading, indent, space_before): (&[u8], f64, f64, f64, f64) =
            match entry.kind {
                StyledLineKind::Heading(1) => (b"F2", 18.0, 23.0, 0.0, 8.0),
                StyledLineKind::Heading(2) => (b"F2", 14.5, 19.0, 0.0, 6.0),
                StyledLineKind::Heading(_) => (b"F2", 12.0, 16.0, 0.0, 4.0),
                StyledLineKind::Body => (b"F1", 10.5, 14.5, 0.0, 0.0),
                StyledLineKind::Bullet => (b"F1", 10.5, 14.5, 14.0, 0.0),
                StyledLineKind::Quote => (b"F1", 10.5, 14.5, 16.0, 0.0),
                StyledLineKind::Code => (b"F3", 9.5, 13.0, 12.0, 0.0),
                StyledLineKind::Blank => (b"F1", 10.5, 8.0, 0.0, 0.0),
            };

        if matches!(entry.kind, StyledLineKind::Blank) {
            y -= leading;
            if y < MARGIN {
                if page_contents.len() >= 250 {
                    break;
                }
                page_contents.push(Vec::new());
                y = PAGE_H - MARGIN;
            }
            continue;
        }

        let max_chars = (((PAGE_W - MARGIN * 2.0 - indent) / (font_sz * 0.54)).floor() as usize).max(20);
        let wrapped = wrap_text_lines(&entry.text, max_chars);
        y -= space_before;

        for (widx, line) in wrapped.into_iter().enumerate() {
            if y - font_sz < MARGIN {
                if page_contents.len() >= 250 {
                    break;
                }
                page_contents.push(Vec::new());
                y = PAGE_H - MARGIN;
            }
            y -= leading;
            let text_out = if matches!(entry.kind, StyledLineKind::Bullet) && widx == 0 {
                format!("•  {line}")
            } else if matches!(entry.kind, StyledLineKind::Quote) {
                format!("|  {line}")
            } else {
                line
            };
            let ops = page_contents.last_mut().unwrap();
            ops.push(Operation::new("BT", vec![]));
            ops.push(Operation::new("Tf", vec![Object::Name(font_name.to_vec()), (font_sz as f32).into()]));
            ops.push(Operation::new("Td", vec![((MARGIN + indent) as f32).into(), (y as f32).into()]));
            ops.push(Operation::new(
                "Tj",
                vec![Object::String(encode_winansi(&text_out), lopdf::StringFormat::Literal)],
            ));
            ops.push(Operation::new("ET", vec![]));
        }
    }

    let mut page_ids = Vec::new();
    for ops in page_contents {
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

fn markdown_to_styled_lines(md: &str) -> (Vec<StyledLine>, String) {
    let mut styled: Vec<StyledLine> = Vec::new();
    let mut plain = String::new();
    let mut cur = String::new();
    let mut heading: Option<u8> = None;
    let mut in_list_item = false;
    let mut in_quote = false;

    let flush = |cur: &mut String, kind: StyledLineKind, styled: &mut Vec<StyledLine>, plain: &mut String| {
        let trimmed = cur.trim();
        if !trimmed.is_empty() {
            if matches!(kind, StyledLineKind::Code) {
                for line in trimmed.lines() {
                    styled.push(StyledLine { kind: StyledLineKind::Code, text: line.to_string() });
                }
            } else {
                styled.push(StyledLine { kind, text: trimmed.to_string() });
            }
            if !plain.is_empty() {
                plain.push('\n');
            }
            plain.push_str(trimmed);
            plain.push('\n');
            styled.push(StyledLine { kind: StyledLineKind::Blank, text: String::new() });
        }
        cur.clear();
    };

    let parser = Parser::new_ext(md, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH);
    for event in parser {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                heading = Some(match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    _ => 3,
                });
            }
            Event::End(TagEnd::Heading(_)) => {
                flush(&mut cur, StyledLineKind::Heading(heading.unwrap_or(2)), &mut styled, &mut plain);
                heading = None;
            }
            Event::Start(Tag::Item) => in_list_item = true,
            Event::End(TagEnd::Item) => {
                flush(&mut cur, StyledLineKind::Bullet, &mut styled, &mut plain);
                in_list_item = false;
            }
            Event::Start(Tag::BlockQuote(_)) => in_quote = true,
            Event::End(TagEnd::BlockQuote(_)) => {
                flush(&mut cur, StyledLineKind::Quote, &mut styled, &mut plain);
                in_quote = false;
            }
            Event::Start(Tag::CodeBlock(_)) => {}
            Event::End(TagEnd::CodeBlock) => {
                flush(&mut cur, StyledLineKind::Code, &mut styled, &mut plain);
            }
            Event::End(TagEnd::Paragraph) => {
                let kind = if in_quote {
                    StyledLineKind::Quote
                } else if in_list_item {
                    StyledLineKind::Bullet
                } else {
                    StyledLineKind::Body
                };
                flush(&mut cur, kind, &mut styled, &mut plain);
            }
            Event::Text(t) | Event::Code(t) => cur.push_str(&t),
            Event::SoftBreak => cur.push(' '),
            Event::HardBreak => cur.push('\n'),
            Event::Rule => {
                styled.push(StyledLine {
                    kind: StyledLineKind::Body,
                    text: "----------------------------------------".into(),
                });
            }
            _ => {}
        }
    }
    flush(&mut cur, StyledLineKind::Body, &mut styled, &mut plain);
    (styled, plain)
}

fn convert_md(req: &ConversionRequest<'_>, stage_path: &Path) -> Result<(), String> {
    let md = subtitle_engine::read_text_lossy(req.source)?;
    let (styled, plain) = markdown_to_styled_lines(&md);
    match req.target {
        FileFormat::Html => {
            let mut body = String::new();
            let parser = Parser::new_ext(&md, Options::all());
            pulldown_cmark::html::push_html(&mut body, parser);
            let title = stripped_base_name(&file_name(req.source));
            let html = format!(
                "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n<title>{title}</title>\n<style>body{{font-family:-apple-system,Segoe UI,sans-serif;max-width:740px;margin:40px auto;padding:0 24px;line-height:1.65;color:#181715;background:#faf9f7}}pre,code{{font-family:Cascadia Mono,Consolas,monospace;background:#efede8;border-radius:4px}}pre{{padding:12px 16px;overflow-x:auto}}code{{padding:2px 5px}}blockquote{{border-left:3px solid #f4844e;margin:16px 0;padding:4px 16px;color:#555}}table{{border-collapse:collapse;width:100%}}th,td{{border:1px solid #d6d3cb;padding:6px 10px;text-align:left}}</style>\n</head>\n<body>\n{body}\n</body>\n</html>\n"
            );
            fs::write(stage_path, html.as_bytes()).map_err(|e| format!("Failed writing HTML: {e}"))?;
        }
        FileFormat::Txt => {
            fs::write(stage_path, plain.as_bytes()).map_err(|e| format!("Failed writing TXT: {e}"))?;
        }
        FileFormat::Pdf => {
            write_styled_pdf(&styled, stage_path)?;
        }
        FileFormat::Docx => {
            let blocks: Vec<DocxBlock> = plain
                .lines()
                .map(|l| DocxBlock::Paragraph(l.to_string()))
                .collect();
            write_docx(&blocks, stage_path)?;
        }
        _ => return Err(format!("Unsupported Markdown conversion to {}.", req.target.display_name())),
    }
    (req.on_progress)(1.0);
    Ok(())
}

fn decode_html_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
        .replace("&mdash;", "—")
        .replace("&ndash;", "–")
}

fn html_to_markdown_and_text(html: &str) -> (String, String) {
    let mut md = String::new();
    let mut txt = String::new();
    let lower = html.to_ascii_lowercase();
    let bytes = html.as_bytes();
    let mut i = 0usize;
    let mut skip_tag: Option<&'static str> = None;

    while i < bytes.len() {
        if let Some(end_tag) = skip_tag {
            if let Some(pos) = lower[i..].find(end_tag) {
                i += pos + end_tag.len();
                skip_tag = None;
                continue;
            } else {
                break;
            }
        }
        if bytes[i] == b'<' {
            if let Some(rel_end) = html[i..].find('>') {
                let raw_tag = html[i + 1..i + rel_end].trim();
                let tag_lower = raw_tag.to_ascii_lowercase();
                let name = tag_lower.split_whitespace().next().unwrap_or("");
                if name == "script" {
                    skip_tag = Some("</script>");
                } else if name == "style" {
                    skip_tag = Some("</style>");
                } else {
                    match name {
                        "h1" => md.push_str("\n# "),
                        "h2" => md.push_str("\n## "),
                        "h3" | "h4" => md.push_str("\n### "),
                        "/h1" | "/h2" | "/h3" | "/h4" | "/h5" | "/h6" | "/p" | "/div" | "/tr" => {
                            md.push_str("\n\n");
                            txt.push('\n');
                        }
                        "li" => {
                            md.push_str("\n- ");
                            txt.push_str("\n• ");
                        }
                        "/li" | "br" | "br/" => {
                            md.push('\n');
                            txt.push('\n');
                        }
                        "strong" | "/strong" | "b" | "/b" => md.push_str("**"),
                        "em" | "/em" | "i" | "/i" => md.push('*'),
                        "code" | "/code" => md.push('`'),
                        "pre" | "/pre" => md.push_str("\n```\n"),
                        "td" | "th" => txt.push('\t'),
                        _ => {}
                    }
                }
                i += rel_end + 1;
                continue;
            }
        }
        let next_lt = html[i..].find('<').map(|p| i + p).unwrap_or(html.len());
        let chunk = decode_html_entities(&html[i..next_lt]);
        let collapsed: String = chunk.split_whitespace().collect::<Vec<_>>().join(" ");
        if !collapsed.is_empty() {
            md.push_str(&collapsed);
            md.push(' ');
            txt.push_str(&collapsed);
            txt.push(' ');
        }
        i = next_lt;
    }

    let clean_lines = |raw: String| -> String {
        let mut out = String::new();
        let mut prev_blank = false;
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                if !prev_blank && !out.is_empty() {
                    out.push('\n');
                    prev_blank = true;
                }
            } else {
                out.push_str(trimmed);
                out.push('\n');
                prev_blank = false;
            }
        }
        out
    };

    (clean_lines(md), clean_lines(txt))
}

fn convert_html(req: &ConversionRequest<'_>, stage_path: &Path) -> Result<(), String> {
    let raw = subtitle_engine::read_text_lossy(req.source)?;
    let (md, txt) = html_to_markdown_and_text(&raw);
    if txt.trim().is_empty() {
        return Err("No readable text content found in HTML file.".into());
    }
    match req.target {
        FileFormat::Txt => {
            fs::write(stage_path, txt.as_bytes()).map_err(|e| format!("Failed writing TXT: {e}"))?;
        }
        FileFormat::Md => {
            fs::write(stage_path, md.as_bytes()).map_err(|e| format!("Failed writing Markdown: {e}"))?;
        }
        FileFormat::Pdf => {
            let (styled, _) = markdown_to_styled_lines(&md);
            write_styled_pdf(&styled, stage_path)?;
        }
        _ => return Err(format!("Unsupported HTML conversion to {}.", req.target.display_name())),
    }
    (req.on_progress)(1.0);
    Ok(())
}

fn parse_delimited_rows(text: &str, delim: u8) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let chars: Vec<char> = text.chars().collect();
    let delim_ch = delim as char;
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        if in_quotes {
            if ch == '"' {
                if chars.get(i + 1) == Some(&'"') {
                    field.push('"');
                    i += 2;
                    continue;
                }
                in_quotes = false;
            } else {
                field.push(ch);
            }
        } else if ch == '"' && field.is_empty() {
            in_quotes = true;
        } else if ch == delim_ch {
            row.push(field.trim().to_string());
            field.clear();
        } else if ch == '\r' || ch == '\n' {
            if ch == '\r' && chars.get(i + 1) == Some(&'\n') {
                i += 1;
            }
            row.push(field.trim().to_string());
            field.clear();
            if row.iter().any(|c| !c.is_empty()) {
                rows.push(row);
            }
            row = Vec::new();
        } else {
            field.push(ch);
        }
        i += 1;
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field.trim().to_string());
        if row.iter().any(|c| !c.is_empty()) {
            rows.push(row);
        }
    }
    rows
}

fn csv_escape_field(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

fn rows_to_table_pdf(rows: &[Vec<String>], dest: &Path) -> Result<(), String> {
    let col_count = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
    let mut widths = vec![4usize; col_count];
    for r in rows.iter().take(200) {
        for (i, cell) in r.iter().enumerate() {
            widths[i] = widths[i].max(cell.chars().count().min(28));
        }
    }
    let sep: String = widths.iter().map(|w| "-".repeat(*w + 2)).collect::<Vec<_>>().join("+");
    let mut styled = Vec::new();
    for (idx, r) in rows.iter().take(1500).enumerate() {
        let mut line = String::new();
        for c in 0..col_count {
            if c > 0 {
                line.push_str(" | ");
            }
            let val = r.get(c).map(String::as_str).unwrap_or("");
            let trunc: String = val.chars().take(widths[c]).collect();
            line.push_str(&format!("{:<width$}", trunc, width = widths[c]));
        }
        styled.push(StyledLine {
            kind: StyledLineKind::Code,
            text: line,
        });
        if idx == 0 && rows.len() > 1 {
            styled.push(StyledLine {
                kind: StyledLineKind::Code,
                text: sep.clone(),
            });
        }
    }
    write_styled_pdf(&styled, dest)
}

fn convert_delimited(req: &ConversionRequest<'_>, delim: u8, stage_path: &Path) -> Result<(), String> {
    let raw = subtitle_engine::read_text_lossy(req.source)?;
    let rows = parse_delimited_rows(&raw, delim);
    if rows.is_empty() {
        return Err("The spreadsheet/CSV file has no rows.".into());
    }
    match req.target {
        FileFormat::Json => {
            let val = if rows.len() >= 2 {
                let headers = &rows[0];
                let objs: Vec<serde_json::Value> = rows[1..]
                    .iter()
                    .map(|r| {
                        let mut map = serde_json::Map::new();
                        for (i, h) in headers.iter().enumerate() {
                            let key = if h.is_empty() { format!("col_{}", i + 1) } else { h.clone() };
                            let cell = r.get(i).cloned().unwrap_or_default();
                            map.insert(key, serde_json::Value::String(cell));
                        }
                        serde_json::Value::Object(map)
                    })
                    .collect();
                serde_json::Value::Array(objs)
            } else {
                serde_json::json!(rows)
            };
            let json = serde_json::to_string_pretty(&val).map_err(|e| e.to_string())?;
            fs::write(stage_path, json.as_bytes()).map_err(|e| format!("Failed writing JSON: {e}"))?;
        }
        FileFormat::Tsv => {
            let out: String = rows
                .iter()
                .map(|r| r.iter().map(|c| c.replace(['\t', '\r', '\n'], " ")).collect::<Vec<_>>().join("\t"))
                .collect::<Vec<_>>()
                .join("\n")
                + "\n";
            fs::write(stage_path, out.as_bytes()).map_err(|e| format!("Failed writing TSV: {e}"))?;
        }
        FileFormat::Csv => {
            let out: String = rows
                .iter()
                .map(|r| r.iter().map(|c| csv_escape_field(c)).collect::<Vec<_>>().join(","))
                .collect::<Vec<_>>()
                .join("\n")
                + "\n";
            fs::write(stage_path, out.as_bytes()).map_err(|e| format!("Failed writing CSV: {e}"))?;
        }
        FileFormat::Txt => {
            let out: String = rows.iter().map(|r| r.join(" | ")).collect::<Vec<_>>().join("\n") + "\n";
            fs::write(stage_path, out.as_bytes()).map_err(|e| format!("Failed writing TXT: {e}"))?;
        }
        FileFormat::Pdf => rows_to_table_pdf(&rows, stage_path)?,
        _ => return Err(format!("Unsupported conversion to {}.", req.target.display_name())),
    }
    (req.on_progress)(1.0);
    Ok(())
}

fn convert_json(req: &ConversionRequest<'_>, stage_path: &Path) -> Result<(), String> {
    let raw = subtitle_engine::read_text_lossy(req.source)?;
    let parsed: serde_json::Value = serde_json::from_str(&raw).map_err(|e| format!("Invalid JSON: {e}"))?;
    match req.target {
        FileFormat::Csv => {
            let arr = parsed
                .as_array()
                .ok_or_else(|| "JSON -> CSV requires a top-level JSON array of objects.".to_string())?;
            let mut headers: Vec<String> = Vec::new();
            for item in arr {
                if let Some(obj) = item.as_object() {
                    for k in obj.keys() {
                        if !headers.contains(k) {
                            headers.push(k.clone());
                        }
                    }
                }
            }
            if headers.is_empty() {
                return Err("No object fields found in JSON array.".into());
            }
            let mut out = headers.iter().map(|h| csv_escape_field(h)).collect::<Vec<_>>().join(",");
            out.push('\n');
            for item in arr {
                let row = headers
                    .iter()
                    .map(|h| {
                        let v = item.get(h).map(|x| match x {
                            serde_json::Value::Null => String::new(),
                            serde_json::Value::String(s) => s.clone(),
                            other => other.to_string(),
                        }).unwrap_or_default();
                        csv_escape_field(&v)
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                out.push_str(&row);
                out.push('\n');
            }
            fs::write(stage_path, out.as_bytes()).map_err(|e| format!("Failed writing CSV: {e}"))?;
        }
        FileFormat::Txt => {
            let pretty = serde_json::to_string_pretty(&parsed).map_err(|e| e.to_string())?;
            fs::write(stage_path, pretty.as_bytes()).map_err(|e| format!("Failed writing TXT: {e}"))?;
        }
        FileFormat::Pdf => {
            let pretty = serde_json::to_string_pretty(&parsed).map_err(|e| e.to_string())?;
            write_text_pdf(&pretty, stage_path)?;
        }
        _ => return Err(format!("Unsupported JSON conversion to {}.", req.target.display_name())),
    }
    (req.on_progress)(1.0);
    Ok(())
}

fn read_zip_string(archive: &mut zip::ZipArchive<File>, name: &str) -> Option<String> {
    let mut entry = archive.by_name(name).ok()?;
    let mut s = String::new();
    entry.read_to_string(&mut s).ok()?;
    Some(s)
}

fn parse_xml_attr<'a>(tag_chunk: &'a str, attr: &str) -> Option<String> {
    for quote in ['"', '\''] {
        let needle = format!("{attr}={quote}");
        if let Some(pos) = tag_chunk.find(&needle) {
            let rest = &tag_chunk[pos + needle.len()..];
            if let Some(end) = rest.find(quote) {
                return Some(rest[..end].to_string());
            }
        }
    }
    None
}

fn convert_epub(req: &ConversionRequest<'_>, stage_path: &Path) -> Result<(), String> {
    let file = File::open(req.source).map_err(|e| format!("Could not open EPUB: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Invalid EPUB archive: {e}"))?;

    let mut chapter_paths: Vec<String> = Vec::new();
    if let Some(container_xml) = read_zip_string(&mut archive, "META-INF/container.xml") {
        let opf_path = container_xml
            .split('<')
            .find(|t| t.trim_start().starts_with("rootfile"))
            .and_then(|t| parse_xml_attr(t, "full-path"));
        if let Some(opf_path) = opf_path {
            if let Some(opf_xml) = read_zip_string(&mut archive, &opf_path) {
                let opf_dir = opf_path.rsplit_once('/').map(|(d, _)| format!("{d}/")).unwrap_or_default();
                let mut manifest: HashMap<String, String> = HashMap::new();
                for tag in opf_xml.split('<') {
                    let t = tag.trim_start();
                    if t.starts_with("item ") || t.starts_with("item\n") || t.starts_with("item\t") {
                        if let (Some(id), Some(href)) = (parse_xml_attr(t, "id"), parse_xml_attr(t, "href")) {
                            manifest.insert(id, format!("{opf_dir}{href}"));
                        }
                    } else if t.starts_with("itemref ") || t.starts_with("itemref\n") {
                        if let Some(idref) = parse_xml_attr(t, "idref") {
                            if let Some(p) = manifest.get(&idref) {
                                chapter_paths.push(p.clone());
                            }
                        }
                    }
                }
            }
        }
    }

    if chapter_paths.is_empty() {
        let mut fallback = Vec::new();
        for i in 0..archive.len() {
            if let Ok(entry) = archive.by_index(i) {
                if let Ok(raw_name) = entry.name() {
                    let n = raw_name.to_string();
                    let nl = n.to_ascii_lowercase();
                    if (nl.ends_with(".xhtml") || nl.ends_with(".html") || nl.ends_with(".htm"))
                        && !nl.contains("nav.")
                    {
                        fallback.push(n);
                    }
                }
            }
        }
        fallback.sort();
        chapter_paths = fallback;
    }

    let mut all_md = String::new();
    let mut all_txt = String::new();
    for (idx, cp) in chapter_paths.iter().enumerate() {
        if let Some(html) = read_zip_string(&mut archive, cp) {
            let (md, txt) = html_to_markdown_and_text(&html);
            if !txt.trim().is_empty() {
                if !all_txt.is_empty() {
                    all_txt.push_str("\n\n");
                    all_md.push_str("\n\n");
                }
                all_txt.push_str(&txt);
                all_md.push_str(&md);
            }
        }
        (req.on_progress)((idx + 1) as f64 / chapter_paths.len().max(1) as f64 * 0.65);
    }

    if all_txt.trim().is_empty() {
        return Err("No readable chapters found inside EPUB.".into());
    }

    match req.target {
        FileFormat::Txt => {
            fs::write(stage_path, all_txt.as_bytes()).map_err(|e| format!("Failed writing TXT: {e}"))?;
        }
        FileFormat::Pdf => {
            let (styled, _) = markdown_to_styled_lines(&all_md);
            write_styled_pdf(&styled, stage_path)?;
        }
        _ => return Err(format!("Unsupported EPUB conversion to {}.", req.target.display_name())),
    }
    (req.on_progress)(1.0);
    Ok(())
}

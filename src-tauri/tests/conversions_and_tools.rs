use image::{DynamicImage, GenericImageView, Rgba, RgbaImage};
use wheel_lib::engines::{
    convert_file, document_engine, docx_reader, docx_writer, image_engine, ConversionRequest,
};
use wheel_lib::models::{
    ConversionMatrix, FileActionId, FileFormat, MetadataField, PhotoAdjustments, RectNorm,
    RedactionBox, RedactionStyle, ToolID,
};
use wheel_lib::operations::image_ops::{
    self, CollageLayout, CollageOptions, FrameOptions, ResizeMode,
};
use wheel_lib::operations::pdf_ops::{self, PdfPageRef, PdfSplitMode};
use wheel_lib::operations::{compressor, file_actions, metadata_ops};
use wheel_lib::paths::{
    strip_verbatim_prefix, stripped_base_name, unique_url, validate_output_dir,
    validate_source_file, StagedOutput, MAX_INPUT_BYTES,
};
use wheel_lib::settings::{AppSettings, CompressionPreset};
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use zip::write::SimpleFileOptions;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ot-win-test-{}-{}",
        name,
        uuid::Uuid::new_v4()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn sample_rgba(w: u32, h: u32) -> DynamicImage {
    let mut img = RgbaImage::new(w, h);
    for (x, y, px) in img.enumerate_pixels_mut() {
        let r = ((x * 255) / w.max(1)) as u8;
        let g = ((y * 255) / h.max(1)) as u8;
        let b = 180u8;
        let a = if x < w / 3 && y < h / 3 { 180 } else { 255 };
        *px = Rgba([r, g, b, a]);
    }
    DynamicImage::ImageRgba8(img)
}

#[test]
fn conversion_matrix_and_tool_catalog_invariants() {
    assert_eq!(ToolID::ALL.len(), 26);
    assert_eq!(FileActionId::ALL.len(), 5);

    let png_targets = ConversionMatrix::targets_for(FileFormat::Png);
    assert!(png_targets.contains(&FileFormat::Jpg));
    assert!(png_targets.contains(&FileFormat::Webp));
    assert!(png_targets.contains(&FileFormat::Pdf));
    assert!(png_targets.contains(&FileFormat::Docx));
    assert!(!png_targets.contains(&FileFormat::Png));

    let common = ConversionMatrix::common_targets(&[FileFormat::Png, FileFormat::Jpg]);
    assert!(common.contains(&FileFormat::Webp));
    assert!(common.contains(&FileFormat::Pdf));
    assert!(!common.contains(&FileFormat::Png));
    assert!(!common.contains(&FileFormat::Jpg));

    assert!(ConversionMatrix::targets_for(FileFormat::Zip).is_empty());

    let single_img_tools = ToolID::available_for(&[FileFormat::Png]);
    assert!(single_img_tools.contains(&ToolID::Compress));
    assert!(single_img_tools.contains(&ToolID::EditImage));
    assert!(!single_img_tools.contains(&ToolID::CreateCollage));

    let multi_img_tools = ToolID::available_for(&[FileFormat::Png, FileFormat::Jpg]);
    assert!(multi_img_tools.contains(&ToolID::CreateCollage));
    assert!(!multi_img_tools.contains(&ToolID::CropImage));

    let single_pdf_tools = ToolID::available_for(&[FileFormat::Pdf]);
    assert!(single_pdf_tools.contains(&ToolID::AnnotatePDF));
    assert!(single_pdf_tools.contains(&ToolID::MergePDF));
    assert!(single_pdf_tools.contains(&ToolID::OrganizePDF));
    assert!(single_pdf_tools.contains(&ToolID::SplitPDF));

    assert!(ToolID::available_for(&[FileFormat::Png, FileFormat::Pdf]).is_empty());
}

#[test]
fn path_collision_validation_and_staged_output() {
    let dir = temp_dir("paths");
    assert_eq!(stripped_base_name("archive.tar.gz"), "archive");
    assert_eq!(stripped_base_name("report.final.pdf"), "report.final");

    let first = dir.join("photo 2.jpg");
    fs::write(&first, b"abc").unwrap();

    let mut reserved = HashSet::new();
    let u1 = unique_url(&dir, "photo", "", "jpg", &reserved);
    assert_eq!(u1, dir.join("photo.jpg"));
    reserved.insert("photo.jpg".into());

    let u2 = unique_url(&dir, "photo", "", "jpg", &reserved);
    // Notice photo 2.jpg already exists on disk -> skips to 3
    assert_eq!(u2, dir.join("photo 3.jpg"));

    let empty = dir.join("empty.txt");
    fs::write(&empty, b"").unwrap();
    assert!(validate_source_file(&empty, MAX_INPUT_BYTES).is_err());
    assert!(validate_source_file(Path::new("relative.txt"), MAX_INPUT_BYTES).is_err());
    assert!(validate_source_file(&first, MAX_INPUT_BYTES).is_ok());
    assert!(validate_output_dir(&dir).is_ok());
    assert_eq!(
        strip_verbatim_prefix(Path::new(r"\\?\C:\Users\Demo\file.png")),
        Path::new(r"C:\Users\Demo\file.png")
    );
    let long_raw = format!(r"\\?\C:\{}", "a".repeat(260));
    assert_eq!(strip_verbatim_prefix(Path::new(&long_raw)), Path::new(&long_raw));

    let dest = dir.join("staged_final.txt");
    let staged = StagedOutput::new(&dest).unwrap();
    fs::write(&staged.stage_path, b"hello stage").unwrap();
    let published = staged.publish().unwrap();
    assert_eq!(published, dest);
    assert_eq!(fs::read(&dest).unwrap(), b"hello stage");

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn image_conversions_svg_and_image_tools() {
    let dir = temp_dir("images");
    let src_png = dir.join("source.png");
    let img = sample_rgba(120, 80);
    image_engine::write_image(&img, &src_png, FileFormat::Png, 0.9, "").unwrap();

    let cfg = AppSettings::default();
    let cancel = AtomicBool::new(false);

    for &(target, ext) in &[
        (FileFormat::Jpg, "jpg"),
        (FileFormat::Webp, "webp"),
        (FileFormat::Bmp, "bmp"),
        (FileFormat::Tiff, "tiff"),
        (FileFormat::Pdf, "pdf"),
        (FileFormat::Docx, "docx"),
    ] {
        let dest = dir.join(format!("out.{ext}"));
        let out = convert_file(ConversionRequest {
            source: &src_png,
            source_format: FileFormat::Png,
            target,
            destination: &dest,
            settings: &cfg,
            cancel: &cancel,
            on_progress: &|_| {},
        })
        .unwrap();
        assert!(out.is_file() && fs::metadata(&out).unwrap().len() > 0);
    }

    // SVG rasterization -> PNG
    let src_svg = dir.join("vector.svg");
    fs::write(
        &src_svg,
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><circle cx="50" cy="50" r="40" fill="#ff5c0f"/></svg>"##,
    )
    .unwrap();
    let svg_png = dir.join("vector_out.png");
    convert_file(ConversionRequest {
        source: &src_svg,
        source_format: FileFormat::Svg,
        target: FileFormat::Png,
        destination: &svg_png,
        settings: &cfg,
        cancel: &cancel,
        on_progress: &|_| {},
    })
    .unwrap();
    let raster = image_engine::load_image(&svg_png, None, "").unwrap();
    assert!(raster.width() > 100 && raster.height() > 100);

    // Image ops: crop, resize, rotate, adjust, redact, frame, collage
    let loaded = image_engine::load_image(&src_png, None, "").unwrap();
    let cropped = image_ops::crop_image(&loaded, 10, 10, 60, 40).unwrap();
    assert_eq!(cropped.dimensions(), (60, 40));

    let resized = image_ops::resize_image(&loaded, ResizeMode::LongEdge, 60, 50, 0, 0, true).unwrap();
    assert_eq!(resized.dimensions(), (60, 40));

    let rotated = image_ops::rotate_and_flip(&loaded, 1, true, false);
    assert_eq!(rotated.dimensions(), (80, 120));

    let adjusted = image_ops::adjust_image(
        &loaded,
        &PhotoAdjustments {
            monochrome: true,
            contrast: 1.2,
            ..Default::default()
        },
    );
    assert_eq!(adjusted.dimensions(), (120, 80));

    let redacted = image_ops::redact_image(
        &loaded,
        &[RedactionBox {
            id: "1".into(),
            rect: RectNorm {
                x: 0.2,
                y: 0.2,
                width: 0.4,
                height: 0.4,
            },
            style: RedactionStyle::Solid,
            color: "#111111".into(),
            start: 0.0,
            end: None,
            label: "Box".into(),
        }],
    );
    let center_px = redacted.get_pixel(45, 32);
    assert_eq!(center_px.0, [17, 17, 17, 255]);

    let framed = image_ops::frame_image(
        &loaded,
        &FrameOptions {
            background_kind: "gradient".into(),
            color: "#ffffff".into(),
            gradient_a: "#ff5c0f".into(),
            gradient_b: "#111318".into(),
            gradient_angle: 45.0,
            background_image_path: None,
            background_blur: 0.0,
            aspect_ratio: Some(1.0),
            padding: 0.1,
            corner_radius: 12.0,
            shadow: 16.0,
        },
        "",
    )
    .unwrap();
    assert_eq!(framed.width(), framed.height());
    assert!(framed.width() >= loaded.width());

    let collage = image_ops::create_collage(
        &[loaded.clone(), cropped],
        &CollageOptions {
            layout: CollageLayout::Grid,
            width: 400,
            height: 300,
            spacing: 12.0,
            corner_radius: 8.0,
            background: "#ffffff".into(),
        },
    )
    .unwrap();
    assert_eq!(collage.dimensions(), (400, 300));

    // Image compressor
    let compressed_jpg = dir.join("compressed.jpg");
    compressor::compress(
        &src_png,
        CompressionPreset::Strong,
        80,
        Some(15_000),
        &compressed_jpg,
        "",
        &cancel,
        &|_| {},
    )
    .unwrap();
    assert!(fs::metadata(&compressed_jpg).unwrap().len() <= 15_000);

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn pdf_merge_split_organize_and_metadata() {
    let dir = temp_dir("docs-pdf");

    let pdf_a = dir.join("a.pdf");
    let pdf_b = dir.join("b.pdf");
    document_engine::write_text_pdf("Page one alpha\x0CPage two beta", &pdf_a).unwrap();
    document_engine::write_text_pdf("Page three gamma", &pdf_b).unwrap();

    let rots_a = pdf_ops::get_page_rotations(&pdf_a).unwrap();
    assert_eq!(rots_a.len(), 2);

    let merged = dir.join("merged.pdf");
    pdf_ops::merge_pdfs(&[pdf_a.clone(), pdf_b.clone()], &merged).unwrap();
    assert_eq!(pdf_ops::get_page_rotations(&merged).unwrap().len(), 3);

    let split_dir = dir.join("split");
    let parts = pdf_ops::split_pdf(&merged, PdfSplitMode::Ranges, 1, "1-2, 3", &split_dir).unwrap();
    assert_eq!(parts.len(), 2);
    assert_eq!(pdf_ops::get_page_rotations(&parts[0]).unwrap().len(), 2);
    assert_eq!(pdf_ops::get_page_rotations(&parts[1]).unwrap().len(), 1);

    let organized = dir.join("organized.pdf");
    pdf_ops::assemble_pages(
        &[
            PdfPageRef {
                id: "p1".into(),
                source_index: 2,
                rotation: 90,
                source_path: merged.to_string_lossy().to_string(),
            },
            PdfPageRef {
                id: "p2".into(),
                source_index: 0,
                rotation: 180,
                source_path: merged.to_string_lossy().to_string(),
            },
        ],
        &organized,
    )
    .unwrap();
    assert_eq!(pdf_ops::get_page_rotations(&organized).unwrap(), vec![90, 180]);

    let pdf_meta_out = dir.join("meta_edited.pdf");
    let cancel = AtomicBool::new(false);
    metadata_ops::write_metadata(
        &organized,
        &[MetadataField {
            id: "pdf.Title".into(),
            group: "Document".into(),
            key: "Title".into(),
            value: "Wheel Report".into(),
            editable: true,
            sensitive: false,
        }],
        false,
        false,
        &pdf_meta_out,
        "",
        &cancel,
        &|_| {},
    )
    .unwrap();
    let fields = metadata_ops::read_metadata(&pdf_meta_out, "");
    assert!(fields
        .iter()
        .any(|f| f.id == "pdf.Title" && f.value == "Wheel Report"));

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn pdf_hayro_thumbnail_and_image_render() {
    let dir = temp_dir("docs-hayro");
    let pdf_a = dir.join("thumb.pdf");
    document_engine::write_text_pdf("Thumbnail test page", &pdf_a).unwrap();
    let thumb_url = pdf_ops::render_pdf_thumbnail_data_url(&pdf_a, 0, 120).unwrap();
    assert!(thumb_url.starts_with("data:image/png;base64,"));

    let cfg = AppSettings::default();
    let cancel = AtomicBool::new(false);
    let png_out = dir.join("rendered_page.png");
    convert_file(ConversionRequest {
        source: &pdf_a,
        source_format: FileFormat::Pdf,
        target: FileFormat::Png,
        destination: &png_out,
        settings: &cfg,
        cancel: &cancel,
        on_progress: &|_| {},
    })
    .unwrap();
    assert!(png_out.is_file() && fs::metadata(&png_out).unwrap().len() > 0);

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn docx_roundtrip_and_xxe_guard() {
    let dir = temp_dir("docs-docx");

    let docx_path = dir.join("sample.docx");
    docx_writer::write_docx(
        &[
            docx_writer::DocxBlock::Paragraph("First heading line".into()),
            docx_writer::DocxBlock::PageBreak,
            docx_writer::DocxBlock::Paragraph("Second page line & <check>".into()),
        ],
        &docx_path,
    )
    .unwrap();
    let extracted = docx_reader::extract_docx_lines(&docx_path).unwrap();
    assert!(extracted.iter().any(|l| l.contains("First heading line")));
    assert!(extracted.iter().any(|l| l.contains("Second page line & <check>")));

    let evil_docx = dir.join("evil.docx");
    {
        let f = fs::File::create(&evil_docx).unwrap();
        let mut zw = zip::ZipWriter::new(f);
        let opt = SimpleFileOptions::default();
        zw.start_file("[Content_Types].xml", opt).unwrap();
        zw.write_all(br#"<!DOCTYPE foo><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>"#).unwrap();
        zw.finish().unwrap();
    }
    assert!(docx_reader::extract_docx_lines(&evil_docx).is_err());

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn subtitle_and_file_actions() {
    let dir = temp_dir("docs-sub");
    let cancel = AtomicBool::new(false);

    let srt_src = dir.join("captions.srt");
    fs::write(
        &srt_src,
        "1\n00:00:01,000 --> 00:00:03,500\nHello Wheel!\n\n2\n00:00:04,000 --> 00:00:06,250\nWindows Edition.\n",
    )
    .unwrap();
    let cfg = AppSettings::default();
    let vtt_dest = dir.join("captions.vtt");
    convert_file(ConversionRequest {
        source: &srt_src,
        source_format: FileFormat::Srt,
        target: FileFormat::Vtt,
        destination: &vtt_dest,
        settings: &cfg,
        cancel: &cancel,
        on_progress: &|_| {},
    })
    .unwrap();
    let vtt_txt = fs::read_to_string(&vtt_dest).unwrap();
    assert!(vtt_txt.starts_with("WEBVTT"));
    assert!(vtt_txt.contains("00:00:01.000 --> 00:00:03.500"));

    let duped = file_actions::duplicate_files(&[srt_src.clone()]).unwrap();
    assert_eq!(duped.len(), 1);
    assert!(duped[0].is_file() && duped[0] != srt_src);

    let duped2 = file_actions::duplicate_files(&[srt_src.clone()]).unwrap();
    assert_ne!(duped2[0], duped[0]);
    assert!(duped2[0].to_string_lossy().contains("copy 2"));

    let wide = file_actions::encode_dropfiles_wide_list(&[srt_src.clone(), vtt_dest.clone()]);
    assert!(wide.ends_with(&[0, 0]));
    #[cfg(windows)]
    {
        let drop_buf = file_actions::build_dropfiles_bytes(&[srt_src.clone(), vtt_dest.clone()]);
        assert_eq!(u32::from_le_bytes(drop_buf[0..4].try_into().unwrap()), 20);
        assert_eq!(u32::from_le_bytes(drop_buf[16..20].try_into().unwrap()), 1);
        assert_eq!(drop_buf.len(), 20 + wide.len() * 2);
    }

    let sha = file_actions::hash_report(&[srt_src]).unwrap();
    assert!(sha.contains("captions.srt"));
    assert!(sha.split_whitespace().next().unwrap().len() == 64);

    let _ = fs::remove_dir_all(dir);
}

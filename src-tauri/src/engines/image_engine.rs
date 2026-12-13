use crate::engines::docx_writer::{write_docx, DocxBlock};
use crate::engines::{ffmpeg, ConversionRequest};
use crate::models::FileFormat;
use crate::paths::{file_name, MAX_INPUT_BYTES, MAX_PIXELS};
use image::codecs::avif::AvifEncoder;
use image::codecs::bmp::BmpEncoder;
use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::tiff::TiffEncoder;
use image::codecs::webp::WebPEncoder;
use image::{DynamicImage, ImageDecoder, ImageEncoder, ImageReader, Rgb, Rgba, RgbaImage};
use little_exif::exif_tag::ExifTag;
use little_exif::metadata::Metadata as LittleExifMetadata;
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, Stream};
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;

pub fn validate_dimensions(w: u32, h: u32) -> Result<(), String> {
    if w == 0 || h == 0 {
        return Err("Cannot read image dimensions. Re-export this image as PNG or JPEG and retry.".into());
    }
    if (w as u64) * (h as u64) > MAX_PIXELS {
        return Err(format!(
            "Image is {w} × {h} pixels; the limit is 40 megapixels. Resize it first, then retry."
        ));
    }
    Ok(())
}

pub fn load_image(path: &Path, max_pixel_size: Option<u32>, ffmpeg_path: &str) -> Result<DynamicImage, String> {
    let meta = fs::metadata(path).map_err(|_| format!("Could not read {}.", file_name(path)))?;
    if meta.len() > MAX_INPUT_BYTES {
        return Err("Use a regular image file smaller than 100 MB.".into());
    }
    let fmt = FileFormat::detect(path);
    if fmt == Some(FileFormat::Svg) {
        return rasterize_svg(path, max_pixel_size);
    }

    let mut img = match try_load_image_crate(path) {
        Ok(i) => i,
        Err(crate_err) => {
            #[cfg(windows)]
            {
                if let Ok(wic_img) = decode_via_wic(path) {
                    wic_img
                } else if let Ok(ff_img) = decode_via_ffmpeg(path, ffmpeg_path) {
                    ff_img
                } else {
                    return Err(crate_err);
                }
            }
            #[cfg(not(windows))]
            {
                if let Ok(ff_img) = decode_via_ffmpeg(path, ffmpeg_path) {
                    ff_img
                } else {
                    return Err(crate_err);
                }
            }
        }
    };

    validate_dimensions(img.width(), img.height())?;
    img = apply_exif_orientation(path, img);

    if let Some(max_edge) = max_pixel_size {
        if max_edge > 0 && img.width().max(img.height()) > max_edge {
            img = img.resize(max_edge, max_edge, image::imageops::FilterType::Lanczos3);
        }
    }
    Ok(img)
}

fn try_load_image_crate(path: &Path) -> Result<DynamicImage, String> {
    let reader = ImageReader::open(path)
        .map_err(|_| format!("Could not read {}.", file_name(path)))?
        .with_guessed_format()
        .map_err(|_| format!("Could not detect format of {}.", file_name(path)))?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(512 * 1024 * 1024);
    limits.max_image_width = Some(16_384);
    limits.max_image_height = Some(16_384);
    let mut decoder = reader.into_decoder().map_err(|e| format!("Unsupported or corrupt image: {e}"))?;
    let _ = decoder.set_limits(limits);
    DynamicImage::from_decoder(decoder).map_err(|e| format!("Could not decode {}: {e}", file_name(path)))
}

fn apply_exif_orientation(path: &Path, img: DynamicImage) -> DynamicImage {
    let Ok(file) = File::open(path) else {
        return img;
    };
    let mut bufreader = std::io::BufReader::new(file);
    let Ok(exif) = exif::Reader::new().read_from_container(&mut bufreader) else {
        return img;
    };
    let Some(field) = exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY) else {
        return img;
    };
    let Some(val) = field.value.get_uint(0) else {
        return img;
    };
    match val {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    }
}

pub fn rasterize_svg(path: &Path, max_pixel_size: Option<u32>) -> Result<DynamicImage, String> {
    let data = fs::read(path).map_err(|_| format!("Could not read {}.", file_name(path)))?;
    let opt = resvg::usvg::Options::default();
    let font_resolver = resvg::usvg::FontdbResolver::system();
    let resolvers = resvg::usvg::Resolvers {
        font: &font_resolver,
        ..Default::default()
    };
    let tree = resvg::usvg::Tree::from_data(&data, &opt, &resolvers)
        .map_err(|e| format!("Could not parse SVG {}: {e}", file_name(path)))?;
    let size = tree.size();
    let w = if size.width() > 0.0 { size.width() } else { 1024.0 };
    let h = if size.height() > 0.0 { size.height() } else { 1024.0 };
    let target = max_pixel_size.unwrap_or(2048) as f32;
    let scale = target / w.max(h);
    let pw = (w * scale).round().max(1.0) as u32;
    let ph = (h * scale).round().max(1.0) as u32;
    validate_dimensions(pw, ph)?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(pw, ph)
        .ok_or_else(|| "Failed allocating SVG pixel buffer.".to_string())?;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    // tiny_skia stores premultiplied RGBA; un-premultiply cleanly
    let mut raw = pixmap.take();
    for px in raw.chunks_exact_mut(4) {
        let a = px[3];
        if a > 0 && a < 255 {
            let af = a as f32 / 255.0;
            px[0] = ((px[0] as f32 / af).min(255.0)) as u8;
            px[1] = ((px[1] as f32 / af).min(255.0)) as u8;
            px[2] = ((px[2] as f32 / af).min(255.0)) as u8;
        }
    }
    let rgba = RgbaImage::from_raw(pw, ph, raw)
        .ok_or_else(|| "Failed creating RGBA image from SVG.".to_string())?;
    Ok(DynamicImage::ImageRgba8(rgba))
}

#[cfg(windows)]
fn decode_via_wic(path: &Path) -> Result<DynamicImage, String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::GENERIC_READ;
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICImagingFactory,
        WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
    };

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("WIC unavailable: {e}"))?;
        let wide: Vec<u16> = path
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let decoder = factory
            .CreateDecoderFromFilename(
                PCWSTR(wide.as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
            .map_err(|e| format!("WIC decode failed: {e}"))?;
        let frame = decoder.GetFrame(0).map_err(|e| format!("WIC frame failed: {e}"))?;
        let mut w = 0u32;
        let mut h = 0u32;
        frame.GetSize(&mut w, &mut h).map_err(|e| format!("WIC size failed: {e}"))?;
        validate_dimensions(w, h)?;
        let converter = factory
            .CreateFormatConverter()
            .map_err(|e| format!("WIC converter failed: {e}"))?;
        converter
            .Initialize(
                &frame,
                &GUID_WICPixelFormat32bppRGBA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .map_err(|e| format!("WIC convert failed: {e}"))?;
        let stride = w * 4;
        let mut buf = vec![0u8; (stride * h) as usize];
        converter
            .CopyPixels(std::ptr::null(), stride, &mut buf)
            .map_err(|e| format!("WIC copy failed: {e}"))?;
        let rgba = RgbaImage::from_raw(w, h, buf).ok_or("Invalid WIC buffer")?;
        Ok(DynamicImage::ImageRgba8(rgba))
    }
}

#[cfg(windows)]
fn encode_heic_via_wic(img: &DynamicImage, dest: &Path, quality: f64) -> Result<(), String> {
    use windows::core::{GUID, PCWSTR};
    use windows::Win32::Foundation::GENERIC_WRITE;
    use windows::Win32::Graphics::Imaging::{
        CLSID_WICImagingFactory, GUID_ContainerFormatHeif, GUID_WICPixelFormat32bppBGRA,
        IWICImagingFactory, WICBitmapEncoderNoCache,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
    };

    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut bgra = rgba.into_raw();
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
    }

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("WIC unavailable: {e}"))?;
        let stream = factory
            .CreateStream()
            .map_err(|e| format!("WIC stream failed: {e}"))?;
        let wide: Vec<u16> = dest
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        stream
            .InitializeFromFilename(PCWSTR(wide.as_ptr()), GENERIC_WRITE.0)
            .map_err(|e| format!("WIC file stream failed: {e}"))?;
        let encoder = factory
            .CreateEncoder(&GUID_ContainerFormatHeif, std::ptr::null())
            .map_err(|_| "Windows HEIF Image Extension encoder is not installed on this PC. Install 'HEIF Image Extensions' from Microsoft Store or convert to WebP/AVIF/JPG.".to_string())?;
        encoder
            .Initialize(&stream, WICBitmapEncoderNoCache)
            .map_err(|e| format!("WIC HEIF init failed: {e}"))?;
        let mut frame = None;
        encoder
            .CreateNewFrame(&mut frame, std::ptr::null_mut())
            .map_err(|e| format!("WIC HEIF frame failed: {e}"))?;
        let frame = frame.ok_or("WIC HEIF frame missing")?;
        let _ = quality;
        frame
            .Initialize(None)
            .map_err(|e| format!("WIC HEIF frame init failed: {e}"))?;
        frame
            .SetSize(w, h)
            .map_err(|e| format!("WIC HEIF set size failed: {e}"))?;
        let mut fmt: GUID = GUID_WICPixelFormat32bppBGRA;
        frame
            .SetPixelFormat(&mut fmt)
            .map_err(|e| format!("WIC HEIF pixel format failed: {e}"))?;
        frame
            .WritePixels(h, w * 4, &bgra)
            .map_err(|e| format!("WIC HEIF write pixels failed: {e}"))?;
        frame.Commit().map_err(|e| format!("WIC HEIF commit failed: {e}"))?;
        encoder.Commit().map_err(|e| format!("WIC HEIF encoder commit failed: {e}"))?;
    }
    Ok(())
}

fn decode_via_ffmpeg(path: &Path, ffmpeg_path: &str) -> Result<DynamicImage, String> {
    let temp = std::env::temp_dir().join(format!("wheel-dec-{}.png", uuid::Uuid::new_v4()));
    let args = vec![
        "-i".to_string(),
        path.to_string_lossy().to_string(),
        "-frames:v".to_string(),
        "1".to_string(),
        temp.to_string_lossy().to_string(),
    ];
    let res = ffmpeg::run_capture(ffmpeg_path, &args, "Decoding image");
    let loaded = res.and_then(|_| try_load_image_crate(&temp));
    let _ = fs::remove_file(&temp);
    loaded
}

pub fn flatten_alpha_white(img: &DynamicImage) -> image::RgbImage {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut rgb = image::RgbImage::new(w, h);
    for (x, y, px) in rgba.enumerate_pixels() {
        let Rgba([r, g, b, a]) = *px;
        if a == 255 {
            rgb.put_pixel(x, y, Rgb([r, g, b]));
        } else if a == 0 {
            rgb.put_pixel(x, y, Rgb([255, 255, 255]));
        } else {
            let af = a as f32 / 255.0;
            let nr = (r as f32 * af + 255.0 * (1.0 - af)).round() as u8;
            let ng = (g as f32 * af + 255.0 * (1.0 - af)).round() as u8;
            let nb = (b as f32 * af + 255.0 * (1.0 - af)).round() as u8;
            rgb.put_pixel(x, y, Rgb([nr, ng, nb]));
        }
    }
    rgb
}

pub fn has_transparency(img: &DynamicImage) -> bool {
    match img {
        DynamicImage::ImageLuma8(_) | DynamicImage::ImageRgb8(_) | DynamicImage::ImageLuma16(_) | DynamicImage::ImageRgb16(_) | DynamicImage::ImageRgb32F(_) => false,
        _ => img.to_rgba8().pixels().any(|p| p.0[3] < 255),
    }
}

pub fn write_image(
    img: &DynamicImage,
    dest: &Path,
    format: FileFormat,
    quality: f64,
    ffmpeg_path: &str,
) -> Result<(), String> {
    let q = (quality * 100.0).round().clamp(1.0, 100.0) as u8;
    match format {
        FileFormat::Png => {
            let file = File::create(dest).map_err(|e| format!("Failed creating PNG: {e}"))?;
            let writer = BufWriter::new(file);
            let rgba = img.to_rgba8();
            PngEncoder::new(writer)
                .write_image(rgba.as_raw(), rgba.width(), rgba.height(), image::ExtendedColorType::Rgba8)
                .map_err(|e| format!("PNG encode failed: {e}"))?;
        }
        FileFormat::Jpg => {
            let rgb = flatten_alpha_white(img);
            let file = File::create(dest).map_err(|e| format!("Failed creating JPEG: {e}"))?;
            let writer = BufWriter::new(file);
            JpegEncoder::new_with_quality(writer, q)
                .write_image(rgb.as_raw(), rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8)
                .map_err(|e| format!("JPEG encode failed: {e}"))?;
        }
        FileFormat::Bmp => {
            let rgb = flatten_alpha_white(img);
            let file = File::create(dest).map_err(|e| format!("Failed creating BMP: {e}"))?;
            let mut writer = BufWriter::new(file);
            BmpEncoder::new(&mut writer)
                .write_image(rgb.as_raw(), rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8)
                .map_err(|e| format!("BMP encode failed: {e}"))?;
        }
        FileFormat::Tiff => {
            let rgba = img.to_rgba8();
            let file = File::create(dest).map_err(|e| format!("Failed creating TIFF: {e}"))?;
            let writer = BufWriter::new(file);
            TiffEncoder::new(writer)
                .write_image(rgba.as_raw(), rgba.width(), rgba.height(), image::ExtendedColorType::Rgba8)
                .map_err(|e| format!("TIFF encode failed: {e}"))?;
        }
        FileFormat::Webp => {
            // If lossy quality requested and FFmpeg has libwebp, use libwebp; else pure-Rust lossless WebP.
            if quality < 0.99 && ffmpeg::resolve_ffmpeg(ffmpeg_path).is_some() {
                if let Some(exe) = ffmpeg::resolve_ffmpeg(ffmpeg_path) {
                    if ffmpeg::available_encoders(&exe).contains("libwebp") {
                        let tmp = std::env::temp_dir().join(format!("ot-webp-{}.png", uuid::Uuid::new_v4()));
                        let res = write_image(img, &tmp, FileFormat::Png, 1.0, "").and_then(|_| {
                            let args = vec![
                                "-i".into(),
                                tmp.to_string_lossy().to_string(),
                                "-frames:v".into(),
                                "1".into(),
                                "-c:v".into(),
                                "libwebp".into(),
                                "-quality".into(),
                                q.to_string(),
                                "-f".into(),
                                "webp".into(),
                                dest.to_string_lossy().to_string(),
                            ];
                            ffmpeg::run_capture(ffmpeg_path, &args, "Encoding WebP").map(|_| ())
                        });
                        let _ = fs::remove_file(&tmp);
                        if res.is_ok() {
                            return Ok(());
                        }
                    }
                }
            }
            let rgba = img.to_rgba8();
            let file = File::create(dest).map_err(|e| format!("Failed creating WebP: {e}"))?;
            let writer = BufWriter::new(file);
            WebPEncoder::new_lossless(writer)
                .write_image(rgba.as_raw(), rgba.width(), rgba.height(), image::ExtendedColorType::Rgba8)
                .map_err(|e| format!("WebP encode failed: {e}"))?;
        }
        FileFormat::Avif => {
            let rgba = img.to_rgba8();
            let file = File::create(dest).map_err(|e| format!("Failed creating AVIF: {e}"))?;
            let writer = BufWriter::new(file);
            AvifEncoder::new_with_speed_quality(writer, 6, q)
                .write_image(rgba.as_raw(), rgba.width(), rgba.height(), image::ExtendedColorType::Rgba8)
                .map_err(|e| format!("AVIF encode failed: {e}"))?;
        }
        FileFormat::Heic => {
            #[cfg(windows)]
            {
                encode_heic_via_wic(img, dest, quality)?;
            }
            #[cfg(not(windows))]
            {
                return Err("HEIC encoding requires Windows HEIF Image Extensions.".into());
            }
        }
        FileFormat::Ico => {
            write_multi_size_ico(img, dest)?;
        }
        _ => return Err(format!("Unsupported image target format: {}", format.display_name())),
    }
    Ok(())
}

pub fn write_multi_size_ico(img: &DynamicImage, dest: &Path) -> Result<(), String> {
    let mut frames = Vec::new();
    for size in [256u32, 128, 64, 48, 32, 16] {
        let resized = img.resize(size, size, image::imageops::FilterType::Lanczos3).to_rgba8();
        let mut canvas = RgbaImage::new(size, size);
        let ox = (size.saturating_sub(resized.width())) / 2;
        let oy = (size.saturating_sub(resized.height())) / 2;
        image::imageops::overlay(&mut canvas, &resized, ox as i64, oy as i64);

        let mut png_bytes = Vec::new();
        PngEncoder::new(&mut png_bytes)
            .write_image(canvas.as_raw(), size, size, image::ExtendedColorType::Rgba8)
            .map_err(|e| format!("ICO PNG frame encode failed: {e}"))?;
        let frame = IcoFrame::with_encoded(png_bytes, size, size, image::ExtendedColorType::Rgba8)
            .map_err(|e| format!("ICO frame error: {e}"))?;
        frames.push(frame);
    }
    let file = File::create(dest).map_err(|e| format!("Failed creating ICO: {e}"))?;
    let writer = BufWriter::new(file);
    IcoEncoder::new(writer)
        .encode_images(&frames)
        .map_err(|e| format!("ICO encode failed: {e}"))?;
    Ok(())
}

pub fn write_images_pdf(
    images: &[DynamicImage],
    page_size_pt: Option<(f64, f64)>,
    margin_pt: f64,
    dest: &Path,
    on_progress: &dyn Fn(f64),
) -> Result<(), String> {
    if images.is_empty() {
        return Err("No images to place in the PDF.".into());
    }
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let mut page_ids = Vec::new();

    for (idx, img) in images.iter().enumerate() {
        let rgb = flatten_alpha_white(img);
        let (iw, ih) = (rgb.width(), rgb.height());
        let mut jpeg_bytes = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg_bytes, 92)
            .write_image(rgb.as_raw(), iw, ih, image::ExtendedColorType::Rgb8)
            .map_err(|e| format!("PDF image encode failed: {e}"))?;

        let (pw, ph, draw_x, draw_y, draw_w, draw_h) = if let Some((fw, fh)) = page_size_pt {
            let avail_w = (fw - margin_pt * 2.0).max(1.0);
            let avail_h = (fh - margin_pt * 2.0).max(1.0);
            let scale = (avail_w / iw as f64).min(avail_h / ih as f64);
            let dw = iw as f64 * scale;
            let dh = ih as f64 * scale;
            (fw, fh, (fw - dw) / 2.0, (fh - dh) / 2.0, dw, dh)
        } else {
            let pw = iw as f64 * 72.0 / 150.0;
            let ph = ih as f64 * 72.0 / 150.0;
            (pw, ph, 0.0, 0.0, pw, ph)
        };

        let img_stream = Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => iw as i64,
                "Height" => ih as i64,
                "ColorSpace" => "DeviceRGB",
                "BitsPerComponent" => 8,
                "Filter" => "DCTDecode",
            },
            jpeg_bytes,
        );
        let img_id = doc.add_object(img_stream);

        let content = Content {
            operations: vec![
                Operation::new("q", vec![]),
                Operation::new(
                    "cm",
                    vec![
                        (draw_w as f32).into(),
                        0.into(),
                        0.into(),
                        (draw_h as f32).into(),
                        (draw_x as f32).into(),
                        (draw_y as f32).into(),
                    ],
                ),
                Operation::new("Do", vec![Object::Name(b"Im0".to_vec())]),
                Operation::new("Q", vec![]),
            ],
        };
        let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode().map_err(|e| e.to_string())?));
        let resources_id = doc.add_object(dictionary! {
            "XObject" => dictionary! {
                "Im0" => img_id,
            }
        });
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), (pw as f32).into(), (ph as f32).into()],
            "Resources" => resources_id,
            "Contents" => content_id,
        });
        page_ids.push(Object::Reference(page_id));
        on_progress((idx + 1) as f64 / images.len() as f64);
    }

    let pages_dict = dictionary! {
        "Type" => "Pages",
        "Count" => page_ids.len() as i64,
        "Kids" => page_ids,
    };
    doc.objects.insert(pages_id, Object::Dictionary(pages_dict));
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    doc.compress();
    doc.save(dest).map_err(|e| format!("Failed saving PDF: {e}"))?;
    Ok(())
}

pub fn convert(req: &ConversionRequest<'_>, stage_path: &Path) -> Result<(), String> {
    let img = load_image(req.source, None, &req.settings.ffmpeg_path)?;
    (req.on_progress)(0.3);
    match req.target {
        FileFormat::Pdf => {
            write_images_pdf(&[img], None, 0.0, stage_path, req.on_progress)?;
        }
        FileFormat::Docx => {
            let tmp = std::env::temp_dir().join(format!("ot-imgdocx-{}.png", uuid::Uuid::new_v4()));
            let res = write_image(&img, &tmp, FileFormat::Png, 1.0, "").and_then(|_| {
                write_docx(&[DocxBlock::Image(tmp.clone(), img.width(), img.height())], stage_path)
            });
            let _ = fs::remove_file(&tmp);
            res?;
        }
        _ => {
            write_image(
                &img,
                stage_path,
                req.target,
                req.settings.jpeg_quality,
                &req.settings.ffmpeg_path,
            )?;
            if req.settings.preserve_metadata
                && matches!(
                    req.target,
                    FileFormat::Jpg | FileFormat::Png | FileFormat::Webp | FileFormat::Tiff
                )
            {
                if let Ok(mut meta) = LittleExifMetadata::new_from_path(req.source) {
                    meta.set_tag(ExifTag::Orientation(vec![1]));
                    let _ = meta.write_to_file(stage_path);
                }
            }
        }
    }
    (req.on_progress)(1.0);
    Ok(())
}

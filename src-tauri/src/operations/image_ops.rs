use crate::engines::image_engine;
use crate::models::{PhotoAdjustments, RedactionBox, RedactionStyle};
use image::imageops::{self, FilterType};
use image::{DynamicImage, GenericImageView, Rgba, RgbaImage};
use serde::{Deserialize, Serialize};

fn clamp_u8(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

pub fn adjust_image(img: &DynamicImage, adj: &PhotoAdjustments) -> DynamicImage {
    let mut rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let exposure_mul = 2.0_f32.powf(adj.exposure as f32);
    let brightness = adj.brightness as f32;
    let contrast = adj.contrast as f32;
    let highlights = adj.highlights as f32;
    let shadows = adj.shadows as f32;
    let saturation = adj.saturation as f32;
    let vibrance = adj.vibrance as f32;
    let sepia = adj.sepia as f32;
    let dehaze = adj.dehaze as f32;
    let vignette = adj.vignette as f32;
    let grain = adj.grain as f32;

    // Temperature & Tint shifts relative to 6500K neutral
    let temp_delta = ((6500.0 - adj.temperature) / 3500.0) as f32;
    let tint_delta = (adj.tint / 100.0) as f32;

    let half_w = (w as f32) * 0.5;
    let half_h = (h as f32) * 0.5;
    let max_dist = (half_w * half_w + half_h * half_h).sqrt().max(1.0);

    // Light blur pass first if noise reduction requested
    if adj.noise_reduction > 0.01 {
        let sigma = (adj.noise_reduction as f32 * 1.6).max(0.4);
        let blurred = imageops::blur(&rgba, sigma);
        let mix = (adj.noise_reduction as f32).clamp(0.0, 0.85);
        for (p, bp) in rgba.pixels_mut().zip(blurred.pixels()) {
            p[0] = clamp_u8(p[0] as f32 * (1.0 - mix) + bp[0] as f32 * mix);
            p[1] = clamp_u8(p[1] as f32 * (1.0 - mix) + bp[1] as f32 * mix);
            p[2] = clamp_u8(p[2] as f32 * (1.0 - mix) + bp[2] as f32 * mix);
        }
    }

    // Clarity & Sharpness via unsharp mask blend
    if adj.clarity > 0.01 {
        let low_freq = imageops::blur(&rgba, 8.0);
        let amt = (adj.clarity as f32) * 0.65;
        for (p, lf) in rgba.pixels_mut().zip(low_freq.pixels()) {
            p[0] = clamp_u8(p[0] as f32 + (p[0] as f32 - lf[0] as f32) * amt);
            p[1] = clamp_u8(p[1] as f32 + (p[1] as f32 - lf[1] as f32) * amt);
            p[2] = clamp_u8(p[2] as f32 + (p[2] as f32 - lf[2] as f32) * amt);
        }
    }
    if adj.sharpness > 0.01 {
        let blurred = imageops::blur(&rgba, 1.1);
        let amt = (adj.sharpness as f32) * 0.9;
        for (p, bp) in rgba.pixels_mut().zip(blurred.pixels()) {
            p[0] = clamp_u8(p[0] as f32 + (p[0] as f32 - bp[0] as f32) * amt);
            p[1] = clamp_u8(p[1] as f32 + (p[1] as f32 - bp[1] as f32) * amt);
            p[2] = clamp_u8(p[2] as f32 + (p[2] as f32 - bp[2] as f32) * amt);
        }
    }

    let mut seed: u32 = 0x1234_5678;

    for (x, y, px) in rgba.enumerate_pixels_mut() {
        let mut r = px[0] as f32 / 255.0;
        let mut g = px[1] as f32 / 255.0;
        let mut b = px[2] as f32 / 255.0;

        // Exposure & brightness
        r = r * exposure_mul + brightness;
        g = g * exposure_mul + brightness;
        b = b * exposure_mul + brightness;

        // Contrast + Dehaze
        let eff_contrast = contrast * (1.0 + dehaze * 0.35);
        let dh_shift = -dehaze * 0.05;
        r = (r - 0.5) * eff_contrast + 0.5 + dh_shift;
        g = (g - 0.5) * eff_contrast + 0.5 + dh_shift;
        b = (b - 0.5) * eff_contrast + 0.5 + dh_shift;

        // Temperature & tint
        if temp_delta.abs() > 0.001 || tint_delta.abs() > 0.001 {
            r += temp_delta * 0.12 - tint_delta * 0.04;
            g += tint_delta * 0.08;
            b -= temp_delta * 0.12 + tint_delta * 0.04;
        }

        // Highlights & shadows
        let lum = (0.2126 * r + 0.7152 * g + 0.0722 * b).clamp(0.0, 1.0);
        if (highlights - 1.0).abs() > 0.001 && lum > 0.5 {
            let factor = 1.0 + (highlights - 1.0) * ((lum - 0.5) * 2.0);
            r *= factor;
            g *= factor;
            b *= factor;
        }
        if shadows.abs() > 0.001 && lum < 0.55 {
            let lift = shadows * 0.35 * (1.0 - lum / 0.55);
            r += lift;
            g += lift;
            b += lift;
        }

        // Saturation + Vibrance + Dehaze saturation
        let eff_sat = saturation * (1.0 + dehaze * 0.2);
        let gray = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let max_c = r.max(g).max(b);
        let min_c = r.min(g).min(b);
        let cur_sat = max_c - min_c;
        let vib_mul = eff_sat + vibrance * (1.0 - cur_sat);
        r = gray + (r - gray) * vib_mul;
        g = gray + (g - gray) * vib_mul;
        b = gray + (b - gray) * vib_mul;

        // Sepia
        if sepia > 0.001 {
            let sr = 0.393 * r + 0.769 * g + 0.189 * b;
            let sg = 0.349 * r + 0.686 * g + 0.168 * b;
            let sb = 0.272 * r + 0.534 * g + 0.131 * b;
            r = r * (1.0 - sepia) + sr * sepia;
            g = g * (1.0 - sepia) + sg * sepia;
            b = b * (1.0 - sepia) + sb * sepia;
        }

        // Monochrome
        if adj.monochrome {
            let m = 0.299 * r + 0.587 * g + 0.114 * b;
            r = m;
            g = m;
            b = m;
        }

        // Vignette
        if vignette > 0.001 {
            let dx = x as f32 - half_w;
            let dy = y as f32 - half_h;
            let dist = (dx * dx + dy * dy).sqrt() / max_dist;
            let falloff = (1.0 - vignette * 0.45 * dist * dist).clamp(0.15, 1.0);
            r *= falloff;
            g *= falloff;
            b *= falloff;
        }

        // Grain
        if grain > 0.001 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (((seed >> 16) & 0xFF) as f32 / 255.0 - 0.5) * grain * 0.22;
            r += noise;
            g += noise;
            b += noise;
        }

        px[0] = clamp_u8(r * 255.0);
        px[1] = clamp_u8(g * 255.0);
        px[2] = clamp_u8(b * 255.0);
    }

    DynamicImage::ImageRgba8(rgba)
}

fn parse_hex_color(hex: &str) -> Rgba<u8> {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() >= 6 {
        let r = u8::from_str_radix(&clean[0..2], 16).unwrap_or(0);
        let g = u8::from_str_radix(&clean[2..4], 16).unwrap_or(0);
        let b = u8::from_str_radix(&clean[4..6], 16).unwrap_or(0);
        let a = if clean.len() >= 8 {
            u8::from_str_radix(&clean[6..8], 16).unwrap_or(255)
        } else {
            255
        };
        return Rgba([r, g, b, a]);
    }
    Rgba([0, 0, 0, 255])
}

pub fn redact_image(img: &DynamicImage, redactions: &[RedactionBox]) -> DynamicImage {
    let mut rgba = img.to_rgba8();
    let (iw, ih) = rgba.dimensions();

    for r in redactions {
        let rx = (r.rect.x * iw as f64).round().max(0.0) as u32;
        let ry = (r.rect.y * ih as f64).round().max(0.0) as u32;
        let rw = (r.rect.width * iw as f64).round().max(0.0) as u32;
        let rh = (r.rect.height * ih as f64).round().max(0.0) as u32;
        if rx >= iw || ry >= ih || rw == 0 || rh == 0 {
            continue;
        }
        let cw = rw.min(iw - rx);
        let ch = rh.min(ih - ry);

        match r.style {
            RedactionStyle::Solid => {
                let col = parse_hex_color(&r.color);
                for y in ry..(ry + ch) {
                    for x in rx..(rx + cw) {
                        rgba.put_pixel(x, y, col);
                    }
                }
            }
            RedactionStyle::Blur => {
                let patch = imageops::crop_imm(&rgba, rx, ry, cw, ch).to_image();
                let sigma = ((cw.min(ch) as f32) / 6.0).clamp(6.0, 32.0);
                let blurred = imageops::blur(&patch, sigma);
                imageops::replace(&mut rgba, &blurred, rx as i64, ry as i64);
            }
            RedactionStyle::Pixelate => {
                let patch = imageops::crop_imm(&rgba, rx, ry, cw, ch).to_image();
                let block = (cw.min(ch) / 8).clamp(8, 36);
                let sw = (cw / block).max(1);
                let sh = (ch / block).max(1);
                let tiny = imageops::resize(&patch, sw, sh, FilterType::Triangle);
                let mosaic = imageops::resize(&tiny, cw, ch, FilterType::Nearest);
                imageops::replace(&mut rgba, &mosaic, rx as i64, ry as i64);
            }
        }
    }

    DynamicImage::ImageRgba8(rgba)
}

pub fn rotate_and_flip(
    img: &DynamicImage,
    quarter_turns: i32,
    flip_h: bool,
    flip_v: bool,
) -> DynamicImage {
    let turns = quarter_turns.rem_euclid(4);
    let mut out = match turns {
        1 => img.rotate90(),
        2 => img.rotate180(),
        3 => img.rotate270(),
        _ => img.clone(),
    };
    if flip_h {
        out = out.fliph();
    }
    if flip_v {
        out = out.flipv();
    }
    out
}

pub fn crop_image(img: &DynamicImage, x: u32, y: u32, w: u32, h: u32) -> Result<DynamicImage, String> {
    let (iw, ih) = img.dimensions();
    let cx = x.min(iw.saturating_sub(1));
    let cy = y.min(ih.saturating_sub(1));
    let cw = w.min(iw.saturating_sub(cx));
    let ch = h.min(ih.saturating_sub(cy));
    if cw == 0 || ch == 0 {
        return Err("Crop dimensions must be greater than zero.".into());
    }
    Ok(img.crop_imm(cx, cy, cw, ch))
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResizeMode {
    LongEdge,
    Percent,
    Exact,
}

pub fn resize_image(
    img: &DynamicImage,
    mode: ResizeMode,
    long_edge: u32,
    percent: u32,
    width: u32,
    height: u32,
    lock_aspect: bool,
) -> Result<DynamicImage, String> {
    let (iw, ih) = img.dimensions();
    let (tw, th) = match mode {
        ResizeMode::LongEdge => {
            let target = long_edge.max(1);
            let longest = iw.max(ih);
            if longest <= target {
                (iw, ih)
            } else {
                let scale = target as f64 / longest as f64;
                ((iw as f64 * scale).round().max(1.0) as u32, (ih as f64 * scale).round().max(1.0) as u32)
            }
        }
        ResizeMode::Percent => {
            let scale = (percent.max(1) as f64) / 100.0;
            ((iw as f64 * scale).round().max(1.0) as u32, (ih as f64 * scale).round().max(1.0) as u32)
        }
        ResizeMode::Exact => {
            let w = width.max(1);
            let h = height.max(1);
            if lock_aspect {
                let scale = (w as f64 / iw as f64).min(h as f64 / ih as f64);
                ((iw as f64 * scale).round().max(1.0) as u32, (ih as f64 * scale).round().max(1.0) as u32)
            } else {
                (w, h)
            }
        }
    };
    image_engine::validate_dimensions(tw, th)?;
    if tw == iw && th == ih {
        return Ok(img.clone());
    }
    Ok(img.resize_exact(tw, th, FilterType::Lanczos3))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameOptions {
    pub background_kind: String, // "color" | "gradient" | "image"
    pub color: String,
    pub gradient_a: String,
    pub gradient_b: String,
    pub gradient_angle: f64,
    pub background_image_path: Option<String>,
    pub background_blur: f64,
    pub aspect_ratio: Option<f64>, // None or <0 => original
    pub padding: f64,
    pub corner_radius: f64,
    pub shadow: f64,
}

fn rounded_rect_alpha(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    if r <= 0.5 {
        return 1.0;
    }
    let rad = r.min(w * 0.5).min(h * 0.5);
    let cx = if x < rad {
        rad - x
    } else if x > w - rad {
        x - (w - rad)
    } else {
        return 1.0;
    };
    let cy = if y < rad {
        rad - y
    } else if y > h - rad {
        y - (h - rad)
    } else {
        return 1.0;
    };
    let dist = (cx * cx + cy * cy).sqrt();
    (rad + 0.5 - dist).clamp(0.0, 1.0)
}

pub fn frame_image(img: &DynamicImage, opts: &FrameOptions, ffmpeg_path: &str) -> Result<DynamicImage, String> {
    let (iw, ih) = (img.width() as f64, img.height() as f64);
    let (mut cw, mut ch) = match opts.aspect_ratio {
        Some(ratio) if ratio > 0.0 => {
            if iw / ih > ratio {
                (iw, iw / ratio)
            } else {
                (ih * ratio, ih)
            }
        }
        _ => (iw, ih),
    };

    let pad = opts.padding.clamp(0.0, 0.4) * cw.min(ch);
    if opts.aspect_ratio.map(|r| r > 0.0).unwrap_or(false) {
        let factor = ((cw + pad * 2.0) / cw).max((ch + pad * 2.0) / ch);
        cw *= factor;
        ch *= factor;
    } else {
        cw += pad * 2.0;
        ch += pad * 2.0;
    }

    let canvas_w = cw.round().max(1.0) as u32;
    let canvas_h = ch.round().max(1.0) as u32;
    image_engine::validate_dimensions(canvas_w, canvas_h)?;

    let scale = ((cw - pad * 2.0) / iw).min((ch - pad * 2.0) / ih);
    let drawn_w = (iw * scale).round().max(1.0) as u32;
    let drawn_h = (ih * scale).round().max(1.0) as u32;
    let ox = ((canvas_w as f64 - drawn_w as f64) * 0.5).round() as i64;
    let oy = ((canvas_h as f64 - drawn_h as f64) * 0.5).round() as i64;

    let mut canvas = RgbaImage::new(canvas_w, canvas_h);

    match opts.background_kind.as_str() {
        "gradient" => {
            let ca = parse_hex_color(&opts.gradient_a);
            let cb = parse_hex_color(&opts.gradient_b);
            let rad = opts.gradient_angle.to_radians();
            let dx = rad.cos();
            let dy = rad.sin();
            for (x, y, px) in canvas.enumerate_pixels_mut() {
                let nx = (x as f64 / canvas_w.max(1) as f64) - 0.5;
                let ny = (y as f64 / canvas_h.max(1) as f64) - 0.5;
                let t = (nx * dx + ny * dy + 0.5).clamp(0.0, 1.0) as f32;
                *px = Rgba([
                    clamp_u8(ca[0] as f32 * (1.0 - t) + cb[0] as f32 * t),
                    clamp_u8(ca[1] as f32 * (1.0 - t) + cb[1] as f32 * t),
                    clamp_u8(ca[2] as f32 * (1.0 - t) + cb[2] as f32 * t),
                    255,
                ]);
            }
        }
        "image" => {
            let bg_src = if let Some(ref p) = opts.background_image_path {
                image_engine::load_image(std::path::Path::new(p), Some(3000), ffmpeg_path)?
            } else {
                img.clone()
            };
            let bg_scale = (canvas_w as f64 / bg_src.width() as f64).max(canvas_h as f64 / bg_src.height() as f64);
            let bw = (bg_src.width() as f64 * bg_scale).round().max(1.0) as u32;
            let bh = (bg_src.height() as f64 * bg_scale).round().max(1.0) as u32;
            let mut resized = bg_src.resize_exact(bw, bh, FilterType::Triangle).to_rgba8();
            let cx = (bw.saturating_sub(canvas_w)) / 2;
            let cy = (bh.saturating_sub(canvas_h)) / 2;
            let mut cropped = imageops::crop(&mut resized, cx, cy, canvas_w.min(bw), canvas_h.min(bh)).to_image();
            if opts.background_blur > 0.5 {
                let sigma = (opts.background_blur as f32 * 0.45).clamp(1.0, 50.0);
                cropped = imageops::blur(&cropped, sigma);
            }
            imageops::replace(&mut canvas, &cropped, 0, 0);
        }
        _ => {
            let col = parse_hex_color(&opts.color);
            for px in canvas.pixels_mut() {
                *px = col;
            }
        }
    }

    // Soft drop shadow
    if opts.shadow > 0.5 {
        let mut shadow_layer = RgbaImage::from_pixel(canvas_w, canvas_h, Rgba([0, 0, 0, 0]));
        let rad = opts.corner_radius as f32;
        let y_off = (opts.shadow / 3.0).round() as i64;
        for ly in 0..drawn_h {
            for lx in 0..drawn_w {
                let sx = ox + lx as i64;
                let sy = oy + ly as i64 + y_off;
                if sx >= 0 && sy >= 0 && (sx as u32) < canvas_w && (sy as u32) < canvas_h {
                    let a = rounded_rect_alpha(lx as f32, ly as f32, drawn_w as f32, drawn_h as f32, rad);
                    if a > 0.0 {
                        shadow_layer.put_pixel(sx as u32, sy as u32, Rgba([0, 0, 0, (a * 92.0) as u8]));
                    }
                }
            }
        }
        let blurred_shadow = imageops::blur(&shadow_layer, (opts.shadow as f32 * 0.55).clamp(1.0, 48.0));
        imageops::overlay(&mut canvas, &blurred_shadow, 0, 0);
    }

    // Rounded foreground image
    let mut fg = img.resize_exact(drawn_w, drawn_h, FilterType::Lanczos3).to_rgba8();
    let rad = opts.corner_radius as f32;
    if rad > 0.5 {
        for (x, y, px) in fg.enumerate_pixels_mut() {
            let mask = rounded_rect_alpha(x as f32, y as f32, drawn_w as f32, drawn_h as f32, rad);
            px[3] = ((px[3] as f32) * mask).round() as u8;
        }
    }
    imageops::overlay(&mut canvas, &fg, ox, oy);
    Ok(DynamicImage::ImageRgba8(canvas))
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CollageLayout {
    Grid,
    Row,
    Column,
    Featured,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollageOptions {
    pub layout: CollageLayout,
    pub width: u32,
    pub height: u32,
    pub spacing: f64,
    pub corner_radius: f64,
    pub background: String,
}

pub fn collage_frames(count: usize, opts: &CollageOptions) -> Vec<(f64, f64, f64, f64)> {
    if count == 0 {
        return vec![];
    }
    let s = opts.spacing.max(0.0);
    let w = opts.width.max(64) as f64;
    let h = opts.height.max(64) as f64;
    let mut frames = Vec::with_capacity(count);
    match opts.layout {
        CollageLayout::Row => {
            let cell = ((w - s * (count + 1) as f64) / count as f64).max(1.0);
            for i in 0..count {
                frames.push((s + i as f64 * (cell + s), s, cell, (h - 2.0 * s).max(1.0)));
            }
        }
        CollageLayout::Column => {
            let cell = ((h - s * (count + 1) as f64) / count as f64).max(1.0);
            for i in 0..count {
                frames.push((s, s + i as f64 * (cell + s), (w - 2.0 * s).max(1.0), cell));
            }
        }
        CollageLayout::Grid => {
            let cols = (count as f64).sqrt().ceil() as usize;
            let rows = ((count as f64) / (cols as f64)).ceil() as usize;
            let cw = ((w - s * (cols + 1) as f64) / cols as f64).max(1.0);
            let ch = ((h - s * (rows + 1) as f64) / rows as f64).max(1.0);
            for i in 0..count {
                let c = i % cols;
                let r = i / cols;
                frames.push((s + c as f64 * (cw + s), s + r as f64 * (ch + s), cw, ch));
            }
        }
        CollageLayout::Featured => {
            if count == 1 {
                return vec![(s, s, (w - 2.0 * s).max(1.0), (h - 2.0 * s).max(1.0))];
            }
            let feat_h = ((h - 3.0 * s) * 0.62).max(1.0);
            frames.push((s, s, (w - 2.0 * s).max(1.0), feat_h));
            let rest = count - 1;
            let cell = ((w - s * (rest + 1) as f64) / rest as f64).max(1.0);
            let rest_h = (h - 3.0 * s - feat_h).max(1.0);
            for i in 0..rest {
                frames.push((s + i as f64 * (cell + s), s * 2.0 + feat_h, cell, rest_h));
            }
        }
    }
    frames
}

pub fn create_collage(images: &[DynamicImage], opts: &CollageOptions) -> Result<DynamicImage, String> {
    let w = opts.width.max(64);
    let h = opts.height.max(64);
    image_engine::validate_dimensions(w, h)?;

    let bg = parse_hex_color(&opts.background);
    let mut canvas = RgbaImage::from_pixel(w, h, bg);
    let frames = collage_frames(images.len(), opts);
    let rad = opts.corner_radius as f32;

    for (img, (fx, fy, fw, fh)) in images.iter().zip(frames.into_iter()) {
        let tw = fw.round().max(1.0) as u32;
        let th = fh.round().max(1.0) as u32;
        let scale = (tw as f64 / img.width() as f64).max(th as f64 / img.height() as f64);
        let sw = (img.width() as f64 * scale).round().max(1.0) as u32;
        let sh = (img.height() as f64 * scale).round().max(1.0) as u32;
        let mut resized = img.resize_exact(sw, sh, FilterType::Lanczos3).to_rgba8();
        let cx = sw.saturating_sub(tw) / 2;
        let cy = sh.saturating_sub(th) / 2;
        let mut cell = imageops::crop(&mut resized, cx, cy, tw.min(sw), th.min(sh)).to_image();
        if rad > 0.5 {
            for (px, py, p) in cell.enumerate_pixels_mut() {
                let m = rounded_rect_alpha(px as f32, py as f32, tw as f32, th as f32, rad);
                p[3] = ((p[3] as f32) * m).round() as u8;
            }
        }
        imageops::overlay(&mut canvas, &cell, fx.round() as i64, fy.round() as i64);
    }

    Ok(DynamicImage::ImageRgba8(canvas))
}

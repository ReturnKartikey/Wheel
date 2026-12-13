use crate::engines::ConversionRequest;
use crate::models::FileFormat;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct SubtitleCue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

pub fn read_text_lossy(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|_| format!("Could not read {}.", path.display()))?;
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return Ok(String::from_utf8_lossy(&bytes[3..]).into_owned());
    }
    if let Ok(s) = std::str::from_utf8(&bytes) {
        return Ok(s.to_string());
    }
    // Fallback ISO-8859-1 / Windows-1252 single-byte decode
    Ok(bytes.iter().map(|&b| b as char).collect())
}

pub fn parse(text: &str, hint: FileFormat) -> Vec<SubtitleCue> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    if hint == FileFormat::Ass
        || (normalized.contains("[Events]") && normalized.contains("Dialogue:"))
    {
        let ass_cues = parse_ass(&normalized);
        if !ass_cues.is_empty() {
            return ass_cues;
        }
    }
    let mut lines: Vec<&str> = normalized.split('\n').collect();
    if hint == FileFormat::Vtt || lines.first().map(|l| l.starts_with("WEBVTT")).unwrap_or(false) {
        let mut idx = 0;
        while idx < lines.len() && !lines[idx].trim().is_empty() && !lines[idx].contains("-->") {
            idx += 1;
        }
        while idx < lines.len() && lines[idx].trim().is_empty() {
            idx += 1;
        }
        lines = lines[idx..].to_vec();
    }
    let mut cues = Vec::new();
    let mut index = 0usize;
    let mut saw_timecode = false;
    while index < lines.len() {
        let line = lines[index].trim();
        if line.contains("-->") {
            saw_timecode = true;
            let parts: Vec<&str> = line.split("-->").collect();
            let start = parse_timestamp(parts[0]);
            let end_token = parts
                .get(1)
                .and_then(|s| s.trim().split_whitespace().next())
                .unwrap_or("");
            let end = parse_timestamp(end_token);
            let mut body = Vec::new();
            index += 1;
            while index < lines.len() && !lines[index].trim().is_empty() {
                body.push(lines[index]);
                index += 1;
            }
            if let (Some(s), Some(e)) = (start, end) {
                if e >= s {
                    cues.push(SubtitleCue {
                        start: s,
                        end: e,
                        text: body.join("\n"),
                    });
                }
            }
        } else {
            index += 1;
        }
    }
    if !saw_timecode {
        return plain_text_cues(&normalized);
    }
    cues
}

pub fn plain_text_cues(text: &str) -> Vec<SubtitleCue> {
    let blocks: Vec<String> = text
        .split("\n\n")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let source: Vec<String> = if blocks.is_empty() {
        text.split('\n')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        blocks
    };
    let mut cues = Vec::new();
    let mut clock = 0.0f64;
    for block in source {
        let words = block.split_whitespace().count();
        let duration = ((words as f64) * 0.35).clamp(1.5, 8.0);
        cues.push(SubtitleCue {
            start: clock,
            end: clock + duration,
            text: block,
        });
        clock += duration;
    }
    cues
}

fn parse_ass(text: &str) -> Vec<SubtitleCue> {
    let mut cues = Vec::new();
    let mut in_events = false;
    let mut start_idx = 1usize;
    let mut end_idx = 2usize;
    let mut text_idx = 9usize;

    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_events = line.eq_ignore_ascii_case("[Events]");
            continue;
        }
        if !in_events {
            continue;
        }
        if let Some(fmt_spec) = line.strip_prefix("Format:") {
            for (i, col) in fmt_spec.split(',').enumerate() {
                let c = col.trim().to_ascii_lowercase();
                if c == "start" {
                    start_idx = i;
                } else if c == "end" {
                    end_idx = i;
                } else if c == "text" {
                    text_idx = i;
                }
            }
            continue;
        }
        let Some(body) = line.strip_prefix("Dialogue:") else {
            continue;
        };
        let fields: Vec<&str> = body.splitn(text_idx + 1, ',').collect();
        let Some(s_raw) = fields.get(start_idx) else {
            continue;
        };
        let Some(e_raw) = fields.get(end_idx) else {
            continue;
        };
        let Some(t_raw) = fields.get(text_idx) else {
            continue;
        };
        if let (Some(start), Some(end)) = (parse_timestamp(s_raw), parse_timestamp(e_raw)) {
            if end >= start {
                let clean_text = strip_tags(&t_raw.trim().replace("\\N", "\n").replace("\\n", "\n"));
                cues.push(SubtitleCue {
                    start,
                    end,
                    text: clean_text,
                });
            }
        }
    }
    cues
}

fn format_ass_timestamp(seconds: f64) -> String {
    let clamped = if seconds.is_finite() {
        seconds.clamp(0.0, 35_999.99)
    } else {
        0.0
    };
    let total_cs = (clamped * 100.0).round() as u64;
    let hours = total_cs / 360_000;
    let minutes = (total_cs / 6_000) % 60;
    let secs = (total_cs / 100) % 60;
    let cs = total_cs % 100;
    format!("{hours}:{minutes:02}:{secs:02}.{cs:02}")
}

pub fn parse_timestamp(raw: &str) -> Option<f64> {
    let cleaned = raw.trim().replace(',', ".");
    let parts: Vec<&str> = cleaned.split(':').collect();
    if parts.is_empty() || parts.len() > 3 {
        return None;
    }
    let mut total = 0.0f64;
    for part in parts {
        let value: f64 = part.parse().ok()?;
        if !value.is_finite() || value < 0.0 {
            return None;
        }
        total = total * 60.0 + value;
    }
    Some(total)
}

pub fn format_timestamp(seconds: f64, sep: char) -> String {
    let clamped = if seconds.is_finite() {
        seconds.clamp(0.0, 315_360_000.0)
    } else {
        0.0
    };
    let total_millis = (clamped * 1000.0).round() as u64;
    let hours = total_millis / 3_600_000;
    let minutes = (total_millis / 60_000) % 60;
    let secs = (total_millis / 1000) % 60;
    let millis = (total_millis % 1000).min(999);
    format!("{hours:02}:{minutes:02}:{secs:02}{sep}{millis:03}")
}

pub fn strip_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_angle = false;
    let mut in_brace = false;
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if !in_angle && !in_brace && chars[i] == '<' {
            in_angle = true;
            i += 1;
            continue;
        }
        if in_angle {
            if chars[i] == '>' {
                in_angle = false;
            }
            i += 1;
            continue;
        }
        if !in_brace && chars[i] == '{' && chars.get(i + 1) == Some(&'\\') {
            in_brace = true;
            i += 2;
            continue;
        }
        if in_brace {
            if chars[i] == '}' {
                in_brace = false;
            }
            i += 1;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

pub fn serialize(cues: &[SubtitleCue], target: FileFormat) -> String {
    match target {
        FileFormat::Vtt => {
            let mut out = String::from("WEBVTT\n\n");
            for cue in cues {
                out.push_str(&format!(
                    "{} --> {}\n{}\n\n",
                    format_timestamp(cue.start, '.'),
                    format_timestamp(cue.end, '.'),
                    cue.text
                ));
            }
            out
        }
        FileFormat::Srt => {
            let mut out = String::new();
            for (idx, cue) in cues.iter().enumerate() {
                out.push_str(&format!(
                    "{}\n{} --> {}\n{}\n\n",
                    idx + 1,
                    format_timestamp(cue.start, ','),
                    format_timestamp(cue.end, ','),
                    cue.text
                ));
            }
            out
        }
        FileFormat::Ass => {
            let mut out = String::from(
                "[Script Info]\nScriptType: v4.00+\nWrapStyle: 0\nScaledBorderAndShadow: yes\nPlayResX: 1920\nPlayResY: 1080\n\n\
                 [V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n\
                 Style: Default,Segoe UI,52,&H00FFFFFF,&H000000FF,&H00000000,&H64000000,0,0,0,0,100,100,0,0,1,2,1,2,24,24,36,1\n\n\
                 [Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n",
            );
            for cue in cues {
                let body = strip_tags(&cue.text).replace("\r\n", "\n").replace('\n', "\\N");
                out.push_str(&format!(
                    "Dialogue: 0,{},{},Default,,0,0,0,,{}\n",
                    format_ass_timestamp(cue.start),
                    format_ass_timestamp(cue.end),
                    body
                ));
            }
            out
        }
        _ => {
            let joined: Vec<String> = cues.iter().map(|c| strip_tags(&c.text)).collect();
            format!("{}\n", joined.join("\n\n"))
        }
    }
}

pub fn convert(req: &ConversionRequest<'_>, stage_path: &Path) -> Result<(), String> {
    let text = read_text_lossy(req.source)?;
    let cues = parse(&text, req.source_format);
    if cues.is_empty() {
        return Err("No valid subtitle cues were found.".into());
    }
    let output = serialize(&cues, req.target);
    fs::write(stage_path, output.as_bytes()).map_err(|e| format!("Failed writing subtitles: {e}"))?;
    (req.on_progress)(1.0);
    Ok(())
}

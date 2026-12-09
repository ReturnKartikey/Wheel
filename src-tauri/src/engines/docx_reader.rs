use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

const MAX_MEMBERS: usize = 2000;
const MAX_PART_BYTES: usize = 1024 * 1024;
const MAX_DOC_BYTES: usize = 32 * 1024 * 1024;
const MAX_TEXT_BYTES: usize = 16 * 1024 * 1024;
pub const PAGE_BREAK: &str = "\x0C";

fn read_bounded_entry(archive: &mut ZipArchive<File>, name: &str, limit: usize) -> Result<String, String> {
    let mut entry = archive
        .by_name(name)
        .map_err(|_| format!("This is not a valid Word document: required part {name} is missing."))?;
    if entry.encrypted() {
        return Err("Encrypted DOCX entries are not supported.".into());
    }
    if entry.size() > limit as u64 {
        return Err("The Word document is too large to extract safely.".into());
    }
    let mut buf = Vec::new();
    let read_n = (&mut entry)
        .take((limit + 1) as u64)
        .read_to_end(&mut buf)
        .map_err(|_| "The Word document archive is damaged.".to_string())?;
    if read_n > limit {
        return Err("The Word document is too large to extract safely.".into());
    }
    String::from_utf8(buf).map_err(|_| "Word XML part is not valid UTF-8.".to_string())
}

fn check_no_doctype(xml: &str) -> Result<(), String> {
    let mut reader = Reader::from_str(xml);
    loop {
        match reader.read_event() {
            Ok(Event::DocType(_)) => {
                return Err("Word documents with DTD or entity declarations are not supported.".into());
            }
            Ok(Event::Eof) => break,
            Err(_) => return Err("The Word document XML is damaged.".into()),
            _ => {}
        }
    }
    Ok(())
}

fn local_name(s: &str) -> String {
    s.rsplit(':').next().unwrap_or(s).to_string()
}

fn main_part_name(archive: &mut ZipArchive<File>) -> Result<String, String> {
    let types_xml = read_bounded_entry(archive, "[Content_Types].xml", MAX_PART_BYTES)?;
    check_no_doctype(&types_xml)?;
    let rels_xml = read_bounded_entry(archive, "_rels/.rels", MAX_PART_BYTES)?;
    check_no_doctype(&rels_xml)?;

    let mut target = String::new();
    let mut reader = Reader::from_str(&rels_xml);
    loop {
        match reader.read_event() {
            Ok(Event::Empty(e)) | Ok(Event::Start(e)) if local_name(e.name().as_ref()) == "Relationship" => {
                let mut rel_type = String::new();
                let mut rel_target = String::new();
                let mut external = false;
                for attr in e.attributes().flatten() {
                    let k = local_name(attr.key.as_ref());
                    let v = attr.normalized_value(XmlVersion::Implicit1_0).unwrap_or_default().to_string();
                    match k.as_str() {
                        "Type" => rel_type = v,
                        "Target" => rel_target = v,
                        "TargetMode" if v == "External" => external = true,
                        _ => {}
                    }
                }
                if !external
                    && (rel_type == "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument"
                        || rel_type == "http://purl.oclc.org/ooxml/officeDocument/relationships/officeDocument")
                {
                    target = rel_target;
                    break;
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => return Err("The Word document relationships XML is damaged.".into()),
            _ => {}
        }
    }

    let clean = target.trim_start_matches('/').to_string();
    if clean.is_empty() || clean.contains("..") || clean.contains('\\') || clean.contains(':') {
        return Err("This is not a Word .docx document: missing main document part.".into());
    }

    let mut overrides: HashMap<String, String> = HashMap::new();
    let mut defaults: HashMap<String, String> = HashMap::new();
    let mut tr = Reader::from_str(&types_xml);
    loop {
        match tr.read_event() {
            Ok(Event::Empty(e)) | Ok(Event::Start(e)) => {
                let lname = local_name(e.name().as_ref());
                if lname == "Override" {
                    let mut pn = String::new();
                    let mut ct = String::new();
                    for attr in e.attributes().flatten() {
                        let k = local_name(attr.key.as_ref());
                        let v = attr.normalized_value(XmlVersion::Implicit1_0).unwrap_or_default().to_string();
                        if k == "PartName" { pn = v.trim_start_matches('/').to_string(); }
                        else if k == "ContentType" { ct = v; }
                    }
                    overrides.insert(pn, ct);
                } else if lname == "Default" {
                    let mut ext = String::new();
                    let mut ct = String::new();
                    for attr in e.attributes().flatten() {
                        let k = local_name(attr.key.as_ref());
                        let v = attr.normalized_value(XmlVersion::Implicit1_0).unwrap_or_default().to_string();
                        if k == "Extension" { ext = v.to_lowercase(); }
                        else if k == "ContentType" { ct = v; }
                    }
                    defaults.insert(ext, ct);
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => return Err("The Word content types XML is damaged.".into()),
            _ => {}
        }
    }

    let ext = Path::new(&clean)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();
    let kind = overrides.get(&clean).or_else(|| defaults.get(&ext)).map(String::as_str).unwrap_or("");
    if kind.contains("macroEnabled") {
        return Err("Macro-enabled Word documents are not supported.".into());
    }
    if !kind.contains("wordprocessingml.document.main") && !kind.contains("wordprocessingml.template.main") {
        return Err("This is not a Word .docx document.".into());
    }
    Ok(clean)
}

pub fn extract_docx_lines(path: &Path) -> Result<Vec<String>, String> {
    let mut f = File::open(path).map_err(|_| "Could not open .docx file.".to_string())?;
    let mut head = [0u8; 8];
    if f.read(&mut head).unwrap_or(0) >= 4 && head.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        return Err("Password-protected or legacy .doc files are not supported; save as an unprotected .docx.".into());
    }
    drop(f);

    let file = File::open(path).map_err(|_| "Could not open .docx file.".to_string())?;
    let mut archive = ZipArchive::new(file).map_err(|_| "This is not a valid .docx file.".to_string())?;
    if archive.len() > MAX_MEMBERS {
        return Err("The Word document has too many parts to extract safely.".into());
    }
    let main_name = main_part_name(&mut archive)?;
    let doc_xml = read_bounded_entry(&mut archive, &main_name, MAX_DOC_BYTES)?;
    check_no_doctype(&doc_xml)?;

    let skipped_tags = [
        "drawing", "pict", "object", "AlternateContent", "del", "moveFrom", "delText",
        "instrText", "footnoteReference", "endnoteReference", "commentReference", "rPr", "pPr",
    ];

    let mut lines: Vec<String> = Vec::new();
    let mut total_bytes: usize = 0;
    let mut skip_depth: usize = 0;
    let mut in_body = false;
    let mut in_p = false;
    let mut in_t = false;
    let mut in_tbl = false;
    let mut in_tr = false;
    let mut in_tc = false;
    let mut current_p = String::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut current_cell = String::new();

    let mut reader = Reader::from_str(&doc_xml);
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = local_name(e.name().as_ref());
                if skip_depth > 0 {
                    skip_depth += 1;
                    continue;
                }
                if skipped_tags.contains(&name.as_str()) {
                    skip_depth = 1;
                    continue;
                }
                match name.as_str() {
                    "body" => in_body = true,
                    "tbl" if in_body => in_tbl = true,
                    "tr" if in_tbl => {
                        in_tr = true;
                        current_row.clear();
                    }
                    "tc" if in_tr => {
                        in_tc = true;
                        current_cell.clear();
                    }
                    "p" if in_body => {
                        in_p = true;
                        current_p.clear();
                    }
                    "t" if in_p => in_t = true,
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                if skip_depth > 0 || !in_body {
                    continue;
                }
                let name = local_name(e.name().as_ref());
                if in_p {
                    match name.as_str() {
                        "tab" => current_p.push('\t'),
                        "cr" => current_p.push('\n'),
                        "noBreakHyphen" => current_p.push('-'),
                        "br" => {
                            let mut is_page = false;
                            for attr in e.attributes().flatten() {
                                if local_name(attr.key.as_ref()) == "type"
                                    && attr.normalized_value(XmlVersion::Implicit1_0).unwrap_or_default() == "page"
                                {
                                    is_page = true;
                                }
                            }
                            if is_page && !in_tc {
                                current_p.push_str(PAGE_BREAK);
                            } else {
                                current_p.push('\n');
                            }
                        }
                        _ => {}
                    }
                }
            }
            Ok(Event::Text(e)) => {
                if skip_depth == 0 && in_t {
                    let txt = e.xml_content(XmlVersion::Implicit1_0);
                    match quick_xml::escape::unescape(&txt) {
                        Ok(u) => current_p.push_str(&u),
                        Err(_) => current_p.push_str(&txt),
                    }
                }
            }
            Ok(Event::GeneralRef(e)) => {
                if skip_depth == 0 && in_t {
                    if let Ok(Some(ch)) = e.resolve_char_ref() {
                        current_p.push(ch);
                    } else if let Some(ent) = quick_xml::escape::resolve_predefined_entity(&e) {
                        current_p.push_str(ent);
                    }
                }
            }
            Ok(Event::End(e)) => {
                let name = local_name(e.name().as_ref());
                if skip_depth > 0 {
                    skip_depth -= 1;
                    continue;
                }
                match name.as_str() {
                    "t" => in_t = false,
                    "p" if in_p => {
                        in_p = false;
                        if in_tc {
                            let flat = current_p.replace([ '\t', '\r', '\n', '\x0C' ], " ");
                            let collapsed: Vec<&str> = flat.split_whitespace().collect();
                            if !collapsed.is_empty() {
                                if !current_cell.is_empty() {
                                    current_cell.push(' ');
                                }
                                current_cell.push_str(&collapsed.join(" "));
                            }
                        } else {
                            for piece in current_p.split(PAGE_BREAK) {
                                for line in piece.split('\n') {
                                    total_bytes += line.len() + 1;
                                    if total_bytes > MAX_TEXT_BYTES {
                                        return Err("Extracted DOCX text is too large.".into());
                                    }
                                    lines.push(line.to_string());
                                }
                            }
                        }
                    }
                    "tc" if in_tc => {
                        in_tc = false;
                        current_row.push(current_cell.trim().to_string());
                    }
                    "tr" if in_tr => {
                        in_tr = false;
                        let joined = current_row.join("\t").trim_end_matches('\t').to_string();
                        total_bytes += joined.len() + 1;
                        if total_bytes > MAX_TEXT_BYTES {
                            return Err("Extracted DOCX text is too large.".into());
                        }
                        lines.push(joined);
                    }
                    "tbl" => in_tbl = false,
                    "body" => in_body = false,
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => return Err("The Word document XML is damaged.".into()),
            _ => {}
        }
    }

    while lines.last().map(|s| s.is_empty() || s == PAGE_BREAK).unwrap_or(false) {
        lines.pop();
    }
    Ok(lines)
}

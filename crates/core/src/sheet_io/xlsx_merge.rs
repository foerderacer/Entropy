//! Kein Vorbild im Original (Zusatz ab 1.0.5).
//!
//! Nachbearbeitung einer mit rust_xlsxwriter geschriebenen xlsx-Datei:
//!
//! 1. Farbschema-Verweise: Platzhalter-Farben in `styles.xml` werden wieder zu
//!    `theme="…" tint="…"` (siehe `xlsx::ColorCtx`).
//! 2. Uebernahme aus der Originaldatei, was das Tabellenmodell nicht kennt:
//!    Diagramme und Bilder (`drawing`), Kommentare (`legacyDrawing`, `comments`, auch
//!    Kommentare mit Antworten samt `persons`), bedingte Formatierung (mit den `dxfs` aus
//!    `styles.xml`), Gueltigkeitsregeln, Links und das Farbschema (`theme1.xml`).
//!
//! Die Blaetter werden ueber ihre Kennung (`sheetId`, im Modell `ws_id`) zugeordnet, sonst
//! ueber den Namen. Teile werden mit ihren Beziehungen rekursiv kopiert.
//! Nicht uebernommen: Tabellen-Objekte („Als Tabelle formatieren“), Pivot-Tabellen,
//! Makros, Druckbereiche und definierte Namen.

use super::xml;
use crate::sheet_model::Workbook;
use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Cursor, Read, Write};

const REL_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const REL_DRAWING: &str = "/drawing";
const REL_VML: &str = "/vmlDrawing";
const REL_COMMENTS: &str = "/comments";
const REL_THREADED: &str = "/threadedComment";
const REL_HYPERLINK: &str = "/hyperlink";
const REL_PERSON: &str = "/person";

/// Reihenfolge der Kind-Elemente von `<worksheet>` (Schema CT_Worksheet).
const ORDER: &[&str] = &[
    "sheetPr", "dimension", "sheetViews", "sheetFormatPr", "cols", "sheetData", "sheetCalcPr", "sheetProtection", "protectedRanges", "scenarios", "autoFilter",
    "sortState", "dataConsolidate", "customSheetViews", "mergeCells", "phoneticPr", "conditionalFormatting", "dataValidations", "hyperlinks", "printOptions",
    "pageMargins", "pageSetup", "headerFooter", "rowBreaks", "colBreaks", "customProperties", "cellWatches", "ignoredErrors", "smartTags", "drawing",
    "legacyDrawing", "legacyDrawingHF", "drawingHF", "picture", "oleObjects", "controls", "webPublishItems", "tableParts", "extLst",
];

fn order_of(name: &str) -> usize {
    ORDER.iter().position(|n| *n == name).unwrap_or(ORDER.len())
}

/// Zip-Inhalt in Reihenfolge.
struct Package {
    entries: Vec<(String, Vec<u8>)>,
}

impl Package {
    fn read(bytes: &[u8]) -> Result<Package, String> {
        let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("xlsx: {e}"))?;
        let mut entries = Vec::new();
        for i in 0..z.len() {
            let mut f = z.by_index(i).map_err(|e| format!("xlsx: {e}"))?;
            if f.is_dir() {
                continue;
            }
            let mut buf = Vec::new();
            f.read_to_end(&mut buf).map_err(|e| format!("xlsx: {e}"))?;
            let name = f.name().map_err(|e| format!("xlsx: {e}"))?.to_string();
            entries.push((name, buf));
        }
        Ok(Package { entries })
    }
    fn get(&self, name: &str) -> Option<&Vec<u8>> {
        let name = name.trim_start_matches('/');
        self.entries.iter().find(|(n, _)| n == name).map(|(_, b)| b)
    }
    fn text(&self, name: &str) -> Option<String> {
        self.get(name).map(|b| String::from_utf8_lossy(b).into_owned())
    }
    fn has(&self, name: &str) -> bool {
        self.get(name).is_some()
    }
    fn set(&mut self, name: &str, data: Vec<u8>) {
        let name = name.trim_start_matches('/');
        match self.entries.iter_mut().find(|(n, _)| n == name) {
            Some(e) => e.1 = data,
            None => self.entries.push((name.to_string(), data)),
        }
    }
    fn write(&self) -> Result<Vec<u8>, String> {
        let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, data) in &self.entries {
            out.start_file(name.as_str(), opts).map_err(|e| format!("xlsx: {e}"))?;
            out.write_all(data).map_err(|e| format!("xlsx: {e}"))?;
        }
        Ok(out.finish().map_err(|e| format!("xlsx: {e}"))?.into_inner())
    }
}

/// Eine Beziehung aus einer `.rels`-Datei.
#[derive(Clone, Debug)]
struct Rel {
    id: String,
    kind: String,
    target: String,
    external: bool,
}

fn rels_path(part: &str) -> String {
    let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
    if dir.is_empty() {
        format!("_rels/{file}.rels")
    } else {
        format!("{dir}/_rels/{file}.rels")
    }
}

/// Ziel relativ zum Ordner des Teils → Pfad im Paket.
fn resolve(part: &str, target: &str) -> String {
    if let Some(t) = target.strip_prefix('/') {
        return t.to_string();
    }
    let mut parts: Vec<&str> = part.split('/').collect();
    parts.pop();
    for p in target.split('/') {
        match p {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            x => parts.push(x),
        }
    }
    parts.join("/")
}

fn read_rels(pkg: &Package, part: &str) -> Vec<Rel> {
    let Some(t) = pkg.text(&rels_path(part)) else { return vec![] };
    let Ok(root) = xml::parse(&t) else { return vec![] };
    root.children_named("Relationship")
        .map(|r| Rel {
            id: r.attr("Id").unwrap_or("").to_string(),
            kind: r.attr("Type").unwrap_or("").to_string(),
            target: r.attr("Target").unwrap_or("").to_string(),
            external: r.attr("TargetMode") == Some("External"),
        })
        .collect()
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;").replace('>', "&gt;")
}

fn write_rels(rels: &[Rel]) -> Vec<u8> {
    let mut s = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"{REL_NS}\">");
    for r in rels {
        s.push_str(&format!("<Relationship Id=\"{}\" Type=\"{}\" Target=\"{}\"", esc(&r.id), esc(&r.kind), esc(&r.target)));
        if r.external {
            s.push_str(" TargetMode=\"External\"");
        }
        s.push_str("/>");
    }
    s.push_str("</Relationships>");
    s.into_bytes()
}

/// Kind-Elemente der Wurzel mit (lokaler Name, Start, Ende) als Byte-Positionen.
fn top_level(text: &str) -> Vec<(String, usize, usize)> {
    let mut r = Reader::from_str(text);
    let mut depth = 0usize;
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut name = String::new();
    loop {
        let before = r.buffer_position() as usize;
        match r.read_event() {
            Ok(Event::Start(e)) => {
                depth += 1;
                if depth == 2 {
                    start = before;
                    name = e.local_name().as_ref().to_string();
                }
            }
            Ok(Event::Empty(e)) => {
                if depth == 1 {
                    out.push((e.local_name().as_ref().to_string(), before, r.buffer_position() as usize));
                }
            }
            Ok(Event::End(_)) => {
                if depth == 2 {
                    out.push((name.clone(), start, r.buffer_position() as usize));
                }
                depth = depth.saturating_sub(1);
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

/// Position des Wurzel-Endes (`</worksheet>` o. ae.).
fn root_end(text: &str) -> usize {
    text.rfind("</").unwrap_or(text.len())
}

/// Start und Ende (Position von `>`) des Start-Tags des Wurzel-Elements.
fn root_open(text: &str) -> Option<(usize, usize)> {
    let mut i = 0;
    loop {
        let lt = text[i..].find('<')? + i;
        let gt = text[lt..].find('>')? + lt;
        if text[lt..].starts_with("<?") || text[lt..].starts_with("<!") {
            i = gt + 1;
            continue;
        }
        return Some((lt, gt));
    }
}

/// Namensraum-Deklarationen (`xmlns:x="…"`) des Wurzel-Elements.
fn root_namespaces(text: &str) -> Vec<(String, String)> {
    let re = regex::Regex::new(r#"xmlns:([A-Za-z0-9_]+)="([^"]*)""#).unwrap();
    let Some((a, b)) = root_open(text) else { return vec![] };
    re.captures_iter(&text[a..b]).map(|c| (c[1].to_string(), c[2].to_string())).collect()
}

/// Fehlende Namensraum-Deklarationen an das Wurzel-Element anhaengen.
fn add_namespaces(text: &str, ns: &[(String, String)]) -> String {
    let have = root_namespaces(text);
    let missing: Vec<&(String, String)> = ns.iter().filter(|(p, _)| !have.iter().any(|(q, _)| q == p)).collect();
    let Some((_, gt)) = root_open(text) else { return text.to_string() };
    if missing.is_empty() {
        return text.to_string();
    }
    let insert_at = if text[..gt].ends_with('/') { gt - 1 } else { gt };
    let extra: String = missing.iter().map(|(p, u)| format!(" xmlns:{p}=\"{u}\"")).collect();
    format!("{}{}{}", &text[..insert_at], extra, &text[insert_at..])
}

/// `prefix:id="alt"` → neue Kennung.
fn remap_ids(fragment: &str, map: &HashMap<String, String>) -> String {
    let re = regex::Regex::new(r#"\b([A-Za-z0-9_]+):id="([^"]*)""#).unwrap();
    re.replace_all(fragment, |c: &regex::Captures| match map.get(&c[2]) {
        Some(n) => format!("{}:id=\"{}\"", &c[1], n),
        None => c[0].to_string(),
    })
    .into_owned()
}

/// Content-Types: Endungen (Default) und Einzelteile (Override).
struct ContentTypes {
    defaults: BTreeMap<String, String>,
    overrides: BTreeMap<String, String>,
}

impl ContentTypes {
    fn parse(text: &str) -> ContentTypes {
        let mut ct = ContentTypes { defaults: BTreeMap::new(), overrides: BTreeMap::new() };
        if let Ok(root) = xml::parse(text) {
            for d in root.children_named("Default") {
                ct.defaults.insert(d.attr("Extension").unwrap_or("").to_lowercase(), d.attr("ContentType").unwrap_or("").to_string());
            }
            for o in root.children_named("Override") {
                ct.overrides.insert(o.attr("PartName").unwrap_or("").to_string(), o.attr("ContentType").unwrap_or("").to_string());
            }
        }
        ct
    }
    fn write(&self) -> Vec<u8> {
        let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">");
        for (e, t) in &self.defaults {
            s.push_str(&format!("<Default Extension=\"{}\" ContentType=\"{}\"/>", esc(e), esc(t)));
        }
        for (p, t) in &self.overrides {
            s.push_str(&format!("<Override PartName=\"{}\" ContentType=\"{}\"/>", esc(p), esc(t)));
        }
        s.push_str("</Types>");
        s.into_bytes()
    }
}

/// Blaetter der Originaldatei: (sheetId, Name, Pfad).
fn original_sheets(pkg: &Package) -> Vec<(u32, String, String)> {
    let Some(t) = pkg.text("xl/workbook.xml") else { return vec![] };
    let Ok(root) = xml::parse(&t) else { return vec![] };
    let rels = read_rels(pkg, "xl/workbook.xml");
    let mut out = Vec::new();
    if let Some(ss) = root.child("sheets") {
        for s in ss.children_named("sheet") {
            let rid = s.attr("id").unwrap_or("");
            let Some(rel) = rels.iter().find(|r| r.id == rid) else { continue };
            out.push((s.attr("sheetId").and_then(|x| x.parse().ok()).unwrap_or(0), s.attr("name").unwrap_or("").to_string(), resolve("xl/workbook.xml", &rel.target)));
        }
    }
    out
}

/// Blattpfade der neuen Datei in Reihenfolge.
fn new_sheet_paths(pkg: &Package) -> Vec<String> {
    original_sheets(pkg).into_iter().map(|(_, _, p)| p).collect()
}

/// Kopiert einen Teil samt seiner Beziehungen (rekursiv) aus `orig` nach `new`.
fn copy_part(orig: &Package, new: &mut Package, ct_orig: &ContentTypes, ct_new: &mut ContentTypes, part: &str, seen: &mut HashSet<String>) {
    if !seen.insert(part.to_string()) || !orig.has(part) {
        return;
    }
    if let Some(data) = orig.get(part) {
        new.set(part, data.clone());
    }
    let key = format!("/{part}");
    if let Some(t) = ct_orig.overrides.get(&key) {
        ct_new.overrides.insert(key, t.clone());
    } else if let Some(ext) = part.rsplit('.').next().map(|e| e.to_lowercase()) {
        if !ct_new.defaults.contains_key(&ext) {
            if let Some(t) = ct_orig.defaults.get(&ext) {
                ct_new.defaults.insert(ext, t.clone());
            }
        }
    }
    let rels = read_rels(orig, part);
    if rels.is_empty() {
        return;
    }
    if let Some(r) = orig.get(&rels_path(part)) {
        new.set(&rels_path(part), r.clone());
    }
    for r in rels {
        if !r.external {
            copy_part(orig, new, ct_orig, ct_new, &resolve(part, &r.target), seen);
        }
    }
}

/// Element `name` aus der Wurzel von `text` (erstes Vorkommen) als Text.
fn element<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    top_level(text).into_iter().find(|(n, _, _)| n == name).map(|(_, a, b)| &text[a..b])
}

/// Siehe Modulbeschreibung.
pub(crate) fn finish(bytes: &[u8], original: Option<&[u8]>, wb: &Workbook, swaps: &[(String, String)]) -> Result<Vec<u8>, String> {
    let orig = match original {
        Some(o) => Some(Package::read(o)?),
        None => None,
    };
    if swaps.is_empty() && orig.is_none() {
        return Ok(bytes.to_vec());
    }
    let mut new = Package::read(bytes)?;

    // 1. Farbschema-Verweise
    if let Some(mut st) = new.text("xl/styles.xml") {
        for (from, to) in swaps {
            st = st.replace(from.as_str(), to);
        }
        new.set("xl/styles.xml", st.into_bytes());
    }

    let Some(orig) = orig else { return new.write() };

    // 2. Uebernahme aus dem Original
    let mut ct_new = ContentTypes::parse(&new.text("[Content_Types].xml").unwrap_or_default());
    let ct_orig = ContentTypes::parse(&orig.text("[Content_Types].xml").unwrap_or_default());
    let mut seen: HashSet<String> = HashSet::new();

    // Farbschema
    if let Some(theme) = orig.get("xl/theme/theme1.xml") {
        new.set("xl/theme/theme1.xml", theme.clone());
    }

    let orig_sheets = original_sheets(&orig);
    let new_paths = new_sheet_paths(&new);
    let mut need_dxfs = false;
    let mut need_persons = false;
    for (i, sheet) in wb.sheets.iter().enumerate() {
        let Some(new_path) = new_paths.get(i) else { continue };
        let found = sheet.ws_id.and_then(|id| orig_sheets.iter().find(|(sid, _, _)| *sid == id)).or_else(|| orig_sheets.iter().find(|(_, n, _)| *n == sheet.name));
        let Some((_, _, orig_path)) = found else { continue };
        let Some(otext) = orig.text(orig_path) else { continue };
        let Some(mut ntext) = new.text(new_path) else { continue };
        let orels = read_rels(&orig, orig_path);
        let mut nrels = read_rels(&new, new_path);
        let mut used_ids: HashSet<String> = nrels.iter().map(|r| r.id.clone()).collect();
        let mut id_map: HashMap<String, String> = HashMap::new();
        let mut next = 1;
        let mut take_rel = |r: &Rel, nrels: &mut Vec<Rel>, id_map: &mut HashMap<String, String>| {
            let mut nid;
            loop {
                nid = format!("rIdE{next}");
                next += 1;
                if !used_ids.contains(&nid) {
                    break;
                }
            }
            used_ids.insert(nid.clone());
            id_map.insert(r.id.clone(), nid.clone());
            nrels.push(Rel { id: nid, ..r.clone() });
        };

        // Elemente, die uebernommen werden
        let wanted = ["conditionalFormatting", "dataValidations", "hyperlinks", "drawing", "legacyDrawing"];
        let existing: HashSet<String> = top_level(&ntext).into_iter().map(|(n, _, _)| n).collect();
        let mut fragments: Vec<(String, String)> = Vec::new();
        for (name, a, b) in top_level(&otext) {
            if wanted.contains(&name.as_str()) && !existing.contains(&name) {
                fragments.push((name, otext[a..b].to_string()));
            }
        }
        if fragments.iter().any(|(n, _)| n == "conditionalFormatting") {
            need_dxfs = true;
        }
        // Beziehungen, auf die die Elemente verweisen, plus Kommentare
        let ref_re = regex::Regex::new(r#"\b[A-Za-z0-9_]+:id="([^"]*)""#).unwrap();
        let mut referenced: HashSet<String> = HashSet::new();
        for (_, f) in &fragments {
            for c in ref_re.captures_iter(f) {
                referenced.insert(c[1].to_string());
            }
        }
        for r in &orels {
            let is_comment = r.kind.ends_with(REL_COMMENTS) || r.kind.ends_with(REL_THREADED);
            let wanted_kind = r.kind.ends_with(REL_DRAWING) || r.kind.ends_with(REL_VML) || r.kind.ends_with(REL_HYPERLINK) || is_comment;
            if !(wanted_kind && (referenced.contains(&r.id) || is_comment)) {
                continue;
            }
            if r.kind.ends_with(REL_THREADED) {
                need_persons = true;
            }
            take_rel(r, &mut nrels, &mut id_map);
            if !r.external {
                copy_part(&orig, &mut new, &ct_orig, &mut ct_new, &resolve(orig_path, &r.target), &mut seen);
            }
        }
        if fragments.is_empty() && id_map.is_empty() {
            continue;
        }
        // Elemente an der richtigen Stelle einfuegen
        for (name, frag) in &fragments {
            let frag = remap_ids(frag, &id_map);
            let pos = top_level(&ntext).into_iter().find(|(n, _, _)| order_of(n) > order_of(name)).map(|(_, a, _)| a).unwrap_or_else(|| root_end(&ntext));
            ntext.insert_str(pos, &frag);
        }
        ntext = add_namespaces(&ntext, &root_namespaces(&otext));
        new.set(new_path, ntext.into_bytes());
        new.set(&rels_path(new_path), write_rels(&nrels));
    }

    // Formate der bedingten Formatierung
    if need_dxfs {
        if let (Some(ost), Some(nst)) = (orig.text("xl/styles.xml"), new.text("xl/styles.xml")) {
            if let Some(odx) = element(&ost, "dxfs") {
                let replaced = match top_level(&nst).into_iter().find(|(n, _, _)| n == "dxfs") {
                    Some((_, a, b)) => format!("{}{}{}", &nst[..a], odx, &nst[b..]),
                    None => {
                        let pos = top_level(&nst).into_iter().find(|(n, _, _)| n == "tableStyles" || n == "colors" || n == "extLst").map(|(_, a, _)| a).unwrap_or_else(|| root_end(&nst));
                        format!("{}{}{}", &nst[..pos], odx, &nst[pos..])
                    }
                };
                let replaced = add_namespaces(&replaced, &root_namespaces(&ost));
                new.set("xl/styles.xml", replaced.into_bytes());
            }
        }
    }

    // Personen der Kommentare mit Antworten (Beziehung an der Arbeitsmappe)
    if need_persons {
        let orels = read_rels(&orig, "xl/workbook.xml");
        let mut nrels = read_rels(&new, "xl/workbook.xml");
        for r in orels.iter().filter(|r| r.kind.ends_with(REL_PERSON)) {
            let target = resolve("xl/workbook.xml", &r.target);
            copy_part(&orig, &mut new, &ct_orig, &mut ct_new, &target, &mut seen);
            if !nrels.iter().any(|x| x.kind == r.kind) {
                let mut n = 1;
                while nrels.iter().any(|x| x.id == format!("rIdP{n}")) {
                    n += 1;
                }
                nrels.push(Rel { id: format!("rIdP{n}"), ..r.clone() });
            }
        }
        new.set(&rels_path("xl/workbook.xml"), write_rels(&nrels));
    }

    new.set("[Content_Types].xml", ct_new.write());
    new.write()
}

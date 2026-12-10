//! Vorbild: src/logic/file-types.js
use crate::stats::is_js_space;
use std::cmp::Ordering;

/// Ansicht zu einer Dateiendung (JS: 'markdown' | 'text' | 'pdf' | 'sheet' | 'external').
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Markdown,
    Text,
    Pdf,
    Sheet,
    External,
}

impl FileKind {
    /// Der JS-Wert als Zeichenkette.
    pub fn as_str(&self) -> &'static str {
        match self {
            FileKind::Markdown => "markdown",
            FileKind::Text => "text",
            FileKind::Pdf => "pdf",
            FileKind::Sheet => "sheet",
            FileKind::External => "external",
        }
    }
}

/// Endungen je Ansicht, in derselben Reihenfolge wie `KINDS` im Original.
const KINDS: [(FileKind, &[&str]); 4] = [
    (FileKind::Markdown, &["md", "markdown"]),
    (
        FileKind::Text,
        &[
            "txt", "log", "json", "yaml", "yml", "toml", "ini", "cfg", "xml", "js", "ts", "py", "rs", "sh", "css", "html",
            "tex", "bib",
        ],
    ),
    (FileKind::Pdf, &["pdf"]),
    (FileKind::Sheet, &["xlsx", "xlsm", "xls", "ods", "csv"]),
];

/// Dateiendung in Kleinbuchstaben; leer, wenn keine (oder nur eine fuehrende `.`-Endung wie `.bashrc`).
pub fn ext_of(path: &str) -> String {
    let name = base_name(path);
    match name.rfind('.') {
        Some(i) if i > 0 => name[i + 1..].to_lowercase(),
        _ => String::new(),
    }
}

/// Letzter Pfadbestandteil (`/` und `\` als Trenner). Bei leerem Rest der ganze Pfad.
pub fn base_name(path: &str) -> &str {
    let last = path.rsplit(['\\', '/']).next().unwrap_or("");
    if last.is_empty() { path } else { last }
}

/// Verzeichnis ohne abschliessende Trenner.
pub fn dir_name(path: &str) -> &str {
    let p = path.trim_end_matches(['\\', '/']);
    match p.rfind(['\\', '/']) {
        Some(i) if i > 0 => &p[..i],
        _ => p,
    }
}

/// Ansicht zu einem Dateipfad.
pub fn file_kind(path: &str) -> FileKind {
    let ext = ext_of(path);
    KINDS
        .iter()
        .find(|(_, exts)| exts.contains(&ext.as_str()))
        .map_or(FileKind::External, |(kind, _)| *kind)
}

pub fn is_editor_kind(kind: FileKind) -> bool {
    matches!(kind, FileKind::Markdown | FileKind::Text)
}

/// Eintraege, die im Ordner-Baum nicht erscheinen.
pub fn is_hidden_entry(name: &str) -> bool {
    name.starts_with('.') || name == "node_modules" || name.starts_with("99_Archiv")
}

/// Symbol in der Dateiliste (wie im Original, inkl. Zeichen).
pub fn file_icon(path: &str) -> &'static str {
    match file_kind(path) {
        FileKind::Markdown => "☰",
        FileKind::Pdf => "▤",
        FileKind::Sheet => "▦",
        FileKind::Text => "≡",
        FileKind::External => "•",
    }
}

/// Eintrag, der sortiert werden kann (JS-Objekte mit `name` und `isDirectory`).
pub trait SortableEntry {
    fn name(&self) -> &str;
    fn is_directory(&self) -> bool;
}

/// Sortiert Verzeichniseintraege: Ordner zuerst, dann natuerlich (numerisch) nach Name.
/// Stabil: gleichwertige Eintraege behalten ihre Reihenfolge.
pub fn sort_entries<T: SortableEntry>(mut entries: Vec<T>) -> Vec<T> {
    entries.sort_by(|a, b| {
        if a.is_directory() != b.is_directory() {
            return if a.is_directory() { Ordering::Less } else { Ordering::Greater };
        }
        locale_cmp_numeric(a.name(), b.name())
    });
    entries
}

/// Verbindet Verzeichnis und Name; der Trenner ist `\`, wenn das Verzeichnis `\` und kein `/` enthaelt.
pub fn join_path(dir: &str, name: &str) -> String {
    let sep = if dir.contains('\\') && !dir.contains('/') { '\\' } else { '/' };
    format!("{}{}{}", dir.trim_end_matches(['\\', '/']), sep, name)
}

// ABWEICHUNG: JS nutzt `localeCompare(b, 'de', { numeric: true, sensitivity: 'base' })` (ICU).
// Hier nachgebaut: Gross-/Kleinschreibung und Akzente werden ignoriert, Ziffernfolgen werden
// numerisch verglichen. Zeichenklassen in ICU-Reihenfolge: Leerraum < Satzzeichen/Symbole < Ziffern < Buchstaben.
// Satzzeichen-ASCII in ICU-Root-Reihenfolge; andere Nicht-Buchstaben nach diesen, nach Codepunkt.
// Sonderfaelle der ICU-Sortierung (Ligaturen, Sortierung nicht-lateinischer Schriften) sind nicht abgebildet.
const ICU_ASCII_PUNCT: &str = "_-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$";

#[derive(Debug, PartialEq, Eq)]
enum Tok {
    /// Ziffernfolge: (Laenge ohne fuehrende Nullen, Ziffern ohne fuehrende Nullen)
    Num(usize, String),
    /// Nicht-Ziffer: (Klasse 0 Leerraum / 1 Satzzeichen / 3 Buchstabe, Schluessel)
    Chr(u8, u32),
}

const CLASS_DIGIT: u8 = 2;

fn fold_char(c: char) -> char {
    let lower = c.to_lowercase().next().unwrap_or(c);
    match lower {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        'ß' => 's',
        other => other,
    }
}

fn chr_tok(f: char) -> Tok {
    if is_js_space(f) || f.is_ascii_control() {
        return Tok::Chr(0, f as u32);
    }
    if let Some(i) = ICU_ASCII_PUNCT.find(f) {
        return Tok::Chr(1, i as u32);
    }
    if f.is_ascii_alphabetic() || (!f.is_ascii() && f.is_alphabetic()) {
        return Tok::Chr(3, f as u32);
    }
    Tok::Chr(1, 1000 + f as u32)
}

fn tokens(s: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut digits = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        if !digits.is_empty() {
            out.push(num_tok(&digits));
            digits.clear();
        }
        out.push(chr_tok(fold_char(c)));
    }
    if !digits.is_empty() {
        out.push(num_tok(&digits));
    }
    out
}

fn num_tok(digits: &str) -> Tok {
    let trimmed = digits.trim_start_matches('0');
    Tok::Num(trimmed.len(), trimmed.to_string())
}

fn tok_cmp(a: &Tok, b: &Tok) -> Ordering {
    match (a, b) {
        (Tok::Num(la, da), Tok::Num(lb, db)) => la.cmp(lb).then_with(|| da.cmp(db)),
        (Tok::Chr(ga, ka), Tok::Chr(gb, kb)) => ga.cmp(gb).then_with(|| ka.cmp(kb)),
        (Tok::Num(..), Tok::Chr(gb, _)) => CLASS_DIGIT.cmp(gb),
        (Tok::Chr(ga, _), Tok::Num(..)) => ga.cmp(&CLASS_DIGIT),
    }
}

fn locale_cmp_numeric(a: &str, b: &str) -> Ordering {
    let (ta, tb) = (tokens(a), tokens(b));
    for (x, y) in ta.iter().zip(tb.iter()) {
        let o = tok_cmp(x, y);
        if o != Ordering::Equal {
            return o;
        }
    }
    ta.len().cmp(&tb.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct E {
        name: &'static str,
        dir: bool,
    }

    impl SortableEntry for E {
        fn name(&self) -> &str {
            self.name
        }
        fn is_directory(&self) -> bool {
            self.dir
        }
    }

    #[test]
    fn ordnet_endungen_zu() {
        assert_eq!(file_kind("/a/b.MD"), FileKind::Markdown);
        assert_eq!(file_kind("x.pdf"), FileKind::Pdf);
        assert_eq!(file_kind("x.xlsx"), FileKind::Sheet);
        assert_eq!(file_kind("x.csv"), FileKind::Sheet);
        assert_eq!(file_kind("x.docx"), FileKind::External);
        assert_eq!(file_kind("x.pptx"), FileKind::External);
        assert_eq!(ext_of(".bashrc"), "");
    }

    #[test]
    fn blendet_versteckte_eintraege_aus() {
        assert!(is_hidden_entry(".git"));
        assert!(is_hidden_entry("node_modules"));
        assert!(is_hidden_entry("99_Archive"));
        assert!(!is_hidden_entry("01_Data"));
    }

    #[test]
    fn sortiert_ordner_zuerst_und_natuerlich() {
        let sorted = sort_entries(vec![
            E { name: "b10.md", dir: false },
            E { name: "b2.md", dir: false },
            E { name: "z", dir: true },
            E { name: "a", dir: true },
        ]);
        let names: Vec<&str> = sorted.iter().map(|e| e.name).collect();
        assert_eq!(names, vec!["a", "z", "b2.md", "b10.md"]);
    }

    #[test]
    fn zerlegt_und_verbindet_pfade() {
        assert_eq!(base_name("/home/u/x.pdf"), "x.pdf");
        assert_eq!(base_name("C:\\Daten\\x.pdf"), "x.pdf");
        assert_eq!(dir_name("/home/u/x.pdf"), "/home/u");
        assert_eq!(join_path("/home/u/", "x"), "/home/u/x");
        assert_eq!(join_path("C:\\Daten", "x"), "C:\\Daten\\x");
    }

    #[test]
    fn icons_je_ansicht() {
        assert_eq!(file_icon("a.md"), "☰");
        assert_eq!(file_icon("a.pdf"), "▤");
        assert_eq!(file_icon("a.csv"), "▦");
        assert_eq!(file_icon("a.rs"), "≡");
        assert_eq!(file_icon("a.docx"), "•");
    }
}

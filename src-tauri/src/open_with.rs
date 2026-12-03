//! "Oeffnen mit ..." – Datei im Standardprogramm oder einem gewaehlten Programm oeffnen.
//!
//! Linux: Programme werden aus den `.desktop`-Dateien gelesen (XDG-Verzeichnisse).
//! Windows: System-Dialog "Oeffnen mit". macOS: nur Standardprogramm.

use serde::Serialize;

#[derive(Serialize, Clone)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
}

#[tauri::command]
pub fn open_default(path: String) -> Result<(), String> {
    tauri_plugin_opener::open_path(&path, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_open_with_apps(path: String) -> Vec<AppEntry> {
    #[cfg(target_os = "linux")]
    {
        linux::apps_for(&path).into_iter().map(|a| a.entry).collect()
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = path;
        Vec::new()
    }
}

#[tauri::command]
pub fn open_with_app(path: String, app_id: String) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        linux::launch(&path, &app_id)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (path, app_id);
        Err("Programmauswahl wird auf diesem System nicht unterstuetzt".into())
    }
}

#[tauri::command]
pub fn open_with_dialog(path: String) -> Result<bool, String> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("rundll32.exe")
            .arg("shell32.dll,OpenAs_RunDLL")
            .arg(&path)
            .spawn()
            .map(|_| true)
            .map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        Ok(false)
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::AppEntry;
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    pub struct DesktopApp {
        pub entry: AppEntry,
        exec: String,
    }

    fn data_dirs() -> Vec<PathBuf> {
        let mut dirs = Vec::new();
        let home = std::env::var("HOME").unwrap_or_default();
        let data_home = std::env::var("XDG_DATA_HOME")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("{home}/.local/share"));
        dirs.push(PathBuf::from(data_home));
        let data_dirs = std::env::var("XDG_DATA_DIRS")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        dirs.extend(data_dirs.split(':').filter(|s| !s.is_empty()).map(PathBuf::from));
        dirs.push(PathBuf::from(format!("{home}/.local/share/flatpak/exports/share")));
        dirs.push(PathBuf::from("/var/lib/flatpak/exports/share"));
        dirs.into_iter().map(|d| d.join("applications")).collect()
    }

    fn mime_of(path: &str) -> Option<String> {
        let out = Command::new("xdg-mime")
            .args(["query", "filetype", path])
            .output()
            .ok()?;
        let mime = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if mime.is_empty() { None } else { Some(mime) }
    }

    fn mime_from_ext(path: &str) -> Option<&'static str> {
        let ext = Path::new(path).extension()?.to_str()?.to_lowercase();
        Some(match ext.as_str() {
            "pdf" => "application/pdf",
            "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "doc" => "application/msword",
            "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            "xls" => "application/vnd.ms-excel",
            "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            "ppt" => "application/vnd.ms-powerpoint",
            "odt" => "application/vnd.oasis.opendocument.text",
            "ods" => "application/vnd.oasis.opendocument.spreadsheet",
            "odp" => "application/vnd.oasis.opendocument.presentation",
            "csv" => "text/csv",
            "md" | "markdown" => "text/markdown",
            "txt" => "text/plain",
            _ => return None,
        })
    }

    fn collect_desktop_files(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() {
                collect_desktop_files(&p, &format!("{prefix}{name}-"), out);
            } else if name.ends_with(".desktop") {
                out.push((format!("{prefix}{name}"), p));
            }
        }
    }

    fn parse(path: &Path, id: &str) -> Option<(DesktopApp, Vec<String>)> {
        let text = std::fs::read_to_string(path).ok()?;
        let lang = std::env::var("LANG").unwrap_or_default();
        let lang = lang.split(['.', '_']).next().unwrap_or("").to_string();
        let (mut name, mut name_local, mut exec, mut mimes) = (None, None, None, Vec::new());
        let (mut is_app, mut hidden, mut in_entry) = (false, false, false);
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                in_entry = line == "[Desktop Entry]";
                continue;
            }
            if !in_entry {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "Type" => is_app = v == "Application",
                "Name" => name = Some(v.to_string()),
                "Exec" => exec = Some(v.to_string()),
                "MimeType" => mimes = v.split(';').filter(|s| !s.is_empty()).map(String::from).collect(),
                "NoDisplay" | "Hidden" => hidden |= v == "true",
                _ if !lang.is_empty() && k == format!("Name[{lang}]") => name_local = Some(v.to_string()),
                _ => {}
            }
        }
        if !is_app || hidden {
            return None;
        }
        let app = DesktopApp {
            entry: AppEntry { id: id.to_string(), name: name_local.or(name)? },
            exec: exec?,
        };
        Some((app, mimes))
    }

    fn all_apps() -> Vec<(DesktopApp, Vec<String>)> {
        let mut seen = HashSet::new();
        let mut apps = Vec::new();
        for dir in data_dirs() {
            let mut files = Vec::new();
            collect_desktop_files(&dir, "", &mut files);
            for (id, p) in files {
                if !seen.insert(id.clone()) {
                    continue;
                }
                if let Some(a) = parse(&p, &id) {
                    apps.push(a);
                }
            }
        }
        apps
    }

    pub fn apps_for(path: &str) -> Vec<DesktopApp> {
        let mime = mime_of(path).or_else(|| mime_from_ext(path).map(String::from));
        let Some(mime) = mime else { return Vec::new() };
        let mut list: Vec<DesktopApp> = all_apps()
            .into_iter()
            .filter(|(_, m)| m.iter().any(|x| x == &mime))
            .map(|(a, _)| a)
            .collect();
        list.sort_by_key(|a| a.entry.name.to_lowercase());
        list
    }

    /// Zerlegt eine Exec-Zeile nach Desktop-Entry-Spezifikation und setzt die Datei ein.
    pub fn build_args(exec: &str, file: &str) -> Vec<String> {
        let mut words = Vec::new();
        let mut cur = String::new();
        let (mut in_quote, mut has_word) = (false, false);
        let mut chars = exec.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '"' => { in_quote = !in_quote; has_word = true; }
                '\\' if in_quote => { if let Some(n) = chars.next() { cur.push(n); } }
                ' ' | '\t' if !in_quote => {
                    if has_word { words.push(std::mem::take(&mut cur)); has_word = false; }
                }
                _ => { cur.push(c); has_word = true; }
            }
        }
        if has_word { words.push(cur); }

        let mut args = Vec::new();
        let mut inserted = false;
        for w in words {
            match w.as_str() {
                "%f" | "%F" | "%u" | "%U" => { args.push(file.to_string()); inserted = true; }
                "%i" | "%c" | "%k" => {}
                _ => args.push(w.replace("%%", "%")),
            }
        }
        if !inserted {
            args.push(file.to_string());
        }
        args
    }

    pub fn launch(path: &str, app_id: &str) -> Result<(), String> {
        let app = all_apps()
            .into_iter()
            .map(|(a, _)| a)
            .find(|a| a.entry.id == app_id)
            .ok_or("Programm nicht gefunden")?;
        let args = build_args(&app.exec, path);
        let (prog, rest) = args.split_first().ok_or("Leere Exec-Zeile")?;
        Command::new(prog)
            .args(rest)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    #[cfg(test)]
    mod tests {
        use super::build_args;

        #[test]
        fn setzt_datei_fuer_platzhalter_ein() {
            assert_eq!(build_args("libreoffice --writer %U", "/a b.docx"), vec!["libreoffice", "--writer", "/a b.docx"]);
        }

        #[test]
        fn haengt_datei_ohne_platzhalter_an() {
            assert_eq!(build_args("evince", "/x.pdf"), vec!["evince", "/x.pdf"]);
        }

        #[test]
        fn beachtet_anfuehrungszeichen_und_entfernt_icon() {
            assert_eq!(build_args("\"/opt/my app/run\" %i %f", "/x.pdf"), vec!["/opt/my app/run", "/x.pdf"]);
        }
    }
}

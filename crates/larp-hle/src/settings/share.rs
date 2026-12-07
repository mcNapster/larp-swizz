//! Export and import of the settings, to share them as one `.ini` (F10's
//! Share page; the launcher's Export and Import write and read the same
//! format, `launcher/Share.cs`). After larp 1.2.0's `settings/share.rs`
//! (gamingwithhomie), written for this menu and bindings.ini.
//!
//! The file has `[larp-settings]` (`format`, `version`), `[settings]` (this
//! menu's options, by key, `default` for the title's own), `[bindings]`
//! (bindings.ini's lines) and, from the launcher, `[launcher]`, which this
//! menu leaves alone. Nothing machine-specific goes in: no output size and
//! nothing for one card ([`excluded`]), no path. On import an unknown key or
//! a value an option does not take is skipped, and the bindings are taken
//! only if larp reads them, at the next start.

use std::path::{Path, PathBuf};

/// The file the export writes and the import reads, beside `settings.ini`.
pub(super) const FILE_NAME: &str = "larp-settings-export.ini";
const FORMAT: &str = "larp-settings";
const VERSION: u32 = 1;
/// A file larger than this is not a settings file.
const MAX_BYTES: u64 = 1 << 20;

/// Options never shared: the output size (the screen's) and the ones for a
/// card of the RTX 40 series.
const EXCLUDED: &[&str] = &["resolution", "dlss_mfg_unlock", "mfg_unlocker"];

pub(super) fn excluded(key: &str) -> bool {
    EXCLUDED.iter().any(|k| k.eq_ignore_ascii_case(key))
}

/// A settings file's sections, as read.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Shared {
    pub(super) settings: Vec<(String, String)>,
    pub(super) bindings: Vec<(String, String)>,
}

/// The file's text: `settings` (key, value) and bindings.ini's `bindings`
/// text (its key lines only).
pub(super) fn render(settings: &[(&str, String)], bindings: Option<&str>) -> String {
    let mut out = String::new();
    out.push_str("; larp settings, to share: the launcher's Import, or F10 > Share > Import with this file\r\n");
    out.push_str("; beside settings.ini. Nothing machine-specific is in it (folders, resolution, memory budgets).\r\n");
    out.push_str(&format!("[{FORMAT}]\r\nformat = {FORMAT}\r\nversion = {VERSION}\r\n\r\n[settings]\r\n"));
    for (k, v) in settings.iter().filter(|(k, _)| !excluded(k)) {
        out.push_str(&format!("{k} = {v}\r\n"));
    }
    if let Some(text) = bindings {
        out.push_str("\r\n[bindings]\r\n");
        for (k, v) in key_lines(text) {
            out.push_str(&format!("{k} = {v}\r\n"));
        }
    }
    out
}

/// The `key = value` lines of an ini text, comments (`#`, `;`) and section
/// headers left out.
fn key_lines(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let t = l.trim().trim_start_matches('\u{feff}');
            if t.is_empty() || t.starts_with(['#', ';', '[']) {
                return None;
            }
            let (k, v) = t.split_once('=')?;
            let v = v.split('#').next().unwrap_or("");
            Some((k.trim().to_owned(), v.trim().to_owned()))
        })
        .collect()
}

/// The sections of a settings file; an error if it is not one.
pub(super) fn parse(text: &str) -> Result<Shared, String> {
    let mut section = String::new();
    let mut shared = Shared::default();
    let (mut format, mut version) = (None, None);
    for line in text.lines() {
        let t = line.trim().trim_start_matches('\u{feff}');
        if t.is_empty() || t.starts_with([';', '#']) {
            continue;
        }
        if let Some(name) = t.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            section = name.trim().to_ascii_lowercase();
            continue;
        }
        let Some((k, v)) = t.split_once('=') else { continue };
        let (k, v) = (k.trim().to_owned(), v.split(['#', ';']).next().unwrap_or("").trim().to_owned());
        match section.as_str() {
            FORMAT if k.eq_ignore_ascii_case("format") => format = Some(v),
            FORMAT if k.eq_ignore_ascii_case("version") => version = v.parse::<u32>().ok(),
            "settings" => shared.settings.push((k, v)),
            "bindings" => shared.bindings.push((k, v)),
            _ => {}
        }
    }
    if format.as_deref() != Some(FORMAT) {
        return Err(format!("not a larp settings file (no [{FORMAT}] format = {FORMAT})"));
    }
    match version {
        Some(v) if v <= VERSION => Ok(shared),
        Some(v) => Err(format!("made by a newer larp (version {v})")),
        None => Err("no version".to_owned()),
    }
}

/// bindings.ini made of `base` (its comments and order) with the shared
/// `lines`: each key's lines as shared, the base's keys not shared left out,
/// and shared keys the base lacks at the end.
pub(super) fn merge_bindings(base: &str, lines: &[(String, String)]) -> String {
    let joined = |key: &str| -> Option<String> {
        let vs: Vec<&str> = lines.iter().filter(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.as_str()).collect();
        (!vs.is_empty()).then(|| vs.join(", "))
    };
    let mut out = String::new();
    let mut done: Vec<String> = Vec::new();
    for line in base.lines() {
        let t = line.trim();
        let key = (!t.is_empty() && !t.starts_with(['#', ';', '['])).then(|| t.split_once('=').map(|(k, _)| k.trim())).flatten();
        match key {
            None => {
                out.push_str(line.trim_end_matches('\r'));
                out.push_str("\r\n");
            }
            Some(k) if done.iter().any(|d| d.eq_ignore_ascii_case(k)) => {}
            Some(k) => {
                if let Some(v) = joined(k) {
                    out.push_str(&format!("{k} = {v}\r\n"));
                }
                done.push(k.to_owned());
            }
        }
    }
    for (k, _) in lines {
        if !done.iter().any(|d| d.eq_ignore_ascii_case(k)) {
            out.push_str(&format!("{k} = {}\r\n", joined(k).unwrap_or_default()));
            done.push(k.clone());
        }
    }
    out
}

/// The file beside the settings file at `settings`.
pub(super) fn path_beside(settings: &Path) -> PathBuf {
    settings.with_file_name(FILE_NAME)
}

/// A settings file's text, refused when too large.
pub(super) fn read(path: &Path) -> Result<String, String> {
    let len = std::fs::metadata(path).map_err(|e| format!("{} not read ({e})", path.display()))?.len();
    if len > MAX_BYTES {
        return Err(format!("{} is too large for a settings file", path.display()));
    }
    std::fs::read_to_string(path).map_err(|e| format!("{} not read ({e})", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rendered_file_reads_back_without_machine_options() {
        let text = render(
            &[("upscaler", "dlss".to_owned()), ("resolution", "2560x1440".to_owned()), ("dlss_mfg_unlock", "on".to_owned()), ("taa", "default".to_owned())],
            Some("# comment\nSensitivity = 0.135\nB = R, Backspace\n[x]\n"),
        );
        let s = parse(&text).unwrap();
        assert_eq!(s.settings, vec![("upscaler".into(), "dlss".into()), ("taa".into(), "default".into())]);
        assert_eq!(s.bindings, vec![("Sensitivity".into(), "0.135".into()), ("B".into(), "R, Backspace".into())]);
    }

    #[test]
    fn foreign_and_newer_files_are_refused() {
        assert!(parse("[settings]\nupscaler = dlss\n").is_err());
        assert!(parse("[larp-settings]\nformat = larp-settings\nversion = 9\n").is_err());
        assert!(parse("\u{feff}[larp-settings]\nformat = larp-settings\nversion = 1\n[launcher]\nfps = 40\n").is_ok());
    }

    #[test]
    fn bindings_merge_keeps_comments_drops_unshared_keys() {
        let base = "# head\r\nA = Enter\r\nB = R\r\n# drive\r\nDrive.RT = W\r\n";
        let lines = vec![("B".to_owned(), "Space".to_owned()), ("LookUp".to_owned(), "I".to_owned()), ("Drive.RT".to_owned(), "W".to_owned())];
        assert_eq!(merge_bindings(base, &lines), "# head\r\nB = Space\r\n# drive\r\nDrive.RT = W\r\nLookUp = I\r\n");
    }
}

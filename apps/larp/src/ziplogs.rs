//! `larp zip-logs`: the latest logs and settings in one `.zip`, with the
//! Windows user name, the PC's name and the profile folder taken out, for a
//! bug report that is safe to send.
//!
//! From gamingwithhomie's larp (1.1.8, `ziplogs.rs`, GPL-3.0): the zip
//! writer and the text decoding. Here the names are taken out wherever they
//! stand and in any letter case (not only in `C:\Users\<name>`), and the
//! launcher's logs (`%LOCALAPPDATA%\larp-nerr\logs`) and `bindings.ini` go in
//! too. The zip is written to the package's `logs` folder; its path is the
//! last line printed.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};

/// The words taken out: the profile folder, the user name and the PC's
/// name (each only when at least 3 characters, so a short name does not
/// take out common text), longest first.
fn secrets() -> Vec<(String, &'static str)> {
    let mut out = Vec::new();
    if let Some(p) = std::env::var_os("USERPROFILE") {
        let p = p.to_string_lossy().into_owned();
        out.push((p.replace('\\', "/"), "<profile>"));
        out.push((p, "<profile>"));
    }
    for (var, mark) in [("USERNAME", "<user>"), ("COMPUTERNAME", "<pc>")] {
        if let Ok(v) = std::env::var(var) {
            out.push((v, mark));
        }
    }
    out.retain(|(s, _)| s.chars().count() >= 3);
    out.sort_by_key(|(s, _)| std::cmp::Reverse(s.len()));
    out
}

/// `input` with every [`secrets`] word replaced, in any letter case.
fn sanitize_text(input: &str) -> String {
    sanitize_with(input, &secrets())
}

fn sanitize_with(input: &str, secrets: &[(String, &str)]) -> String {
    let mut out = input.to_owned();
    for (word, mark) in secrets {
        let lower_word = word.to_lowercase();
        // ASCII-only lower casing keeps byte offsets the same as `out`'s.
        if !word.is_ascii() {
            out = out.replace(word.as_str(), mark);
            continue;
        }
        let mut result = String::with_capacity(out.len());
        let lower = out.to_ascii_lowercase();
        let mut at = 0;
        while let Some(i) = lower[at..].find(&lower_word) {
            result.push_str(&out[at..at + i]);
            result.push_str(mark);
            at += i + lower_word.len();
        }
        result.push_str(&out[at..]);
        out = result;
    }
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Writes a standard uncompressed (Store) ZIP file containing `(name, bytes)` entries.
/// The text of a log or settings file whatever its encoding: UTF-16 by its
/// byte order mark (LE or BE), UTF-8 without its mark, and anything else as
/// UTF-8 with the bytes that are not UTF-8 replaced, so no file is left out of
/// the zip for its encoding. A UTF-16 file cut off after an odd byte ends
/// in U+FFFD for it.
fn decode_text(bytes: &[u8]) -> String {
    let utf16 = |rest: &[u8], word: fn([u8; 2]) -> u16| {
        let words = rest.chunks_exact(2).map(|c| word([c[0], c[1]]));
        let mut text: String = char::decode_utf16(words)
            .map(|c| c.unwrap_or('\u{FFFD}'))
            .collect();
        if !rest.len().is_multiple_of(2) {
            text.push('\u{FFFD}');
        }
        text
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// Adds the file at `path`, decoded ([`decode_text`]) and redacted
/// ([`sanitize_text`]), to `entries` as `zip_name`; a file that cannot be
/// read is left out.
fn add_text_file(entries: &mut Vec<(String, Vec<u8>)>, zip_name: String, path: &Path) {
    if let Ok(bytes) = fs::read(path) {
        let clean = sanitize_text(&decode_text(&bytes));
        entries.push((zip_name, clean.into_bytes()));
    }
}

fn write_zip(dest: &Path, entries: &[(String, Vec<u8>)]) -> Result<()> {
    let mut f = File::create(dest).with_context(|| format!("creating {}", dest.display()))?;
    let mut central = Vec::new();
    let mut offset = 0u32;

    for (name, data) in entries {
        let name_bytes = name.as_bytes();
        let crc = crc32(data);
        let size = data.len() as u32;

        // Local file header
        let mut local = Vec::with_capacity(30 + name_bytes.len());
        local.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
        local.extend_from_slice(&20u16.to_le_bytes()); // version needed
        local.extend_from_slice(&0u16.to_le_bytes()); // flags
        local.extend_from_slice(&0u16.to_le_bytes()); // method = Store
        local.extend_from_slice(&0u16.to_le_bytes()); // mod time
        local.extend_from_slice(&0u16.to_le_bytes()); // mod date
        local.extend_from_slice(&crc.to_le_bytes());
        local.extend_from_slice(&size.to_le_bytes());
        local.extend_from_slice(&size.to_le_bytes());
        local.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes()); // extra len
        local.extend_from_slice(name_bytes);

        f.write_all(&local)?;
        f.write_all(data)?;

        // Central directory header
        central.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&0u16.to_le_bytes()); // method = Store
        central.extend_from_slice(&0u16.to_le_bytes()); // mod time
        central.extend_from_slice(&0u16.to_le_bytes()); // mod date
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&size.to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra len
        central.extend_from_slice(&0u16.to_le_bytes()); // comment len
        central.extend_from_slice(&0u16.to_le_bytes()); // disk start
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);

        offset = offset.wrapping_add((local.len() + data.len()) as u32);
    }

    let cd_offset = offset;
    let cd_size = central.len() as u32;
    f.write_all(&central)?;

    // End of central directory record
    let count = entries.len() as u16;
    f.write_all(&0x0605_4B50u32.to_le_bytes())?;
    f.write_all(&0u16.to_le_bytes())?;
    f.write_all(&0u16.to_le_bytes())?;
    f.write_all(&count.to_le_bytes())?;
    f.write_all(&count.to_le_bytes())?;
    f.write_all(&cd_size.to_le_bytes())?;
    f.write_all(&cd_offset.to_le_bytes())?;
    f.write_all(&0u16.to_le_bytes())?;
    Ok(())
}

/// The newest `count` files in `dir` whose names end in `.log`.
fn newest_logs(dir: &Path, count: usize) -> Vec<PathBuf> {
    let mut logs: Vec<(SystemTime, PathBuf)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("log")))
        .map(|p| (fs::metadata(&p).and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH), p))
        .collect();
    logs.sort_by(|a, b| b.0.cmp(&a.0));
    logs.into_iter().take(count).map(|(_, p)| p).collect()
}

pub fn run() -> Result<()> {
    let exe = std::env::current_exe().context("locating larp.exe")?;
    let bin_dir = exe.parent().unwrap_or_else(|| Path::new("."));
    let root = if bin_dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("bin")) {
        bin_dir.parent().unwrap_or(bin_dir)
    } else {
        bin_dir
    };

    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    let mut add_file = |zip_name: String, path: &Path| add_text_file(&mut entries, zip_name, path);

    // 1. The package's logs (play.log, precompile.log), and the launcher's newest five.
    for p in newest_logs(&root.join("logs"), 8) {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        add_file(format!("logs/{name}"), &p);
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        for p in newest_logs(&Path::new(&local).join("larp-nerr").join("logs"), 5) {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            add_file(format!("launcher-logs/{name}"), &p);
        }
    }

    // 2. The package's settings.
    for name in ["options.ini", "bindings.ini", "BUILD.txt", "version.txt"] {
        let p = root.join(name);
        if p.is_file() {
            add_file(name.to_owned(), &p);
        }
    }

    // 3. data\<title>\crashes.log and settings.ini (not the saves).
    let data_dir = std::env::var_os("LARP_DATA_DIR").map_or_else(|| root.join("data"), PathBuf::from);
    if let Ok(rd) = fs::read_dir(&data_dir) {
        for ent in rd.flatten() {
            let sub = ent.path();
            if sub.is_dir() {
                let title_id = sub.file_name().unwrap_or_default().to_string_lossy().into_owned();
                for fname in ["crashes.log", "settings.ini"] {
                    let p = sub.join(fname);
                    if p.is_file() {
                        add_file(format!("data/{title_id}/{fname}"), &p);
                    }
                }
            }
        }
    }

    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let out_dir = root.join("logs");
    fs::create_dir_all(&out_dir).with_context(|| format!("making {}", out_dir.display()))?;
    let zip_path = out_dir.join(format!("larp-logs-{stamp}.zip"));
    write_zip(&zip_path, &entries)?;

    for (name, _) in &entries {
        println!("in the zip: {name}");
    }
    if entries.is_empty() {
        println!("No log files found yet.");
    }
    let kb = fs::metadata(&zip_path).map_or(0, |m| m.len()).div_ceil(1024);
    println!("Logs zipped ({kb} KB; user name, PC name and profile folder taken out):");
    println!("{}", zip_path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{decode_text, sanitize_with};

    #[test]
    fn names_go_in_any_case_and_place() {
        let secrets = vec![
            (r"C:\Users\Someone".to_owned(), "<profile>"),
            ("C:/Users/Someone".to_owned(), "<profile>"),
            ("DESK-42".to_owned(), "<pc>"),
            ("Someone".to_owned(), "<user>"),
        ];
        let text = r"at c:\users\someone\larp\bin\larp.exe on desk-42, D:\SOMEONE\games, someone@mail, C:/Users/Someone/x";
        assert_eq!(
            sanitize_with(text, &secrets),
            r"at <profile>\larp\bin\larp.exe on <pc>, D:\<user>\games, <user>@mail, <profile>/x"
        );
    }

    #[test]
    fn every_encoding_decodes() {
        let be: Vec<u8> = [0xFE, 0xFF].into_iter().chain("é ok".encode_utf16().flat_map(u16::to_be_bytes)).collect();
        assert_eq!(decode_text(&be), "é ok", "UTF-16 BE");
        assert_eq!(decode_text(b"\xEF\xBB\xBFkey = 1"), "key = 1", "UTF-8 without its mark");
        assert_eq!(decode_text(b"caf\xE9 crash"), "caf\u{FFFD} crash");
    }
}

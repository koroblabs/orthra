//! A Hunspell dictionary's own encoding, read as UTF-8: what an install does once, so that every
//! dictionary orthra holds is UTF-8 and nothing past the install knows encodings exist.
//!
//! An `.aff` names its encoding with `SET` (`SET ISO8859-2`, LibreOffice's Polish dictionary), and
//! its `.dic` is written in the same. Without a `SET`, Hunspell reads ISO8859-1; a dictionary that
//! is UTF-8 and says nothing is read as UTF-8, as orthra always has.

use std::borrow::Cow;

use encoding_rs::Encoding;

use crate::DictError;

#[cfg(test)]
mod tests;

/// A dictionary's `.aff` and `.dic`, from the encoding its `SET` names to UTF-8, with the `SET`
/// line saying so. An encoding orthra does not know, or bytes that are not in the encoding named,
/// are an error: a dictionary read wrong accepts nothing, quietly (`CLAUDE.md` §8.1).
pub fn to_utf8(aff: &[u8], dic: &[u8]) -> Result<(String, String), DictError> {
    let encoding = match declared(aff) {
        Some(name) => encoding_named(&name)?,
        None if std::str::from_utf8(aff).is_ok() && std::str::from_utf8(dic).is_ok() => {
            encoding_rs::UTF_8
        }
        None => encoding_rs::WINDOWS_1252,
    };
    let read = |bytes: &[u8], file: &str| -> Result<String, DictError> {
        encoding
            .decode_without_bom_handling_and_without_replacement(bytes)
            .map(Cow::into_owned)
            .ok_or_else(|| {
                DictError(format!(
                    "the .{file} is not {} as its .aff says",
                    encoding.name()
                ))
            })
    };
    let aff = read(aff, "aff")?;
    let dic = read(dic, "dic")?;
    Ok((said_utf8(&aff), dic))
}

/// The encoding `SET` names in `aff`, read before anything is decoded: the line is ASCII in every
/// encoding a dictionary can be in.
fn declared(aff: &[u8]) -> Option<String> {
    aff.split(|&b| b == b'\n').find_map(|line| {
        let line = std::str::from_utf8(line).ok()?.trim();
        let rest = line.strip_prefix("SET")?;
        rest.starts_with(char::is_whitespace)
            .then(|| rest.trim().to_owned())
    })
}

/// The encoding Hunspell calls `name`. Hunspell's names are mostly the Encoding Standard's labels
/// (`ISO8859-2`, `KOI8-U`); its own `microsoft-cp1251` and `TIS620-2533` are mapped by hand.
/// ISO8859-1 reads as windows-1252, which the Encoding Standard makes of it and which holds it.
fn encoding_named(name: &str) -> Result<&'static Encoding, DictError> {
    let label = match name.to_ascii_lowercase().as_str() {
        "microsoft-cp1251" => "windows-1251".to_owned(),
        "tis620-2533" => "tis-620".to_owned(),
        other => other.to_owned(),
    };
    Encoding::for_label(label.as_bytes())
        .ok_or_else(|| DictError(format!("SET {name}: not an encoding orthra reads")))
}

/// `aff` with its `SET` line saying UTF-8, which it is once read.
fn said_utf8(aff: &str) -> String {
    let mut out = String::with_capacity(aff.len());
    for line in aff.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if trimmed
            .strip_prefix("SET")
            .is_some_and(|rest| rest.starts_with(char::is_whitespace))
        {
            out.push_str("SET UTF-8");
            out.push_str(if line.ends_with("\r\n") {
                "\r\n"
            } else if line.ends_with('\n') {
                "\n"
            } else {
                ""
            });
        } else {
            out.push_str(line);
        }
    }
    out
}

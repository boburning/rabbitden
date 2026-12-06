//! Plain display form for Windows verbatim paths.
//!
//! The desktop applies the same rules in `apps/desktop/src/lib/format.ts`
//! (`displayPath`). Both test suites check the shared cases in
//! `display-cases.json`.

use std::borrow::Cow;

/// A plain path needs fewer UTF-16 units than `MAX_PATH` with its terminator.
const MAX_PLAIN_PATH: usize = 260;
const MAX_COMPONENT: usize = 255;
/// Windows maps these names to devices in plain paths, with any extension.
const RESERVED_NAMES: [&str; 32] = [
    "CON", "PRN", "AUX", "NUL", "COM0", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
    "COM8", "COM9", "COM¹", "COM²", "COM³", "LPT0", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6",
    "LPT7", "LPT8", "LPT9", "LPT¹", "LPT²", "LPT³", "CONIN$", "CONOUT$",
];

/// Show a stored path the way people type it on Windows.
///
/// Canonical Windows paths use the verbatim `\\?\` prefix. Return the plain
/// drive or UNC form only when Windows resolves it to the same file. Keep any
/// other path, including POSIX paths, unchanged.
pub fn display_path(path: &str) -> Cow<'_, str> {
    let Some(verbatim) = path.strip_prefix(r"\\?\") else {
        return Cow::Borrowed(path);
    };
    let (plain, components) = match verbatim.get(..4) {
        Some(unc) if unc.eq_ignore_ascii_case(r"UNC\") => {
            let share = &verbatim[4..];
            let mut parts = share.split('\\');
            if parts.next().is_none_or(str::is_empty) || parts.next().is_none_or(str::is_empty) {
                return Cow::Borrowed(path);
            }
            (format!(r"\\{share}"), share)
        }
        _ => {
            let bytes = verbatim.as_bytes();
            if bytes.len() < 3 || !bytes[0].is_ascii_alphabetic() || &bytes[1..3] != br":\" {
                return Cow::Borrowed(path);
            }
            (verbatim.to_owned(), &verbatim[3..])
        }
    };
    // A drive root has no components; one trailing separator names a folder.
    let components = components
        .strip_suffix('\\')
        .filter(|named| !named.is_empty())
        .unwrap_or(components);
    if plain.encode_utf16().count() < MAX_PLAIN_PATH
        && (components.is_empty() || components.split('\\').all(plain_component))
    {
        Cow::Owned(plain)
    } else {
        Cow::Borrowed(path)
    }
}

fn plain_component(name: &str) -> bool {
    // Trim every character either implementation treats as trailing space,
    // so a doubtful device name keeps its verbatim form.
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(|character: char| character.is_whitespace() || character == '\u{feff}');
    !name.is_empty()
        && name.encode_utf16().count() <= MAX_COMPONENT
        && name != "."
        && name != ".."
        && !name
            .chars()
            .any(|character| character < ' ' || r#"<>:"/|?*"#.contains(character))
        && !name.ends_with(['.', ' '])
        && !RESERVED_NAMES.contains(&stem.to_uppercase().as_str())
}

#[cfg(test)]
mod tests {
    use super::display_path;

    #[derive(serde::Deserialize)]
    struct Cases {
        plain: Vec<Plain>,
        kept: Vec<String>,
        unchanged: Vec<String>,
    }

    #[derive(serde::Deserialize)]
    struct Plain {
        path: String,
        display: String,
    }

    #[test]
    fn matches_the_shared_display_cases() {
        let cases: Cases = serde_json::from_str(include_str!("display-cases.json")).unwrap();
        for case in cases.plain {
            assert_eq!(display_path(&case.path), case.display, "{}", case.path);
        }
        for path in cases.kept.iter().chain(&cases.unchanged) {
            assert_eq!(display_path(path), path.as_str(), "{path}");
        }
    }
}

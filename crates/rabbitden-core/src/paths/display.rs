//! Plain display form for Windows verbatim paths.
//!
//! The desktop applies the same rules in `apps/desktop/src/lib/format.ts`
//! (`displayPath`). Keep the two in step.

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
    let components = components.strip_suffix('\\').unwrap_or(components);
    if plain.encode_utf16().count() < MAX_PLAIN_PATH
        && (components.is_empty() || components.split('\\').all(plain_component))
    {
        Cow::Owned(plain)
    } else {
        Cow::Borrowed(path)
    }
}

fn plain_component(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().trim_end();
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

    #[test]
    fn shows_drive_and_unc_paths_without_the_verbatim_prefix() {
        for (verbatim, plain) in [
            (
                r"\\?\C:\Games\Moonlit Color.gbc",
                r"C:\Games\Moonlit Color.gbc",
            ),
            (r"\\?\d:\", r"d:\"),
            (r"\\?\C:\Games\", r"C:\Games\"),
            (
                r"\\?\UNC\nas\games\GBC\Copy.gbc",
                r"\\nas\games\GBC\Copy.gbc",
            ),
            (r"\\?\unc\nas\games", r"\\nas\games"),
        ] {
            assert_eq!(display_path(verbatim), plain);
        }
        // A plain path of 259 UTF-16 units fits MAX_PATH with its terminator.
        let longest = format!(r"C:\{}\game.gbc", "a".repeat(247));
        assert_eq!(longest.len(), 259);
        assert_eq!(display_path(&format!(r"\\?\{longest}")), longest);
        // Limits count UTF-16 units: 254 units here, but 508 bytes.
        let wide = format!(r"C:\{}", "\u{1F3AE}".repeat(127));
        assert_eq!(display_path(&format!(r"\\?\{wide}")), wide);
    }

    #[test]
    fn keeps_the_verbatim_form_when_the_plain_path_could_name_a_different_file() {
        let too_long = format!(r"\\?\C:\{}\game.gbc", "a".repeat(248));
        // 256 UTF-16 units in one name, though only 128 characters.
        let wide = format!(r"\\?\C:\{}", "\u{1F3AE}".repeat(128));
        for path in [
            too_long.as_str(),
            wide.as_str(),
            r"\\?\C:\Games\CON",
            r"\\?\C:\Games\nul.gbc",
            r"\\?\C:\Games\com1 .sav",
            "\\\\?\\C:\\Games\\COM\u{b9}.sav",
            "\\\\?\\C:\\Games\\lpt\u{b3}",
            r"\\?\C:\Games\CONOUT$",
            r"\\?\UNC\.\pipe\game",
            r"\\?\UNC\?\C:\game",
            r"\\?\UNC\nas",
            r"\\?\UNC\\games",
            r"\\?\C:\Games\trailing.",
            r"\\?\C:\Games\trailing \game.gbc",
            r"\\?\C:\Games\..\game.gbc",
            r"\\?\C:\Games\\game.gbc",
            r"\\?\C:",
            r"\\?\Volume{01234567-89ab-cdef-0123-456789abcdef}\game.gbc",
            r"\\?\GLOBALROOT\Device\HarddiskVolume1\game.gbc",
        ] {
            assert_eq!(display_path(path), path, "{path}");
        }
    }

    #[test]
    fn leaves_plain_windows_and_posix_paths_unchanged() {
        for path in [
            r"C:\Games\game.gbc",
            r"\\nas\games\game.gbc",
            "/home/player/game.gbc",
        ] {
            assert_eq!(display_path(path), path);
        }
    }
}

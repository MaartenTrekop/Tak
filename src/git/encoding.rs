//! Text that is not UTF-8. Older Windows projects often have files in Windows-1252, where
//! `é` is a single byte. Such a file is decoded for the screen and written back in the
//! same encoding, so nothing outside the change itself becomes different.

use encoding_rs::WINDOWS_1252;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Encoding {
    Utf8,
    Windows1252,
}

impl Encoding {
    /// The encoding that fits all these versions of one file. `None` if one version is
    /// Windows-1252 and another uses special characters in UTF-8: put together they would
    /// be unreadable in either encoding.
    pub(crate) fn of(versions: &[&[u8]]) -> Option<Encoding> {
        if versions.iter().all(|v| std::str::from_utf8(v).is_ok()) {
            return Some(Encoding::Utf8);
        }
        versions
            .iter()
            .all(|v| v.is_ascii() || std::str::from_utf8(v).is_err())
            .then_some(Encoding::Windows1252)
    }

    /// Every byte has a character in Windows-1252, so decoding never loses anything.
    pub(crate) fn decode(self, bytes: &[u8]) -> String {
        match self {
            Encoding::Utf8 => String::from_utf8_lossy(bytes).into_owned(),
            Encoding::Windows1252 => WINDOWS_1252
                .decode_without_bom_handling(bytes)
                .0
                .into_owned(),
        }
    }

    /// `None` if the text has a character this encoding does not have.
    pub(crate) fn encode(self, text: &str) -> Option<Vec<u8>> {
        match self {
            Encoding::Utf8 => Some(text.as_bytes().to_vec()),
            Encoding::Windows1252 => {
                let (bytes, _, missing) = WINDOWS_1252.encode(text);
                (!missing).then(|| bytes.into_owned())
            }
        }
    }
}

/// Git output with lines from files in it, for showing. Each line on its own is UTF-8 or
/// else Windows-1252: a commit can change the encoding of a file, so one diff can have both.
pub(crate) fn shown(out: &[u8]) -> String {
    if let Ok(text) = std::str::from_utf8(out) {
        return text.to_string();
    }
    out.split_inclusive(|b| *b == b'\n')
        .map(|line| match std::str::from_utf8(line) {
            Ok(text) => text.to_string(),
            Err(_) => Encoding::Windows1252.decode(line),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_byte_survives_the_round_trip() {
        let all: Vec<u8> = (0..=255).collect();
        let text = Encoding::Windows1252.decode(&all);
        assert_eq!(Encoding::Windows1252.encode(&text), Some(all));
        assert_eq!(Encoding::Windows1252.decode(b"caf\xe9 \x80"), "café €");
    }

    #[test]
    fn picks_one_encoding_for_all_versions() {
        let of = |v: &[&[u8]]| Encoding::of(v);
        assert_eq!(of(&[b"plain", "café".as_bytes()]), Some(Encoding::Utf8));
        assert_eq!(of(&[b"plain", b"caf\xe9"]), Some(Encoding::Windows1252));
        assert_eq!(of(&["café".as_bytes(), b"caf\xe9"]), None, "mixed");
    }

    #[test]
    fn shows_both_encodings_in_one_diff() {
        assert_eq!(shown(b"-caf\xe9\n+caf\xc3\xa9\n"), "-café\n+café\n");
    }

    #[test]
    fn a_character_that_does_not_fit_is_refused() {
        assert_eq!(Encoding::Windows1252.encode("日本"), None);
    }
}

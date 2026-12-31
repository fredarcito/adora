//! Lyrics files. Reads plain text and the files a church downloads from CCLI SongSelect.
//! Nothing here needs a network.
use crate::songs::heading;

#[derive(Debug, Default, PartialEq)]
pub struct Lyrics {
    pub title: String,
    pub artist: String,
    pub text: String,
}
/// Old exports are not always UTF-8.
pub fn decode(bytes: &[u8]) -> Option<String> {
    let text = match bytes {
        [0xff, 0xfe, rest @ ..] => {
            let units = rest
                .chunks_exact(2)
                .map(|v| u16::from_le_bytes([v[0], v[1]]));
            char::decode_utf16(units).collect::<Result<_, _>>().ok()?
        }
        _ => match std::str::from_utf8(bytes) {
            Ok(v) => v.trim_start_matches('\u{feff}').to_owned(),
            Err(_) => bytes.iter().map(|b| *b as char).collect(),
        },
    };
    (!text.contains('\0')).then_some(text)
}
/// None when the text is not a SongSelect file. It is then plain lyrics.
pub fn parse(text: &str) -> Option<Lyrics> {
    let song = if text
        .lines()
        .any(|l| l.trim().starts_with("Type=SongSelect"))
    {
        fields(text)
    } else {
        sheet(text)
    }?;
    (!song.title.is_empty() && !song.text.is_empty()).then_some(song)
}
/// Labels come in the language of the account. Unknown ones never reach the lyrics.
fn label(raw: &str) -> Option<String> {
    let raw = raw.trim().trim_matches(['(', ')', '[', ']', ':']).trim();
    let lower = raw.to_lowercase();
    let stem = lower.trim_end_matches(|c: char| c.is_ascii_digit() || c.is_whitespace());
    let number = &lower[stem.len()..];
    let name = match stem {
        "verse" | "vers" | "strophe" => "Verso",
        "chorus" | "refrain" => "Coro",
        "pre-chorus" | "prechorus" | "pre chorus" => "Precoro",
        "bridge" | "brücke" | "ponte" => "Puente",
        "ending" | "outro" | "tag" => "Final",
        "interlude" => "Interludio",
        "misc" | "other" | "andere" | "otro" | "otros" => "",
        _ => return heading(raw),
    };
    Some(if name.is_empty() {
        String::new()
    } else {
        format!("{name}{number}")
    })
}
fn push(out: &mut String, label: &str, body: &str) {
    if body.trim().is_empty() {
        return;
    }
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    if !label.is_empty() {
        out.push_str(&format!("[{label}]\n"));
    }
    out.push_str(body.trim());
}
/// `.usr` and `.bin`. Lists are split by a literal `/t` and lines by a literal `/n`.
fn fields(text: &str) -> Option<Lyrics> {
    let get = |key: &str| {
        text.lines()
            .find_map(|l| l.trim().strip_prefix(key))
            .unwrap_or_default()
            .trim()
    };
    let mut out = String::new();
    let names: Vec<_> = get("Fields=").split("/t").collect();
    for (i, words) in get("Words=").split("/t").enumerate() {
        let body = words.replace("/n", "\n").replace(" | ", "\n");
        let mut name = names.get(i).and_then(|v| label(v)).unwrap_or_default();
        let mut body = body.trim();
        // Special parts carry their real name in the first line.
        if let Some((first, rest)) = body.split_once('\n')
            && first.trim().starts_with('(')
            && let Some(real) = label(first)
        {
            name = real;
            body = rest;
        }
        push(&mut out, &name, body);
    }
    let artist: Vec<_> = get("Author=")
        .split('|')
        .map(|a| match a.split_once(',') {
            Some((last, first)) => format!("{} {}", first.trim(), last.trim()),
            None => a.trim().to_owned(),
        })
        .filter(|a| !a.is_empty())
        .collect();
    Some(Lyrics {
        title: get("Title=").into(),
        artist: artist.join(", "),
        text: out,
    })
}
/// `.txt`. The title goes first and the CCLI number starts the footer.
/// Since 2023 the authors come right before that number, earlier they came after it.
fn sheet(text: &str) -> Option<Lyrics> {
    let lines: Vec<_> = text.lines().map(str::trim).collect();
    let ccli = lines
        .iter()
        .position(|l| l.starts_with("CCLI") && l.chars().any(|c| c.is_ascii_digit()))?;
    let title = lines
        .iter()
        .position(|l| !l.is_empty())
        .filter(|i| *i < ccli)?;
    let before = ccli > title + 1 && !lines[ccli - 1].is_empty();
    let artist = if before {
        lines[ccli - 1]
    } else {
        lines[ccli + 1..]
            .iter()
            .find(|l| !l.is_empty())
            .filter(|l| !l.starts_with(['©', '(']) && !l.starts_with("CCLI"))
            .copied()
            .unwrap_or_default()
    };
    let mut out = String::new();
    for block in lines[title + 1..ccli - usize::from(before)].split(|l| l.is_empty()) {
        match block {
            [] => {}
            [first, rest @ ..] => match label(first) {
                Some(name) => push(&mut out, &name, &rest.join("\n")),
                None => push(&mut out, "", &block.join("\n")),
            },
        }
    }
    Some(Lyrics {
        title: lines[title].into(),
        artist: artist
            .split('|')
            .map(str::trim)
            .collect::<Vec<_>>()
            .join(", "),
        text: out,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    const BODY: &str = "[Verso 1]\nUno\nDos\n\n[Coro]\nTres";
    #[test]
    fn reads_every_songselect_format() {
        let usr = "[File]\nType=SongSelect Import File\nVersion=3.0\n[S A0000000]\nTitle=Canto\nAuthor=Pérez, Ana | Luis Gil\nFields=Verse 1/tChorus\nWords=Uno/nDos/n/tTres/n/t";
        let old = "Canto\n\n\nVerse 1\nUno\nDos\n\n\nChorus\nTres\n\nCCLI Song # 0000000\nAna Pérez | Luis Gil\n© 2011 Editorial\nCCLI License # 00000";
        let new = "Canto\r\n\r\n\r\nVerso 1\r\nUno\r\nDos\r\n\r\n\r\nCoro\r\nTres\r\n\r\nAna Pérez, Luis Gil\r\nCCLI Song #123456\r\n© 2023 Editorial\r\nCCLI License #00000";
        for file in [usr, old, new] {
            let song = parse(file).unwrap();
            assert_eq!((song.title.as_str(), song.text.as_str()), ("Canto", BODY));
            assert_eq!(song.artist, "Ana Pérez, Luis Gil");
        }
        let slides = crate::songs::sections(BODY);
        assert_eq!(slides.len(), 2);
        assert_eq!(slides[1].label, "Coro");
    }
    #[test]
    fn unknown_labels_never_become_lyrics() {
        let usr = "Type=SongSelect Import File\nTitle=A\nFields=Misc 1/tMisc 2\nWords=Uno/n/t(PRE-CHORUS 2)/nDos/n/t";
        assert_eq!(parse(usr).unwrap().text, "Uno\n\n[Precoro 2]\nDos");
    }
    #[test]
    fn plain_lyrics_stay_plain() {
        assert_eq!(parse("Uno\nDos\n\nCoro\nTres"), None);
        assert_eq!(parse("CCLI 123"), None);
        assert_eq!(decode(b"Jes\xfas").unwrap(), "Jesús");
        assert_eq!(decode(&[0xff, 0xfe, b'S', 0, 0xed, 0]).unwrap(), "Sí");
        assert!(decode(b"PK\0\0").is_none());
    }
}

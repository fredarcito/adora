//! Bible versions. The church downloads the free ones it wants (ebible.rs) or imports its own files.
//! Nothing here needs a network.
use crate::bible::{Bible, normalize};
use std::io::Read;

pub struct Free {
    pub id: &'static str,
    pub short: &'static str,
    pub name: &'static str,
    pub credit: &'static str,
    /// Megabytes to download.
    pub size: &'static str,
}
macro_rules! free {
    ($id:literal, $short:literal, $name:literal, $credit:literal, $size:literal) => {
        Free {
            id: $id,
            short: $short,
            name: $name,
            credit: $credit,
            size: $size,
        }
    };
}
/// Reina-Valera 1909 is not here. It is the base that every reference points to.
pub const BASE: &str = "rv1909";
pub const FREE: &[Free] = &[
    free!(
        "sparvg",
        "RVG",
        "Reina Valera Gómez",
        "Español · © Humberto Gómez Caballero · sin fines de lucro",
        "4,4 MB"
    ),
    free!(
        "spav1602p",
        "V1602P",
        "Valera 1602 Purificada",
        "Español · © Iglesia Bautista Bíblica de la Gracia · sin fines de lucro",
        "4,5 MB"
    ),
    free!(
        "spabes",
        "BES",
        "Biblia en Español Sencillo 2026",
        "Español · Dominio público",
        "4,2 MB"
    ),
    free!(
        "spabll",
        "SBLL",
        "Santa Biblia libre, Latinoamérica",
        "Español · Dominio público · borrador en revisión",
        "5,7 MB"
    ),
    free!(
        "spablm",
        "SBLM",
        "Santa Biblia libre, España",
        "Español · Dominio público · borrador en revisión",
        "5,6 MB"
    ),
    free!(
        "spavbl",
        "VBL",
        "Versión Biblia Libre",
        "Español · © Jonathan Gallagher · CC BY-SA 4.0",
        "4,7 MB"
    ),
    free!(
        "spapddpt",
        "PdDpt",
        "Palabra de Dios para ti",
        "Español · © Asociación Bíblica Latinoamericana · CC BY 4.0",
        "4,3 MB"
    ),
    free!(
        "spaonbv",
        "NBV",
        "Nueva Biblia Viva 2008",
        "Español · © Biblica, Inc. · CC BY-SA 4.0",
        "4,7 MB"
    ),
    free!(
        "eng-kjv2006",
        "KJV",
        "King James Version",
        "Inglés · Dominio público",
        "4,4 MB"
    ),
    free!(
        "engwebp",
        "WEB",
        "World English Bible",
        "Inglés · Dominio público",
        "4,3 MB"
    ),
    free!(
        "engbsb",
        "BSB",
        "Berean Standard Bible",
        "Inglés · Dominio público",
        "4,3 MB"
    ),
    free!(
        "porbr2018",
        "BLIVRE",
        "Bíblia Livre",
        "Portugués · © Santos, Sérgio y Teles · CC BY 3.0 BR",
        "4,4 MB"
    ),
];

/// Adora's own format, documented in docs/formato-biblias.md.
pub const TEMPLATE: &str = include_str!("../assets/plantilla-biblia.json");
const HELP: &str = "Compáralo con el que da «Guardar plantilla»";

pub fn unpack(data: &[u8]) -> Result<String, String> {
    let mut text = String::new();
    flate2::read::GzDecoder::new(data)
        .take(64 << 20)
        .read_to_string(&mut text)
        .map_err(|_| "La Biblia guardada está dañada".to_owned())?;
    Ok(text)
}
pub fn pack(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut gz = flate2::read::GzEncoder::new(text.as_bytes(), flate2::Compression::default());
    // Reading from memory cannot fail.
    let _ = gz.read_to_end(&mut out);
    out
}
impl Free {
    pub fn open(&self, data: &[u8]) -> Result<Bible, String> {
        // Its license does not allow removing a single sign.
        let exact = self.id == "spav1602p";
        Ok(Bible::with(&unpack(data)?, exact))
    }
}

/// Codes in the order of the 66 books, as in the base file.
pub const CODES: [&str; 66] = [
    "GEN", "EXO", "LEV", "NUM", "DEU", "JOS", "JDG", "RUT", "1SA", "2SA", "1KI", "2KI", "1CH",
    "2CH", "EZR", "NEH", "EST", "JOB", "PSA", "PRO", "ECC", "SOL", "ISA", "JER", "LAM", "EZE",
    "DAN", "HOS", "JOE", "AMO", "OBA", "JON", "MIC", "NAH", "HAB", "ZEP", "HAG", "ZEC", "MAL",
    "MAT", "MAR", "LUK", "JOH", "ACT", "ROM", "1CO", "2CO", "GAL", "EPH", "PHI", "COL", "1TH",
    "2TH", "1TI", "2TI", "TIT", "PHM", "HEB", "JAM", "1PE", "2PE", "1JO", "2JO", "3JO", "JUD",
    "REV",
];
/// Book from a code of eBible, USFM or OSIS. Never a guess: unknown books are left out.
pub fn book(code: &str) -> Option<usize> {
    let code = code.trim().to_uppercase();
    if let Some(i) = CODES.iter().position(|c| *c == code) {
        return Some(i);
    }
    let same = match code.as_str() {
        "EXOD" => "EXO",
        "DEUT" => "DEU",
        "JOSH" => "JOS",
        "JUDG" => "JDG",
        "RUTH" => "RUT",
        "1SAM" => "1SA",
        "2SAM" => "2SA",
        "1KGS" => "1KI",
        "2KGS" => "2KI",
        "1CHR" => "1CH",
        "2CHR" => "2CH",
        "EZRA" => "EZR",
        "ESTH" => "EST",
        "PS" | "PSS" => "PSA",
        "PROV" => "PRO",
        "ECCL" => "ECC",
        "SONG" | "SNG" => "SOL",
        "EZEK" | "EZK" => "EZE",
        "JOEL" | "JOL" => "JOE",
        "AMOS" => "AMO",
        "OBAD" => "OBA",
        "JONAH" => "JON",
        "NAM" => "NAH",
        "ZEPH" => "ZEP",
        "ZECH" => "ZEC",
        "MATT" => "MAT",
        "MARK" | "MRK" => "MAR",
        "LUKE" => "LUK",
        "JOHN" | "JHN" => "JOH",
        "ACTS" => "ACT",
        "1COR" => "1CO",
        "2COR" => "2CO",
        "PHIL" | "PHP" => "PHI",
        "1THESS" => "1TH",
        "2THESS" => "2TH",
        "1TIM" => "1TI",
        "2TIM" => "2TI",
        "TITUS" => "TIT",
        "PHLM" => "PHM",
        "JAS" => "JAM",
        "1PET" => "1PE",
        "2PET" => "2PE",
        "1JOHN" | "1JN" => "1JO",
        "2JOHN" | "2JN" => "2JO",
        "3JOHN" | "3JN" => "3JO",
        "JUDE" => "JUD",
        _ => return None,
    };
    CODES.iter().position(|c| *c == same)
}

#[derive(Debug)]
pub struct Imported {
    pub name: String,
    pub short: String,
    /// One verse per line, like the files that travel inside Adora.
    pub text: String,
    pub language: &'static str,
    pub verses: usize,
}
/// Order of the groups in the list.
pub const LANGUAGES: [&str; 4] = ["Español", "Inglés", "Portugués", "Otros idiomas"];
/// Common words are enough to tell these three apart over a whole Bible.
fn language(text: &str) -> &'static str {
    let words = [
        ["los", "el", "y", "con"],
        ["the", "and", "of", "to"],
        ["os", "não", "e", "com"],
    ];
    let mut hits = [0usize; 3];
    let mut total = 0;
    for word in text.split_whitespace().take(200_000) {
        total += 1;
        for (n, list) in words.iter().enumerate() {
            hits[n] += list.contains(&word) as usize;
        }
    }
    let (best, count) = hits.iter().enumerate().max_by_key(|v| v.1).unwrap();
    // Other languages share a word or two, never this many.
    if count * 20 < total {
        LANGUAGES[3]
    } else {
        LANGUAGES[best]
    }
}
#[derive(Default)]
struct Found {
    name: String,
    short: String,
    verses: Vec<(usize, u16, u16, String)>,
}
impl Found {
    fn add(&mut self, book: Option<usize>, chapter: Option<u16>, number: Option<u16>, text: &str) {
        if let (Some(b), Some(c), Some(n)) = (book.filter(|b| *b < 66), chapter, number) {
            let text = clean(text);
            if !text.is_empty() {
                self.verses.push((b, c, n, text));
            }
        }
    }
}
/// Remove notes and marks and keep the words.
fn clean(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        let Some(end) = rest[at..].find('>') else {
            rest = &rest[at..];
            break;
        };
        let tag = &rest[at + 1..at + end];
        rest = &rest[at + end + 1..];
        // Notes, headings and Strong numbers are not part of the verse.
        let close = match tag.split_whitespace().next().unwrap_or_default() {
            "S" => "</S>",
            "f" => "</f>",
            "n" => "</n>",
            "h" => "</h>",
            "m" => "</m>",
            "RF" => "<Rf>",
            _ if tag.starts_with("TS") => "<Ts",
            _ => {
                if matches!(tag, "br" | "br/" | "pb/" | "t" | "CM" | "CL") {
                    out.push(' ');
                }
                continue;
            }
        };
        if let Some(stop) = rest.find(close) {
            rest = &rest[stop..];
            rest = &rest[rest.find('>').map_or(rest.len(), |i| i + 1)..];
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Abbreviation for a file that brings none: «nvi.converted» is NVI.
fn initials(stem: &str) -> String {
    let base = stem.split('.').next().unwrap_or(stem).trim();
    let base = if base.is_empty() { stem } else { base };
    if base.chars().count() <= 8 && !base.contains(' ') {
        base.to_uppercase()
    } else {
        base.to_owned()
    }
}
pub fn import(bytes: &[u8], file: &str) -> Result<Imported, String> {
    let mut found = if bytes.starts_with(b"SQLite format 3\0") {
        database(bytes)?
    } else if file.to_lowercase().ends_with(".bib") {
        return Err("Holyrics guarda sus biblias cifradas y Adora no puede leerlas. Usa Zefania, OSIS, USFX, OpenSong, MyBible, MySword, JSON o texto".into());
    } else if bytes.starts_with(b"PK\x03\x04") {
        // As downloaded from ebible.org on another computer.
        let text = crate::ebible::text(bytes)
            .ok_or("Es un ZIP. Descomprímelo e importa el archivo de dentro")?;
        let mut found = lines(&text);
        if let Some(v) = FREE.iter().find(|v| file.starts_with(v.id)) {
            (found.name, found.short) = (v.name.into(), v.short.into());
        }
        found
    } else {
        let text =
            crate::songselect::decode(bytes).ok_or("No se reconoce el formato de este archivo")?;
        if text.trim_start().starts_with('<') {
            xml(&text)?
        } else if text.trim_start().starts_with(['{', '[']) {
            json(&text)?
        } else {
            lines(&text)
        }
    };
    found.verses.sort_by_key(|v| (v.0, v.1, v.2));
    found.verses.dedup_by_key(|v| (v.0, v.1, v.2));
    // A whole New Testament has almost 8000 verses.
    if found.verses.len() < 7000 {
        return Err(if found.verses.is_empty() {
            "No se reconoce el formato de este archivo".into()
        } else {
            format!(
                "Solo se leyeron {} versículos y hacen falta 7000. No se importó",
                found.verses.len()
            )
        });
    }
    let stem = file.rsplit_once('.').map_or(file, |v| v.0).trim();
    let name = if found.name.trim().is_empty() {
        stem
    } else {
        found.name.trim()
    };
    let short = if found.short.trim().is_empty() {
        initials(stem)
    } else {
        found.short.trim().to_owned()
    };
    let mut text = String::new();
    for (b, c, n, verse) in &found.verses {
        text += &format!("{} {c}:{n} {verse}\n", CODES[*b]);
    }
    Ok(Imported {
        name: name.chars().take(60).collect(),
        short: short.chars().take(12).collect(),
        language: language(&text),
        text,
        verses: found.verses.len(),
    })
}
fn number(s: &str) -> Option<u16> {
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    s[..end].parse().ok()
}
/// «GEN 1:1 texto», «Juan 3:16 texto» or the same with tabs.
fn lines(text: &str) -> Found {
    let names = Bible::names();
    let mut found = Found::default();
    for line in text.lines() {
        let line = line.replace('\t', " ");
        let Some(colon) = line.find(':') else {
            continue;
        };
        let (left, right) = (line[..colon].trim(), &line[colon + 1..]);
        let Some((name, chapter)) = left.rsplit_once(' ') else {
            continue;
        };
        let end = right
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(right.len());
        let code = book(name).or_else(|| {
            let name = normalize(name).replace(' ', "");
            names.iter().position(|b| b.aliases.contains(&name))
        });
        found.add(
            code,
            chapter.parse().ok(),
            right[..end].parse().ok(),
            &right[end..],
        );
    }
    found
}
/// The two layouts that free Bible projects share: books with numbered chapters and verses,
/// or 66 books in order with plain lists of verses.
fn json(text: &str) -> Result<Found, String> {
    use serde_json::Value;
    let doc: Value =
        serde_json::from_str(text).map_err(|_| "El archivo JSON está incompleto o dañado")?;
    let field = |key: &str| doc[key].as_str().unwrap_or_default().to_owned();
    let name = field("name");
    let mut found = Found {
        name: if name.is_empty() {
            field("translation")
        } else {
            name
        },
        short: field("abbreviation"),
        ..Default::default()
    };
    let Some(books) = doc.as_array().or(doc["books"].as_array()) else {
        return Err(format!("Falta la lista «books» en el JSON. {HELP}"));
    };
    let names = Bible::names();
    let count = |v: &Value| v.as_u64().and_then(|n| u16::try_from(n).ok());
    for (i, b) in books.iter().enumerate() {
        let name = b["name"]
            .as_str()
            .or(b["abbrev"].as_str())
            .unwrap_or_default();
        let plain = normalize(name).replace(' ', "");
        // Complete Bibles come in order. Otherwise only a known name says which book it is.
        let code = if books.len() == 66 {
            Some(i)
        } else {
            book(name).or_else(|| names.iter().position(|n| n.aliases.contains(&plain)))
        };
        for (c, chapter) in b["chapters"].as_array().into_iter().flatten().enumerate() {
            let place = count(&chapter["chapter"]).or(Some(c as u16 + 1));
            let verses = chapter.as_array().or(chapter["verses"].as_array());
            for (n, v) in verses.into_iter().flatten().enumerate() {
                match v.as_str() {
                    Some(text) => found.add(code, place, Some(n as u16 + 1), text),
                    None => {
                        let text = v["text"].as_str().unwrap_or_default();
                        found.add(code, place, count(&v["verse"]), text)
                    }
                }
            }
        }
    }
    if found.verses.is_empty() {
        return Err(format!("No hay versículos donde Adora los espera. {HELP}"));
    }
    Ok(found)
}
/// Zefania, OpenSong, OSIS and USFX.
fn xml(text: &str) -> Result<Found, String> {
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let doc = roxmltree::Document::parse_with_options(text, options)
        .map_err(|_| "El archivo XML está incompleto o dañado".to_owned())?;
    let mut found = Found::default();
    let root = doc.root_element();
    let kind = root.tag_name().name().to_lowercase();
    let first = |tag: &str| {
        doc.descendants()
            .find(|n| n.tag_name().name() == tag)
            .and_then(|n| n.text())
            .unwrap_or_default()
            .to_owned()
    };
    // Notes are inside the verse in most formats.
    let words = |node: roxmltree::Node| {
        node.descendants()
            .filter(|n| n.is_text() && !n.ancestors().take_while(|a| *a != node).any(skipped))
            .filter_map(|n| n.text())
            .collect::<String>()
    };
    match kind.as_str() {
        "xmlbible" => {
            found.name = root
                .attribute("biblename")
                .map_or_else(|| first("title"), Into::into);
            found.short = first("identifier");
            for v in doc.descendants().filter(|n| n.has_tag_name("VERS")) {
                let up = |tag: &str, key: &str| {
                    v.ancestors()
                        .find(|a| a.has_tag_name(tag))?
                        .attribute(key)
                        .and_then(number)
                };
                found.add(
                    up("BIBLEBOOK", "bnumber").and_then(|n| (n as usize).checked_sub(1)),
                    up("CHAPTER", "cnumber"),
                    v.attribute("vnumber").and_then(number),
                    &words(v),
                );
            }
        }
        "bible" => {
            found.name = root
                .attribute("name")
                .or(root.attribute("n"))
                .unwrap_or_default()
                .into();
            let names = Bible::names();
            for (i, b) in root.children().filter(|n| n.has_tag_name("b")).enumerate() {
                let name = b.attribute("n").unwrap_or_default();
                let plain = normalize(name).replace(' ', "");
                // Without a known name, only a complete Bible says which book this is.
                let code = book(name)
                    .or_else(|| names.iter().position(|n| n.aliases.contains(&plain)))
                    .or(
                        (root.children().filter(|n| n.has_tag_name("b")).count() == 66)
                            .then_some(i),
                    );
                for c in b.children().filter(|n| n.has_tag_name("c")) {
                    for v in c.children().filter(|n| n.has_tag_name("v")) {
                        found.add(
                            code,
                            c.attribute("n").and_then(number),
                            v.attribute("n").and_then(number),
                            &words(v),
                        );
                    }
                }
            }
        }
        // Both can mark only where a verse starts, so the text is read in order.
        "osis" | "usfx" => {
            found.name = first("title");
            let osis = kind == "osis";
            let mut place: (Option<usize>, Option<u16>, Option<u16>) = Default::default();
            let mut open = false;
            let mut verse = String::new();
            for n in doc.descendants() {
                if n.is_text() {
                    if open && !n.ancestors().any(skipped) {
                        verse.push_str(n.text().unwrap_or_default());
                    }
                    continue;
                }
                let tag = n.tag_name().name();
                let starts = match (osis, tag) {
                    (true, "verse") => n.attribute("osisID").is_some(),
                    (false, "v") => true,
                    _ => false,
                };
                let ends = starts
                    || (osis && tag == "verse" && n.attribute("eID").is_some())
                    || matches!(tag, "ve" | "book" | "chapter" | "c")
                    || n.attribute("type") == Some("book");
                if ends && open {
                    found.add(place.0, place.1, place.2, &std::mem::take(&mut verse));
                    open = false;
                }
                if osis && starts {
                    let id = n.attribute("osisID").unwrap_or_default();
                    let mut id = id.split_whitespace().next().unwrap_or_default().split('.');
                    place = (
                        id.next().and_then(book),
                        id.next().and_then(number),
                        id.next().and_then(number),
                    );
                    open = true;
                } else if !osis {
                    match tag {
                        "book" => place = (n.attribute("id").and_then(book), None, None),
                        "c" => place.1 = n.attribute("id").and_then(number),
                        "v" => {
                            place.2 = n.attribute("id").and_then(number);
                            open = true;
                        }
                        _ => {}
                    }
                }
            }
            if open {
                found.add(place.0, place.1, place.2, &verse);
            }
        }
        _ => {}
    }
    Ok(found)
}
fn skipped(n: roxmltree::Node) -> bool {
    matches!(
        n.tag_name().name(),
        "note"
            | "NOTE"
            | "f"
            | "x"
            | "title"
            | "CAPTION"
            | "REMARK"
            | "XREF"
            | "header"
            | "s"
            | "h"
            | "toc"
            | "id"
            | "d"
            | "reference"
    )
}
/// MyBible and MySword modules. Encrypted ones are not opened.
fn database(bytes: &[u8]) -> Result<Found, String> {
    use rusqlite::Connection;
    let fail =
        |_| "No se pudo leer este módulo. Puede estar protegido o ser de otro programa".to_owned();
    let mut db = Connection::open_in_memory().map_err(fail)?;
    db.deserialize_read_exact("main", bytes, bytes.len(), true)
        .map_err(fail)?;
    let has = |table: &str| {
        db.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE lower(name)=?)",
            [table],
            |r| r.get::<_, bool>(0),
        )
        .unwrap_or(false)
    };
    let mut found = Found::default();
    let mybible = has("verses");
    let sql = if mybible {
        "SELECT book_number,chapter,verse,text FROM verses"
    } else if has("bible") {
        "SELECT Book,Chapter,Verse,Scripture FROM Bible"
    } else {
        return Err(fail(rusqlite::Error::InvalidQuery));
    };
    if mybible {
        found.name = db
            .query_row("SELECT value FROM info WHERE name='description'", [], |r| {
                r.get(0)
            })
            .unwrap_or_default();
    } else {
        let _ = db.query_row("SELECT Description,Abbreviation FROM Details", [], |r| {
            found.name = r.get(0)?;
            found.short = r.get(1)?;
            Ok(())
        });
    }
    let mut statement = db.prepare(sql).map_err(fail)?;
    let mut rows = statement.query([]).map_err(fail)?;
    while let Some(row) = rows.next().map_err(fail)? {
        let n: i64 = row.get(0).map_err(fail)?;
        let text: String = row.get(3).map_err(fail)?;
        found.add(
            if mybible {
                mybible_book(n)
            } else {
                usize::try_from(n - 1).ok()
            },
            row.get(1).ok(),
            row.get(2).ok(),
            &text,
        );
    }
    drop(rows);
    drop(statement);
    Ok(found)
}
/// MyBible leaves gaps for books that are not among the 66.
fn mybible_book(n: i64) -> Option<usize> {
    const OLD: [i64; 39] = [
        10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120, 130, 140, 150, 160, 190, 220, 230, 240,
        250, 260, 290, 300, 310, 330, 340, 350, 360, 370, 380, 390, 400, 410, 420, 430, 440, 450,
        460,
    ];
    OLD.iter().position(|v| *v == n).or_else(|| {
        (470..=730).contains(&n).then_some(())?;
        (n % 10 == 0).then_some(39 + (n as usize - 470) / 10)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn verse(b: &Bible, q: &str) -> String {
        b.verses[b.search(q)[0]].text.to_string()
    }
    /// As they came from ebible.org. Only the tests carry them.
    fn sample(v: &Free) -> Vec<u8> {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/bibles");
        std::fs::read(format!("{dir}/{}.txt.gz", v.id)).unwrap()
    }
    #[test]
    fn free_versions_share_the_references() {
        let base = Bible::load();
        for v in FREE {
            let b = v.open(&sample(v)).unwrap();
            assert_eq!(b.verses.len(), base.verses.len(), "{}", v.id);
            for (i, n) in [
                ("Juan 3:16", 40),
                ("Salmos 23:1", 20),
                ("Ap 22:21", 20),
                ("Ro 16:27", 20),
            ] {
                assert!(verse(&b, i).len() > n, "{} {i}", v.id);
            }
            let empty = b.verses.iter().filter(|v| v.text.is_empty()).count();
            assert!(
                empty < if v.id == "spaonbv" { 2100 } else { 60 },
                "{} {empty}",
                v.id
            );
            for v in b.verses.iter().filter(|v| !v.text.is_empty()) {
                assert!(crate::bible::pages(&v.text).iter().all(|p| !p.is_empty()));
            }
        }
    }
    #[test]
    fn the_template_is_what_lumina_reads() {
        let found = json(TEMPLATE).unwrap();
        assert_eq!(found.short, "SIGLA");
        let places: Vec<_> = found.verses.iter().map(|v| (v.0, v.1, v.2)).collect();
        assert_eq!(places, [(0, 1, 1), (0, 1, 2), (42, 3, 16)]);
        assert!(json("{}").err().unwrap().contains("books"));
        assert!(json("{\"books\":[{\"name\":\"Juan\"}]}").is_err());
        assert!(
            import(TEMPLATE.as_bytes(), "a.json")
                .unwrap_err()
                .contains("3 versículos")
        );
    }
    #[test]
    fn abbreviation_from_the_file_name() {
        for (file, short) in [
            ("abc.converted", "ABC"),
            ("rvg", "RVG"),
            ("Biblia Libre", "Biblia Libre"),
        ] {
            assert_eq!(initials(file), short);
        }
    }
    #[test]
    fn languages_are_told_apart() {
        for v in FREE {
            let expected = v.credit.split(" · ").next().unwrap();
            assert_eq!(language(&unpack(&sample(v)).unwrap()), expected, "{}", v.id);
        }
        assert_eq!(language(include_str!("../assets/rv1909.txt")), "Español");
        assert_eq!(
            language("Am Anfang schuf Gott Himmel und Erde"),
            "Otros idiomas"
        );
    }
    /// The same Bible in every format must come back identical.
    #[test]
    fn imports_every_format() {
        let base = Bible::load();
        let list: Vec<_> = base.verses.iter().filter(|v| !v.text.is_empty()).collect();
        let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;");
        let mut plain = String::new();
        let mut zef = String::from(
            "<?xml version=\"1.0\"?><XMLBIBLE biblename=\"Prueba\"><INFORMATION><identifier>PRB</identifier></INFORMATION>",
        );
        let mut song = String::from("<bible>");
        let mut osis = String::from(
            "<osis xmlns=\"http://www.bibletechnologies.net/2003/OSIS/namespace\"><osisText>",
        );
        let mut usfx = String::from("<usfx>");
        let mut last = (99, 0);
        for v in &list {
            let (b, c, n, t) = (v.book, v.chapter, v.number, esc(&v.text));
            plain += &format!("{} {c}:{n}\t{}\n", base.books[b].name, v.text);
            if last != (b, c) {
                if last.1 != 0 {
                    zef += "</CHAPTER>";
                    song += "</c>";
                }
                if last.0 != b {
                    if last.1 != 0 {
                        zef += "</BIBLEBOOK>";
                        song += "</b>";
                        usfx += "</book>";
                    }
                    zef += &format!("<BIBLEBOOK bnumber=\"{}\">", b + 1);
                    song += &format!("<b n=\"{}\">", base.books[b].name);
                    usfx += &format!("<book id=\"{}\"><h>Titulo</h>", CODES[b]);
                }
                zef += &format!("<CHAPTER cnumber=\"{c}\">");
                song += &format!("<c n=\"{c}\">");
                usfx += &format!("<c id=\"{c}\"/>");
                last = (b, c);
            }
            zef += &format!("<VERS vnumber=\"{n}\">{t}<NOTE>nota</NOTE></VERS>");
            song += &format!("<v n=\"{n}\">{t}</v>");
            usfx += &format!("<v id=\"{n}\"/>{t}<f>nota</f><ve/>");
            osis += &format!(
                "<verse osisID=\"{0}.{c}.{n}\" sID=\"x\"/>{t}<note>nota</note><verse eID=\"x\"/>",
                CODES[b]
            );
        }
        zef += "</CHAPTER></BIBLEBOOK></XMLBIBLE>";
        song += "</c></b></bible>";
        usfx += "</book></usfx>";
        osis += "</osisText></osis>";
        let mut numbered: Vec<serde_json::Value> = vec![];
        let mut listed: Vec<Vec<Vec<&str>>> = vec![];
        for v in &base.verses {
            if listed.len() == v.book {
                listed.push(vec![]);
                numbered.push(serde_json::json!({"name": "Book", "chapters": []}));
            }
            let chapters = numbered[v.book]["chapters"].as_array_mut().unwrap();
            if chapters.len() < v.chapter as usize {
                chapters.push(serde_json::json!({"chapter": v.chapter, "verses": []}));
                listed[v.book].push(vec![]);
            }
            let verses = chapters.last_mut().unwrap()["verses"]
                .as_array_mut()
                .unwrap();
            verses.push(serde_json::json!({"verse": v.number, "text": &*v.text}));
            listed[v.book].last_mut().unwrap().push(&v.text);
        }
        let numbered = serde_json::json!({"translation": "Prueba", "books": numbered}).to_string();
        let listed: Vec<_> = listed
            .iter()
            .map(|c| serde_json::json!({"abbrev": "x", "chapters": c}))
            .collect();
        let listed = serde_json::to_string(&listed).unwrap();
        let db = rusqlite::Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE info(name,value); INSERT INTO info VALUES('description','Prueba'); CREATE TABLE verses(book_number INTEGER,chapter INTEGER,verse INTEGER,text TEXT); BEGIN;").unwrap();
        {
            let mut add = db.prepare("INSERT INTO verses VALUES(?,?,?,?)").unwrap();
            for v in &list {
                let code = (10..=730)
                    .find(|n| mybible_book(*n) == Some(v.book))
                    .unwrap();
                let text = format!("<pb/>{}<S>123</S><f>[1]</f>", v.text);
                add.execute(rusqlite::params![code, v.chapter, v.number, text])
                    .unwrap();
            }
        }
        db.execute_batch("COMMIT").unwrap();
        let module = db.serialize("main").unwrap().to_vec();
        for (kind, bytes) in [
            ("txt", plain.as_bytes()),
            ("zefania", zef.as_bytes()),
            ("opensong", song.as_bytes()),
            ("osis", osis.as_bytes()),
            ("usfx", usfx.as_bytes()),
            ("mybible", &module),
            ("json", numbered.as_bytes()),
            ("json en listas", listed.as_bytes()),
        ] {
            let got = import(bytes, "RVX.xml").unwrap_or_else(|e| panic!("{kind}: {e}"));
            assert_eq!(got.verses, list.len(), "{kind}");
            let b = Bible::with(&unpack(&pack(&got.text)).unwrap(), true);
            for (x, y) in b.verses.iter().zip(&base.verses) {
                assert!(
                    x.text.split_whitespace().eq(y.text.split_whitespace()),
                    "{kind}: {}",
                    y.text
                );
            }
        }
        assert_eq!(import(zef.as_bytes(), "a.xml").unwrap().short, "PRB");
        assert!(import(b"PK\x03\x04", "a.zip").is_err());
        assert!(import(b"Juan 3:16 Hola", "a.txt").is_err());
        assert!(import(&module[..5000], "a.SQLite3").is_err());
        assert_eq!(
            clean("<TS1>Titulo<Ts>Hola <WG12>mundo<RF>n<Rf>."),
            "Hola mundo."
        );
    }
}

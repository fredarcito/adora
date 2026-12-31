use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, path::Path};

/// Family chosen by the operator. Empty means the typeface of the app.
/// Names are kept once, so a style can still be copied.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Typeface(&'static str);
impl Typeface {
    pub fn new(name: &str) -> Self {
        static NAMES: std::sync::Mutex<std::collections::BTreeSet<&'static str>> =
            std::sync::Mutex::new(std::collections::BTreeSet::new());
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 100 || name.chars().any(char::is_control) {
            return Self("");
        }
        let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(known) = names.get(name) {
            return Self(known);
        }
        let kept: &'static str = Box::leak(name.to_owned().into_boxed_str());
        names.insert(kept);
        Self(kept)
    }
    pub const EMPTY: Self = Self("");
    pub fn name(self) -> &'static str {
        self.0
    }
}
impl Serialize for Typeface {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.0)
    }
}
impl<'de> Deserialize<'de> for Typeface {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d).map(|v| Self::new(&v))
    }
}
/// Bible reference, drawn apart from the verse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cite {
    /// Percent of the verse size.
    pub size: u8,
    /// Space between both, in percent of the verse size.
    pub gap: u16,
    pub align: i8,
    pub above: bool,
}
impl Default for Cite {
    fn default() -> Self {
        Self {
            size: 60,
            gap: 60,
            align: 0,
            above: false,
        }
    }
}
/// `Style::align` for lines that fill the whole width.
pub const JUSTIFIED: i8 = 2;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub font: Typeface,
    pub italic: bool,
    /// Line height, in percent of the text size.
    pub spacing: u16,
    pub size: u16,
    pub color: u32,
    pub bold: bool,
    pub serif: bool,
    pub align: i8,
    pub vertical: u8,
    pub shadow: bool,
    /// Border around the letters, in percent of the text size. Zero is none.
    pub outline: u8,
    pub outline_color: u32,
    pub background: Option<u32>,
    /// When set, the text holds a reference separated by an empty line.
    pub cite: Option<Cite>,
}
impl Style {
    /// The main text and, apart, its reference.
    pub fn split<'a>(&self, text: &'a str) -> (&'a str, Option<(&'a str, Cite)>) {
        let parts = self.cite.and_then(|cite| {
            if cite.above {
                text.split_once("\n\n")
                    .map(|(tag, verse)| (verse, tag, cite))
            } else {
                text.rsplit_once("\n\n")
                    .map(|(verse, tag)| (verse, tag, cite))
            }
        });
        match parts {
            Some((verse, tag, cite)) => (verse, Some((tag, cite))),
            None => (text, None),
        }
    }
    /// Height of a text of so many lines with its reference in one line.
    pub fn height(&self, lines: f32, size: f32, cite: Option<Cite>) -> f32 {
        let extra = cite.map_or(0., |c| {
            c.gap as f32 / 100. + c.size as f32 / 100. * self.leading()
        });
        size * (lines * self.leading() + extra)
    }
    pub fn leading(&self) -> f32 {
        self.spacing.clamp(80, 200) as f32 / 100.
    }
    /// Where to repeat the letters behind the text so that they show a border.
    pub fn ring(&self, size: f32, steps: usize) -> Vec<(f32, f32)> {
        if self.outline == 0 {
            return vec![];
        }
        let reach = size * self.outline.min(12) as f32 / 100.;
        (0..steps)
            .map(|i| {
                let (y, x) = (std::f32::consts::TAU * i as f32 / steps as f32).sin_cos();
                (x * reach, y * reach)
            })
            .collect()
    }
}
impl Default for Style {
    fn default() -> Self {
        Self {
            font: Typeface::default(),
            italic: false,
            spacing: 125,
            size: 84,
            color: 0xffffff,
            bold: true,
            serif: false,
            align: 0,
            vertical: 50,
            shadow: false,
            outline: 0,
            outline_color: 0,
            background: None,
            cite: None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Content {
    Text(String),
    Image(String),
    Rectangle,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub content: Content,
    pub x: u8,
    pub y: u8,
    pub width: u8,
    pub height: u8,
    pub opacity: u8,
    pub color: u32,
    pub locked: bool,
}
impl Layer {
    pub fn rect(&self) -> [f32; 4] {
        let w = self.width.clamp(1, 100);
        let h = self.height.clamp(1, 100);
        [self.x.min(100 - w), self.y.min(100 - h), w, h].map(|v| v as f32 / 100.)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slide {
    #[serde(default)]
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub style: Style,
    pub label: String,
    pub text: String,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct SongInfo {
    pub folder: String,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub presentation: bool,
    pub used: u64,
    pub uses: u64,
}
#[derive(Clone, Debug)]
pub struct Song {
    pub info: SongInfo,
    pub id: i64,
    pub title: String,
    pub artist: String,
    pub original: String,
    pub slides: Vec<Slide>,
}

impl Song {
    pub fn matches(&self, query: &str) -> bool {
        if query.trim().is_empty() {
            return true;
        }
        let mut text = format!(
            "{} {} {} {}",
            self.title,
            self.artist,
            self.info.folder,
            self.info.tags.join(" ")
        );
        for part in std::iter::once(&self.original).chain(self.slides.iter().map(|v| &v.text)) {
            text.push(' ');
            text.push_str(part);
        }
        crate::catalog::contains_words(&text, query)
    }
}

pub(crate) fn heading(line: &str) -> Option<String> {
    let label = line
        .strip_prefix('[')
        .and_then(|v| v.strip_suffix(']'))
        .unwrap_or(line.trim_end_matches(':'))
        .trim();
    let lower = label.to_lowercase();
    let stem = lower.trim_end_matches(|c: char| c.is_ascii_digit() || c.is_whitespace());
    matches!(
        stem,
        "intro"
            | "estrofa"
            | "verso"
            | "verse"
            | "coro"
            | "chorus"
            | "precoro"
            | "pre-coro"
            | "pre coro"
            | "pre-chorus"
            | "prechorus"
            | "pre chorus"
            | "introducción"
            | "introduccion"
            | "outro"
            | "interludio"
            | "estribillo"
            | "puente"
            | "bridge"
            | "instrumental"
            | "final"
    )
    .then(|| label.to_owned())
}

pub fn sections(lyrics: &str) -> Vec<Slide> {
    let mut out = Vec::new();
    let mut label = String::new();
    let mut lines = Vec::new();
    for line in lyrics.lines().map(str::trim).chain([""]) {
        let header = heading(line);
        if line.is_empty() || header.is_some() {
            if !lines.is_empty() {
                out.push(Slide {
                    layers: vec![],
                    style: Default::default(),
                    label: std::mem::take(&mut label),
                    text: lines.join("\n"),
                });
                lines.clear();
            }
            if let Some(h) = header {
                label = h
            }
        } else {
            lines.push(line)
        }
    }
    // Index explicit labels before inferring unnamed sections, even when
    // the first occurrence precedes the labeled one.
    let mut occurrences = std::collections::HashMap::new();
    for slide in &out {
        let (count, label) = occurrences.entry(slide.text.clone()).or_insert((0, None));
        *count += 1;
        if label.is_none() && !slide.label.is_empty() {
            *label = Some(slide.label.clone());
        }
    }
    let mut verse = 0;
    for slide in &mut out {
        if !slide.label.is_empty() {
            continue;
        }
        let (count, label) = &occurrences[&slide.text];
        slide.label = if let Some(label) = label {
            label.clone()
        } else if *count > 1 {
            "Coro".into()
        } else {
            verse += 1;
            format!("Verso {verse}")
        };
    }
    out
}
pub fn apply_repetitions(slides: &mut Vec<Slide>, repeat: bool) {
    if !repeat {
        let mut seen = HashSet::new();
        slides.retain(|s| seen.insert(s.text.clone()));
    }
}
pub fn split_slide(slides: &mut Vec<Slide>, idx: usize) {
    let Some(s) = slides.get(idx) else { return };
    let mid = s.text.chars().count() / 2;
    let boundary = |ch: fn(char) -> bool| {
        s.text
            .char_indices()
            .enumerate()
            .filter(|(_, (_, c))| ch(*c))
            .min_by_key(|(n, _)| n.abs_diff(mid))
            .map(|(_, (i, _))| i)
    };
    if let Some(i) = boundary(|c| c == '\n').or_else(|| boundary(char::is_whitespace)) {
        let (a, b) = s.text.split_at(i);
        let next = Slide {
            layers: s.layers.clone(),
            style: s.style,
            label: s.label.clone(),
            text: b.trim().to_owned(),
        };
        slides[idx].text = a.trim().to_owned();
        slides.insert(idx + 1, next);
    }
}

pub struct Library(Connection);
impl Library {
    pub fn open(path: &Path) -> Result<Self, String> {
        let db = Connection::open(path).map_err(|e| e.to_string())?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS workspace_settings(name TEXT PRIMARY KEY,value TEXT NOT NULL);").map_err(|e|e.to_string())?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS songs(id INTEGER PRIMARY KEY, title TEXT NOT NULL, artist TEXT NOT NULL, original TEXT NOT NULL, slides TEXT NOT NULL);").map_err(|e|e.to_string())?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS rv1909_bookmarks(pinned INTEGER NOT NULL,verse INTEGER NOT NULL,PRIMARY KEY(pinned,verse));").map_err(|e|e.to_string())?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS bible_downloads(id TEXT PRIMARY KEY,body BLOB NOT NULL);CREATE TABLE IF NOT EXISTS bibles(id INTEGER PRIMARY KEY,name TEXT NOT NULL,short TEXT NOT NULL,body BLOB NOT NULL,language TEXT NOT NULL DEFAULT '');").map_err(|e|e.to_string())?;
        if db.prepare("SELECT language FROM bibles").is_err() {
            db.execute_batch("ALTER TABLE bibles ADD COLUMN language TEXT NOT NULL DEFAULT '';")
                .map_err(|e| e.to_string())?;
        }
        let has_info: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('songs') WHERE name='info')",
                [],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if !has_info {
            db.execute_batch("ALTER TABLE songs ADD COLUMN info TEXT NOT NULL DEFAULT '{}';")
                .map_err(|e| e.to_string())?;
        }
        Ok(Self(db))
    }
    pub fn save_info(&self, id: i64, info: &SongInfo) -> Result<(), String> {
        let value = serde_json::to_string(info).map_err(|e| e.to_string())?;
        match self
            .0
            .execute("UPDATE songs SET info=? WHERE id=?", params![value, id])
        {
            Ok(1) => Ok(()),
            Ok(_) => Err("El elemento ya no está en la biblioteca.".into()),
            Err(e) => Err(e.to_string()),
        }
    }
    pub fn save(&self, s: &Song) -> Result<i64, String> {
        if s.title.trim().is_empty()
            || s.slides.is_empty()
            || s.slides
                .iter()
                .any(|v| v.text.trim().is_empty() && (!s.info.presentation || v.layers.is_empty()))
        {
            return Err("Escribe un título y completa las diapositivas.".into());
        }
        let slides = serde_json::to_string(&s.slides).map_err(|e| e.to_string())?;
        let info = serde_json::to_string(&s.info).map_err(|e| e.to_string())?;
        if s.id == 0 {
            self.0
                .execute(
                    "INSERT INTO songs(title,artist,original,slides,info) VALUES (?,?,?,?,?)",
                    params![s.title, s.artist, s.original, slides, info],
                )
                .map_err(|e| e.to_string())?;
            Ok(self.0.last_insert_rowid())
        } else {
            let n = self
                .0
                .execute(
                    "UPDATE songs SET title=?,artist=?,original=?,slides=?,info=? WHERE id=?",
                    params![s.title, s.artist, s.original, slides, info, s.id],
                )
                .map_err(|e| e.to_string())?;
            if n == 0 {
                return Err("El canto ya no está disponible.".into());
            }
            Ok(s.id)
        }
    }
    pub fn remove_song(&self, id: i64) -> Result<(), String> {
        self.0
            .execute("DELETE FROM songs WHERE id=?", [id])
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    pub fn all(&self) -> Result<Vec<Song>, String> {
        let mut query = self
            .0
            .prepare("SELECT id,title,artist,original,slides,info FROM songs ORDER BY id DESC")
            .map_err(|e| e.to_string())?;
        let rows = query
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        rows.map(|r| {
            let (id, title, artist, original, slides, info) = r.map_err(|e| e.to_string())?;
            Ok(Song {
                info: serde_json::from_str(&info).map_err(|e| e.to_string())?,
                id,
                title,
                artist,
                original,
                slides: serde_json::from_str(&slides).map_err(|e| e.to_string())?,
            })
        })
        .collect()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn later_label_applies_to_first_occurrence() {
        let slides = sections("Texto A\n\nTexto B\n\n[Puente]\nTexto A");
        assert_eq!(slides[0].label, "Puente");
        assert_eq!(slides[1].label, "Verso 1");
    }
    #[test]
    fn repeated() {
        let mut slides =
            sections("[Verso 1]\r\nHola\r\nCoro:\n\nCantamos\n\n[Verso 2]\nAdiós\n\nCantamos");
        assert_eq!(slides.len(), 4);
        assert_eq!(slides[3].label, "Coro");
        apply_repetitions(&mut slides, false);
        assert_eq!(slides.len(), 3);
    }
    #[test]
    fn divide() {
        let mut s = sections("Árbol\nÁguila\nQué paz\nCielo");
        split_slide(&mut s, 0);
        assert_eq!(s[0].text, "Árbol\nÁguila");
        assert_eq!(s[1].text, "Qué paz\nCielo");
    }
    #[test]
    fn persistence() {
        let db = Library::open(Path::new(":memory:")).unwrap();
        let mut song = Song {
            info: Default::default(),
            id: 0,
            title: "Prueba".into(),
            artist: String::new(),
            original: "Hola".into(),
            slides: sections("Hola"),
        };
        song.id = db.save(&song).unwrap();
        song.title = "Cambio".into();
        db.save(&song).unwrap();
        let rows = db.all().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].title, "Cambio");
        assert_eq!(rows[0].slides, song.slides);
    }
}

/// Update identical linked instances in reverse order so that inserting
/// a new slide doesn't invalidate the remaining positions.
pub fn edit_group(
    slides: &mut Vec<Slide>,
    idx: usize,
    linked: bool,
    edit: impl Fn(&mut Vec<Slide>, usize),
) -> usize {
    let original = slides[idx].clone();
    let mut selected = idx;
    for i in (0..slides.len()).rev() {
        if i == idx || (linked && slides[i] == original) {
            let before = slides.len();
            edit(slides, i);
            if i < idx {
                selected += slides.len() - before
            }
        }
    }
    selected
}

#[test]
fn split_linked() {
    let mut slides = sections("[Coro]\nHoy\nAquí\n\n[Verso]\nOtro\n\n[Coro]\nHoy\nAquí");
    let i = edit_group(&mut slides, 2, true, split_slide);
    assert_eq!(i, 3);
    assert_eq!(slides[0], slides[3]);
    assert_eq!(slides[1], slides[4]);
    assert_eq!(slides.len(), 5);
}

impl Library {
    /// Bibles that the church imported: id, name, abbreviation and language.
    pub fn bibles(&self) -> rusqlite::Result<Vec<(i64, String, String, String)>> {
        let mut statement = self
            .0
            .prepare("SELECT id,name,short,language FROM bibles ORDER BY name COLLATE NOCASE")?;
        statement
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect()
    }
    pub fn bible(&self, id: i64) -> rusqlite::Result<Vec<u8>> {
        self.0
            .query_row("SELECT body FROM bibles WHERE id=?", [id], |r| r.get(0))
    }
    /// Free versions saved in this computer, by their id.
    pub fn downloads(&self) -> rusqlite::Result<Vec<String>> {
        let mut statement = self.0.prepare("SELECT id FROM bible_downloads")?;
        statement.query_map([], |r| r.get(0))?.collect()
    }
    pub fn download(&self, id: &str) -> rusqlite::Result<Vec<u8>> {
        self.0
            .query_row("SELECT body FROM bible_downloads WHERE id=?", [id], |r| {
                r.get(0)
            })
    }
    pub fn add_download(&self, id: &str, body: &[u8]) -> rusqlite::Result<()> {
        self.0.execute(
            "INSERT OR REPLACE INTO bible_downloads(id,body) VALUES(?,?)",
            params![id, body],
        )?;
        Ok(())
    }
    pub fn remove_download(&self, id: &str) -> rusqlite::Result<()> {
        self.0
            .execute("DELETE FROM bible_downloads WHERE id=?", [id])?;
        Ok(())
    }
    pub fn rename_bible(&self, id: i64, name: &str, short: &str) -> rusqlite::Result<()> {
        self.0.execute(
            "UPDATE bibles SET name=?,short=? WHERE id=?",
            params![name, short, id],
        )?;
        Ok(())
    }
    pub fn remove_bible(&self, id: i64) -> rusqlite::Result<()> {
        self.0.execute("DELETE FROM bibles WHERE id=?", [id])?;
        Ok(())
    }
    /// The same name replaces the text and keeps its place.
    pub fn add_bible(
        &self,
        name: &str,
        short: &str,
        language: &str,
        body: &[u8],
    ) -> rusqlite::Result<i64> {
        let old = self.bibles()?.into_iter().find(|b| b.1 == name);
        if let Some((id, ..)) = old {
            self.0.execute(
                "UPDATE bibles SET short=?,language=?,body=? WHERE id=?",
                params![short, language, body, id],
            )?;
            return Ok(id);
        }
        self.0.execute(
            "INSERT INTO bibles(name,short,language,body) VALUES(?,?,?,?)",
            params![name, short, language, body],
        )?;
        Ok(self.0.last_insert_rowid())
    }
    pub fn bookmarks(&self, pinned: bool) -> rusqlite::Result<Vec<usize>> {
        let mut statement = self
            .0
            .prepare("SELECT verse FROM rv1909_bookmarks WHERE pinned=? ORDER BY rowid DESC")?;
        statement.query_map([pinned], |row| row.get(0))?.collect()
    }
    pub fn set_bookmark(&self, pinned: bool, verse: usize, enabled: bool) -> rusqlite::Result<()> {
        self.0.execute(
            if enabled {
                "INSERT OR IGNORE INTO rv1909_bookmarks(pinned,verse) VALUES(?,?)"
            } else {
                "DELETE FROM rv1909_bookmarks WHERE pinned=? AND verse=?"
            },
            params![pinned, verse],
        )?;
        Ok(())
    }
}
#[test]
fn independent_marks() {
    let db = Library::open(Path::new(":memory:")).unwrap();
    db.set_bookmark(true, 5, true).unwrap();
    db.set_bookmark(false, 5, true).unwrap();
    db.set_bookmark(false, 5, false).unwrap();
    assert!(db.bookmarks(false).unwrap().is_empty());
    assert_eq!(db.bookmarks(true).unwrap(), vec![5]);
}

impl Library {
    pub fn setting<T: serde::de::DeserializeOwned>(&self, key: &str) -> Result<Option<T>, String> {
        use rusqlite::OptionalExtension;
        let raw: Option<String> = self
            .0
            .query_row(
                "SELECT value FROM workspace_settings WHERE name=?",
                [key],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        raw.map(|json| serde_json::from_str(&json).map_err(|e| e.to_string()))
            .transpose()
    }
    pub fn store<T: Serialize>(&self, key: &str, value: &T) -> Result<(), String> {
        let raw = serde_json::to_string(value).map_err(|e| e.to_string())?;
        self.0
            .execute(
                "INSERT OR REPLACE INTO workspace_settings(name,value) VALUES(?,?)",
                params![key, raw],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

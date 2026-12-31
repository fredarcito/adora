use super::*;
use crate::controls::palette;
use crate::interface::{level, level_field};
use gpui_component::menu::ContextMenuExt;
use gpui_component::{
    color_picker::ColorPickerState,
    input::InputEvent,
    select::{SearchableVec, SelectEvent, SelectItem, SelectState},
};
use lumina::{
    catalog::{Hit, normalized},
    songs::{SongInfo, Style, Typeface},
};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy)]
pub enum Cmd {
    /// Look for the lyrics in the browser.
    Web,
    Layer(usize),
    Images,
    Catalog,
    /// Look online for what was typed in the library.
    Lookup,
    /// Let the AI read a free request, then search the catalog.
    Ask,
    /// Bring the lyrics of the typed title from LRCLIB.
    Bring,
    /// Turn LRCLIB on or off.
    Online(bool),
    OtherLyrics,
    Use(bool, usize),
    UseSong(usize),
    Models,
    Model(usize),
    Cancel,
    Presentation,
    Favorite(usize),
    Filter(usize),
    Folder(usize),
    Case(u8),
    Undo,
    Redo,
    Add,
    Duplicate,
    Join,
    Remove,
    Cut,
    Replace,
    Theme(bool),
    /// Which options the side panel shows.
    About(bool),
    /// Name the section of a slide: slide, position in SECTIONS and number, zero for none.
    Section(usize, u8, u8),
    /// Write any other name for the section.
    Rename(usize),
    Style(Style),
    Update(usize),
    Resume,
    Ignore,
    FitObs,
    Origin(usize),
    NameFolder,
    MoveSong,
    Design(bool),
    Scope(bool),
    Preview,
    Full,
}
#[derive(Serialize, Deserialize)]
pub struct Draft {
    pub id: i64,
    name: String,
    artist: String,
    lyrics: String,
    slides: Vec<Slide>,
    presentation: bool,
    folder: String,
    #[serde(default)]
    tags: String,
    idx: usize,
}
type Snapshot = (Vec<Slide>, usize);
pub struct Studio {
    /// Position of the song list.
    pub scroll: UniformListScrollHandle,
    top: thumbs::Top,
    /// Last search and its songs. Scrolling does not read every lyric again.
    found: std::cell::RefCell<(u64, Vec<usize>)>,
    /// Tab of the first wizard step. Search, paste or import.
    pub origin: usize,
    pub naming: bool,
    pub move_to: Entity<InputState>,
    /// Design controls of the editor instead of the lyrics ones.
    pub design: bool,
    /// Side panel: options of the slide instead of the text.
    pub about: bool,
    /// The editor fills the window. The wizard shows a short review instead.
    pub full: bool,
    pub preview: bool,
    pub area: std::rc::Rc<std::cell::Cell<(f32, f32)>>,
    pub layer: usize,
    pub images: bool,
    pub layer_text: Entity<InputState>,
    pub query: Entity<InputState>,
    /// Slide being dragged and the place where it would fall.
    pub drop: Option<(usize, usize)>,
    pub fonts: Entity<Families>,
    /// Installed families, sorted.
    pub installed: Vec<SharedString>,
    pub ink: Entity<ColorPickerState>,
    pub rim: Entity<ColorPickerState>,
    pub fill: Entity<ColorPickerState>,
    pub folder: Entity<InputState>,
    pub tags: Entity<InputState>,
    pub body: Entity<InputState>,
    pub label: Entity<InputState>,
    pub find: Entity<InputState>,
    pub replace: Entity<InputState>,
    pub catalog: Vec<Hit>,
    pub catalog_error: Option<String>,
    pub results: Vec<Hit>,
    pub searching: bool,
    /// The search in course uses AI.
    pub smart: bool,
    /// Last text sent to the online catalog.
    pub searched: String,
    pub search_error: String,
    /// What the AI understood, for the operator to check.
    pub understood: String,
    search_epoch: u64,
    pub lyrics: Lyrics,
    pub models: Vec<String>,
    pub model: Option<String>,
    pub epoch: u64,
    pub presentation: bool,
    pub filter: usize,
    pub in_folder: Option<String>,
    pub all: bool,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    pub draft: bool,
    pub revision: u64,
    pub ignore: bool,
}
impl Studio {
    pub fn new(
        db: &Library,
        root: &std::path::Path,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Self {
        let catalog = lumina::catalog::catalog(root);
        let catalog_error = catalog.as_ref().err().cloned();
        let query = input("Título, artista, enlace o una descripción", 1, w, cx);
        cx.observe(&query, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(
            &query,
            w,
            |this, _, event: &InputEvent, w, cx| match event {
                InputEvent::PressEnter { .. } => this.act(Action::Studio(Cmd::Catalog), w, cx),
                // Old references must not look like results of the new text.
                InputEvent::Change
                    if this.studio.query.read(cx).value() != this.studio.searched =>
                {
                    let st = &mut this.studio;
                    st.search_epoch += 1;
                    st.searching = false;
                    st.searched.clear();
                    st.search_error.clear();
                    st.understood.clear();
                    st.results.clear();
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();
        let list = SearchableVec::new(vec![Family("".into())]);
        let fonts = cx.new(|cx| SelectState::new(list, None, w, cx).searchable(true));
        cx.subscribe_in(
            &fonts,
            w,
            |this, _, event: &SelectEvent<SearchableVec<Family>>, w, cx| {
                let SelectEvent::Confirm(Some(name)) = event else {
                    return;
                };
                if let Some(slide) = this.slides.get(this.idx) {
                    let style = Style {
                        font: Typeface::new(name),
                        serif: false,
                        ..slide.style
                    };
                    this.act(Action::Studio(Cmd::Style(style)), w, cx);
                }
            },
        )
        .detach();
        // Reading every font takes a moment. The window does not wait for it.
        cx.spawn_in(w, async move |this, cx| {
            let names = cx
                .background_executor()
                .spawn(async { crate::output::families() })
                .await;
            let _ = this.update_in(cx, |this, w, cx| {
                let known: std::collections::HashSet<_> =
                    w.text_system().all_font_names().into_iter().collect();
                let st = &mut this.studio;
                st.installed = names
                    .into_iter()
                    .filter(|n| known.contains(n))
                    .map(SharedString::from)
                    .collect();
                let items: Vec<_> = std::iter::once("".into())
                    .chain(st.installed.iter().cloned())
                    .map(Family)
                    .collect();
                st.fonts.update(cx, |v, cx| {
                    v.set_items(SearchableVec::new(items.clone()), w, cx)
                });
                this.reader
                    .fields
                    .fonts
                    .update(cx, |v, cx| v.set_items(SearchableVec::new(items), w, cx));
                this.sync_look(w, cx);
                this.sync_format(w, cx);
                cx.notify();
            });
        })
        .detach();
        // Showing the color of another slide also reports a change, with nothing to do.
        let restyle = |edit: fn(&mut Style, u32)| {
            move |this: &mut Workspace, color, w: &mut Window, cx: &mut Context<Workspace>| {
                let Some(slide) = this.slides.get(this.idx) else {
                    return;
                };
                let mut style = slide.style;
                edit(&mut style, color);
                if style != slide.style {
                    this.act(Action::Studio(Cmd::Style(style)), w, cx);
                }
            }
        };
        let ink = palette(w, cx, restyle(|s, color| s.color = color));
        let rim = palette(w, cx, restyle(|s, color| s.outline_color = color));
        let fill = palette(w, cx, restyle(|s, color| s.background = Some(color)));
        let body = input("Texto de la diapositiva", 5, w, cx);
        let label = input("Sección", 1, w, cx);
        let folder = input("Carpeta", 1, w, cx);
        let move_to = input("Nombre de la carpeta", 1, w, cx);
        cx.subscribe_in(&move_to, w, |this, _, event: &InputEvent, w, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.act(Action::Studio(Cmd::MoveSong), w, cx)
            }
        })
        .detach();
        let tags = input("Etiquetas separadas por coma", 1, w, cx);
        for field in [&body, &label, &folder, &tags] {
            cx.subscribe(field, |this, _, event: &InputEvent, cx| {
                if this.page != Page::Review || !matches!(event, InputEvent::Change) {
                    return;
                }
                let Some(prev) = this.slides.get(this.idx).cloned() else {
                    return;
                };
                let mut updated = prev.clone();
                updated.text = this.studio.body.read(cx).value().to_string();
                updated.label = this.studio.label.read(cx).value().to_string();
                if updated != prev {
                    this.remember();
                    for (i, s) in this.slides.iter_mut().enumerate() {
                        if i == this.idx || (this.linked && *s == prev) {
                            *s = updated.clone();
                        }
                    }
                    this.studio.ignore = false;
                }
                this.schedule_draft(cx);
                cx.notify();
            })
            .detach();
        }
        Self {
            origin: 1,
            scroll: Default::default(),
            top: Default::default(),
            found: Default::default(),
            naming: false,
            move_to,
            design: false,
            about: false,
            full: false,
            preview: false,
            area: Default::default(),
            layer: 0,
            images: false,
            layer_text: input("Texto de otra capa", 1, w, cx),
            body,
            label,
            folder,
            tags,
            query,
            drop: None,
            fonts,
            installed: vec![],
            ink,
            rim,
            fill,
            find: input("Buscar", 1, w, cx),
            replace: input("Reemplazar", 1, w, cx),
            catalog: catalog.unwrap_or_default(),
            catalog_error,
            results: vec![],
            searching: false,
            smart: false,
            searched: String::new(),
            search_error: String::new(),
            understood: String::new(),
            search_epoch: 0,
            lyrics: Lyrics {
                on: db.setting("online-lyrics").ok().flatten().unwrap_or(false),
                ..Default::default()
            },
            models: vec![],
            model: std::env::var("LUMINA_LOCAL_MODEL").ok().or_else(|| {
                db.setting::<Option<String>>("local-model")
                    .ok()
                    .flatten()
                    .flatten()
            }),
            epoch: 0,
            presentation: false,
            filter: 0,
            in_folder: None,
            all: false,
            undo: vec![],
            redo: vec![],
            draft: db
                .setting::<Option<Draft>>("draft")
                .ok()
                .flatten()
                .flatten()
                .is_some(),
            revision: 0,
            ignore: false,
        }
    }
}
fn obs_overflow(w: &Window, line: &str, size: u16) -> bool {
    let mut face = gpui::font(SANS);
    face.weight = FontWeight::SEMIBOLD;
    let run = TextRun {
        len: line.len(),
        font: face,
        color: rgb(0xffffff).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    w.text_system()
        .shape_line(line.to_owned().into(), px(size as f32), &[run], None)
        .width
        > px(1920. * 0.88)
}

// Split only by operator request. Never split a word or drop an oversized one.
fn obs_pages(text: &str, overflow: impl Fn(&str) -> bool) -> Option<Vec<String>> {
    let mut lines = Vec::new();
    for source in text.lines() {
        let mut line = String::new();
        for word in source.split_whitespace() {
            let previous = line.len();
            if previous != 0 {
                line.push(' ');
            }
            line.push_str(word);
            if overflow(&line) {
                if previous == 0 || overflow(word) {
                    return None;
                }
                line.truncate(previous);
                lines.push(line);
                line = word.to_owned();
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    Some(lines.chunks(2).map(|pair| pair.join("\n")).collect())
}

fn convert(text: &str, mode: u8) -> String {
    match mode {
        0 => text.to_uppercase(),
        1 => text.to_lowercase(),
        _ => {
            let mut start = true;
            let mut out = String::new();
            for c in text.chars() {
                if c.is_alphabetic() {
                    if start {
                        out.extend(c.to_uppercase())
                    } else {
                        out.extend(c.to_lowercase())
                    }
                    start = false;
                } else {
                    if (mode == 3 && c.is_whitespace()) || matches!(c, '.' | '!' | '?' | '\n') {
                        start = true
                    }
                    out.push(c);
                }
            }
            out
        }
    }
}
pub const FOLDERS: [u32; 6] = [0x4aa8f0, 0x35c98a, 0xf0c33c, 0xf0564f, 0xc98af0, 0x4fd0d8];
/// Usual sections of a song. The first one is numbered.
pub const SECTIONS: [&str; 7] = [
    "Verso",
    "Pre-coro",
    "Coro",
    "Puente",
    "Intro",
    "Interludio",
    "Final",
];
/// Solid section label over a slide.
pub fn chip(text: String, label: &str) -> Div {
    let fill = match badge(label) {
        0xe3b575 => 0x6b4312,
        0x69d9b0 => 0x14532f,
        0xc797ec => 0x44307d,
        _ => 0x1c3f86,
    };
    div()
        .px(px(6.))
        .rounded_sm()
        .bg(rgb(fill))
        .text_size(px(10.))
        .line_height(px(16.))
        .text_color(rgb(0xffffff))
        .child(text)
}
pub fn chevron() -> Svg {
    icon("right").size(px(10.))
}
pub fn sidebar() -> Div {
    col().p_2().gap(px(6.)).h_full().bg(rgb(BG))
}
pub fn badge(label: &str) -> u32 {
    let s = normalized(label);
    if s.contains("pre") {
        0xe3b575
    } else if s.contains("coro") || s.contains("chorus") {
        0x69d9b0
    } else if s.contains("puente") || s.contains("bridge") {
        0xc797ec
    } else {
        0x91bafe
    }
}
/// The search needs an AI that is not set up yet.
pub const NEEDS_AI: &str = "Falta configurar la IA.";
pub const NO_LYRICS: &str =
    "LRCLIB no tiene esta letra. Búscala en el navegador, cópiala y pégala aquí.";
/// Address that searches for the lyrics of a song in the browser.
fn web_search(title: &str, artist: &str) -> String {
    let mut url = "https://www.google.com/search?q=".to_owned();
    for b in format!("letra {} {}", title.trim(), artist.trim())
        .trim()
        .bytes()
    {
        if b.is_ascii_alphanumeric() {
            url.push(b as char)
        } else {
            url += &format!("%{b:02X}")
        }
    }
    url
}
/// A family in the menu, written with its own letters.
#[derive(Clone)]
pub struct Family(pub SharedString);
impl SelectItem for Family {
    type Value = SharedString;
    fn title(&self) -> SharedString {
        if self.0.is_empty() {
            "Fuente de Adora".into()
        } else {
            self.0.clone()
        }
    }
    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let name = if self.0.is_empty() {
            SANS.into()
        } else {
            self.0.clone()
        };
        div()
            .font_family(name)
            .text_size(px(15.))
            .child(self.title())
    }
    fn value(&self) -> &SharedString {
        &self.0
    }
}
pub type Families = SelectState<SearchableVec<Family>>;
/// Lyrics brought from LRCLIB, still waiting for the operator to review them.
#[derive(Default)]
pub struct Lyrics {
    pub on: bool,
    /// The notice about rights is open.
    pub asking: bool,
    pub busy: bool,
    pub versions: Vec<lumina::lrclib::Version>,
    pub shown: usize,
    epoch: u64,
}
impl Lyrics {
    /// The version in the field, unless the operator already changed it.
    pub fn current(&self, text: &str) -> Option<&lumina::lrclib::Version> {
        self.versions.get(self.shown).filter(|v| v.text == text)
    }
}
impl Workspace {
    fn bring_lyrics(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let read = |this: &Self, cx: &App| {
            [&this.name, &this.artist, &this.lyrics].map(|v| v.read(cx).value().to_string())
        };
        let before = read(self, cx);
        let state = &mut self.studio.lyrics;
        if !before[2].trim().is_empty() && state.current(&before[2]).is_none() {
            self.notice = "Ya hay una letra escrita. Bórrala si quieres traer otra.".into();
            return;
        }
        state.epoch += 1;
        let id = state.epoch;
        state.busy = true;
        self.notice.clear();
        let [title, artist, _] = before.clone();
        cx.spawn_in(w, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { lumina::lrclib::lyrics(&title, &artist) })
                .await;
            let _ = this.update_in(cx, |this, w, cx| {
                if this.studio.lyrics.epoch != id {
                    return;
                }
                this.studio.lyrics.busy = false;
                cx.notify();
                // Never write over something typed while waiting.
                if read(this, cx) != before {
                    return;
                }
                match result {
                    Ok(v) if v.is_empty() => this.notice = NO_LYRICS.into(),
                    Ok(v) => {
                        this.studio.lyrics.versions = v;
                        this.show_lyrics(0, w, cx);
                    }
                    Err(e) => this.notice = e,
                }
            });
        })
        .detach();
    }
    fn show_lyrics(&mut self, i: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Some(v) = self.studio.lyrics.versions.get(i).cloned() else {
            return;
        };
        self.studio.lyrics.shown = i;
        self.lyrics
            .update(cx, |f, cx| f.set_value(v.text.clone(), w, cx));
        // The field may normalize the text. Compare with what it really holds.
        self.studio.lyrics.versions[i].text = self.lyrics.read(cx).value().to_string();
        if self.artist.read(cx).value().trim().is_empty() {
            self.artist.update(cx, |f, cx| f.set_value(v.artist, w, cx));
        }
    }
    /// Lower thirds hold two lines inside the safe width.
    pub fn obs_too_long(&self, w: &Window, s: &Slide) -> bool {
        let size = self.screens.saved.lower_size();
        s.text.lines().count() > 2
            || s.text
                .lines()
                .filter(|l| !l.is_empty())
                .any(|line| obs_overflow(w, line, size))
    }
    pub fn remember(&mut self) {
        if self.slides.is_empty() {
            return;
        }
        let history = &mut self.studio.undo;
        if history.len() >= 48 {
            history.remove(0);
        }
        history.push((self.slides.clone(), self.idx));
        self.studio.redo.clear()
    }
    pub fn schedule_draft(&mut self, cx: &mut Context<Self>) {
        self.studio.revision += 1;
        let revision = self.studio.revision;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(450))
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.studio.revision == revision && this.page == Page::Review {
                    this.write_draft(cx);
                    cx.notify()
                }
            });
        })
        .detach();
    }
    pub fn write_draft(&mut self, cx: &App) {
        let draft = Draft {
            id: self.editing,
            name: self.name.read(cx).value().to_string(),
            artist: self.artist.read(cx).value().to_string(),
            lyrics: self.lyrics.read(cx).value().to_string(),
            slides: self.slides.clone(),
            presentation: self.studio.presentation,
            tags: self.studio.tags.read(cx).value().to_string(),
            folder: self.studio.folder.read(cx).value().to_string(),
            idx: self.idx,
        };
        match self.db.store("draft", &draft) {
            Ok(()) => self.studio.draft = true,
            Err(e) => self.notice = e,
        }
    }
    /// Show the font and color of the current slide in the controls.
    fn sync_format(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(style) = self.slides.get(self.idx).map(|s| s.style) else {
            return;
        };
        let name = match style.font.name() {
            "" if style.serif => SERIF,
            name => name,
        };
        self.studio
            .fonts
            .update(cx, |v, cx| v.set_selected_value(&name.into(), w, cx));
        self.studio
            .ink
            .update(cx, |v, cx| v.set_value(rgb(style.color), w, cx));
        self.studio
            .rim
            .update(cx, |v, cx| v.set_value(rgb(style.outline_color), w, cx));
        if let Some(color) = style.background {
            self.studio
                .fill
                .update(cx, |v, cx| v.set_value(rgb(color), w, cx));
        }
    }
    /// The family the canvas must use. A missing one looks the same as when projected.
    pub fn family(&self, style: &Style) -> SharedString {
        let name = style.font.name();
        let list = &self.studio.installed;
        if !name.is_empty()
            && (list.is_empty() || list.binary_search_by(|v| v.as_ref().cmp(name)).is_ok())
        {
            name.into()
        } else if style.serif {
            SERIF.into()
        } else {
            SANS.into()
        }
    }
    pub fn refresh_editor(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(slide) = self.slides.get(self.idx) {
            self.studio.layer = 0;
            self.studio
                .layer_text
                .update(cx, |v, cx| v.set_value("", w, cx));
            self.studio
                .body
                .update(cx, |v, cx| v.set_value(slide.text.clone(), w, cx));
            self.studio
                .label
                .update(cx, |v, cx| v.set_value(slide.label.clone(), w, cx));
            self.studio.ignore = false;
            self.sync_format(w, cx);
            self.schedule_draft(cx)
        }
    }
    pub fn begin_editor(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.studio.undo.clear();
        self.studio.redo.clear();
        // A new song gets one look. Later edits change one slide at a time.
        self.studio.all = !self.studio.full;
        self.studio.preview = false;
        self.studio.images = false;
        self.studio.design = self.studio.presentation;
        self.linked = !self.studio.presentation;
        self.page = Page::Review;
        w.blur();
        self.refresh_editor(w, cx);
    }
    pub fn info(&self, cx: &App) -> SongInfo {
        let mut info = self
            .songs
            .iter()
            .find(|s| s.id == self.editing)
            .map(|s| s.info.clone())
            .unwrap_or_default();
        info.folder = self.studio.folder.read(cx).value().trim().into();
        let mut seen = std::collections::HashSet::new();
        info.tags = self
            .studio
            .tags
            .read(cx)
            .value()
            .split(',')
            .map(str::trim)
            .filter(|v| !v.is_empty() && seen.insert(normalized(v)))
            .map(str::to_owned)
            .collect();
        info.presentation = self.studio.presentation;
        info
    }
    pub fn studio_action(&mut self, cmd: Cmd, w: &mut Window, cx: &mut Context<Self>) {
        match cmd {
            Cmd::Images => {
                self.studio.images = !self.studio.images;
                self.studio.design |= self.studio.images;
                return;
            }
            Cmd::Layer(i) => {
                self.studio.layer = i;
                if let Some(lumina::songs::Layer {
                    content: lumina::songs::Content::Text(t),
                    ..
                }) = self.slides[self.idx].layers.get(i)
                {
                    self.studio
                        .layer_text
                        .update(cx, |v, cx| v.set_value(t.clone(), w, cx));
                }
                return;
            }
            Cmd::Filter(f) => {
                self.studio.filter = f;
                self.studio.in_folder = None;
                return;
            }
            Cmd::Origin(tab) => {
                self.studio.origin = tab;
                return;
            }
            Cmd::Section(i, kind, number) => {
                let Some(prev) = self.slides.get(i).cloned() else {
                    return;
                };
                let mut label = SECTIONS[kind as usize].to_owned();
                if number > 0 {
                    label += &format!(" {number}");
                }
                self.idx = i;
                if prev.label != label {
                    self.remember();
                    for (j, s) in self.slides.iter_mut().enumerate() {
                        if j == i || (self.linked && *s == prev) {
                            s.label = label.clone();
                        }
                    }
                }
                self.refresh_editor(w, cx);
                return;
            }
            Cmd::Rename(i) => {
                if i >= self.slides.len() {
                    return;
                }
                self.idx = i;
                self.studio.about = true;
                self.refresh_editor(w, cx);
                self.studio.label.update(cx, |v, cx| v.focus(w, cx));
                return;
            }
            Cmd::About(on) => {
                self.studio.about = on;
            }
            Cmd::Design(on) => {
                self.studio.design = on;
                return;
            }
            Cmd::Scope(all) => {
                self.studio.all = all;
                return;
            }
            Cmd::Preview => {
                self.studio.preview = !self.studio.preview;
                return;
            }
            Cmd::Full => {
                self.studio.full = true;
                return;
            }
            Cmd::NameFolder => {
                self.studio.naming = !self.studio.naming && self.selected.is_some();
                if self.studio.naming {
                    self.studio.move_to.update(cx, |v, cx| {
                        v.set_value("", w, cx);
                        v.focus(w, cx)
                    });
                } else if self.selected.is_none() {
                    self.notice = "Elige primero un canto.".into();
                }
                return;
            }
            Cmd::MoveSong => {
                let folder = self.studio.move_to.read(cx).value().trim().to_owned();
                if let Some(id) = self.selected.and_then(|i| self.songs.get(i)).map(|s| s.id) {
                    self.file_song(id, folder);
                }
                return;
            }
            Cmd::Folder(i) => {
                if self.studio.in_folder.as_ref() == Some(&self.songs[i].info.folder) {
                    self.studio.in_folder = None;
                    return;
                }
                self.studio.in_folder = Some(self.songs[i].info.folder.clone());
                self.studio.filter = 0;
                return;
            }
            Cmd::Favorite(i) => {
                let mut info = self.songs[i].info.clone();
                info.favorite = !info.favorite;
                match self.db.save_info(self.songs[i].id, &info) {
                    Ok(()) => self.songs[i].info = info,
                    Err(e) => self.notice = e,
                }
                return;
            }
            Cmd::Presentation => {
                self.editing = 0;
                self.idx = 0;
                self.studio.presentation = true;
                self.studio.tags.update(cx, |v, cx| v.set_value("", w, cx));
                self.fill("Nueva presentación", "", "", w, cx);
                self.studio
                    .folder
                    .update(cx, |v, cx| v.set_value("", w, cx));
                self.slides = vec![Slide {
                    layers: vec![],
                    label: "Portada".into(),
                    text: "Bienvenidos".into(),
                    style: Style::default(),
                }];
                self.studio.full = true;
                self.begin_editor(w, cx);
                return;
            }
            Cmd::Resume => {
                if let Ok(Some(Some(d))) = self.db.setting::<Option<Draft>>("draft")
                    && d.idx < d.slides.len()
                {
                    self.editing = d.id;
                    self.studio.presentation = d.presentation;
                    self.idx = d.idx;
                    self.slides = d.slides;
                    self.studio.full = true;
                    self.fill(&d.name, &d.artist, &d.lyrics, w, cx);
                    self.studio
                        .folder
                        .update(cx, |v, cx| v.set_value(d.folder, w, cx));
                    self.studio
                        .tags
                        .update(cx, |v, cx| v.set_value(d.tags, w, cx));
                    self.begin_editor(w, cx);
                }
                return;
            }
            Cmd::Cancel => {
                self.studio.epoch += 1;
                self.working = false;
                self.notice = "Análisis descartado. Puedes continuar con Sin IA.".into();
                return;
            }
            Cmd::Lookup => {
                let q = self.search.read(cx).value();
                self.act(Action::CreateFrom(0), w, cx);
                self.studio.query.update(cx, |v, cx| v.set_value(q, w, cx));
                self.act(Action::Studio(Cmd::Catalog), w, cx);
                return;
            }
            Cmd::Catalog | Cmd::Ask => {
                let q = self.studio.query.read(cx).value().trim().to_string();
                let engine = self.provider.preferred;
                // Links need no AI.
                let smart = matches!(cmd, Cmd::Ask) && !q.contains("://");
                let missing = match engine {
                    _ if !smart => None,
                    _ if self.ai_missing(engine).is_some() => Some(NEEDS_AI),
                    _ if q.chars().count() < 2 => Some("Escribe qué canto buscas."),
                    _ => None,
                };
                if let Some(text) = missing {
                    self.studio.search_error = text.into();
                    cx.notify();
                    return;
                }
                let model = self.studio.model.clone();
                let access = (smart && engine == Engine::Cloud)
                    .then(|| self.provider.active.clone())
                    .flatten()
                    .map(|p| crate::provider::access(p, cx));
                let st = &mut self.studio;
                st.search_epoch += 1;
                let id = st.search_epoch;
                st.searched = q.clone();
                st.search_error.clear();
                st.understood.clear();
                st.results.clear();
                st.searching = true;
                st.smart = smart;
                // The rest of the wizard stays usable while the catalog answers.
                cx.spawn(async move |this, cx| {
                    let credential = match access {
                        Some(task) => task.await.map(Some),
                        None => Ok(None),
                    };
                    // The text may have changed while the vault was open.
                    if !this
                        .update(cx, |this, _| this.studio.search_epoch == id)
                        .unwrap_or(false)
                    {
                        return;
                    }
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            if !smart {
                                return lumina::catalog::metadata(&q).map(|v| (v, String::new()));
                            }
                            let hits = lumina::analysis::suggest(engine, &q, model, credential?)?;
                            let note = if hits.is_empty() {
                                String::new()
                            } else {
                                "La IA cree que puede ser uno de estos. Revisa el título y el artista.".into()
                            };
                            Ok((hits, note))
                        })
                        .await;
                    let _ = this.update(cx, |this, cx| {
                        let st = &mut this.studio;
                        if st.search_epoch != id {
                            return;
                        }
                        st.searching = false;
                        match result {
                            Ok((hits, understood)) => {
                                if hits.is_empty() {
                                    st.search_error = if smart {
                                        "La IA no encontró ningún canto así. Da más detalles, como una frase o el artista."
                                    } else {
                                        "Nada en línea con ese texto. Prueba solo con el título."
                                    }
                                    .into();
                                }
                                st.results = hits;
                                st.understood = understood;
                            }
                            Err(e) => st.search_error = e,
                        }
                        cx.notify();
                    });
                })
                .detach();
                return;
            }
            Cmd::Models => {
                self.studio.epoch += 1;
                let id = self.studio.epoch;
                self.working = true;
                cx.spawn(async move |this, cx| {
                    let result = cx
                        .background_executor()
                        .spawn(async move { lumina::analysis::local_models() })
                        .await;
                    let _ = this.update(cx, |this, cx| {
                        if this.studio.epoch != id {
                            return;
                        }
                        this.working = false;
                        let st = &mut this.studio;
                        match result {
                            Ok(models) => {
                                if !st.model.as_ref().is_some_and(|n| models.contains(n)) {
                                    st.model = models.first().cloned();
                                }
                                st.models = models;
                            }
                            Err(e) => {
                                st.models.clear();
                                this.notice = e;
                            }
                        }
                        cx.notify();
                    });
                })
                .detach();
                return;
            }
            Cmd::Model(i) => {
                self.studio.model = self.studio.models.get(i).cloned();
                return;
            }
            Cmd::Bring if !self.studio.lyrics.on => {
                self.studio.lyrics.asking = !self.studio.lyrics.asking;
                return;
            }
            Cmd::Bring => {
                self.bring_lyrics(w, cx);
                return;
            }
            Cmd::Online(on) => {
                if let Err(e) = self.db.store("online-lyrics", &on) {
                    self.notice = e;
                    return;
                }
                self.studio.lyrics.on = on;
                self.studio.lyrics.asking = false;
                if on
                    && self.page == Page::Origin
                    && !self.provider.open
                    && !self.name.read(cx).value().trim().is_empty()
                {
                    self.bring_lyrics(w, cx);
                }
                return;
            }
            Cmd::OtherLyrics => {
                let st = &self.studio.lyrics;
                // Changes made by the operator are never replaced.
                if st.current(&self.lyrics.read(cx).value()).is_some() {
                    let next = (st.shown + 1) % st.versions.len();
                    self.show_lyrics(next, w, cx);
                }
                return;
            }
            Cmd::Web => {
                let read = |v: &Entity<InputState>| v.read(cx).value().to_string();
                cx.open_url(&web_search(&read(&self.name), &read(&self.artist)));
                return;
            }
            Cmd::Use(local, i) => {
                let hits = if local {
                    &self.studio.catalog
                } else {
                    &self.studio.results
                };
                if let Some(h) = hits.get(i).cloned() {
                    let mut lyrics = self.lyrics.read(cx).value().to_string();
                    if local && !h.lyrics.is_empty() {
                        lyrics = h.lyrics
                    }
                    self.fill(&h.title, &h.artist, &lyrics, w, cx);
                    // The next thing the operator needs is the lyrics field.
                    self.studio.origin = 1;
                    if lyrics.trim().is_empty() && self.studio.lyrics.on {
                        self.bring_lyrics(w, cx);
                    } else if lyrics.trim().is_empty() {
                        // Offer the lyrics here instead of leaving an empty field.
                        self.studio.lyrics.asking = true;
                        self.notice = format!(
                            "Elegiste «{}». Activa LRCLIB para traer la letra o pégala aquí.",
                            h.title
                        );
                        self.lyrics.update(cx, |v, cx| v.focus(w, cx));
                    }
                }
                return;
            }
            Cmd::UseSong(i) => {
                self.section = None;
                self.selected = Some(i);
                self.studio.in_folder = None;
                self.studio.filter = 0;
                self.search.update(cx, |s, cx| s.set_value("", w, cx));
                self.idx = 0;
                self.page = Page::Home;
                return;
            }
            Cmd::Update(i) => {
                self.editing = self.songs[i].id;
                self.act(Action::Save(false), w, cx);
                return;
            }
            Cmd::FitObs => {
                let Some(parts) = obs_pages(&self.slides[self.idx].text, |line| {
                    obs_overflow(w, line, self.screens.saved.lower_size())
                }) else {
                    self.notice =
                        "Una palabra supera el ancho de OBS. Revísala manualmente.".into();
                    return;
                };
                if parts.is_empty() {
                    return;
                }
                self.remember();
                self.idx = edit_group(&mut self.slides, self.idx, self.linked, |slides, i| {
                    let template = slides[i].clone();
                    slides.splice(
                        i..=i,
                        parts.iter().map(|text| Slide {
                            text: text.clone(),
                            ..template.clone()
                        }),
                    );
                });
                self.refresh_editor(w, cx);
                self.notice = format!(
                    "Ajuste para OBS · {} diapositivas. Revisa los cortes.",
                    parts.len()
                );
                return;
            }
            Cmd::Ignore => {
                self.studio.ignore = true;
                return;
            }
            Cmd::Undo | Cmd::Redo => {
                let st = &mut self.studio;
                let (from, to) = if matches!(cmd, Cmd::Undo) {
                    (&mut st.undo, &mut st.redo)
                } else {
                    (&mut st.redo, &mut st.undo)
                };
                if let Some((slides, idx)) = from.pop() {
                    to.push((std::mem::replace(&mut self.slides, slides), self.idx));
                    self.idx = idx;
                    self.refresh_editor(w, cx)
                }
                return;
            }
            _ => {}
        }
        let i = self.idx;
        let Some(prev) = self.slides.get(i).cloned() else {
            return;
        };
        self.remember();
        match cmd {
            Cmd::Add | Cmd::Duplicate => {
                let slide = if matches!(cmd, Cmd::Add) {
                    Slide {
                        layers: vec![],
                        style: prev.style,
                        label: if self.studio.presentation {
                            "Texto"
                        } else {
                            "Verso"
                        }
                        .into(),
                        text: String::new(),
                    }
                } else {
                    prev
                };
                self.slides.insert(i + 1, slide);
                self.idx += 1;
                self.linked = false;
            }
            Cmd::Join if i + 1 < self.slides.len() => {
                let next = self.slides.remove(i + 1);
                self.slides[i].text.push('\n');
                self.slides[i].text.push_str(&next.text);
            }
            Cmd::Remove if self.slides.len() > 1 => {
                self.slides.remove(i);
                self.idx = i.min(self.slides.len() - 1);
            }
            Cmd::Cut => {
                let cursor = self.studio.body.read(cx).cursor();
                if !prev.text.is_char_boundary(cursor)
                    || prev.text[..cursor].trim().is_empty()
                    || prev.text[cursor..].trim().is_empty()
                {
                    self.notice = "Coloca el cursor dentro del texto para cortar.".into();
                    return;
                }
                self.idx = edit_group(&mut self.slides, i, self.linked, |slides, j| {
                    let mut part = slides[j].clone();
                    part.text = part.text[cursor..].trim().into();
                    slides[j].text.truncate(cursor);
                    slides[j].text = slides[j].text.trim().into();
                    slides.insert(j + 1, part)
                });
            }
            Cmd::Theme(true) => {
                self.notice = match self.db.store("theme", &prev.style) {
                    Ok(()) => "Tema guardado.".into(),
                    Err(e) => e,
                };
                return;
            }
            _ => {
                let find = self.studio.find.read(cx).value();
                let replace = self.studio.replace.read(cx).value();
                let theme = self
                    .db
                    .setting::<Style>("theme")
                    .ok()
                    .flatten()
                    .unwrap_or_default();
                for (j, s) in self.slides.iter_mut().enumerate() {
                    if j != i && !self.studio.all && !(self.linked && *s == prev) {
                        continue;
                    }
                    match cmd {
                        Cmd::Style(style) => s.style = style,
                        Cmd::Theme(false) => s.style = theme,
                        Cmd::Case(mode) => s.text = convert(&s.text, mode),
                        Cmd::Replace if !find.is_empty() => {
                            s.text = s.text.replace(find.as_str(), replace.as_str())
                        }
                        _ => {}
                    }
                }
            }
        }
        self.refresh_editor(w, cx)
    }
    pub fn studio_btn(
        &self,
        id: &'static str,
        label: &'static str,
        on: bool,
        cmd: Cmd,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.button(id, label, on, Action::Studio(cmd), cx)
            .px_2()
            .py_1()
            .text_xs()
    }
}
#[cfg(test)]
mod tests {
    use super::convert;
    #[test]
    fn obs_wraps_on_words_and_respects_existing_lines() {
        let parts =
            super::obs_pages("Árbol verde azul\nDos\nTres", |s| s.chars().count() > 11).unwrap();
        assert_eq!(parts, vec!["Árbol verde\nazul", "Dos\nTres"]);
        assert!(super::obs_pages("Largo", |s| s.len() > 2).is_none());
    }
    #[test]
    fn case_preserves_accents() {
        assert_eq!(convert("ÁRBOL DE LUZ", 3), "Árbol De Luz");
        assert_eq!(convert("HOLA. ¿CÓMO?", 2), "Hola. ¿Cómo?");
    }
}

/// A song on its way to a folder.
#[derive(Clone)]
struct SongDrag {
    id: i64,
    title: String,
}
impl Render for SongDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        row()
            .h(px(28.))
            .px_3()
            .max_w(px(240.))
            .rounded_md()
            .border_1()
            .border_color(rgb(ACCENT))
            .bg(rgb(0x1c2547))
            .shadow_lg()
            .text_size(px(12.5))
            .text_color(rgb(0xffffff))
            .child(icon("songs").size(px(12.)))
            .child(div().min_w_0().truncate().child(self.title.clone()))
    }
}
/// Marks the row that will take the song.
fn receives(el: Stateful<Div>) -> Stateful<Div> {
    el.drag_over::<SongDrag>(|el, _, _, _| el.bg(rgb(ACCENT)).text_color(rgb(0xffffff)))
}
impl Workspace {
    /// Put a song in a folder. An empty name takes it out.
    fn file_song(&mut self, id: i64, folder: String) {
        let Some(song) = self.songs.iter_mut().find(|s| s.id == id) else {
            return;
        };
        if song.info.folder == folder {
            self.studio.naming = false;
            return;
        }
        let mut info = song.info.clone();
        info.folder = folder;
        match self.db.save_info(song.id, &info) {
            Ok(()) => {
                self.notice = if info.folder.is_empty() {
                    format!("{} ya no está en una carpeta.", song.title)
                } else {
                    format!("{} guardado en {}.", song.title, info.folder)
                };
                song.info = info;
                self.studio.naming = false;
            }
            Err(e) => self.notice = e,
        }
    }
    /// Typing searches everything. Folders and filters only apply without a query.
    fn found_songs(&self, q: &str) -> Vec<usize> {
        use std::hash::{DefaultHasher, Hash, Hasher};
        if q.is_empty() {
            return self.library_hits(q);
        }
        // Saving a song gives it new texts, which changes these addresses.
        let mut key = DefaultHasher::new();
        q.hash(&mut key);
        for s in &self.songs {
            (s.id, &s.title, &s.artist, &s.info.folder, &s.info.tags).hash(&mut key);
            (s.original.as_ptr() as usize, s.original.len()).hash(&mut key);
            for slide in &s.slides {
                (slide.text.as_ptr() as usize, slide.text.len()).hash(&mut key);
            }
        }
        let key = key.finish();
        let mut found = self.studio.found.borrow_mut();
        if found.0 != key {
            *found = (key, self.library_hits(q));
        }
        found.1.clone()
    }
    pub fn library_hits(&self, q: &str) -> Vec<usize> {
        let st = &self.studio;
        let mut hits: Vec<_> = self
            .songs
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                if !q.is_empty() {
                    return s.matches(q);
                }
                st.in_folder.as_ref().is_none_or(|f| f == &s.info.folder)
                    && match st.filter {
                        1 => s.info.favorite,
                        2 => s.info.used > 0,
                        3 => s.info.presentation,
                        _ => true,
                    }
            })
            .collect();
        if !q.is_empty() {
            // Titles go before songs that only mention the words in their lyrics.
            hits.sort_by_key(|(_, s)| !lumina::catalog::contains_words(&s.title, q));
        } else if st.filter == 2 {
            hits.sort_by_key(|(_, s)| std::cmp::Reverse(s.info.used));
        }
        hits.into_iter().map(|(i, _)| i).collect()
    }
    fn song_row(&self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let s = &self.songs[i];
        let favorite = s.info.favorite;
        let row = self
            .entry(
                ("song", i),
                if s.info.presentation { "deck" } else { "songs" },
                0xf3f5fb,
                s.title.clone(),
                self.selected == Some(i),
                Action::Open(i),
                cx,
            )
            .group("song-row")
            .on_drag(
                SongDrag {
                    id: s.id,
                    title: s.title.clone(),
                },
                |d, _, _, cx| cx.new(|_| d.clone()),
            )
            .child(
                div()
                    .id(("fav", i))
                    .when(!favorite, |el| {
                        el.invisible().group_hover("song-row", |el| el.visible())
                    })
                    .child(
                        icon(if favorite { "star-on" } else { "star" })
                            .size(px(12.))
                            .text_color(rgb(if favorite { 0xffd16d } else { MUTED })),
                    )
                    .on_click(cx.listener(move |this, _, w, cx| {
                        cx.stop_propagation();
                        this.act(Action::Studio(Cmd::Favorite(i)), w, cx)
                    })),
            );
        // Each menu keeps its state under the name of its own wrapper.
        div()
            .id(("song-menu", s.id as usize))
            .w_full()
            .child(row.context_menu(self.song_menu(i, cx)))
            .into_any_element()
    }
    pub fn library_view(&self, cx: &mut Context<Self>) -> Div {
        if self.services.side {
            return self.service_side(cx);
        }
        let st = &self.studio;
        let q = self.search.read(cx).value();
        let mut names = std::collections::BTreeMap::new();
        for (i, s) in self.songs.iter().enumerate() {
            if !s.info.folder.is_empty() {
                names.insert(&s.info.folder, i);
            }
        }
        let mut folders = col()
            .id("song-folders")
            .flex_none()
            .max_h(px(112.))
            .gap_0()
            .overflow_y_scroll();
        for (n, (name, i)) in names.into_iter().enumerate() {
            let on = st.in_folder.as_ref() == Some(name);
            let target = name.clone();
            folders = folders.child(
                receives(self.entry(
                    ("song-folder", i),
                    "folder",
                    FOLDERS[n % FOLDERS.len()],
                    name.clone(),
                    on,
                    Action::Studio(Cmd::Folder(i)),
                    cx,
                ))
                .on_drop(cx.listener(move |this, d: &SongDrag, _, cx| {
                    this.file_song(d.id, target.clone());
                    cx.notify()
                }))
                .child(chevron()),
            );
        }
        let mut list = col().flex_1().min_h_0().gap_0();
        let q = q.trim().to_owned();
        let songs = self.found_songs(&q);
        st.top.follow((&q, &st.in_folder, st.filter), &st.scroll);
        if !q.is_empty() {
            list = list.child(
                muted(match songs.len() {
                    0 => format!("«{q}» no está en tu biblioteca."),
                    1 => "1 canto en toda la biblioteca".into(),
                    n => format!("{n} cantos en toda la biblioteca"),
                })
                .flex_none()
                .whitespace_normal()
                .p_2(),
            );
        } else if songs.is_empty() {
            list = list.child(muted("Todavía no hay cantos aquí").p_2());
        }
        if songs.is_empty() && !q.is_empty() {
            list = list.child(
                self.tool(
                    "lookup",
                    "search",
                    "Buscar en línea",
                    true,
                    Action::Studio(Cmd::Lookup),
                    cx,
                )
                .mx_2()
                .py(px(5.)),
            );
        }
        let count = songs.len();
        let list = list.child(
            thumbs::tiles(
                "library",
                count,
                1,
                0.,
                move |this, n, cx| this.song_row(songs[n], cx),
                cx,
            )
            .track_scroll(st.scroll.clone())
            .flex_1(),
        );
        let mut filters = col().flex_none().gap_0();
        for (n, symbol, label) in [
            (0, "songs", "Todos los cantos"),
            (1, "star", "Favoritos"),
            (2, "clock", "Recientes"),
        ] {
            // The full list is the resting state and needs no highlight.
            let on = n > 0 && st.filter == n;
            filters = filters.child(
                self.entry(
                    ("song-filter", n),
                    symbol,
                    0xf3f5fb,
                    label,
                    on,
                    Action::Studio(Cmd::Filter(n)),
                    cx,
                )
                // Back to the full list means out of its folder.
                .when(n == 0, |el| {
                    receives(el).on_drop(cx.listener(|this, d: &SongDrag, _, cx| {
                        this.file_song(d.id, String::new());
                        cx.notify()
                    }))
                })
                .child(chevron()),
            );
        }
        sidebar()
            .child(self.library_tabs(cx))
            .child(finder(&self.search).cleanable(true))
            .child(filters.child(self.entry(
                "song-topic",
                "spark",
                0xb0a4ff,
                "Cantos para la prédica",
                false,
                Action::Topic(topic::Cmd::Window),
                cx,
            )))
            .child(
                row()
                    .flex_none()
                    .px_1()
                    .child(eyebrow("CARPETAS"))
                    .child(spacer())
                    .child(
                        self.symbol(
                            "move-to-folder",
                            "plus",
                            "Guardar el canto elegido en una carpeta",
                            st.naming,
                            Action::Studio(Cmd::NameFolder),
                            cx,
                        )
                        .border_0()
                        .h(px(18.)),
                    ),
            )
            .when(st.naming, |el| {
                el.child(
                    row()
                        .flex_none()
                        .gap_1()
                        .child(div().flex_1().min_w_0().child(level_field(&st.move_to)))
                        .child(level(self.symbol(
                            "move-now",
                            "check",
                            "Guardar en esta carpeta",
                            true,
                            Action::Studio(Cmd::MoveSong),
                            cx,
                        ))),
                )
            })
            .child(folders)
            .when(cx.has_active_drag(), |el| {
                el.child(
                    receives(row().id("new-folder"))
                        .flex_none()
                        .h(px(28.))
                        .px_2()
                        .rounded_md()
                        .border_1()
                        .border_dashed()
                        .border_color(rgb(ACCENT))
                        .child(icon("folder-add").size(px(13.)))
                        .child(div().text_size(px(12.)).child("Nueva carpeta"))
                        .on_drop(cx.listener(|this, d: &SongDrag, w, cx| {
                            let Some(i) = this.songs.iter().position(|s| s.id == d.id) else {
                                return;
                            };
                            this.studio.naming = false;
                            this.act(Action::Open(i), w, cx);
                            this.act(Action::Studio(Cmd::NameFolder), w, cx)
                        })),
                )
            })
            .child(rule())
            .child(list)
            .when(st.draft, |el| {
                el.child(
                    self.studio_btn("resume", "Recuperar borrador", false, Cmd::Resume, cx)
                        .text_center(),
                )
            })
            .child(
                // Searching, writing and importing are tabs of the same window.
                self.tool(
                    "new",
                    "spark",
                    "Nuevo canto",
                    true,
                    Action::CreateFrom(0),
                    cx,
                )
                .flex_none()
                .py(px(5.))
                .justify_center(),
            )
    }
    pub fn styled(&self, s: &Slide, scale: f32, monitor: bool) -> Div {
        if monitor && self.live_image.is_some() {
            return self.live_picture();
        }
        let style = s.style;
        use lumina::songs::Content;
        let mut frame = div().size_full().relative().overflow_hidden();
        if monitor
            && self
                .output
                .as_ref()
                .is_some_and(|p| p.scene.photo.is_some())
        {
            return self.visual("", true);
        }
        if let Some(color) = style.background {
            frame = frame.bg(rgb(color))
        } else {
            frame = frame.child(self.visual("", monitor))
        }
        for layer in s
            .layers
            .iter()
            .filter(|v| !monitor || !matches!(v.content, Content::Text(_)) || !s.text.is_empty())
        {
            let [x, y, w, h] = layer.rect();
            let mut item = div()
                .absolute()
                .left(relative(x))
                .top(relative(y))
                .w(relative(w))
                .h(relative(h))
                .overflow_hidden()
                .opacity(layer.opacity as f32 / 100.);
            item = match &layer.content {
                Content::Rectangle => item.bg(rgb(layer.color)),
                Content::Image(hash) => {
                    if let Some(media) = self.gallery.items.iter().find(|m| &m.hash == hash) {
                        item.child(
                            img(media.thumb.clone())
                                .size_full()
                                .object_fit(ObjectFit::Contain),
                        )
                    } else {
                        item
                    }
                }
                Content::Text(value) => item
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_center()
                    .text_color(rgb(layer.color))
                    .font_family(SANS)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px((scale * 180. * h).max(4.)))
                    .child(value.clone()),
            };
            frame = frame.child(item);
        }
        // Same margins, line height and shrinking rule as the projected layout.
        let floor = 3.;
        let mut size = scale * style.size as f32;
        let height = scale * 1080.;
        let (verse, tag) = style.split(&s.text);
        // Lines that will wrap count too, with the average width of a letter.
        let lines = |size: f32| {
            let across = scale * 1920. * 0.88 / (size * 0.5);
            let rows = |l: &str| (l.chars().count() as f32 / across).ceil().max(1.);
            verse.lines().map(rows).sum::<f32>().max(1.)
        };
        while style.height(lines(size), size, tag.map(|t| t.1)) > height * 0.85 && size > floor {
            size *= 0.86;
        }
        let size = size.max(floor);
        let room = |share: u8| {
            let mut gap = div().min_h_0();
            gap.style().flex_grow = Some(share as f32);
            gap.style().flex_basis = Some(px(0.).into());
            gap
        };
        // One block of text with its border behind.
        let piece = |text: &str, size: f32, align: i8| {
            let copy = || {
                let el = div().w_full().whitespace_normal();
                if align != lumina::songs::JUSTIFIED {
                    return el.child(text.to_owned());
                }
                el.children(text.lines().map(|line| {
                    let words = line.split_whitespace().map(|w| div().child(w.to_owned()));
                    div()
                        .w_full()
                        .flex()
                        .flex_wrap()
                        .justify_between()
                        .gap_x(px(size * 0.26))
                        .children(words)
                        // The last line is not stretched.
                        .child(div().flex_grow())
                }))
            };
            div()
                .relative()
                .w_full()
                .text_size(px(size))
                .line_height(px(size * style.leading()))
                .map(|el| match align {
                    -1 | lumina::songs::JUSTIFIED => el.text_left(),
                    1 => el.text_right(),
                    _ => el.text_center(),
                })
                .children(
                    // Small thumbnails need fewer copies to look the same.
                    style
                        .ring(size, if scale < 0.12 { 4 } else { 12 })
                        .into_iter()
                        .map(|(x, y)| {
                            copy()
                                .absolute()
                                .left(px(x))
                                .top(px(y))
                                .text_color(rgb(style.outline_color))
                        }),
                )
                .child(copy().relative())
        };
        let at = style.vertical.min(100);
        frame.child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(relative(0.06))
                .right(relative(0.06))
                .flex()
                .flex_col()
                .child(room(at))
                .child(
                    div()
                        .w_full()
                        .flex_none()
                        .text_color(rgb(style.color))
                        .font_family(self.family(&style))
                        .when(style.italic, |el| el.italic())
                        .font_weight(if style.bold {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .map(|el| {
                            let verse = piece(verse, size, style.align);
                            let Some((tag, cite)) = tag else {
                                return el.child(verse);
                            };
                            let tag = piece(tag, size * cite.size as f32 / 100., cite.align);
                            let gap = div().h(px(size * cite.gap as f32 / 100.));
                            if cite.above {
                                el.child(tag).child(gap).child(verse)
                            } else {
                                el.child(verse).child(gap).child(tag)
                            }
                        }),
                )
                .child(room(100 - at)),
        )
    }
}

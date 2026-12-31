use super::*;
use crate::interface::dot;
use crate::interface::{level, level_field};
use gpui_component::{
    Sizable,
    input::InputEvent,
    slider::{Slider, SliderEvent, SliderState},
    tooltip::Tooltip,
};
use lumina::bible::Bible;
use lumina::versions;

pub struct Reader {
    pub bible: Bible,
    /// Id in FREE, the base, or «own:» and the row of an imported Bible.
    version: String,
    short: String,
    own: Vec<(i64, String, String, String)>,
    loading: bool,
    /// Included versions that the church does not want in the list.
    /// Free versions saved in this computer, and those on their way.
    got: Vec<String>,
    fetching: Vec<&'static str>,
    /// Files being added.
    importing: usize,
    /// Waiting for the second click before removing it.
    removing: Option<String>,
    /// Imported version whose name is being edited.
    naming: Option<i64>,
    name: Entity<InputState>,
    pub initials: Entity<InputState>,
    pub search: Entity<InputState>,
    size: Entity<SliderState>,
    pub cursor: usize,
    live: Option<usize>,
    pub part: usize,
    results: Vec<usize>,
    /// Position in the results. Only the visible ones are drawn.
    /// The wheel never goes past the rows already measured, so the margin is
    /// wide enough for a fast one.
    pub matches: ListState,
    passage: Option<std::ops::Range<usize>>,
    /// Projected verse and local time.
    history: Vec<(usize, String)>,
    testament: Option<bool>,
    marks: [Vec<usize>; 2],
    group: usize,
    pub picker: Option<Picker>,
    pub look: crate::look::Look,
    /// The design panel shows the options of the reference.
    pub tag_tab: bool,
    pub fields: crate::look::Fields,
    scroll: ScrollHandle,
    show_matches: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Picker {
    Book,
    Chapter,
    Verse,
    Version,
    Look,
}
#[derive(Clone, Copy)]
pub enum Command {
    Version(usize),
    Remove(usize),
    Fetch(usize),
    Look(crate::look::Look),
    LookTab(bool),
    Rename(usize),
    SaveName,
    Template,
    Import,
    Group(usize),
    Mark(bool),
    Pick(Picker),
    Testament(bool),
    SelectAt(usize, Picker),
    Search,
    Project(usize),
    /// Selects a verse, and shows it only when something is already projected.
    Choose(usize),
    Browse(usize),
    Step(bool),
    Chapter(bool),
    Return,
}
impl Reader {
    pub fn new(db: &Library, w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let search = input("Busca una cita o una frase. Ej.: mateo 5:23", 1, w, cx);
        let name = input("Nombre de la Biblia", 1, w, cx);
        let initials = input("Sigla", 1, w, cx);
        for field in [&name, &initials] {
            cx.subscribe_in(field, w, |this, _, event: &InputEvent, w, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.act(Action::Bible(Command::SaveName), w, cx)
                }
            })
            .detach();
        }
        let size = cx.new(|_| {
            SliderState::new()
                .min(13.)
                .max(28.)
                .step(1.)
                .default_value(15.)
        });
        cx.subscribe(&size, |_, _, _: &SliderEvent, cx| cx.notify())
            .detach();
        cx.subscribe_in(&search, w, |this, input, event: &InputEvent, w, cx| {
            if this.page != Page::Bible
                || this.provider.open
                || this.screens.open
                || this.services.open
            {
                return;
            }
            let r = &mut this.reader;
            match event {
                InputEvent::Change => {
                    let q = input.read(cx).value();
                    if !q.is_empty() {
                        r.picker = None;
                    }
                    r.passage = r.bible.passage(&q);
                    r.results = match &r.passage {
                        Some(range) => vec![range.start],
                        None => r.bible.search(&q),
                    };
                    r.matches.reset(r.results.len());
                    r.show_matches = !q.trim().is_empty() && r.results.len() != 1;
                    if let [idx] = r.results[..] {
                        r.go(idx)
                    }
                    cx.notify()
                }
                InputEvent::PressEnter { .. } => {
                    if !r.show_matches {
                        let idx = r.cursor;
                        this.act(Action::Bible(Command::Project(idx)), w, cx)
                    }
                }
                _ => {}
            }
        })
        .detach();
        cx.observe_keystrokes(move |this, e, w, cx| {
            let editing = !matches!(this.page, Page::Home | Page::Bible | Page::Media);
            match e.keystroke.key.as_str() {
                "f1" if !editing => return this.act(Action::Page(Page::Home), w, cx),
                "f2" if !editing => return this.act(Action::Page(Page::Media), w, cx),
                "f3" if !editing => return this.act(Action::Bible(Command::Search), w, cx),
                _ => {}
            }
            // Fields, menus and pickers keep their own arrows.
            let busy = e.context_stack.iter().any(|c| {
                ["Input", "Select", "ColorPicker", "List"]
                    .iter()
                    .any(|name| c.contains(name))
            });
            let m = e.keystroke.modifiers;
            if !busy && !(m.shift || m.control || m.alt || m.platform) {
                this.song_key(e.keystroke.key.as_str(), w, cx);
            }
            if this.provider.open
                || this.services.open
                || this.screens.open
                || !matches!(this.page, Page::Home | Page::Bible | Page::Media)
            {
                return;
            }
            let key = e.keystroke.key.as_str();
            if this.removing.is_some() {
                if key == "escape" {
                    this.act(Action::Remove(remove::Cmd::Keep), w, cx);
                }
                return;
            }
            if key == "escape" && this.page == Page::Media && this.gallery.selected.is_some() {
                return this.act(Action::Gallery(gallery::Command::Unselect), w, cx);
            }
            if this.topic.open && this.page == Page::Home {
                if key == "escape" {
                    this.act(Action::Topic(topic::Cmd::Window), w, cx);
                }
                return;
            }
            if let Some(trimmer) = this.trimmer.clone() {
                if key == "escape" {
                    trimmer.update(cx, |v, cx| v.release(cx));
                    this.trimmer = None;
                    return cx.notify();
                }
                return trimmer.update(cx, |v, cx| v.key(key, cx));
            }
            if key == "f" && (e.keystroke.modifiers.control || e.keystroke.modifiers.platform) {
                match this.page {
                    Page::Bible => this.act(Action::Bible(Command::Search), w, cx),
                    Page::Home => this.search.update(cx, |v, cx| v.focus(w, cx)),
                    Page::Media => this.gallery.query.update(cx, |v, cx| v.focus(w, cx)),
                    _ => {}
                }
                return;
            }
            if this.page != Page::Bible
                || this.provider.open
                || this.screens.open
                || this.services.open
            {
                return;
            }
            if let Some(kind @ (Picker::Version | Picker::Look)) = this.reader.picker {
                if key == "escape" {
                    if this.reader.naming.take().is_some() {
                        w.blur();
                        return cx.notify();
                    }
                    this.act(Action::Bible(Command::Pick(kind)), w, cx);
                }
                return;
            }
            if key == "escape" {
                return this.act(Action::Bible(Command::Return), w, cx);
            }
            if this
                .gallery
                .bg_query
                .read(cx)
                .focus_handle(cx)
                .is_focused(w)
                || this.reader.search.read(cx).focus_handle(cx).is_focused(w)
            {
                return;
            }
            let command = match key {
                "right" | "left" if e.keystroke.modifiers.shift => Command::Chapter(key == "right"),
                "space" | "right" => Command::Step(true),
                "left" => Command::Step(false),
                _ => return,
            };
            this.act(Action::Bible(command), w, cx)
        })
        .detach();
        let own = db.bibles().unwrap_or_default();
        let got = db.downloads().unwrap_or_default();
        let saved = db.setting::<String>("bible").ok().flatten();
        let opened = saved.and_then(|id| {
            let entry = shelf(&own, &got).into_iter().find(|v| v.0 == id)?;
            Some((source(db, &id).ok()?.open().ok()?, id, entry.1))
        });
        let (bible, version, short) =
            opened.unwrap_or_else(|| (Bible::load(), versions::BASE.into(), "RV 1909".into()));
        let cursor = bible.search("Juan 4:1")[0];
        let marks = [false, true].map(|p| {
            db.bookmarks(p)
                .unwrap_or_default()
                .into_iter()
                .filter(|i| *i < bible.verses.len())
                .collect()
        });
        Self {
            marks,
            group: 0,
            picker: None,
            look: db.setting("bible-look").ok().flatten().unwrap_or_default(),
            tag_tab: false,
            fields: crate::look::Fields::new(w, cx),
            bible,
            version,
            short,
            own,
            loading: false,
            got,
            fetching: vec![],
            importing: 0,
            removing: None,
            naming: None,
            name,
            initials,
            search,
            size,
            cursor,
            live: None,
            part: 0,
            results: vec![],
            matches: ListState::new(0, ListAlignment::Top, px(900.)),
            passage: None,
            history: vec![],
            testament: None,
            scroll: ScrollHandle::new(),
            show_matches: false,
        }
    }
    pub fn live_index(&self) -> Option<usize> {
        self.live
    }
    fn shelf(&self) -> Vec<(String, String, String, String)> {
        shelf(&self.own, &self.got)
    }
    /// Reference that the monitor arrows start from.
    pub fn position(&self) -> String {
        let i = self.live.unwrap_or(self.cursor);
        let count = self.look.pages(&self.bible.verses[i].text).len();
        let name = self.bible.reference(i);
        if count > 1 {
            // The operator must know that the verse goes on.
            format!("{name} · {}/{count}", self.part.min(count - 1) + 1)
        } else {
            name
        }
    }
    /// Keep the previous verse in view above the chosen one.
    fn reveal(&self) {
        let row = self.cursor - self.bible.chapter(self.cursor).start;
        self.scroll.scroll_to_top_of_item(row.saturating_sub(1));
    }
    fn go(&mut self, i: usize) {
        self.cursor = i;
        self.show_matches = false;
        self.reveal();
    }
    pub fn content(&self, i: usize) -> String {
        self.content_as(&self.look, i)
    }
    pub fn content_as(&self, look: &crate::look::Look, i: usize) -> String {
        let parts = look.pages(&self.bible.verses[i].text);
        let part = self.part.min(parts.len() - 1);
        let tag = if parts.len() > 1 {
            format!("{}/{}", part + 1, parts.len())
        } else {
            String::new()
        };
        let reference = self.bible.reference(i);
        look.text(parts[part], &reference, &self.short, &tag)
    }
    /// What the projection holds if it still shows the Bible.
    pub fn live_text(&self) -> Option<String> {
        self.live.map(|i| self.content(i))
    }
    fn adjacent(&self, forward: bool) -> Option<(usize, usize)> {
        let Some(i) = self.live else {
            return Some((self.cursor, 0));
        };
        if forward && self.part + 1 < self.look.pages(&self.bible.verses[i].text).len() {
            return Some((i, self.part + 1));
        }
        if !forward && self.part > 0 {
            return Some((i, self.part - 1));
        }
        let next = self.bible.step(i, forward)?;
        let part = if forward {
            0
        } else {
            self.look.pages(&self.bible.verses[next].text).len() - 1
        };
        Some((next, part))
    }
}
/// Groups of books, with the color of their mark.
const GROUPS: [(&str, u32, std::ops::Range<usize>); 10] = [
    ("Ley", 0xf2b65c, 0..5),
    ("Históricos", 0x7cc7ff, 5..17),
    ("Poesía", 0xc79bff, 17..22),
    ("Prof. mayores", 0xff9d8a, 22..27),
    ("Prof. menores", 0x7fdca4, 27..39),
    ("Evangelios", 0xf2b65c, 39..43),
    ("Historia", 0x7cc7ff, 43..44),
    ("Pablo", 0xc79bff, 44..57),
    ("Cartas", 0x7fdca4, 57..65),
    ("Profecía", 0xff9d8a, 65..66),
];
/// Every version in the order of the list: id, abbreviation, name and credit.
fn shelf(
    own: &[(i64, String, String, String)],
    got: &[String],
) -> Vec<(String, String, String, String)> {
    let base = (
        versions::BASE.into(),
        "RV 1909".into(),
        "Reina-Valera 1909".into(),
        "Español · Dominio público".into(),
    );
    let mut list: Vec<(String, String, String, String)> = own
        .iter()
        .map(|(id, name, short, language)| {
            let language = if language.is_empty() {
                versions::LANGUAGES[3]
            } else {
                language
            };
            (
                format!("own:{id}"),
                short.clone(),
                name.clone(),
                format!("{language} · Importada por la iglesia"),
            )
        })
        .chain([base])
        .chain(
            versions::FREE
                .iter()
                .filter(|v| got.iter().any(|id| id == v.id))
                .map(|v| (v.id.into(), v.short.into(), v.name.into(), v.credit.into())),
        )
        .collect();
    // Stable, so the ones of the church stay first in their language.
    list.sort_by_key(|v| versions::LANGUAGES.iter().position(|l| v.3.starts_with(l)));
    list
}
enum Source {
    Base,
    Free(&'static versions::Free, Vec<u8>),
    Own(Vec<u8>),
}
impl Source {
    fn open(self) -> Result<Bible, String> {
        Ok(match self {
            Self::Base => Bible::load(),
            Self::Free(v, data) => v.open(&data)?,
            Self::Own(data) => Bible::with(&versions::unpack(&data)?, false),
        })
    }
}
fn source(db: &Library, id: &str) -> Result<Source, String> {
    if let Some(row) = id.strip_prefix("own:") {
        let row = row.parse().map_err(|_| "Biblia no disponible")?;
        return db.bible(row).map(Source::Own).map_err(|e| e.to_string());
    }
    let Some(v) = versions::FREE.iter().find(|v| v.id == id) else {
        return Ok(Source::Base);
    };
    let data = db.download(id).map_err(|e| e.to_string())?;
    Ok(Source::Free(v, data))
}
/// 4218 as «4.218».
fn thousands(n: usize) -> String {
    if n < 1000 {
        return n.to_string();
    }
    format!("{}.{:03}", n / 1000, n % 1000)
}
impl Workspace {
    /// Reading a version takes a moment, so the window never waits for it.
    fn open_version(&mut self, id: String, short: String, cx: &mut Context<Self>) {
        if self.reader.loading {
            return;
        }
        let source = match source(&self.db, &id) {
            Ok(v) => v,
            Err(e) => {
                self.notice = e;
                return;
            }
        };
        self.reader.loading = true;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { source.open() })
                .await;
            let _ = this.update(cx, |this, cx| {
                let r = &mut this.reader;
                r.loading = false;
                match result {
                    Ok(bible) => {
                        // The projection keeps its text until the operator chooses a verse.
                        r.bible = bible;
                        r.short = short;
                        r.version = id;
                        r.part = 0;
                        r.passage = None;
                        r.results.clear();
                        r.matches.reset(0);
                        r.show_matches = false;
                        r.reveal();
                        if let Err(e) = this.db.store("bible", &this.reader.version) {
                            this.notice = e;
                        }
                    }
                    Err(e) => this.notice = e,
                }
                cx.notify()
            });
        })
        .detach();
    }
    fn fetch_bible(&mut self, n: usize, cx: &mut Context<Self>) {
        let Some(v) = versions::FREE.get(n) else {
            return;
        };
        if self.reader.fetching.contains(&v.id) {
            return;
        }
        self.reader.fetching.push(v.id);
        self.notice.clear();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { lumina::ebible::download(v).map(|text| versions::pack(&text)) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.reader.fetching.retain(|id| *id != v.id);
                let saved = result
                    .and_then(|body| this.db.add_download(v.id, &body).map_err(|e| e.to_string()));
                this.notice = match saved {
                    Ok(()) => {
                        this.reader.got.push(v.id.into());
                        format!("{} descargada. Ya funciona sin internet.", v.name)
                    }
                    Err(e) => e,
                };
                cx.notify()
            });
        })
        .detach();
    }
    fn save_template(&mut self, cx: &mut Context<Self>) {
        let folder = dirs::document_dir()
            .or(dirs::home_dir())
            .unwrap_or_default();
        let path = cx.prompt_for_new_path(&folder, Some("plantilla-biblia.json"));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = path.await else {
                return;
            };
            let saved = std::fs::write(&path, versions::TEMPLATE);
            let _ = this.update(cx, |this, cx| {
                this.notice = match saved {
                    Ok(()) => "Plantilla guardada. Complétala y añádela aquí.".into(),
                    Err(e) => format!("No se pudo guardar la plantilla: {e}"),
                };
                cx.notify()
            });
        })
        .detach();
    }
    fn import_bible(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.reader.picker = Some(Picker::Version);
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Importar Biblia".into()),
        });
        cx.spawn_in(w, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| this.import_bibles(paths, cx));
        })
        .detach();
    }
    pub fn import_bibles(&mut self, paths: Vec<std::path::PathBuf>, cx: &mut Context<Self>) {
        self.notice.clear();
        self.reader.importing = paths.len();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let mut errors = vec![];
            let mut last = None;
            for path in paths {
                let file = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                let name = file.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let size = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
                        if size > 64 << 20 {
                            return Err("El archivo es demasiado grande".to_owned());
                        }
                        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
                        let bible = versions::import(&bytes, &name)?;
                        let body = versions::pack(&bible.text);
                        Ok((bible, body))
                    })
                    .await;
                let saved = this.update(cx, |this, _| {
                    let (bible, body) = result?;
                    let id = this
                        .db
                        .add_bible(&bible.name, &bible.short, bible.language, &body)
                        .map_err(|e| e.to_string())?;
                    this.reader.own = this.db.bibles().map_err(|e| e.to_string())?;
                    Ok::<_, String>((id, bible))
                });
                match saved {
                    Ok(Ok(v)) => last = Some(v),
                    Ok(Err(e)) => errors.push(format!("{file}: {e}.")),
                    Err(_) => return,
                }
            }
            let _ = this.update(cx, |this, cx| {
                this.reader.importing = 0;
                this.notice = errors.join(" ");
                if let Some((id, bible)) = last {
                    if errors.is_empty() {
                        this.notice =
                            format!("{} importada con {} versículos.", bible.name, bible.verses);
                    }
                    this.open_version(format!("own:{id}"), bible.short, cx);
                }
                cx.notify()
            });
        })
        .detach();
    }
    pub fn read_bible(&mut self, command: Command, w: &mut Window, cx: &mut Context<Self>) {
        self.services.open = false;
        self.page = Page::Bible;
        let open = self.output.is_some() || matches!(command, Command::Project(_));
        // The list stays still under the pointer, or a double click would hit another verse.
        let still = !open && matches!(command, Command::Choose(_));
        let waits: &[u64] = if still { &[] } else { &[30, 120] };
        // Row heights of a chapter are only known after its first layout.
        cx.spawn_in(w, async move |this, cx| {
            for &wait in waits {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(wait))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.reader.reveal();
                    cx.notify()
                });
            }
        })
        .detach();
        let r = &mut self.reader;
        let previous = r.picker.take();
        let removing = r.removing.take();
        let naming = r.naming.take();
        let (index, part) = match command {
            Command::Group(group) => {
                r.group = group;
                return;
            }
            Command::Mark(pinned) => {
                let list = &mut r.marks[pinned as usize];
                let enable = !list.contains(&r.cursor);
                if let Err(e) = self.db.set_bookmark(pinned, r.cursor, enable) {
                    self.notice = e.to_string();
                    return;
                }
                list.retain(|i| *i != r.cursor);
                if enable {
                    list.insert(0, r.cursor);
                    r.group = 1 + pinned as usize;
                }
                return;
            }
            Command::Version(n) => {
                if let Some((id, short, ..)) = r.shelf().into_iter().nth(n) {
                    self.open_version(id, short, cx);
                }
                return;
            }
            Command::Remove(n) => {
                r.picker = Some(Picker::Version);
                let Some((id, _, name, _)) = r.shelf().into_iter().nth(n) else {
                    return;
                };
                if id == versions::BASE {
                    return;
                }
                if removing.as_ref() != Some(&id) {
                    r.removing = Some(id);
                    return;
                }
                let own = id.strip_prefix("own:").and_then(|v| v.parse().ok());
                let saved = if let Some(row) = own {
                    self.db.remove_bible(row).map_err(|e| e.to_string())
                } else {
                    self.db.remove_download(&id).map_err(|e| e.to_string())
                };
                if let Err(e) = saved {
                    self.notice = e;
                    return;
                }
                match own {
                    Some(row) => r.own.retain(|b| b.0 != row),
                    None => r.got.retain(|v| *v != id),
                }
                let active = r.version == id;
                self.notice = format!("{name} eliminada de este equipo.");
                if active {
                    self.open_version(versions::BASE.into(), "RV 1909".into(), cx);
                }
                return;
            }
            Command::Rename(n) => {
                r.picker = Some(Picker::Version);
                let Some((id, short, name, _)) = r.shelf().into_iter().nth(n) else {
                    return;
                };
                r.naming = id.strip_prefix("own:").and_then(|v| v.parse().ok());
                r.name.update(cx, |s, cx| s.set_value(name, w, cx));
                r.initials.update(cx, |s, cx| {
                    s.set_value(short, w, cx);
                    s.focus(w, cx)
                });
                return;
            }
            Command::SaveName => {
                r.picker = Some(Picker::Version);
                let Some(id) = naming else {
                    return;
                };
                let read = |field: &Entity<InputState>, most: usize| -> String {
                    field.read(cx).value().trim().chars().take(most).collect()
                };
                let (name, short) = (read(&r.name, 60), read(&r.initials, 12));
                let repeated = r.own.iter().any(|b| b.0 != id && b.1 == name);
                if name.is_empty() || short.is_empty() || repeated {
                    r.naming = naming;
                    self.notice = if repeated {
                        "Ya hay otra Biblia con ese nombre.".into()
                    } else {
                        "Escribe el nombre y la sigla.".into()
                    };
                    return;
                }
                if let Err(e) = self.db.rename_bible(id, &name, &short) {
                    r.naming = naming;
                    self.notice = e.to_string();
                    return;
                }
                w.blur();
                if r.version == format!("own:{id}") {
                    r.short = short.clone();
                }
                if let Some(b) = r.own.iter_mut().find(|b| b.0 == id) {
                    b.1 = name;
                    b.2 = short;
                }
                self.notice.clear();
                return;
            }
            Command::Fetch(n) => {
                r.picker = Some(Picker::Version);
                return self.fetch_bible(n, cx);
            }
            Command::Template => {
                r.picker = Some(Picker::Version);
                return self.save_template(cx);
            }
            Command::Import => return self.import_bible(w, cx),
            Command::LookTab(tag) => {
                r.picker = Some(Picker::Look);
                r.tag_tab = tag;
                return;
            }
            Command::Look(look) => {
                r.picker = Some(Picker::Look);
                return self.set_look(look, w, cx);
            }
            Command::Pick(Picker::Look) if previous != Some(Picker::Look) => {
                r.picker = Some(Picker::Look);
                self.notice.clear();
                return self.sync_look(w, cx);
            }
            Command::Pick(kind) => {
                r.testament = None;
                w.blur();
                r.search.update(cx, |s, cx| s.set_value("", w, cx));
                r.show_matches = false;
                if previous != Some(kind) {
                    r.picker = Some(kind);
                }
                return;
            }
            Command::Testament(new) => {
                let same = previous == Some(Picker::Book) && r.testament == Some(new);
                w.blur();
                r.search.update(cx, |s, cx| s.set_value("", w, cx));
                r.show_matches = false;
                r.testament = Some(new);
                r.picker = (!same).then_some(Picker::Book);
                return;
            }
            Command::SelectAt(index, next) => {
                r.go(index);
                r.picker = Some(next);
                return;
            }

            Command::Search => {
                r.search.update(cx, |s, cx| {
                    s.set_value("", w, cx);
                    s.focus(w, cx)
                });
                r.show_matches = false;
                return;
            }
            Command::Return => {
                w.blur();
                r.search.update(cx, |s, cx| s.set_value("", w, cx));
                r.go(r.live.unwrap_or(r.cursor));
                return;
            }
            Command::Step(forward) => {
                let next = if open {
                    r.adjacent(forward)
                } else {
                    r.bible.step(r.cursor, forward).map(|i| (i, 0))
                };
                let Some(next) = next else {
                    return;
                };
                next
            }
            Command::Browse(i) => {
                w.blur();
                r.search.update(cx, |s, cx| s.set_value("", w, cx));
                r.go(i);
                return;
            }
            Command::Chapter(forward) => {
                let range = r.bible.chapter(r.cursor);
                let next = if forward {
                    range.end
                } else {
                    range.start.saturating_sub(1)
                };
                if next < r.bible.verses.len() {
                    w.blur();
                    r.search.update(cx, |s, cx| s.set_value("", w, cx));
                    r.go(r.bible.chapter(next).start);
                }
                return;
            }
            Command::Project(i) | Command::Choose(i) => (i, 0),
        };
        if r.bible.verses[index].text.is_empty() {
            self.notice =
                "Versículo sin texto en esta edición. La proyección no ha cambiado.".into();
            return;
        }
        w.blur();
        if !r
            .passage
            .as_ref()
            .is_some_and(|range| range.contains(&index))
        {
            r.search.update(cx, |s, cx| s.set_value("", w, cx));
        }
        r.part = part;
        if !open {
            r.live = None;
            if still {
                r.cursor = index;
                r.show_matches = false;
            } else {
                r.go(index);
            }
            return;
        }
        r.go(index);
        r.live = Some(index);
        r.history.retain(|v| v.0 != index);
        r.history
            .insert(0, (index, chrono::Local::now().format("%H:%M").to_string()));
        r.history.truncate(100);
        let text = r.content(index);
        let style = r.look.projected();
        let next = r
            .adjacent(true)
            .and_then(|(i, part)| {
                r.look
                    .pages(&r.bible.verses[i].text)
                    .get(part)
                    .map(|s| format!("{}  ·  {}", r.bible.reference(i), s))
            })
            .unwrap_or_default();
        self.live_song = None;
        self.show_text(text, next, "Biblia".into(), style, vec![], cx);
    }

    /// Both testaments side by side, in columns of the same width.
    fn book_chooser(&self, wide: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let r = &self.reader;
        let current = r.bible.verses[r.cursor].book;
        let mut halves = row()
            .id("books")
            .flex_1()
            .min_h_0()
            .items_start()
            .gap_4()
            .overflow_y_scroll();
        for (new, name, books, columns) in [
            (false, "Antiguo Testamento", 0..39, if wide { 4 } else { 3 }),
            (true, "Nuevo Testamento", 39..66, if wide { 3 } else { 2 }),
        ] {
            if r.testament.is_some_and(|only| only != new) {
                continue;
            }
            let alone = r.testament.is_some();
            let columns = match (alone, wide) {
                (true, true) => 6,
                (true, false) => 5,
                _ => columns,
            };
            let mut legend = row().flex_none().flex_wrap().gap_x(px(6.)).gap_y_0();
            for (label, color, _) in GROUPS.iter().filter(|g| books.contains(&g.2.start)) {
                legend = legend.child(
                    row()
                        .gap(px(3.))
                        .child(dot(*color).size(px(6.)))
                        .child(muted(*label).text_size(px(10.))),
                );
            }
            let mut half = col()
                .min_w_0()
                .gap(px(5.))
                .child(title(name).text_size(px(15.)).line_height(px(20.)))
                .child(legend);
            half.style().flex_grow = Some(columns as f32);
            half.style().flex_basis = Some(px(0.).into());
            let books: Vec<_> = books.collect();
            for line in books.chunks(columns) {
                let mut cells = row().flex_none().w_full().gap(px(5.));
                for n in 0..columns {
                    let mut cell = div().flex_1().min_w_0();
                    if let Some(&book) = line.get(n)
                        && let Some(first) = r.bible.lookup(book, 1, 1)
                    {
                        let color = GROUPS
                            .iter()
                            .find(|g| g.2.contains(&book))
                            .map_or(EDGE, |g| g.1);
                        cell = cell.child(
                            self.press(
                                ("book", book),
                                book == current,
                                Action::Bible(Command::SelectAt(first, Picker::Chapter)),
                                cx,
                            )
                            .w_full()
                            .h(px(if wide { 34. } else { 30. }))
                            .px(px(7.))
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_size(px(13.))
                            .child(
                                div()
                                    .w(px(3.))
                                    .h(px(16.))
                                    .flex_none()
                                    .rounded_full()
                                    .bg(rgb(color)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(r.bible.books[book].name),
                            ),
                        );
                    }
                    cells = cells.child(cell);
                }
                half = half.child(cells);
            }
            halves = halves.child(half);
        }
        halves
    }
    fn number_chooser(&self, verses: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let r = &self.reader;
        let b = &r.bible;
        let here = &b.verses[r.cursor];
        let name = b.books[here.book].name;
        let (label, choices): (_, Vec<_>) = if verses {
            let list = b
                .chapter(r.cursor)
                .map(|i| (b.verses[i].number, Command::Choose(i)));
            (
                format!("{name} {} · Versículo", here.chapter),
                list.collect(),
            )
        } else {
            let list = (1..=150).filter_map(|ch| {
                Some((
                    ch,
                    Command::SelectAt(b.lookup(here.book, ch, 1)?, Picker::Verse),
                ))
            });
            (format!("{name} · Capítulo"), list.collect())
        };
        let current = if verses { here.number } else { here.chapter };
        let mut grid = div().flex().flex_wrap().gap(px(6.));
        for (n, command) in choices {
            grid = grid.child(
                self.press(
                    ("number-choice", n as usize),
                    n == current,
                    Action::Bible(command),
                    cx,
                )
                .w(px(52.))
                .h(px(38.))
                .px_0()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(14.))
                .child(n.to_string()),
            );
        }
        col()
            .id(("numbers", verses as usize))
            .flex_1()
            .min_h_0()
            .gap_2()
            .overflow_y_scroll()
            .child(
                title(label)
                    .flex_none()
                    .text_size(px(15.))
                    .line_height(px(20.)),
            )
            .child(grid)
    }

    fn bible_side(&self, cx: &mut Context<Self>) -> Div {
        if self.services.side {
            return self.service_side(cx);
        }
        let r = &self.reader;
        let b = &r.bible;
        let previous = r.history.get(1).map(|v| v.0);
        let mut groups = col().flex_none().gap_0();
        if let Some(i) = previous {
            groups = groups.child(
                self.entry(
                    "previous-passage",
                    "back",
                    0xf3f5fb,
                    "Pasaje anterior",
                    false,
                    Action::Bible(Command::Browse(i)),
                    cx,
                )
                .child(muted(b.reference(i))),
            );
        }
        for (n, symbol, label) in [
            (0, "clock", "Historial"),
            (1, "star", "Favoritos"),
            (2, "pin", "Fijados"),
        ] {
            groups = groups.child(
                self.entry(
                    ("group", n),
                    symbol,
                    0xf3f5fb,
                    label,
                    r.group == n && n > 0,
                    Action::Bible(Command::Group(n)),
                    cx,
                )
                .child(studio::chevron()),
            );
        }
        let current = r.live_index().filter(|_| self.output.is_some());
        let entries: Vec<(usize, String)> = if r.group == 0 {
            r.history.iter().cloned().collect()
        } else {
            r.marks[r.group - 1]
                .iter()
                .map(|i| (*i, String::new()))
                .collect()
        };
        let mut passages = col().id("history").flex_1().overflow_y_scroll().gap_0();
        if entries.is_empty() {
            passages = passages.child(
                muted(if r.group == 0 {
                    "Los pasajes que proyectes aparecen aquí."
                } else {
                    "Sin pasajes guardados."
                })
                .px_2()
                .whitespace_normal(),
            );
        }
        for (i, time) in entries {
            passages = passages.child(
                self.entry(
                    ("history", i),
                    "bible",
                    MUTED,
                    b.reference(i),
                    current == Some(i),
                    Action::Bible(Command::Browse(i)),
                    cx,
                )
                .child(muted(time)),
            );
        }
        let mut books = col().flex_none().gap_0();
        for (new, label) in [(false, "Antiguo Testamento"), (true, "Nuevo Testamento")] {
            books = books.child(
                self.entry(
                    ("testament", new as usize),
                    "folder",
                    0xf3f5fb,
                    label,
                    r.picker == Some(Picker::Book) && r.testament == Some(new),
                    Action::Bible(Command::Testament(new)),
                    cx,
                )
                .child(studio::chevron()),
            );
        }
        studio::sidebar()
            .child(self.library_tabs(cx))
            .child(groups)
            .child(rule())
            .child(eyebrow(["HISTORIAL DE HOY", "FAVORITOS", "FIJADOS"][r.group]).px_1())
            .child(passages)
            .child(rule())
            .child(eyebrow("LIBROS").px_1())
            .child(books)
    }
    /// Window to choose, add and remove Bibles. The page behind stays as it was.
    pub fn bibles_window(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let r = &self.reader;
        if self.page != Page::Bible || r.picker != Some(Picker::Version) {
            return None;
        }
        let mut list = col().gap_0().flex_1().id("versions").overflow_y_scroll();
        let mut group = String::new();
        for (n, (id, short, name, credit)) in r.shelf().into_iter().enumerate() {
            let (language, credit) = credit.split_once(" · ").unwrap_or((&credit, ""));
            if group != language {
                group = language.to_owned();
                list = list.child(
                    eyebrow(group.to_uppercase())
                        .flex_none()
                        .px_3()
                        .pb_1()
                        .when(n > 0, |el| el.pt_4()),
                );
            }
            let active = id == r.version;
            let asking = r.removing.as_ref() == Some(&id);
            let imported = id.starts_with("own:");
            if r.naming.is_some_and(|own| id == format!("own:{own}")) {
                list = list.child(
                    row()
                        .flex_none()
                        .px_3()
                        .py_2()
                        .gap_2()
                        .border_b_1()
                        .border_color(rgb(EDGE))
                        .bg(rgb(0x18233c))
                        .child(div().w(px(110.)).child(level_field(&r.initials)))
                        .child(div().flex_1().min_w_0().child(level_field(&r.name)))
                        .child(level(self.button(
                            "version-save",
                            "Guardar",
                            true,
                            Action::Bible(Command::SaveName),
                            cx,
                        ))),
                );
                continue;
            }
            let rename = (imported && !asking).then(|| {
                self.symbol(
                    ("version-rename", n),
                    "edit",
                    "Cambiar el nombre y la sigla",
                    false,
                    Action::Bible(Command::Rename(n)),
                    cx,
                )
            });
            let remove = (id != versions::BASE).then(|| {
                let action = Action::Bible(Command::Remove(n));
                if asking {
                    let label = "Eliminar del equipo";
                    self.button(("version-sure", n), label, false, action, cx)
                        .text_color(rgb(0xffb4b4))
                        .border_color(rgb(0x7d3039))
                } else {
                    self.symbol(
                        ("version-remove", n),
                        "trash",
                        "Eliminar esta Biblia",
                        false,
                        action,
                        cx,
                    )
                }
            });
            let line = row()
                .flex_none()
                .pr_3()
                .gap_2()
                .border_b_1()
                .border_color(rgb(EDGE))
                .when(active, |el| el.bg(rgb(0x18233c)))
                .hover(|el| el.bg(rgb(0x1d2940)));
            list = list.child(
                line.child(
                    row()
                        .id(("version-row", n))
                        .flex_1()
                        .min_w_0()
                        .px_3()
                        .py(px(6.))
                        .gap_3()
                        .cursor_pointer()
                        .child(
                            div()
                                .w(px(76.))
                                .flex_none()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(short),
                        )
                        .child(
                            col()
                                .gap_0()
                                .flex_1()
                                .min_w_0()
                                .child(div().truncate().child(name))
                                .child(muted(credit.to_owned()).truncate()),
                        )
                        .when(active, |el| el.child(icon("check").size(px(14.))))
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.act(Action::Bible(Command::Version(n)), w, cx)
                        })),
                )
                .children(rename)
                .children(remove),
            );
        }
        let mut group = "";
        for (n, v) in versions::FREE.iter().enumerate() {
            if r.got.iter().any(|id| id == v.id) {
                continue;
            }
            let (language, credit) = v.credit.split_once(" · ").unwrap_or((v.credit, ""));
            if group != language {
                group = language;
                list = list.child(
                    eyebrow(format!("DISPONIBLES · {}", language.to_uppercase()))
                        .flex_none()
                        .px_3()
                        .pt_4()
                        .pb_1(),
                );
            }
            let busy = r.fetching.contains(&v.id);
            list = list.child(
                row()
                    .flex_none()
                    .px_3()
                    .py(px(6.))
                    .gap_3()
                    .border_b_1()
                    .border_color(rgb(EDGE))
                    .child(
                        div()
                            .w(px(76.))
                            .flex_none()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(MUTED))
                            .child(v.short),
                    )
                    .child(
                        col()
                            .gap_0()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().child(v.name))
                            .child(muted(format!("{credit} · {}", v.size)).truncate()),
                    )
                    .child(if busy {
                        row()
                            .flex_none()
                            .child(crate::interface::spin(v.id, 13.))
                            .child(muted("Descargando…"))
                    } else {
                        div().flex_none().child(self.button(
                            ("bible-fetch", n),
                            "Descargar",
                            false,
                            Action::Bible(Command::Fetch(n)),
                            cx,
                        ))
                    }),
            );
        }

        let close = Action::Bible(Command::Pick(Picker::Version));
        let panel = col()
            .id("bibles-panel")
            .occlude()
            .w(px(620.))
            .max_w_full()
            .h(px(520.))
            .max_h_full()
            .p_4()
            .gap_3()
            .rounded_lg()
            .border_1()
            .border_color(rgb(EDGE))
            .bg(rgb(PANEL))
            .shadow_lg()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                row()
                    .flex_none()
                    .child(title("Biblias").text_size(px(18.)).line_height(px(24.)))
                    .child(spacer())
                    .child(
                        self.tool(
                            "bible-look",
                            "type",
                            "Personalizar",
                            false,
                            Action::Bible(Command::Pick(Picker::Look)),
                            cx,
                        )
                        .h(px(30.))
                        .px_3(),
                    )
                    .child(
                        self.tool(
                            "bible-import",
                            "plus",
                            "Añadir Biblia",
                            true,
                            Action::Bible(Command::Import),
                            cx,
                        )
                        .h(px(30.))
                        .px_3(),
                    )
                    .child(
                        self.symbol("bibles-close", "close", "Cerrar", false, close, cx)
                            .h(px(30.)),
                    ),
            )
            .when(r.importing > 0, |el| {
                el.child(crate::interface::waiting(
                    "bible-wait",
                    if r.importing == 1 {
                        "Importando la Biblia…".to_owned()
                    } else {
                        format!("Importando {} biblias…", r.importing)
                    },
                ))
            })
            .child(list)
            .child(
                row()
                    .flex_none()
                    .gap_3()
                    .child(
                        muted("Añade biblias que tu iglesia tenga derecho a usar. Formatos: JSON de Adora, .txt, Zefania, OSIS, USFX, OpenSong, MyBible y MySword.")
                            .flex_1()
                            .min_w_0()
                            .whitespace_normal(),
                    )
                    .child(self.button(
                        "bible-template",
                        "Guardar plantilla",
                        false,
                        Action::Bible(Command::Template),
                        cx,
                    )),
            )
            .when(!self.notice.is_empty(), |el| {
                el.child(
                    div()
                        .flex_none()
                        .whitespace_normal()
                        .text_color(rgb(0xf4c866))
                        .child(self.notice.clone()),
                )
            });
        Some(
            div()
                .id("bibles-back-drop")
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .p_4()
                .bg(rgba(0x02040bb8))
                .on_click(cx.listener(move |this, _, w, cx| this.act(close, w, cx)))
                .child(panel),
        )
    }
    fn found_verse(&self, n: usize, cx: &mut Context<Self>) -> AnyElement {
        let r = &self.reader;
        let Some(&i) = r.results.get(n) else {
            return div().into_any_element();
        };
        let text = r.bible.verses[i].text.clone();
        let marked = HighlightStyle {
            color: Some(rgb(0xffde86).into()),
            background_color: Some(rgba(0xffde8626).into()),
            font_weight: Some(FontWeight::SEMIBOLD),
            ..Default::default()
        };
        let marks: Vec<_> = lumina::bible::marks(&text, &r.search.read(cx).value())
            .into_iter()
            .map(|part| (part, marked))
            .collect();
        div()
            .w_full()
            .pb_2()
            .child(
                card()
                    .id(("match", i))
                    .cursor_pointer()
                    .hover(|el| el.border_color(rgb(ACCENT)))
                    .child(title(r.bible.reference(i)))
                    .child(
                        div().whitespace_normal().child(
                            StyledText::new(SharedString::from(text)).with_highlights(marks),
                        ),
                    )
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.act(Action::Bible(Command::Browse(i)), w, cx)
                    })),
            )
            .into_any_element()
    }
    pub fn bible_view(&self, width: f32, cx: &mut Context<Self>) -> Div {
        let r = &self.reader;
        let b = &r.bible;
        let verse = &b.verses[r.cursor];
        let current = r.live.filter(|i| {
            self.output
                .as_ref()
                .is_some_and(|p| p.presented == p.seq && p.scene.visible() == r.content(*i))
        });
        let next = current
            .and_then(|_| r.adjacent(true).map(|pair| pair.0))
            .filter(|i| Some(*i) != current);
        // One bar: what to look for and in which version.
        let version = self
            .press(
                "version",
                r.picker == Some(Picker::Version),
                Action::Bible(Command::Pick(Picker::Version)),
                cx,
            )
            .h(px(30.))
            .px_3()
            .flex()
            .items_center()
            .gap_2()
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .when(r.loading, |el| {
                el.child(crate::interface::spin("version-wait", 13.))
            })
            .child(if r.loading {
                "Abriendo…".into()
            } else {
                r.short.clone()
            })
            .child(icon("down").size(px(10.)))
            .tooltip(|w, cx| Tooltip::new("Cambiar de versión de la Biblia").build(w, cx));
        let header = row().flex_none().child(
            Input::new(&r.search)
                .large()
                .rounded(px(10.))
                .text_size(px(15.))
                .cleanable(true)
                .prefix(icon("search").size(px(17.)).text_color(rgb(MUTED)).mr_1())
                .suffix(
                    row()
                        .gap_2()
                        .child(
                            muted("F3")
                                .px_1()
                                .rounded_sm()
                                .border_1()
                                .border_color(rgb(EDGE)),
                        )
                        .child(version),
                ),
        );
        let pick = |id: &'static str, label: String, kind: Picker, cx: &mut Context<Self>| {
            self.press(
                id,
                r.picker == Some(kind),
                Action::Bible(Command::Pick(kind)),
                cx,
            )
            .flex()
            .items_center()
            .gap_3()
            .child(label)
            .child(spacer())
            .child(icon("down").size(px(10.)))
        };
        let mut body = col().child(header).child(
            row()
                .flex_none()
                .child(pick(
                    "book",
                    b.books[verse.book].name.to_owned(),
                    Picker::Book,
                    cx,
                ))
                .child(pick(
                    "chapter",
                    format!("Capítulo {}", verse.chapter),
                    Picker::Chapter,
                    cx,
                ))
                .child(pick(
                    "number",
                    format!("Versículo {}", verse.number),
                    Picker::Verse,
                    cx,
                ))
                .child(self.symbol(
                    "chapter-prev",
                    "left",
                    "Capítulo anterior",
                    false,
                    Action::Bible(Command::Chapter(false)),
                    cx,
                ))
                .child(self.symbol(
                    "chapter-next",
                    "right",
                    "Capítulo siguiente",
                    false,
                    Action::Bible(Command::Chapter(true)),
                    cx,
                ))
                .child(spacer())
                .child(self.tool(
                    "bible-look",
                    "type",
                    "Personalizar",
                    r.picker == Some(Picker::Look),
                    Action::Bible(Command::Pick(Picker::Look)),
                    cx,
                ))
                .child(self.tool(
                    "service-add",
                    "plus",
                    "Añadir al servicio",
                    false,
                    Action::Service(service::Cmd::Add),
                    cx,
                )),
        );
        if let Some(kind) = r
            .picker
            .filter(|k| !matches!(k, Picker::Version | Picker::Look))
        {
            body = body.child(match kind {
                Picker::Book => self.book_chooser(width > 1360., cx),
                _ => self.number_chooser(kind == Picker::Verse, cx),
            });
        } else if r.show_matches {
            let hint = match r.results.len() {
                0 => "Sin resultados. Prueba «jn 4 1» o unas palabras del versículo.".into(),
                n => format!(
                    "{} versículos. Elige uno para leer el capítulo antes de proyectar.",
                    thousands(n)
                ),
            };
            body = body.child(muted(hint)).child(
                list(
                    r.matches.clone(),
                    cx.processor(|this, n: usize, _, cx| this.found_verse(n, cx)),
                )
                .flex_1()
                .min_h_0(),
            );
        } else {
            let pinned = r.marks[1].contains(&r.cursor);
            let starred = r.marks[0].contains(&r.cursor);
            let mark = |id: &'static str,
                        symbol: &'static str,
                        hint: &'static str,
                        pin: bool,
                        cx: &mut Context<Self>| {
                self.symbol(
                    id,
                    symbol,
                    hint,
                    false,
                    Action::Bible(Command::Mark(pin)),
                    cx,
                )
                .border_0()
                .bg(rgb(BG))
            };
            body = body.child(
                row()
                    .flex_none()
                    .child(
                        title(format!("{} {}", b.books[verse.book].name, verse.chapter))
                            .text_size(px(20.))
                            .line_height(px(26.)),
                    )
                    .child(
                        mark("pin", "pin", "Fijar el versículo elegido", true, cx)
                            .when(pinned, |el| el.bg(rgb(BLUE))),
                    )
                    .child(mark(
                        "star",
                        if starred { "star-on" } else { "star" },
                        "Añadir el versículo elegido a favoritos",
                        false,
                        cx,
                    ))
                    .child(spacer())
                    .child(self.softness(crate::fade::Kind::Text).mr_3())
                    .child(muted("Texto"))
                    .child(div().text_size(px(11.)).child("A"))
                    .child(div().w(px(100.)).child(Slider::new(&r.size)))
                    .child(div().text_size(px(17.)).child("A")),
            );
            let mut list = col()
                .gap_0()
                .flex_1()
                .id("verses")
                .rounded_sm()
                .bg(rgb(PANEL))
                .track_scroll(&r.scroll)
                .overflow_y_scroll();
            let size = r.size.read(cx).value().start();
            for i in b.chapter(r.cursor) {
                let v = &b.verses[i];
                let active = Some(i) == current;
                let selected =
                    i == r.cursor || r.passage.as_ref().is_some_and(|range| range.contains(&i));
                list = list.child(
                    row()
                        .id(("verse", i))
                        .w_full()
                        .min_w_0()
                        .flex_none()
                        .px_3()
                        .py(px(6.))
                        .border_b_1()
                        .border_color(rgb(if active { 0xb03842 } else { EDGE }))
                        .bg(rgb(if active {
                            0x451a24
                        } else if selected {
                            0x18233c
                        } else {
                            PANEL
                        }))
                        .cursor_pointer()
                        .hover(|el| el.bg(rgb(if active { 0x54202c } else { 0x1d2940 })))
                        .relative()
                        .when(active || selected, |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .top_0()
                                    .bottom_0()
                                    .w(px(3.))
                                    .bg(rgb(if active { 0xff3434 } else { ACCENT })),
                            )
                        })
                        .child(
                            div()
                                .w(px(28.))
                                .flex_none()
                                .text_size(px(size))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(if active || next == Some(i) {
                                    ACCENT
                                } else {
                                    0xf3f5fb
                                }))
                                .child(v.number.to_string()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .whitespace_normal()
                                .text_size(px(size))
                                .line_height(px(size * 1.3))
                                .child(div().w_full().whitespace_normal().child(
                                    if v.text.is_empty() {
                                        "Sin texto propio en esta edición".into()
                                    } else {
                                        SharedString::from(v.text.clone())
                                    },
                                )),
                        )
                        .when(active, |el| {
                            el.child(
                                row()
                                    .flex_none()
                                    .gap_1()
                                    .px_2()
                                    .py(px(2.))
                                    .rounded_md()
                                    .border_1()
                                    .border_color(rgb(0x7d3039))
                                    .bg(rgb(0x2b0f16))
                                    .text_size(px(10.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(interface::dot(0xff3434))
                                    .child("EN VIVO"),
                            )
                        })
                        .when(next == Some(i), |el| {
                            el.child(
                                div()
                                    .flex_none()
                                    .px_2()
                                    .rounded_sm()
                                    .bg(rgb(BLUE))
                                    .text_size(px(10.))
                                    .child("Siguiente"),
                            )
                        })
                        .on_click(cx.listener(move |this, e: &ClickEvent, w, cx| {
                            if e.click_count() < 2 {
                                this.act(Action::Bible(Command::Choose(i)), w, cx)
                            } else if this.output.is_none() {
                                this.act(Action::Bible(Command::Project(i)), w, cx)
                            }
                        })),
                );
            }
            body = body.child(list);
        }
        let side = self.bible_side(cx);
        let idle = self.in_panel(|| self.passage_preview(256. / 1920.));
        let monitor = self.live_panel(idle, Action::Bible(Command::Project(r.cursor)), cx);
        self.columns("bible-widths", side, body, monitor)
    }
}

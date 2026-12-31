use super::*;
use crate::projector::{Cut, Framing};
use gpui_component::menu::{ContextMenuExt, PopupMenu, PopupMenuItem};
use gpui_component::slider::{SliderEvent, SliderState};
use lumina::media::{Item, Media};
use std::path::PathBuf;

// Keep bundled artwork separate from user imports, playlists and library search.
/// The logo of Adora filling the screen, until the church has its own.
fn own_logo(root: &std::path::Path) -> (PathBuf, PathBuf) {
    let keep = |name: &str, data: &[u8]| {
        let path = root.join(name);
        if std::fs::metadata(&path).map(|m| m.len()).ok() != Some(data.len() as u64)
            && let Err(e) = std::fs::write(&path, data)
        {
            eprintln!("Logo: {e}");
        }
        path
    };
    (
        keep("adora-logo-v1.jpg", include_bytes!("../assets/logo.jpg")),
        keep(
            "adora-logo-v1-sm.jpg",
            include_bytes!("../assets/logo-sm.jpg"),
        ),
    )
}
fn landscapes(root: &std::path::Path) -> Vec<(PathBuf, PathBuf)> {
    const ART: &[(&[u8], &[u8])] = &[
        (
            include_bytes!("../assets/scenes/0.jpg"),
            include_bytes!("../assets/scenes/0-sm.jpg"),
        ),
        (
            include_bytes!("../assets/scenes/1.jpg"),
            include_bytes!("../assets/scenes/1-sm.jpg"),
        ),
        (
            include_bytes!("../assets/scenes/2.jpg"),
            include_bytes!("../assets/scenes/2-sm.jpg"),
        ),
        (
            include_bytes!("../assets/scenes/3.jpg"),
            include_bytes!("../assets/scenes/3-sm.jpg"),
        ),
        (
            include_bytes!("../assets/scenes/4.jpg"),
            include_bytes!("../assets/scenes/4-sm.jpg"),
        ),
        (
            include_bytes!("../assets/scenes/5.jpg"),
            include_bytes!("../assets/scenes/5-sm.jpg"),
        ),
        (
            include_bytes!("../assets/scenes/6.jpg"),
            include_bytes!("../assets/scenes/6-sm.jpg"),
        ),
        (
            include_bytes!("../assets/scenes/7.jpg"),
            include_bytes!("../assets/scenes/7-sm.jpg"),
        ),
        (
            include_bytes!("../assets/scenes/8.jpg"),
            include_bytes!("../assets/scenes/8-sm.jpg"),
        ),
        (
            include_bytes!("../assets/scenes/9.jpg"),
            include_bytes!("../assets/scenes/9-sm.jpg"),
        ),
        (
            include_bytes!("../assets/scenes/10.jpg"),
            include_bytes!("../assets/scenes/10-sm.jpg"),
        ),
        (
            include_bytes!("../assets/scenes/11.jpg"),
            include_bytes!("../assets/scenes/11-sm.jpg"),
        ),
        (
            include_bytes!("../assets/scenes/12.mp4"),
            include_bytes!("../assets/scenes/12-sm.jpg"),
        ),
        (
            include_bytes!("../assets/scenes/13.mp4"),
            include_bytes!("../assets/scenes/13-sm.jpg"),
        ),
    ];
    let cache = root.join("lumina-scenes-v1");
    if std::fs::create_dir_all(&cache).is_err() {
        return vec![];
    }
    ART.iter()
        .enumerate()
        .filter_map(|(i, (large, small))| {
            let ext = if i >= 12 { "video" } else { "jpg" };
            let file = cache.join(format!("{i}.{ext}"));
            let thumb = cache.join(format!("{i}-sm.jpg"));
            for (path, data) in [(&file, *large), (&thumb, *small)] {
                if std::fs::metadata(path).map(|m| m.len()).ok() != Some(data.len() as u64) {
                    std::fs::write(path, data).ok()?;
                }
            }
            Some((file, thumb))
        })
        .collect()
}
pub struct Gallery {
    art: Vec<(PathBuf, PathBuf)>,
    /// Built-in folder. False for mountains and true for moving scenes.
    builtins: Option<bool>,
    quick: usize,
    favorites: Vec<String>,
    /// Files that do not use the whole picture with bars.
    frames: std::collections::BTreeMap<String, Framing>,
    /// Videos that start later or end sooner than their file.
    pub cuts: std::collections::BTreeMap<String, Cut>,
    recent: Vec<String>,
    /// Picture of the church, shown while no song is chosen.
    logo: Option<String>,
    /// Full size and small.
    usual_logo: (PathBuf, PathBuf),
    pub table: bool,
    width: std::rc::Rc<std::cell::Cell<f32>>,
    bg_width: std::rc::Rc<std::cell::Cell<f32>>,
    videos_only: bool,
    filter: usize,
    pub root: PathBuf,
    pub items: Vec<Item>,
    folder: Option<String>,
    pub selected: Option<usize>,
    pub query: Entity<InputState>,
    size: Entity<SliderState>,
    busy: bool,
    bg_folder: Option<String>,
    pub bg_query: Entity<InputState>,
    bg_size: Entity<SliderState>,
    pub background: Option<PathBuf>,
}
#[derive(Clone, Copy)]
pub enum Command {
    BgFolder(Option<usize>),
    Builtin(bool),
    Quick(usize),
    Favorite(usize),
    Frame(usize, Framing),
    Trim(usize),
    /// Use this picture as the logo, or stop using it.
    Logo(usize),
    PickLogo,
    ShowLogo,
    /// Back to what the logo was covering.
    HideLogo,
    Table(bool),
    VideoFilter,
    Landscape(usize),
    Filter(usize),
    Background(usize),
    Import(bool),
    Select(usize),
    Folder(usize),
    Apply,
    Clear,
    Project,
    Restore,
}

impl Gallery {
    pub fn new(
        db: &Library,
        root: PathBuf,
        items: Vec<Item>,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Self {
        let bg_query = input("Buscar carpeta", 1, w, cx);
        let bg_size = cx.new(|_| {
            SliderState::new()
                .min(75.)
                .max(165.)
                .step(5.)
                .default_value(92.)
        });
        cx.subscribe(&bg_size, |_, _, _: &SliderEvent, cx| cx.notify())
            .detach();
        cx.observe(&bg_query, |_, _, cx| cx.notify()).detach();
        let query = input("Buscar archivos", 1, w, cx);
        let size = cx.new(|_| {
            SliderState::new()
                .max(300.)
                .min(120.)
                .step(10.)
                .default_value(150.)
        });
        cx.subscribe(&size, |_, _, _: &SliderEvent, cx| cx.notify())
            .detach();
        cx.observe(&query, |_, _, cx| cx.notify()).detach();
        let art = landscapes(&root);
        let background = art.first().map(|v| v.0.clone());
        Self {
            art,
            builtins: None,
            quick: 0,
            frames: db
                .setting("media_frames")
                .ok()
                .flatten()
                .unwrap_or_default(),
            cuts: db.setting("media_cuts").ok().flatten().unwrap_or_default(),
            favorites: db
                .setting("media_favorites")
                .ok()
                .flatten()
                .unwrap_or_default(),
            recent: db
                .setting("media_recent")
                .ok()
                .flatten()
                .unwrap_or_default(),
            usual_logo: own_logo(&root),
            logo: db.setting("logo").ok().flatten().unwrap_or_default(),
            table: false,
            width: Default::default(),
            bg_width: Default::default(),
            videos_only: false,
            filter: 0,
            root,
            bg_query,
            bg_size,
            bg_folder: None,
            items,
            folder: None,
            selected: None,
            query,
            size,
            busy: false,
            background,
        }
    }
}

impl Workspace {
    pub fn gallery_command(&mut self, cmd: Command, w: &mut Window, cx: &mut Context<Self>) {
        let base = self.base_scene();
        let mut shown = None;
        let g = &mut self.gallery;
        match cmd {
            Command::Filter(filter) => {
                g.filter = filter;
                g.selected = None;
                if filter == 3 {
                    g.folder = None;
                }
            }
            Command::VideoFilter => g.videos_only = !g.videos_only,
            Command::Builtin(motion) => {
                g.videos_only = false;
                g.builtins = Some(motion);
                g.bg_folder = None;
            }
            Command::BgFolder(index) => {
                g.builtins = None;
                g.bg_folder = index.map(|i| g.items[i].folder.clone());
            }
            Command::Table(on) => g.table = on,
            Command::Quick(n) => {
                g.quick = n;
                g.folder = None;
                g.selected = None;
                if n > 0 && g.filter == 3 {
                    g.filter = 0;
                }
            }
            Command::Favorite(i) => {
                let hash = g.items[i].hash.clone();
                let mut list = g.favorites.clone();
                if list.contains(&hash) {
                    list.retain(|h| *h != hash);
                } else {
                    list.push(hash);
                }
                match self.db.store("media_favorites", &list) {
                    Ok(()) => g.favorites = list,
                    Err(e) => self.notice = e,
                }
            }
            Command::Import(folder) => {
                if g.busy {
                    return;
                }
                let files = cx.prompt_for_paths(PathPromptOptions {
                    files: !folder,
                    directories: folder,
                    multiple: true,
                    prompt: Some("Importar".into()),
                });
                let root = g.root.clone();
                g.busy = true;
                cx.spawn_in(w,async move|this,cx|{
                    let paths=files.await;
                    let result=if let Ok(Ok(Some(paths)))=paths{
                        Some(cx.background_executor().spawn(async move{
                            let media=Media::open(&root)?;
                            let (added,failed)=media.add_paths(paths);
                            Ok::<_,String>((media.all()?,added,failed))
                        }).await)
                    }else{None};
                    let _=this.update_in(cx,|this,w,cx|{
                        this.gallery.busy=false;
                        match result{
                            Some(Ok((items,added,failed)))=>{
                                this.gallery.items=items;
                                this.gallery.selected=None;
                                this.gallery.folder=None;
                                this.gallery.query.update(cx,|s,cx|s.set_value("",w,cx));
                                this.notice=format!("{added} archivos nuevos · {failed} errores. Se omiten duplicados y formatos no compatibles.");
                            }
                            Some(Err(e))=>this.notice=e,
                            None=>{}
                        }
                        cx.notify();
                    });
                }).detach()
            }
            Command::Frame(i, frame) => {
                let item = &g.items[i];
                let (path, duration) = (item.path.clone(), item.duration);
                let mut frames = g.frames.clone();
                frames.insert(item.hash.clone(), frame);
                frames.retain(|_, v| *v != Framing::Whole);
                if frames == g.frames {
                    return;
                }
                if let Err(e) = self.db.store("media_frames", &frames) {
                    self.notice = e;
                    return;
                }
                g.frames = frames;
                let mut scene = base;
                if self.output.is_some() && scene.photo.as_ref() == Some(&path) {
                    if lumina::clips::video(&path) && !self.queue.done {
                        // Continue from the same moment with the other framing.
                        scene.offset_ms = self.elapsed(duration);
                        self.queue.frames = 0;
                        self.queue.serial += 1;
                        scene.token = self.queue.serial;
                    }
                    self.send_scene(scene, cx);
                }
            }
            Command::Select(i) => g.selected = Some(i),
            Command::Logo(i) => {
                let hash = g.items[i].hash.clone();
                let logo = (g.logo.as_ref() != Some(&hash)).then_some(hash);
                self.change_logo(logo, w, cx);
            }
            Command::HideLogo => {
                let empty = self
                    .output
                    .as_ref()
                    .is_some_and(|p| p.scene.text.is_empty());
                match self.selected {
                    // It opened with the logo: there is nothing below to return to.
                    Some(i) if empty => self.project_song(i, self.idx, cx),
                    _ => self.act(Action::Gallery(Command::Restore), w, cx),
                }
            }
            Command::PickLogo => {
                if g.busy {
                    return;
                }
                let files = cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: Some("Usar como logo".into()),
                });
                let root = g.root.clone();
                g.busy = true;
                cx.spawn_in(w, async move |this, cx| {
                    let path = match files.await {
                        Ok(Ok(Some(mut paths))) => paths.pop(),
                        _ => None,
                    };
                    let result = match path {
                        Some(path) => Some(
                            cx.background_executor()
                                .spawn(async move { Media::open(&root)?.add_logo(&path) })
                                .await,
                        ),
                        None => None,
                    };
                    let _ = this.update_in(cx, |this, w, cx| {
                        this.gallery.busy = false;
                        match result {
                            Some(Ok((items, hash))) => {
                                // The new list moves every position.
                                this.gallery.items = items;
                                this.gallery.selected = None;
                                this.gallery.folder = None;
                                this.change_logo(Some(hash), w, cx);
                            }
                            Some(Err(e)) => this.notice = e,
                            None => {}
                        }
                        cx.notify();
                    });
                })
                .detach()
            }
            Command::Trim(i) => {
                let item = &g.items[i];
                if !item.path.is_file() || item.duration < 2000 {
                    self.notice = "Este video no se puede recortar.".into();
                    return;
                }
                let cut = g.cut(Some(&item.path));
                self.trimmer = Some(trim::Trimmer::open(item, cut, cx));
            }
            Command::Folder(i) => {
                if g.filter == 3 {
                    g.filter = 0;
                }
                g.quick = 0;
                g.folder = Some(g.items[i].folder.clone());
                g.selected = None
            }
            Command::Landscape(_)
            | Command::Background(_)
            | Command::Apply
            | Command::Clear
            | Command::Project
            | Command::ShowLogo
            | Command::Restore => {
                let mut scene = base;
                match cmd {
                    Command::Landscape(i) => {
                        g.background = Some(g.art[i].0.clone());
                        scene.background = g.background.clone();
                        scene.style.background = None;
                        scene.photo = None;
                    }
                    Command::Restore => scene.photo = None,
                    Command::ShowLogo if g.logo_index().is_none() => {
                        scene.photo = Some(g.usual_logo.0.clone());
                        scene.audio = false;
                        scene.cut = Default::default();
                        scene.offset_ms = 0;
                        self.queue.playing = None;
                    }
                    Command::Clear => {
                        g.background = None;
                        scene.background = None;
                        scene.photo = None
                    }
                    _ => {
                        let i = match (cmd, g.selected) {
                            (Command::Background(i), _) => i,
                            (Command::ShowLogo, _) => match g.logo_index() {
                                Some(i) => i,
                                None => return,
                            },
                            (_, Some(i)) => i,
                            _ => return,
                        };
                        let item = &g.items[i];
                        if !item.path.is_file() {
                            self.notice = "No se encontró la copia local del archivo.".into();
                            return;
                        }
                        if matches!(cmd, Command::Project | Command::ShowLogo) {
                            scene.photo = Some(item.path.clone());
                            shown = Some(item.hash.clone());
                            self.queue.playing = None;
                            self.queue.done = false;
                            self.queue.serial += 1;
                            scene.token = self.queue.serial;
                            scene.repeat = matches!(cmd, Command::ShowLogo);
                            scene.audio = item.audio && !scene.repeat;
                            scene.paused = false;
                            scene.volume = self.queue.gain(cx);
                            scene.cut = g.cut(Some(&item.path));
                            scene.offset_ms = scene.cut.from;
                            self.queue.frames = 0;
                        } else {
                            scene.style.background = None;
                            g.background = Some(item.path.clone());
                            scene.background = g.background.clone();
                            scene.photo = None;
                        }
                    }
                }
                if self.output.is_some() || matches!(cmd, Command::Project | Command::ShowLogo) {
                    self.send_scene(scene, cx);
                    if let Some(hash) = shown {
                        self.touch_media(&hash);
                    }
                } else {
                    self.notice = "Fondo preparado para la próxima proyección.".into()
                }
            }
        }
    }
    fn media_side(&self, cx: &mut Context<Self>) -> Div {
        if self.services.side {
            return self.service_side(cx);
        }
        let g = &self.gallery;
        let mut quick = col().flex_none().gap_0();
        for (n, symbol, label) in [
            (0, "media", "Todos los archivos"),
            (1, "star", "Favoritos"),
            (2, "clock", "Recientes"),
        ] {
            quick = quick.child(
                self.entry(
                    ("media-quick", n),
                    symbol,
                    0xf3f5fb,
                    label,
                    n > 0 && g.quick == n,
                    Action::Gallery(Command::Quick(n)),
                    cx,
                )
                .child(studio::chevron()),
            );
        }
        let mut folders = col().id("folders").flex_1().gap_0().overflow_y_scroll();
        let names: std::collections::HashSet<&str> =
            g.items.iter().map(|v| v.folder.as_str()).collect();
        let mut order = 0;
        for (i, item) in g.items.iter().enumerate() {
            if i > 0 && g.items[i - 1].folder == item.folder {
                continue;
            }
            // A subfolder is indented only under a parent that is also listed.
            let (label, nested) = match item.folder.rsplit_once(" / ") {
                Some((parent, name)) if names.contains(parent) => (name, true),
                _ => (item.folder.as_str(), false),
            };
            if !nested {
                order += 1;
            }
            folders = folders.child(
                self.entry(
                    ("folder", i),
                    "folder",
                    studio::FOLDERS[(order + 2) % studio::FOLDERS.len()],
                    label.to_owned(),
                    g.folder.as_ref() == Some(&item.folder),
                    Action::Gallery(Command::Folder(i)),
                    cx,
                )
                .when(nested, |el| el.pl(px(24.)))
                .on_drag(queue::FolderDrag(item.folder.clone()), |d, _, _, cx| {
                    cx.new(|_| d.clone())
                }),
            );
        }
        studio::sidebar()
            .child(self.library_tabs(cx))
            .child(finder(&g.query))
            .child(quick)
            .child(
                row()
                    .flex_none()
                    .px_1()
                    .child(eyebrow("CARPETAS"))
                    .child(spacer())
                    .child(
                        self.symbol(
                            "import-folder",
                            "plus",
                            "Importar una carpeta",
                            false,
                            Action::Gallery(Command::Import(true)),
                            cx,
                        )
                        .border_0()
                        .h(px(18.)),
                    ),
            )
            .child(rule())
            .child(folders)
            .child(
                row()
                    .flex_none()
                    .child(
                        self.tool(
                            "deck",
                            "plus",
                            "Presentación",
                            false,
                            Action::Studio(studio::Cmd::Presentation),
                            cx,
                        )
                        .py(px(5.)),
                    )
                    .child(
                        self.tool(
                            "import-images",
                            if g.busy { "wait" } else { "import" },
                            if g.busy { "Importando…" } else { "Importar" },
                            true,
                            Action::Gallery(Command::Import(false)),
                            cx,
                        )
                        .flex_1()
                        .py(px(5.)),
                    ),
            )
    }
    pub fn gallery_view(&self, cx: &mut Context<Self>) -> Div {
        let g = &self.gallery;
        let query = g.query.read(cx).value().to_lowercase();
        const GAP: f32 = 8.;
        let size = fit(g.width.get(), g.size.read(cx).value().start(), GAP);
        let mut grid = div()
            .id("pictures")
            .size_full()
            .flex()
            .flex_wrap()
            .content_start()
            .overflow_y_scroll()
            .gap(px(if g.table { 2. } else { GAP }));
        let mut shown: Vec<usize> = (0..g.items.len())
            .filter(|&i| {
                let item = &g.items[i];
                let video = lumina::clips::video(&item.path);
                g.folder.as_ref().is_none_or(|f| f == &item.folder)
                    && item.name.to_lowercase().contains(&query)
                    && match g.filter {
                        1 => video,
                        2 => !video,
                        3 => false,
                        _ => true,
                    }
                    && match g.quick {
                        1 => g.favorites.contains(&item.hash),
                        2 => g.recent.contains(&item.hash),
                        _ => true,
                    }
            })
            .collect();
        if g.quick == 2 {
            shown.sort_by_key(|i| g.recent.iter().position(|h| *h == g.items[*i].hash));
        }
        let mut count = shown.len();
        for i in shown {
            let item = &g.items[i];
            let is_video = lumina::clips::video(&item.path);
            let on = g.selected == Some(i);
            let favorite = g.favorites.contains(&item.hash);
            let star = div()
                .id(("media-fav", i))
                .flex_none()
                .when(!favorite, |el| {
                    el.invisible().group_hover("media-card", |el| el.visible())
                })
                .child(
                    icon(if favorite { "star-on" } else { "star" })
                        .size(px(12.))
                        .text_color(rgb(if favorite { 0xffd16d } else { 0xf3f5fb })),
                )
                .on_click(cx.listener(move |this, _, w, cx| {
                    cx.stop_propagation();
                    this.act(Action::Gallery(Command::Favorite(i)), w, cx)
                }));
            let symbol = icon(if is_video { "film" } else { "media" }).size(px(12.));
            let name = div().flex_1().min_w_0().truncate().child(item.name.clone());
            let card = div()
                .id(("photo", i))
                .group("media-card")
                .cursor_pointer()
                .when(is_video, |el| {
                    el.on_drag(
                        queue::Drag {
                            from: None,
                            hash: item.hash.clone(),
                            name: item.name.clone(),
                        },
                        |d, _, _, cx| cx.new(|_| d.clone()),
                    )
                })
                .on_click(cx.listener(move |this, e: &ClickEvent, w, cx| {
                    this.act(Action::Gallery(Command::Select(i)), w, cx);
                    if e.click_count() == 2 {
                        this.act(Action::Gallery(Command::Project), w, cx)
                    }
                }));
            let card = if g.table {
                card.w_full().child(
                    row()
                        .h(px(30.))
                        .px_2()
                        .rounded_sm()
                        .bg(rgb(if on { BLUE } else { PANEL }))
                        .child(
                            img(item.thumb.clone())
                                .w(px(40.))
                                .h(px(23.))
                                .object_fit(ObjectFit::Cover),
                        )
                        .child(symbol)
                        .child(name)
                        .child(star)
                        .child(muted(item.folder.clone()))
                        .when(is_video, |el| {
                            el.child(muted(lumina::clips::clock(g.length(item))))
                        }),
                )
            } else {
                card.w(px(size))
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .h(px(size * 0.5625))
                            .rounded_md()
                            .overflow_hidden()
                            .border_2()
                            .border_color(rgb(if on { ACCENT } else { EDGE }))
                            .hover(|s| s.border_color(rgb(ACCENT)))
                            .child(
                                img(item.thumb.clone())
                                    .size_full()
                                    .object_fit(ObjectFit::Cover),
                            )
                            .when(on && is_video, |el| {
                                el.children(
                                    self.in_panel_video()
                                        .map(|v| div().absolute().inset_0().child(v)),
                                )
                            })
                            .child(div().absolute().top(px(5.)).right(px(5.)).child(star))
                            .when(is_video, |el| el.child(time_badge(g.length(item)))),
                    )
                    .child(row().h(px(20.)).gap_1().px_1().child(symbol).child(name))
            };
            // Each menu keeps its state under the name of its own wrapper.
            grid = grid.child(
                div()
                    .id(("photo-menu", i))
                    .when(g.table, |el| el.w_full())
                    .child(card.context_menu(self.media_menu(i, None, cx))),
            );
        }
        if g.folder.is_none() && g.quick == 0 && matches!(g.filter, 0 | 3) {
            for (i, deck) in self
                .songs
                .iter()
                .enumerate()
                .filter(|(_, s)| s.info.presentation && s.matches(&query))
            {
                count += 1;
                let line = row()
                    .h(px(20.))
                    .gap_1()
                    .px_1()
                    .child(icon("deck").size(px(12.)))
                    .child(div().flex_1().truncate().child(deck.title.clone()));
                let card = div().id(("deck", i)).cursor_pointer().on_click(cx.listener(
                    move |this, _, w, cx| this.act(Action::Studio(studio::Cmd::UseSong(i)), w, cx),
                ));
                grid = grid.child(if g.table {
                    card.w_full()
                        .child(line.h(px(30.)).px_2().rounded_sm().bg(rgb(PANEL)))
                } else {
                    card.w(px(size))
                        .child(
                            div()
                                .h(px(size * 0.5625))
                                .rounded_md()
                                .border_2()
                                .border_color(rgb(EDGE))
                                .hover(|s| s.border_color(rgb(ACCENT)))
                                .overflow_hidden()
                                .child(self.styled(&deck.slides[0], size / 1920., false)),
                        )
                        .child(line)
                });
            }
        }
        if count == 0 {
            grid = grid.child(
                col()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .child(icon("media").size(px(30.)).text_color(rgb(ACCENT)))
                    .child(muted(if g.items.is_empty() {
                        "Importa carpetas, imágenes y videos de este equipo."
                    } else {
                        "No hay archivos con estos filtros."
                    })),
            )
        }
        let place = match (&g.folder, g.quick) {
            (Some(name), _) => name.clone(),
            (_, 1) => "Favoritos".into(),
            (_, 2) => "Recientes".into(),
            _ => "Todos los archivos".into(),
        };
        let folder = g
            .folder
            .as_ref()
            .and_then(|name| g.items.iter().position(|v| &v.folder == name));
        let mut center = col()
            .child(
                row()
                    .flex_none()
                    .h(px(26.))
                    .child(icon("folder").size(px(18.)))
                    .child(title(place).text_size(px(16.)).min_w_0().truncate())
                    .child(muted(format!(
                        "{count} {}",
                        if count == 1 { "archivo" } else { "archivos" }
                    )))
                    .when_some(folder, |el, i| {
                        el.child(self.symbol(
                            "folder-list",
                            "plan",
                            "Añadir los videos de la carpeta a la lista",
                            false,
                            Action::Queue(queue::Cmd::Folder(i)),
                            cx,
                        ))
                    })
                    .child(spacer())
                    .when(!g.table, |el| el.child(sizer(&g.size, 96.)))
                    .child(
                        row()
                            .gap_0()
                            .child(self.symbol(
                                "as-grid",
                                "grid",
                                "Miniaturas",
                                !g.table,
                                Action::Gallery(Command::Table(false)),
                                cx,
                            ))
                            .child(self.symbol(
                                "as-list",
                                "plan",
                                "Lista",
                                g.table,
                                Action::Gallery(Command::Table(true)),
                                cx,
                            )),
                    ),
            )
            .child(
                row()
                    .flex_none()
                    .gap_3()
                    .child(
                        Self::segments().flex_1().min_w_0().children(
                            ["Todo", "Videos", "Imágenes", "Presentaciones"]
                                .into_iter()
                                .enumerate()
                                .map(|(i, label)| {
                                    self.segment(
                                        ("type", i),
                                        label,
                                        g.filter == i,
                                        Action::Gallery(Command::Filter(i)),
                                        cx,
                                    )
                                }),
                        ),
                    )
                    .child(self.softness(crate::fade::Kind::Media)),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(measure(&g.width))
                    .child(grid),
            );
        if let Some(item) = g.selected.and_then(|i| g.items.get(i)) {
            let i = g.selected.unwrap_or_default();
            let video = lumina::clips::video(&item.path);
            center = center.child(
                row()
                    .flex_none()
                    .mb_1()
                    .p_1()
                    .pl_2()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(EDGE))
                    .bg(rgb(PANEL))
                    .child(icon(if video { "film" } else { "media" }))
                    .child(div().min_w_0().truncate().child(item.name.clone()))
                    .when(video, |el| {
                        el.child(muted(lumina::clips::clock(g.length(item))))
                    })
                    .child(spacer())
                    .when(!video, |el| el.child(muted("Doble clic para proyectar")))
                    .child(self.symbol(
                        "service-add",
                        "plus",
                        "Añadir al servicio",
                        false,
                        Action::Service(service::Cmd::Add),
                        cx,
                    ))
                    .when(video, |el| {
                        el.child(self.tool(
                            "trim",
                            "scissors",
                            "Recorte y portada",
                            !g.cuts.is_empty() && g.cuts.contains_key(&item.hash),
                            Action::Gallery(Command::Trim(i)),
                            cx,
                        ))
                        .child(self.symbol(
                            "add-clip",
                            "plan",
                            "Añadir a la lista de reproducción",
                            false,
                            Action::Queue(queue::Cmd::Add(i)),
                            cx,
                        ))
                    })
                    .child(self.tool(
                        "use",
                        "media",
                        "Usar como fondo",
                        false,
                        Action::Gallery(Command::Apply),
                        cx,
                    ))
                    .child(
                        self.tool(
                            "show",
                            "play",
                            "Proyectar",
                            true,
                            Action::Gallery(Command::Project),
                            cx,
                        )
                        .px_4(),
                    ),
            );
        }
        let idle = match g.selected.and_then(|i| g.items.get(i)) {
            Some(item) => media_preview(&item.thumb, g.frame(Some(&item.path)))
                .children(self.in_panel_video()),
            None => self.in_panel(|| self.visual("", false)),
        };
        let side = self.media_side(cx);
        let open = if g.selected.is_some() {
            Action::Gallery(Command::Project)
        } else {
            Action::Screens(screens::Cmd::Panel)
        };
        let monitor = self.live_panel(idle, open, cx);
        self.columns("media-widths", side, center, monitor)
    }
}

impl Gallery {
    pub fn frame(&self, path: Option<&std::path::Path>) -> Framing {
        // A logo takes the whole screen unless another framing was chosen for it.
        let usual = if path.is_some_and(|p| self.is_logo(p)) {
            Framing::Fill
        } else {
            Framing::default()
        };
        path.and_then(|p| self.items.iter().find(|v| v.path == p))
            .and_then(|v| self.frames.get(&v.hash))
            .copied()
            .unwrap_or(usual)
    }
    pub fn cut(&self, path: Option<&std::path::Path>) -> Cut {
        if self.cuts.is_empty() {
            return Cut::default();
        }
        path.and_then(|p| self.items.iter().find(|v| v.path == p))
            .and_then(|v| self.cuts.get(&v.hash))
            .copied()
            .unwrap_or_default()
    }
    /// How long a video lasts once trimmed.
    pub fn length(&self, item: &Item) -> u64 {
        let cut = self.cuts.get(&item.hash).copied().unwrap_or_default();
        cut.end(item.duration).saturating_sub(cut.from)
    }
    pub fn is_logo(&self, path: &std::path::Path) -> bool {
        match self.logo_index() {
            Some(i) => self.items[i].path == path,
            None => self.usual_logo.0 == path,
        }
    }
    pub fn logo_index(&self) -> Option<usize> {
        let hash = self.logo.as_ref()?;
        self.items.iter().position(|v| &v.hash == hash)
    }
    pub fn thumb(&self, path: Option<&PathBuf>) -> Option<PathBuf> {
        let path = path?;
        if let Some((_, thumb)) = self.art.iter().find(|v| &v.0 == path) {
            return Some(thumb.clone());
        }
        self.items
            .iter()
            .find(|item| &item.path == path)
            .map(|item| item.thumb.clone())
    }
}

impl Workspace {
    fn keep_logo(&mut self, logo: Option<String>) {
        match self.db.store("logo", &logo) {
            Ok(()) => self.gallery.logo = logo,
            Err(e) => self.notice = e,
        }
    }
    /// Whoever is seeing the logo sees the new one at once. Otherwise nothing goes out.
    fn change_logo(&mut self, logo: Option<String>, w: &mut Window, cx: &mut Context<Self>) {
        let live = self.logo_live();
        self.keep_logo(logo);
        if live {
            self.act(Action::Gallery(Command::ShowLogo), w, cx);
        } else if self.output.is_some() {
            self.notice = "Logo cambiado. Pulsa «Mostrar logo» para verlo.".into();
        }
    }
    /// The logo of the church, or the one of Adora until there is one.
    pub fn logo_preview(&self) -> Div {
        let g = &self.gallery;
        match g.logo_index().map(|i| &g.items[i]) {
            Some(item) => media_preview(&item.thumb, g.frame(Some(&item.path))).children(
                // Moving in the panel, still in the page.
                self.in_panel_video().filter(|_| self.trailer.inside.get()),
            ),
            None => media_preview(&g.usual_logo.1, Framing::Fill),
        }
    }
    /// Middle of the songs page while none is chosen.
    pub fn welcome(&self, cx: &mut Context<Self>) -> Div {
        let empty = self.songs.is_empty();
        let own = self.gallery.logo_index().is_some();
        let pick = Action::Gallery(Command::PickLogo);
        col()
            .justify_center()
            .items_center()
            .gap_3()
            .child(
                div()
                    .w(px(320.))
                    .h(px(180.))
                    .rounded_lg()
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(EDGE))
                    .child(self.logo_preview()),
            )
            .child(
                title(if empty {
                    "Prepara tu primer canto"
                } else {
                    "Elige un canto de la lista"
                })
                .text_size(px(20.)),
            )
            .child(muted(if empty {
                "Pega la letra o importa un archivo de texto para empezar."
            } else if own {
                "Mientras tanto puedes proyectar el logo."
            } else {
                "Puedes poner aquí el logo de tu iglesia, en imagen o video."
            }))
            .child(
                row()
                    .gap_2()
                    .when(empty, |el| {
                        el.child(self.button("start", "Crear canto", true, Action::Create, cx))
                            .child(self.button(
                                "demo",
                                "Explorar con un ejemplo",
                                false,
                                Action::Demo,
                                cx,
                            ))
                    })
                    .child(self.tool(
                        "pick-logo",
                        "media",
                        if own { "Cambiar logo" } else { "Elegir logo" },
                        false,
                        pick,
                        cx,
                    )),
            )
    }
    /// Remember a projected file for the Recientes filter.
    pub fn touch_media(&mut self, hash: &str) {
        let recent = &mut self.gallery.recent;
        recent.retain(|h| h != hash);
        recent.insert(0, hash.to_owned());
        recent.truncate(40);
        if let Err(e) = self.db.store("media_recent", recent) {
            self.notice = e;
        }
    }
    pub fn backgrounds(&self, cx: &mut Context<Self>) -> Div {
        let g = &self.gallery;
        let q = g.bg_query.read(cx).value().to_lowercase();
        let mut folders = col().gap_0().flex_1().id("bg-folders").overflow_y_scroll();
        for (id, name, on, cmd) in [
            (
                "bg-all",
                "Todos los fondos",
                g.bg_folder.is_none() && g.builtins.is_none(),
                Command::BgFolder(None),
            ),
            (
                "bg-mountains",
                "Montañas",
                g.builtins == Some(false),
                Command::Builtin(false),
            ),
            (
                "bg-motion",
                "Abstractos",
                g.builtins == Some(true),
                Command::Builtin(true),
            ),
        ] {
            if !name.to_lowercase().contains(&q) || (g.art.is_empty() && id != "bg-all") {
                continue;
            }
            folders = folders.child(self.entry(
                id,
                "folder",
                0xf3f5fb,
                name,
                on,
                Action::Gallery(cmd),
                cx,
            ));
        }
        for (i, item) in g.items.iter().enumerate() {
            if (i > 0 && g.items[i - 1].folder == item.folder)
                || !item.folder.to_lowercase().contains(&q)
            {
                continue;
            }
            folders = folders.child(self.entry(
                ("bg-dir", i),
                "folder",
                0xf3f5fb,
                item.folder.clone(),
                g.bg_folder.as_ref() == Some(&item.folder),
                Action::Gallery(Command::BgFolder(Some(i))),
                cx,
            ))
        }
        const GAP: f32 = 6.;
        let size = fit(g.bg_width.get(), g.bg_size.read(cx).value().start(), GAP);
        let mut grid = div()
            .id("backgrounds")
            .size_full()
            .flex()
            .flex_wrap()
            .content_start()
            .gap(px(GAP))
            .overflow_y_scroll();
        // Built-in scenes first, then the personal library.
        let art = g.art.iter().enumerate().filter_map(|(i, (path, thumb))| {
            let video = lumina::clips::video(path);
            (g.bg_folder.is_none() && g.builtins.is_none_or(|v| v == video)).then_some((
                Command::Landscape(i),
                path,
                thumb,
                video.then_some(8000),
            ))
        });
        let own = g.items.iter().enumerate().filter_map(|(i, item)| {
            (g.builtins.is_none() && g.bg_folder.as_ref().is_none_or(|f| f == &item.folder))
                .then_some((
                    Command::Background(i),
                    &item.path,
                    &item.thumb,
                    lumina::clips::video(&item.path).then(|| g.length(item)),
                ))
        });
        let mut total = 0usize;
        for (cmd, path, thumb, motion) in art.chain(own) {
            if g.videos_only && motion.is_none() {
                continue;
            }
            total += 1;
            grid = grid.child(
                div()
                    .id(("background", total))
                    .relative()
                    .w(px(size))
                    .h(px(size * 0.5625))
                    .rounded_md()
                    .overflow_hidden()
                    .border_2()
                    .border_color(rgb(if g.background.as_ref() == Some(path) {
                        ACCENT
                    } else {
                        EDGE
                    }))
                    .cursor_pointer()
                    .hover(|e| e.border_color(rgb(ACCENT)))
                    .child(img(thumb.clone()).size_full().object_fit(ObjectFit::Cover))
                    .when_some(motion, |el, ms| el.child(time_badge(ms)))
                    .on_click(
                        cx.listener(move |this, _, w, cx| this.act(Action::Gallery(cmd), w, cx)),
                    ),
            );
        }
        let name = match (g.builtins, &g.bg_folder) {
            (Some(false), _) => "Montañas".to_owned(),
            (Some(true), _) => "Abstractos".to_owned(),
            (_, Some(name)) => name.clone(),
            _ => "Todos los fondos".to_owned(),
        };
        let moving = g.background.as_deref().is_some_and(lumina::clips::video);
        let header = row()
            .flex_none()
            .child(title(name).text_size(px(14.)).min_w_0().truncate())
            .child(separator().mx_0())
            .child(muted(format!("{total} fondos")))
            .child(self.tool(
                "filter-motion",
                "play",
                "Videos",
                g.videos_only,
                Action::Gallery(Command::VideoFilter),
                cx,
            ))
            .when(moving, |el| {
                el.child(muted("En bucle, sin audio").text_color(rgb(0x61dab4)))
            })
            .child(spacer())
            .child(self.softness(crate::fade::Kind::Media))
            .child(sizer(&g.bg_size, 86.))
            .when(g.background.is_some(), |el| {
                el.child(self.symbol(
                    "no-bg",
                    "close",
                    "Quitar el fondo",
                    false,
                    Action::Gallery(Command::Clear),
                    cx,
                ))
            })
            .child(self.tool(
                "add-bg",
                if g.busy { "wait" } else { "plus" },
                if g.busy { "Importando…" } else { "Importar" },
                false,
                Action::Gallery(Command::Import(false)),
                cx,
            ));
        shelf(
            studio::sidebar()
                .child(
                    row()
                        .flex_none()
                        .px_1()
                        .child(title("Fondos").text_size(px(14.)))
                        .child(spacer())
                        .child(
                            self.symbol(
                                "bg-import-folder",
                                "folder-add",
                                "Importar una carpeta de fondos",
                                false,
                                Action::Gallery(Command::Import(true)),
                                cx,
                            )
                            .border_0()
                            .h(px(18.))
                            .bg(rgb(BG)),
                        ),
                )
                .child(finder(&g.bg_query))
                .child(folders),
            header,
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(measure(&g.bg_width))
                .child(grid),
        )
    }
}
/// Bottom area shared by backgrounds and playlists.
pub fn shelf(side: Div, header: Div, content: Div) -> Div {
    row()
        .gap_0()
        .min_h_0()
        .border_t_1()
        .border_color(rgb(EDGE))
        .child(
            side.w(px(188.))
                .flex_none()
                .border_r_1()
                .border_color(rgb(EDGE)),
        )
        .child(
            col()
                .flex_1()
                .h_full()
                .px_3()
                .py_2()
                .child(header)
                .child(content),
        )
}
pub fn time_badge(ms: u64) -> Div {
    row()
        .absolute()
        .bottom(px(4.))
        .right(px(4.))
        .gap_1()
        .px_1()
        .rounded_sm()
        .bg(rgba(0x030614cc))
        .text_size(px(10.))
        .line_height(px(15.))
        .child(icon("play").size(px(8.)).text_color(rgb(0xffffff)))
        .child(lumina::clips::clock(ms))
}

impl Workspace {
    /// Actions of the right click on a file, or on its place in the playlist.
    pub fn media_menu(
        &self,
        i: usize,
        clip: Option<usize>,
        cx: &mut Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
        let item = &self.gallery.items[i];
        let video = lumina::clips::video(&item.path);
        let favorite = self.gallery.favorites.contains(&item.hash);
        let logo = self.gallery.logo.as_ref() == Some(&item.hash);
        let name = item.name.clone();
        let view = cx.entity().downgrade();
        move |menu, _, _| {
            let item = |label: &'static str, actions: Vec<Action>| {
                let view = view.clone();
                PopupMenuItem::new(label).on_click(move |_, w, cx| {
                    let _ = view.update(cx, |this, cx| {
                        for a in &actions {
                            this.act(*a, w, cx)
                        }
                    });
                })
            };
            let pick = Action::Gallery(Command::Select(i));
            let mut menu = menu.min_w(px(210.)).max_w(px(320.)).label(name.clone());
            if video {
                menu = menu
                    .item(item(
                        "Editar recorte y portada…",
                        vec![Action::Gallery(Command::Trim(i))],
                    ))
                    .separator();
            }
            menu = menu
                .item(item(
                    "Proyectar",
                    match clip {
                        Some(n) => vec![Action::Queue(queue::Cmd::Play(n))],
                        None => vec![pick, Action::Gallery(Command::Project)],
                    },
                ))
                .item(item(
                    "Usar como fondo",
                    vec![Action::Gallery(Command::Background(i))],
                ));
            menu = menu.item(item(
                if logo {
                    "Dejar de usar como logo"
                } else {
                    "Usar como logo"
                },
                vec![Action::Gallery(Command::Logo(i))],
            ));
            menu = menu.separator();
            if video && clip.is_none() {
                menu = menu.item(item(
                    "Añadir a la lista de reproducción",
                    vec![Action::Queue(queue::Cmd::Add(i))],
                ));
            }
            menu = menu
                .item(item(
                    "Añadir al servicio",
                    vec![pick, Action::Service(service::Cmd::Add)],
                ))
                .item(item(
                    if favorite {
                        "Quitar de favoritos"
                    } else {
                        "Añadir a favoritos"
                    },
                    vec![Action::Gallery(Command::Favorite(i))],
                ));
            if let Some(n) = clip {
                menu = menu.separator().item(item(
                    "Quitar de la lista",
                    vec![Action::Queue(queue::Cmd::Remove(n))],
                ));
            }
            menu
        }
    }
    fn in_panel_video(&self) -> Option<Entity<LiveImage>> {
        self.trailer.image.clone()
    }
}
fn media_preview(thumb: &std::path::Path, frame: Framing) -> Div {
    div()
        .size_full()
        .relative()
        .bg(rgb(0))
        .overflow_hidden()
        .child(
            img(thumb.to_path_buf())
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(match frame {
                    Framing::Whole => ObjectFit::Contain,
                    Framing::Fill => ObjectFit::Cover,
                    Framing::Stretch => ObjectFit::Fill,
                }),
        )
}

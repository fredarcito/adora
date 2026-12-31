// Without this, Windows opens a console behind Adora and behind every projection.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
mod controls;
mod cover;
mod displays;
mod editor;
mod engine;
mod fade;
mod gallery;
mod interface;
mod layers;
mod look;
use interface::{eyebrow, finder, fit, icon, measure, rule, separator, sizer};
mod monitor;
mod output;
mod picture;
mod playback;
mod projector;
mod provider;
mod queue;
mod reader;
mod remove;
#[cfg(debug_assertions)]
mod review;
mod screens;
mod service;
mod studio;
mod thumbs;
mod topic;
mod trim;
mod video;
use gpui::{Window, prelude::*, *};
use gpui_component::resizable::{h_resizable, resizable_panel, v_resizable};
use gpui_component::{
    Root, Theme, ThemeMode,
    input::{Input, InputState},
};
use lumina::{
    analysis::{Engine, analyze},
    songs::{Library, Slide, Song, apply_repetitions, edit_group, split_slide},
};
use projector::{Projector, Scene};

/// The canvas and the projected output use the same typeface.
const SANS: &str = if cfg!(target_os = "macos") {
    "Avenir Next"
} else if cfg!(windows) {
    "Segoe UI"
} else {
    "Noto Sans"
};
const SERIF: &str = if cfg!(any(target_os = "macos", windows)) {
    "Georgia"
} else {
    "Noto Serif"
};
const BG: u32 = 0x070b14;
const PANEL: u32 = 0x0b111d;
const FIELD: u32 = 0x0a101b;
const EDGE: u32 = 0x263147;
const MUTED: u32 = 0x9daec5;
const BLUE: u32 = 0x4e5cc4;
const ACCENT: u32 = 0x9d90ff;
const EXAMPLE: &str = "[Verso 1]\nEn la calma de la noche\nse escuchó tu voz\nTú nos llamas a vivir\n\n[Coro]\nTu luz despierta la ciudad\nLa mañana vuelve a cantar\nEn tu luz encontramos paz\nY seguimos tras de ti\n\n[Verso 2]\nCaminamos en tu gracia\nhoy otra vez\n\n[Coro]\nTu luz despierta la ciudad\nLa mañana vuelve a cantar\nEn tu luz encontramos paz\nY seguimos tras de ti";

fn row() -> Div {
    div().flex().items_center().gap_2()
}
fn col() -> Div {
    div().flex().flex_col().gap_2().min_h_0().min_w_0()
}
fn card() -> Div {
    col()
        .bg(rgb(PANEL))
        .p_2()
        .rounded_sm()
        .border_1()
        .border_color(rgb(EDGE))
}
fn muted(s: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(11.))
        .text_color(rgb(MUTED))
        .child(s.into())
}
fn title(s: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(s.into())
}
fn spacer() -> Div {
    div().flex_1()
}
fn preview(s: &Slide) -> Div {
    div()
        .w_full()
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .p_3()
        .rounded_lg()
        .bg(linear_gradient(
            155.,
            linear_color_stop(rgb(0x594b76), 0.),
            linear_color_stop(rgb(0x112f54), 1.),
        ))
        .text_center()
        .font_weight(FontWeight::SEMIBOLD)
        .child(s.text.clone())
}
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Media,
    Bible,
    Home,
    Origin,
    Structure,
    Review,
}
#[derive(Clone, Copy)]
enum Action {
    Remove(remove::Cmd),
    Menu,
    Monitor(usize),
    Step(bool),
    Freeze,
    /// Play or hold videos in the operator preview.
    /// Pause or play the file chosen in Multimedia, before projecting it.
    HoldPreview,
    Moving,
    LayerEye(u8),
    Backgrounds,
    CreateFrom(usize),
    Provider(provider::Cmd),
    Topic(topic::Cmd),
    Layer(layers::Cmd),
    Service(service::Cmd),
    Studio(studio::Cmd),
    Screens(screens::Cmd),
    Queue(queue::Cmd),
    Gallery(gallery::Command),
    Bible(reader::Command),
    Project,
    CloseOutput,
    Black,
    Hide,
    Create,
    Example,
    Demo,
    Import,
    Open(usize),
    Edit,
    Page(Page),
    Choose(Engine),
    Repeat,
    Generate,
    UseParagraphs,
    Select(usize),
    Section(Option<usize>),
    Move(isize),
    Split,
    Link,
    Save(bool),
}
/// The picture and whether the window has drawn it yet.
struct LiveImage(std::sync::Arc<RenderImage>, bool);
impl LiveImage {
    /// Replace the picture without repainting the controls around it.
    fn show<T: 'static>(
        slot: &mut Option<Entity<Self>>,
        pixels: image::RgbaImage,
        cx: &mut Context<T>,
    ) {
        let next = std::sync::Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]));
        if let Some(view) = slot {
            view.update(cx, |view, cx| {
                let old = std::mem::replace(&mut view.0, next);
                view.1 = false;
                cx.drop_image(old, None);
                cx.notify();
            });
        } else {
            *slot = Some(cx.new(|_| LiveImage(next, false)));
        }
    }
}
impl Render for LiveImage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.1 = true;
        img(self.0.clone())
            .absolute()
            .inset_0()
            .size_full()
            .object_fit(ObjectFit::Contain)
    }
}
/// Areas of the window that redraw on their own.
#[derive(Clone, Copy)]
enum Part {
    Top,
    Bottom,
    Wizard,
}
/// Keeps the last drawing of its area. Scrolling, typing or a live frame in one
/// area leaves the others untouched. A change in the workspace redraws them all.
struct Pane {
    workspace: WeakEntity<Workspace>,
    part: Part,
}
impl Pane {
    fn create(part: Part, cx: &mut Context<Workspace>) -> Entity<Self> {
        let workspace = cx.entity();
        cx.new(|cx| {
            cx.observe(&workspace, |_, _, cx| cx.notify()).detach();
            Self {
                workspace: workspace.downgrade(),
                part,
            }
        })
    }
}
impl Render for Pane {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let part = self.part;
        let content = self.workspace.update(cx, |this, cx| match part {
            Part::Top => this.top_view(f32::from(w.viewport_size().width), cx),
            Part::Bottom => this.bottom_view(cx),
            Part::Wizard => this.wizard(w, cx),
        });
        div()
            .relative()
            .size_full()
            .children(content.ok().map(|el| el.size_full()))
    }
}
/// Video moving in the operator panel while nothing is projected.
#[derive(Default)]
struct Trailer {
    /// Chosen by the operator. Modest computers may prefer a still picture.
    on: bool,
    wanted: Option<(std::path::PathBuf, projector::Framing, projector::Cut)>,
    image: Option<Entity<LiveImage>>,
    /// The file chosen in Multimedia, stopped or started by hand.
    held: bool,
    asked: bool,
    /// True only while the panel is being built, so thumbnails stay still.
    inside: std::cell::Cell<bool>,
    epoch: usize,
}
struct Workspace {
    trimmer: Option<Entity<trim::Trimmer>>,
    /// What is about to be deleted, while it is being asked.
    removing: Option<remove::Target>,
    trailer: Trailer,
    panes: [Entity<Pane>; 3],
    timer: interface::Timer,
    timer_view: Entity<interface::Clock>,
    clock_view: Entity<interface::Clock>,
    menu: bool,
    menu_closed: std::time::Instant,
    /// Output shown in the operator monitor.
    monitor: usize,
    /// Song and slide being projected, which may differ from the prepared one.
    live_song: Option<(i64, usize)>,
    /// Latest scene prepared while the congregation is frozen.
    held: Option<Scene>,
    show_backgrounds: bool,
    tiles: std::rc::Rc<std::cell::Cell<f32>>,
    live_image: Option<Entity<LiveImage>>,
    grid_scroll: ScrollHandle,
    order_scroll: ScrollHandle,
    preview_probe: Option<std::rc::Rc<std::cell::Cell<usize>>>,
    provider: provider::Provider,
    topic: topic::Topic,
    services: service::Services,
    studio: studio::Studio,
    screens: screens::Screens,
    queue: queue::Queue,
    tile_size: Entity<gpui_component::slider::SliderState>,
    /// Soft change of the lyrics and of the pictures.
    fades: [Entity<gpui_component::slider::SliderState>; 2],
    gallery: gallery::Gallery,
    reader: reader::Reader,
    output: Option<Projector>,
    generation: u64,
    db: Library,
    songs: Vec<Song>,
    selected: Option<usize>,
    section: Option<usize>,
    page: Page,
    search: Entity<InputState>,
    name: Entity<InputState>,
    artist: Entity<InputState>,
    lyrics: Entity<InputState>,
    linked: bool,
    engine: Engine,
    repeat: bool,
    working: bool,
    notice: String,
    slides: Vec<Slide>,
    idx: usize,
    editing: i64,
}
fn input(hint: &'static str, rows: usize, w: &mut Window, cx: &mut App) -> Entity<InputState> {
    cx.new(|cx| {
        let state = InputState::new(w, cx).placeholder(hint);
        if rows > 1 {
            state.multi_line(true).rows(rows)
        } else {
            // An unhandled Enter arrives as text, and a line break here stops the program.
            state.validate(|text, _| !text.contains(['\n', '\r']))
        }
    })
}
impl Workspace {
    fn new(
        db: Library,
        songs: Vec<Song>,
        root: std::path::PathBuf,
        items: Vec<lumina::media::Item>,
        media: lumina::media::Media,
        lists: Vec<lumina::clips::Playlist>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let tile_size = cx.new(|_| {
            gpui_component::slider::SliderState::new()
                .max(260.)
                .min(90.)
                .step(5.)
                .default_value(150.)
        });
        cx.subscribe(
            &tile_size,
            |_, _, _: &gpui_component::slider::SliderEvent, cx| cx.notify(),
        )
        .detach();
        let mut usual = fade::USUAL;
        let fades = fade::Kind::BOTH.map(|kind| {
            // Until the second one is chosen, it follows the first.
            usual = db.setting(kind.key()).ok().flatten().unwrap_or(usual);
            fade::choose(kind, usual);
            let slider = cx.new(|_| {
                gpui_component::slider::SliderState::new()
                    .max(fade::MAX as f32)
                    .step(100.)
                    .default_value(usual as f32)
            });
            cx.subscribe(
                &slider,
                move |this, _, e: &gpui_component::slider::SliderEvent, cx| {
                    let gpui_component::slider::SliderEvent::Change(value) = e;
                    fade::choose(kind, value.start().round() as u16);
                    if let Err(e) = this.db.store(kind.key(), &fade::chosen(kind)) {
                        this.notice = e;
                    }
                    cx.notify()
                },
            )
            .detach();
            slider
        });
        let name = input("Título", 1, w, cx);
        cx.subscribe(
            &name,
            |this, _, e: &gpui_component::input::InputEvent, cx| {
                if this.page == Page::Review
                    && matches!(e, gpui_component::input::InputEvent::Change)
                {
                    this.schedule_draft(cx);
                    cx.notify();
                }
            },
        )
        .detach();
        let search = input("Buscar cantos", 1, w, cx);
        cx.observe(&search, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(
            &search,
            w,
            |this, _, e: &gpui_component::input::InputEvent, w, cx| {
                if matches!(e, gpui_component::input::InputEvent::PressEnter { .. }) {
                    let q = this.search.read(cx).value().trim().to_owned();
                    if q.is_empty() {
                        return;
                    }
                    let action = match this.library_hits(&q).first() {
                        Some(&i) => Action::Open(i),
                        None => Action::Studio(studio::Cmd::Lookup),
                    };
                    this.act(action, w, cx)
                }
            },
        )
        .detach();
        let this = cx.entity();
        cx.observe(&this, |this, _, cx| this.sync_trailer(cx))
            .detach();
        let timer = interface::Timer::default();
        let clock = timer.clone();
        Self {
            panes: [Part::Top, Part::Bottom, Part::Wizard].map(|part| Pane::create(part, cx)),
            timer_view: cx.new(|cx| interface::Clock::new(Some(clock), cx)),
            clock_view: cx.new(|cx| interface::Clock::new(None, cx)),
            timer,
            menu: false,
            menu_closed: std::time::Instant::now(),
            monitor: 0,
            live_song: None,
            held: None,
            show_backgrounds: true,
            tiles: Default::default(),
            live_image: None,
            trailer: Trailer {
                on: db.setting("moving-preview").ok().flatten().unwrap_or(true),
                ..Default::default()
            },
            grid_scroll: Default::default(),
            order_scroll: Default::default(),
            preview_probe: None,
            provider: provider::Provider::new(&db, w, cx),
            topic: topic::Topic::new(w, cx),
            services: service::Services::new(&db, w, cx),
            studio: studio::Studio::new(&db, &root, w, cx),
            screens: screens::Screens::new(&db, w, cx),
            queue: queue::Queue::new(
                media,
                lists,
                db.setting("playlist-rows").ok().flatten().unwrap_or(false),
                w,
                cx,
            ),
            tile_size,
            fades,
            gallery: gallery::Gallery::new(&db, root, items, w, cx),
            reader: reader::Reader::new(&db, w, cx),
            output: None,
            trimmer: None,
            removing: None,
            generation: 0,
            db,
            section: None,
            // Nothing is ready to go out by mistake when opening.
            selected: None,
            songs,
            page: Page::Home,
            search,
            name,
            artist: input("Artista (opcional)", 1, w, cx),
            lyrics: input(
                "Pega o escribe la letra. Separa las estrofas con una línea vacía.",
                10,
                w,
                cx,
            ),
            linked: true,
            engine: Engine::Offline,
            repeat: true,
            working: false,
            notice: String::new(),
            slides: vec![],
            idx: 0,
            editing: 0,
        }
    }
    fn fill(
        &mut self,
        name: &str,
        artist: &str,
        lyrics: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for (field, s) in [
            (&self.name, name),
            (&self.artist, artist),
            (&self.lyrics, lyrics),
        ] {
            field.update(cx, |v, cx| v.set_value(s.to_string(), w, cx));
        }
    }
    fn open_file(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Importar letra".into()),
        });
        cx.spawn_in(w, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            let Some(path) = paths.first().cloned() else {
                return;
            };
            let _ = this.update_in(cx, |this, w, cx| this.import_lyrics(path, w, cx));
        })
        .detach();
    }
    pub fn import_lyrics(
        &mut self,
        path: std::path::PathBuf,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use lumina::songselect::{Lyrics, decode, parse};
        cx.spawn_in(w, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let ext = path.extension()?.to_string_lossy().to_lowercase();
                    if !["txt", "usr", "bin"].contains(&ext.as_str())
                        || std::fs::metadata(&path).ok()?.len() > 65536
                    {
                        return None;
                    }
                    let text = decode(&std::fs::read(&path).ok()?)?;
                    if let Some(song) = parse(&text) {
                        return Some((song, true));
                    }
                    // The other two formats only exist in SongSelect.
                    (ext == "txt").then(|| {
                        let title = path.file_stem().unwrap_or_default().to_string_lossy();
                        let song = Lyrics {
                            title: title.into(),
                            artist: String::new(),
                            text,
                        };
                        (song, false)
                    })
                })
                .await;
            let _ = this.update_in(cx, |this, w, cx| {
                if let Some((mut song, songselect)) = result {
                    if songselect {
                        this.notice = "Archivo de SongSelect importado. Revisa la letra.".into();
                    } else {
                        // Plain text knows no title. Keep what was already typed.
                        let title = this.name.read(cx).value().to_string();
                        if !title.trim().is_empty() {
                            song.title = title;
                        }
                        song.artist = this.artist.read(cx).value().to_string();
                    }
                    this.studio.origin = 1;
                    this.fill(&song.title, &song.artist, &song.text, w, cx)
                } else {
                    this.notice =
                        "No se pudo leer. Elige un .txt, .usr o .bin de hasta 64 KiB.".into()
                }
                cx.notify()
            });
        })
        .detach();
    }
    fn project_song(&mut self, i: usize, idx: usize, cx: &mut Context<Self>) {
        let song = &mut self.songs[i];
        let Some(slide) = song.slides.get(idx) else {
            return;
        };
        let live = (song.id, idx);
        let text = slide.text.clone();
        let section = slide.label.clone();
        let style = slide.style;
        let layers = slide.layers.clone();
        let next = song
            .slides
            .get(idx + 1)
            .map(|v| v.text.clone())
            .unwrap_or_default();
        self.show_text(text, next, section, style, layers, cx);
        // Dispatch the scene before recording library usage.
        if self.output.is_some() {
            self.live_song = Some(live);
            let song = &mut self.songs[i];
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            if now.saturating_sub(song.info.used) > 60 {
                let mut info = song.info.clone();
                info.used = now;
                info.uses = info.uses.saturating_add(1);
                match self.db.save_info(song.id, &info) {
                    Ok(()) => song.info = info,
                    Err(e) => self.notice = e,
                }
            }
        }
    }
    fn show_text(
        &mut self,
        text: String,
        next_text: String,
        section: String,
        style: lumina::songs::Style,
        layers: Vec<lumina::songs::Layer>,
        cx: &mut Context<Self>,
    ) {
        let background = self.gallery.background.clone();
        self.send_scene(
            Scene {
                text,
                next_text,
                section,
                layers,
                media_root: Some(self.gallery.root.join("media")),
                style,
                background,
                black: self.output.as_ref().is_some_and(|p| p.scene.black),
                ..Default::default()
            },
            cx,
        )
    }
    /// Scene that new changes build on. While frozen it is the prepared one.
    fn base_scene(&self) -> Scene {
        self.held
            .clone()
            .or_else(|| self.output.as_ref().map(|p| p.scene.clone()))
            .unwrap_or_default()
    }
    fn send_scene(&mut self, mut scene: Scene, cx: &mut Context<Self>) {
        if let Some(p) = &self.output {
            // New content brings its layer back, moving through a song does not.
            scene.no_media = p.scene.no_media && scene.token == p.scene.token;
            scene.no_background = p.scene.no_background && scene.background == p.scene.background;
            scene.frozen = false;
            if p.scene.frozen {
                self.held = Some(scene);
                self.notice = "Preparado. Se mostrará al quitar Congelar.".into();
                return;
            }
        }
        if !scene.photo.as_deref().is_some_and(lumina::clips::video) {
            self.queue.playing = None;
        }
        scene.upcoming = self.upcoming_path();
        scene.upcoming_frame = self.gallery.frame(scene.upcoming.as_deref());
        scene.upcoming_cut = self.gallery.cut(scene.upcoming.as_deref());
        scene.background_cut = self.gallery.cut(scene.background.as_deref());
        scene.frame = self.gallery.frame(scene.photo.as_deref());
        if self.output.is_none() {
            // Known to be missing: straight to a window, without a failed attempt first.
            let absent = self.screens.absent().cloned();
            self.screens.windowed |= absent.is_some();
            let (p, frames) = match Projector::routed(
                &self.screens.house_route(),
                self.screens.saved.card.clone(),
            ) {
                Ok(pair) => pair,
                Err(err) => {
                    self.notice = format!("No se pudo abrir la salida: {err}");
                    return;
                }
            };
            self.output = Some(p);
            self.start_extras(cx);
            if let Some(display) = absent {
                self.notice = self.windowed_notice(&display);
                self.watch_displays(cx);
            }
            self.generation += 1;
            let generation = self.generation;
            cx.spawn(async move |this, cx| {
                while let Ok(mut frame) = frames.recv().await {
                    if this
                        .update(cx, |this, cx| {
                            if generation == this.generation
                                && let Some(p) = this.output.as_mut()
                            {
                                if p.seq != frame.seq {
                                    return;
                                }
                                let changed = p.presented != frame.seq
                                    || this.live_image.is_none()
                                    || this.screens.dimensions != Some((frame.width, frame.height));
                                if p.presented == 0 {
                                    if let Some(text) = p.warning() {
                                        this.notice = text;
                                    }
                                    if let Some(way) = p.found()
                                        && this.screens.way.as_ref() != Some(&way)
                                        && this.db.store("output-engine", &way).is_ok()
                                    {
                                        this.screens.way = Some(way);
                                    }
                                }
                                p.presented = frame.seq;
                                if let Some(pixels) = frame.pixels.take() {
                                    LiveImage::show(&mut this.live_image, pixels, cx);
                                } else if !p.route.preview || frame.missing {
                                    if let Some(old) = this.live_image.take() {
                                        let pixels = old.read(cx).0.clone();
                                        cx.drop_image(pixels, None);
                                    }
                                }
                                this.screens.dimensions = Some((frame.width, frame.height));
                                if frame.missing {
                                    this.notice = "No se pudo leer el archivo multimedia.".into();
                                }
                                // Refresh transport and status at a lower rate than the picture.
                                if changed
                                    || frame.missing
                                    || frame.ended
                                    || frame.video_frames / 6 != this.queue.frames / 6
                                        && p.scene.photo.is_some()
                                {
                                    this.video_update(&frame, cx);
                                    cx.notify();
                                }
                            }
                        })
                        .is_err()
                    {
                        return;
                    }
                }
                let _ = this.update(cx, |this, cx| {
                    if generation == this.generation
                        && let Some(p) = this.output.take()
                    {
                        if let Some(old) = this.live_image.take() {
                            let pixels = old.read(cx).0.clone();
                            cx.drop_image(pixels, None);
                        }
                        this.house_closed(p.scene.clone(), p.presented > 0, p.failed(), cx);
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        if let Some(p) = self.output.as_mut() {
            p.send(scene)
        }
        self.sync_extras();
    }
    fn available(&self, a: Action) -> bool {
        // A photo, a video or the logo has no lyrics to hide.
        if matches!(a, Action::Hide)
            && self
                .output
                .as_ref()
                .is_some_and(|p| p.scene.photo.is_some())
        {
            return false;
        }
        !self.working
            || matches!(
                a,
                Action::Studio(studio::Cmd::Cancel)
                    | Action::Screens(_)
                    | Action::Menu
                    | Action::Monitor(_)
                    | Action::Step(_)
                    | Action::Freeze
                    | Action::LayerEye(_)
                    | Action::Black
                    | Action::Hide
                    | Action::CloseOutput
            )
    }
    fn act(&mut self, a: Action, w: &mut Window, cx: &mut Context<Self>) {
        if !self.available(a) {
            return;
        }
        self.notice.clear();
        let menu = std::mem::take(&mut self.menu);
        // Any destination of the header leaves the settings panels.
        if matches!(a, Action::Page(_) | Action::Bible(_) | Action::Service(_)) {
            self.screens.open = false;
            if self.provider.open {
                self.provider_action(provider::Cmd::Panel, w, cx);
            }
        }
        match a {
            Action::Provider(cmd) => self.provider_action(cmd, w, cx),
            Action::Topic(cmd) => self.topic_action(cmd, w, cx),
            Action::Remove(cmd) => self.remove_action(cmd, cx),
            Action::Service(cmd) => self.service_action(cmd, w, cx),
            Action::Layer(cmd) => self.layer_action(cmd, cx),
            Action::Studio(cmd) => self.studio_action(cmd, w, cx),
            Action::Screens(cmd) => {
                if self.provider.open {
                    self.provider_action(provider::Cmd::Panel, w, cx);
                }
                self.screen_action(cmd, cx);
            }
            Action::Queue(cmd) => self.queue_action(cmd, w, cx),
            Action::Gallery(cmd) => self.gallery_command(cmd, w, cx),
            Action::Bible(cmd) => self.read_bible(cmd, w, cx),
            Action::Project => {
                if let Some(i) = self.selected {
                    self.project_song(i, self.idx, cx);
                } else {
                    // Exactly what the preview shows.
                    self.act(Action::Gallery(gallery::Command::ShowLogo), w, cx);
                }
            }
            Action::Menu => self.menu = !menu && self.menu_closed.elapsed().as_millis() > 250,
            Action::Monitor(i) => self.monitor = i,
            Action::Backgrounds => self.show_backgrounds = !self.show_backgrounds,
            Action::Step(forward) => self.step_live(forward, w, cx),
            Action::CreateFrom(tab) => {
                self.act(Action::Create, w, cx);
                self.studio.origin = tab;
                if tab == 0 {
                    // Ready to type, without another click.
                    self.studio.query.update(cx, |q, cx| q.focus(w, cx))
                }
            }
            Action::HoldPreview => {
                let t = &mut self.trailer;
                t.held = (t.on || t.asked) && !t.held;
                t.asked |= !t.held;
            }
            Action::Moving => {
                let on = !self.trailer.on;
                if let Err(e) = self.db.store("moving-preview", &on) {
                    self.notice = e;
                } else {
                    self.trailer.on = on;
                }
            }
            Action::Freeze | Action::LayerEye(1..) => {
                let Some(p) = self.output.as_mut() else {
                    return;
                };
                if matches!(a, Action::Freeze) && p.scene.frozen {
                    p.scene.frozen = false;
                    let mut scene = self.held.take().unwrap_or_else(|| p.scene.clone());
                    scene.black = p.scene.black;
                    self.send_scene(scene, cx);
                } else {
                    let mut scene = p.scene.clone();
                    match a {
                        Action::LayerEye(1) => scene.no_media = !scene.no_media,
                        Action::LayerEye(_) => scene.no_background = !scene.no_background,
                        _ => scene.frozen = true,
                    }
                    p.send(scene);
                    self.sync_extras();
                }
            }
            Action::CloseOutput => {
                self.held = None;
                self.live_song = None;
                self.monitor = 0;
                self.screens.forget();
                if let Some(old) = self.live_image.take() {
                    let pixels = old.read(cx).0.clone();
                    cx.drop_image(pixels, Some(w));
                }
                self.screens.close();
                self.queue.playing = None;
                self.output = None;
            }
            Action::Black | Action::Hide | Action::LayerEye(0) => {
                if let Some(p) = self.output.as_mut() {
                    let mut scene = p.scene.clone();
                    if matches!(a, Action::Black) {
                        scene.black = !scene.black
                    } else {
                        scene.hidden = !scene.hidden
                    }
                    p.send(scene);
                    self.sync_extras();
                }
            }
            Action::Create => {
                self.editing = 0;
                self.studio.presentation = false;
                self.studio.tags.update(cx, |v, cx| v.set_value("", w, cx));
                self.studio.results.clear();
                self.engine = self.provider.preferred;
                self.studio.folder.update(cx, |v, cx| {
                    v.set_value(self.studio.in_folder.clone().unwrap_or_default(), w, cx)
                });
                self.studio.query.update(cx, |v, cx| v.set_value("", w, cx));
                self.fill("", "", "", w, cx);
                self.page = Page::Origin;
            }
            Action::Demo => {
                self.act(Action::Create, w, cx);
                self.act(Action::Example, w, cx);
                self.act(Action::Generate, w, cx);
            }
            Action::Example => self.fill("Luz del alba", "Comunidad Norte", EXAMPLE, w, cx),
            Action::Import => self.open_file(w, cx),
            Action::Open(i) => {
                self.section = None;
                self.selected = Some(i);
                self.idx = 0;
                self.grid_scroll.scroll_to_item(0);
                // The search field would keep the arrows for itself.
                w.blur();
            }
            Action::Edit => {
                if let Some(song) = self.selected.map(|i| self.songs[i].clone()) {
                    self.editing = song.id;
                    self.fill(&song.title, &song.artist, &song.original, w, cx);
                    self.studio.presentation = song.info.presentation;
                    self.studio
                        .tags
                        .update(cx, |v, cx| v.set_value(song.info.tags.join(", "), w, cx));
                    self.studio
                        .folder
                        .update(cx, |v, cx| v.set_value(song.info.folder, w, cx));
                    self.slides = song.slides;
                    self.studio.full = true;
                    self.begin_editor(w, cx);
                }
            }
            Action::Page(page) => {
                self.services.open = false;
                if self.page == Page::Review {
                    self.write_draft(cx);
                }
                if page == Page::Structure
                    && (self.name.read(cx).value().trim().is_empty()
                        || self.lyrics.read(cx).value().trim().is_empty())
                {
                    self.studio.origin = 1;
                    self.notice = "Escribe el título y la letra para continuar.".into();
                } else if page == Page::Structure && self.lyrics.read(cx).value().len() > 65536 {
                    self.notice = "La letra supera el límite de 64 KiB.".into();
                } else {
                    self.page = page;
                    self.idx = 0
                }
            }
            Action::Choose(e) => self.engine = e,
            Action::Repeat => self.repeat = !self.repeat,
            Action::Generate | Action::UseParagraphs => {
                if matches!(a, Action::UseParagraphs) {
                    self.engine = Engine::Offline;
                }
                if self.engine != Engine::Offline && self.ai_missing(self.engine).is_some() {
                    self.notice = "Configura la IA o elige «Sin IA».".into();
                    cx.notify();
                    return;
                }
                let text = self.lyrics.read(cx).value().to_string();
                let engine = self.engine;
                let local_model = self.studio.model.clone();
                let access = if engine == Engine::Cloud {
                    self.provider
                        .active
                        .clone()
                        .map(|p| provider::access(p, cx))
                } else {
                    None
                };
                self.studio.epoch += 1;
                let epoch = self.studio.epoch;
                self.working = true;
                cx.spawn_in(w, async move |this, cx| {
                    let credential = match access {
                        Some(task) => task.await.map(Some),
                        None => Ok(None),
                    };
                    // Discard a canceled request before sending lyrics if the vault was pending.
                    if !this
                        .update_in(cx, |this, _, _| this.studio.epoch == epoch)
                        .unwrap_or(false)
                    {
                        return;
                    }
                    let result = match credential {
                        Ok(cloud) => {
                            cx.background_executor()
                                .spawn(async move { analyze(engine, &text, local_model, cloud) })
                                .await
                        }
                        Err(e) => Err(e),
                    };
                    let _ = this.update_in(cx, |this, w, cx| {
                        if this.studio.epoch != epoch {
                            return;
                        }
                        this.working = false;
                        match result {
                            Ok(mut slides) => {
                                apply_repetitions(&mut slides, this.repeat);
                                this.slides = slides;
                                this.idx = 0;
                                this.studio.full = false;
                                this.begin_editor(w, cx);
                            }
                            Err(message) => this.notice = message,
                        }
                        cx.notify()
                    });
                })
                .detach();
            }
            Action::Section(i) => self.section = i,
            Action::Select(i) => {
                if self.page == Page::Home
                    && let Some(section) = self.section
                    && let Some(song) = self.selected.and_then(|id| self.songs.get(id))
                    && song.slides.get(section).map(|v| &v.label)
                        != song.slides.get(i).map(|v| &v.label)
                {
                    self.section = None;
                }
                self.idx = i;
                w.blur();
                if self.page == Page::Review {
                    self.refresh_editor(w, cx);
                }
                if self.page == Page::Home
                    && self.output.is_some()
                    && let Some(song) = self.selected
                {
                    self.project_song(song, i, cx)
                }
            }
            Action::Move(delta) => {
                let i = self.idx.saturating_add_signed(delta);
                if i < self.slides.len() {
                    self.remember();
                    self.slides.swap(i, self.idx);
                    self.idx = i;
                    self.refresh_editor(w, cx);
                }
            }
            Action::Link => self.linked = !self.linked,
            Action::Split => {
                self.remember();
                let len = self.slides.len();
                self.idx = edit_group(&mut self.slides, self.idx, self.linked, split_slide);
                self.refresh_editor(w, cx);
                if len == self.slides.len() {
                    self.notice = "No hay palabras que separar.".into()
                }
            }
            Action::Save(copy) => {
                let mut song = Song {
                    info: self.info(cx),
                    id: if copy { 0 } else { self.editing },
                    title: self.name.read(cx).value().trim().into(),
                    artist: self.artist.read(cx).value().trim().into(),
                    original: self.lyrics.read(cx).value().to_string(),
                    slides: self.slides.clone(),
                };
                if copy {
                    song.info.uses = 0;
                    song.info.used = 0;
                    song.info.favorite = false;
                }
                if !copy && self.editing == 0 && self.duplicate(cx) {
                    self.notice = "El canto ya existe. Puedes guardar otra versión.".into();
                } else {
                    match self.db.save(&song) {
                        Ok(id) => {
                            song.id = id;
                            self.songs.retain(|s| s.id != id);
                            self.songs.insert(0, song);
                            self.selected = Some(0);
                            self.section = None;
                            self.idx = 0;
                            self.search.update(cx, |s, cx| s.set_value("", w, cx));
                            self.page = Page::Home;
                            self.studio.draft = false;
                            self.studio.revision += 1;
                            self.studio.filter = 0;
                            self.studio.in_folder = None;
                            self.notice =
                                match self.db.store("draft", &Option::<studio::Draft>::None) {
                                    Ok(()) => "Guardado en la biblioteca.".into(),
                                    Err(e) => e,
                                };
                        }
                        Err(e) => self.notice = e,
                    }
                }
            }
        }
        cx.notify()
    }
    fn duplicate(&self, cx: &App) -> bool {
        self.duplicate_index(cx).is_some()
    }
    fn duplicate_index(&self, cx: &App) -> Option<usize> {
        use lumina::catalog::normalized;
        let title = normalized(&self.name.read(cx).value());
        let artist = normalized(&self.artist.read(cx).value());
        self.songs.iter().position(|s| {
            s.id != self.editing
                && self.studio.presentation == s.info.presentation
                && normalized(&s.title) == title
                && normalized(&s.artist) == artist
        })
    }
    fn button(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        selected: bool,
        a: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let id = id.into();
        interface::explain(self.press(id.clone(), selected, a, cx), &id).child(label.into())
    }
    fn press(
        &self,
        id: impl Into<ElementId>,
        selected: bool,
        a: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let available = self.available(a);
        div()
            .id(id)
            .flex_none()
            .px_2()
            .py(px(3.))
            .rounded_md()
            .text_size(px(11.5))
            .line_height(px(15.))
            .font_weight(FontWeight::MEDIUM)
            .border_1()
            .border_color(rgb(if selected { 0x6571dd } else { EDGE }))
            .bg(rgb(if selected { BLUE } else { 0x0e1523 }))
            .cursor_pointer()
            .hover(|s| s.border_color(rgb(ACCENT)))
            .when(!available, |s| s.opacity(0.55))
            .on_click(cx.listener(move |this, _, w, cx| this.act(a, w, cx)))
    }
    fn live_picture(&self) -> Div {
        let mut panel = div()
            .relative()
            .size_full()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .bg(rgb(0));
        if let Some(pic) = &self.live_image {
            panel = panel.child(pic.clone());
        }
        panel
    }
    /// Video that the panel would show, moving or not.
    fn trailer_source(&self) -> Option<(std::path::PathBuf, projector::Framing)> {
        if self.provider.open || self.screens.open || self.services.open || self.trimmer.is_some() {
            return None;
        }
        let g = &self.gallery;
        // While projecting, the panel belongs to the live output. A video chosen
        // in Multimedia plays only in its own card, unless it is already live.
        if self.output.is_some() || self.monitor != 0 {
            let item = g
                .selected
                .filter(|_| self.page == Page::Media && !g.table)
                .and_then(|i| g.items.get(i))?;
            let live = self
                .output
                .as_ref()
                .is_some_and(|p| p.scene.photo.as_ref() == Some(&item.path));
            return (!live && lumina::clips::video(&item.path))
                .then(|| (item.path.clone(), g.frame(Some(&item.path))));
        }
        let (path, fill) = match self.page {
            Page::Media => match g.selected.and_then(|i| g.items.get(i)) {
                Some(item) => (&item.path, g.frame(Some(&item.path))),
                None => return self.moving_logo(),
            },
            Page::Bible => (g.background.as_ref()?, projector::Framing::Fill),
            Page::Home => {
                // A slide with its own color hides the background.
                let Some(i) = self.selected else {
                    return self.moving_logo();
                };
                if let Some(slide) = self.songs[i].slides.get(self.idx)
                    && slide.style.background.is_some()
                {
                    return None;
                }
                (g.background.as_ref()?, projector::Framing::Fill)
            }
            _ => return None,
        };
        lumina::clips::video(path).then(|| (path.clone(), fill))
    }
    /// With nothing chosen the panel shows the logo, which may be a video.
    fn moving_logo(&self) -> Option<(std::path::PathBuf, projector::Framing)> {
        let g = &self.gallery;
        let logo = &g.items.get(g.logo_index()?)?.path;
        lumina::clips::video(logo).then(|| (logo.clone(), g.frame(Some(logo))))
    }
    /// The panel has a file of Multimedia, with its own pause.
    fn own_preview(&self) -> bool {
        self.page == Page::Media && self.gallery.selected.is_some()
    }
    /// Start, change or stop the moving preview to match what the panel shows.
    fn sync_trailer(&mut self, cx: &mut Context<Self>) {
        let wanted = self
            .trailer_source()
            .filter(|_| self.trailer.on || self.trailer.asked && self.own_preview())
            .map(|(path, fill)| {
                let cut = self.gallery.cut(Some(&path));
                (path, fill, cut)
            });
        if wanted == self.trailer.wanted {
            return;
        }
        self.trailer.wanted = wanted.clone();
        self.trailer.epoch += 1;
        if let Some(old) = self.trailer.image.take() {
            let pixels = old.read(cx).0.clone();
            cx.drop_image(pixels, None);
        }
        let Some((path, fill, cut)) = wanted else {
            return;
        };
        let epoch = self.trailer.epoch;
        cx.spawn(async move |this, cx| {
            use playback::Loop;
            // Wait a moment: the operator may only be passing by.
            cx.background_executor()
                .timer(std::time::Duration::from_millis(150))
                .await;
            let current = |this: &Self| this.trailer.epoch == epoch;
            if !this.update(cx, |this, _| current(this)).unwrap_or(false) {
                return;
            }
            let video = Loop::new(&path, fill, cut);
            loop {
                cx.background_executor().timer(Loop::INTERVAL).await;
                let on = this.update(cx, |this, cx| {
                    if !current(this) {
                        return false;
                    }
                    // A covered window draws nothing. The decoder waits with it,
                    // and with the pause.
                    if this.trailer.held && this.own_preview()
                        || this.trailer.image.as_ref().is_some_and(|v| !v.read(cx).1)
                    {
                        return true;
                    }
                    // Without the video the still picture stays in place.
                    let Ok(frame) = video.poll() else {
                        return false;
                    };
                    let first = this.trailer.image.is_none();
                    if let Some(pixels) =
                        frame.and_then(|f| image::RgbaImage::from_raw(Loop::W, Loop::H, f))
                    {
                        LiveImage::show(&mut this.trailer.image, pixels, cx);
                        if first {
                            cx.notify();
                        }
                    }
                    true
                });
                if !on.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }
    /// Build the panel picture, using the moving video where there is one.
    fn in_panel(&self, build: impl FnOnce() -> Div) -> Div {
        self.trailer.inside.set(true);
        let picture = build();
        self.trailer.inside.set(false);
        picture
    }
    fn moving(&self) -> Option<Entity<LiveImage>> {
        self.trailer
            .image
            .clone()
            .filter(|_| self.trailer.inside.get())
    }
    fn visual(&self, text: &str, monitor: bool) -> Div {
        let photo = if monitor {
            self.output.as_ref().and_then(|p| p.scene.photo.as_ref())
        } else {
            None
        };
        if let Some(path) = self
            .gallery
            .thumb(photo.or(self.gallery.background.as_ref()))
        {
            let mut layer = div()
                .relative()
                .size_full()
                .bg(rgb(0))
                .child(img(path).size_full().object_fit(if photo.is_some() {
                    ObjectFit::Contain
                } else {
                    ObjectFit::Cover
                }))
                .children(self.moving());
            if photo.is_none() {
                layer = layer.child(
                    div()
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x04062042))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_center()
                        .font_family(SANS)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(
                            div()
                                .w_full()
                                .min_w_0()
                                .px_3()
                                .whitespace_normal()
                                .child(text.to_owned()),
                        ),
                )
            }
            layer
        } else {
            preview(&Slide {
                layers: vec![],
                style: Default::default(),
                label: String::new(),
                text: text.to_string(),
            })
            .p_1()
        }
    }
    /// Library on top and backgrounds or playlists below.
    fn pane(&self, part: Part) -> AnyView {
        AnyView::from(self.panes[part as usize].clone())
            .cached(StyleRefinement::default().size_full())
    }
    fn top_view(&self, width: f32, cx: &mut Context<Self>) -> Div {
        match self.page {
            Page::Media => self.gallery_view(cx),
            Page::Bible => self.bible_view(width, cx),
            _ => self.home(cx),
        }
    }
    fn bottom_view(&self, cx: &mut Context<Self>) -> Div {
        if self.page == Page::Media {
            self.playlist_view(cx)
        } else {
            self.backgrounds(cx)
        }
    }
    fn stage_view(&self) -> Div {
        let (id, height) = match self.page {
            Page::Media => ("media-height", 186.),
            Page::Bible => ("bible-height", 171.),
            _ => ("songs-height", 171.),
        };
        let area = div().flex_1().min_h_0();
        if self.page != Page::Media && !self.show_backgrounds {
            return area.child(self.pane(Part::Top));
        }
        area.child(
            v_resizable(id)
                .child(
                    resizable_panel()
                        .size_range(px(276.)..px(10000.))
                        .child(self.pane(Part::Top)),
                )
                .child(
                    resizable_panel()
                        .size(px(height))
                        .size_range(px(128.)..px(640.))
                        .child(self.pane(Part::Bottom)),
                ),
        )
    }
    fn columns(&self, id: &'static str, side: Div, center: Div, monitor: Div) -> Div {
        // Absolute children give every column a definite size. Percentages inside
        // a flexible panel could otherwise collapse to zero and hide the monitor.
        let fill = |el: Div| {
            div()
                .relative()
                .size_full()
                .child(el.absolute().top_0().left_0().size_full())
        };
        div().size_full().min_h_0().child(
            h_resizable(id)
                .child(
                    resizable_panel()
                        .size(px(202.))
                        .size_range(px(180.)..px(410.))
                        .child(fill(side)),
                )
                .child(
                    resizable_panel()
                        .size_range(px(300.)..px(10000.))
                        .child(fill(center.px_3().pt_2())),
                )
                .child(
                    resizable_panel()
                        .size(px(274.))
                        .size_range(px(274.)..px(460.))
                        .child(fill(monitor)),
                ),
        )
    }
    fn home(&self, cx: &mut Context<Self>) -> Div {
        let side = self.library_view(cx);
        let Some(s) = self.selected.map(|i| &self.songs[i]) else {
            let center = self.welcome(cx);
            let monitor =
                self.live_panel(self.in_panel(|| self.logo_preview()), Action::Project, cx);
            return self.columns("songs-widths", side, center, monitor);
        };
        const GAP: f32 = interface::GRID_GAP;
        let tile = fit(
            self.tiles.get(),
            self.tile_size.read(cx).value().start(),
            GAP,
        );
        let mut grid = div()
            .id("grid")
            .track_scroll(&self.grid_scroll)
            .size_full()
            .flex()
            .flex_wrap()
            .content_start()
            .gap(px(GAP))
            .overflow_y_scroll();
        let live = self
            .output
            .as_ref()
            .filter(|p| {
                p.presented == p.seq && p.scene.photo.is_none() && !p.scene.visible().is_empty()
            })
            .and(self.live_song);
        let mut sections = Self::segments()
            .id("section-tabs")
            .overflow_x_scroll()
            .child(self.segment(
                "all-parts",
                "Todas",
                self.section.is_none(),
                Action::Section(None),
                cx,
            ));
        let mut seen = std::collections::HashSet::new();
        let filter = self.section.and_then(|i| s.slides.get(i)).map(|v| &v.label);
        for (i, slide) in s.slides.iter().enumerate() {
            if !slide.label.is_empty() && seen.insert(&slide.label) {
                sections = sections.child(self.segment(
                    ("part-tab", i),
                    slide.label.clone(),
                    filter == Some(&slide.label),
                    Action::Section(Some(i)),
                    cx,
                ));
            }
            if filter.is_some_and(|label| label != &slide.label) {
                continue;
            }
            let is_live = live == Some((s.id, i));
            grid = grid.child(
                div()
                    .id(("tile", i))
                    .w(px(tile))
                    .cursor_pointer()
                    .child(
                        // The same shape and scale as the projection.
                        div()
                            .w_full()
                            .h(px((tile - 4.) * 0.5625 + 4.))
                            .rounded_md()
                            .overflow_hidden()
                            .border_2()
                            .border_color(rgb(if is_live {
                                0xff3434
                            } else if self.idx == i {
                                ACCENT
                            } else {
                                EDGE
                            }))
                            .hover(|e| e.border_color(rgb(ACCENT)))
                            .child(self.styled(slide, (tile - 4.) / 1920., false)),
                    )
                    .relative()
                    .child(
                        // Below the slide, so that it never covers the lyrics.
                        row().h(px(24.)).child(studio::chip(
                            format!("{} · {}", i + 1, slide.label),
                            &slide.label,
                        )),
                    )
                    .when(is_live, |el| {
                        el.child(
                            div()
                                .absolute()
                                .top(px(5.))
                                .right(px(5.))
                                .p_1()
                                .rounded_sm()
                                .bg(rgba(0x3a1020cc))
                                .child(interface::dot(0xff3030)),
                        )
                    })
                    .on_click(
                        cx.listener(move |this, _, w, cx| this.act(Action::Select(i), w, cx)),
                    ),
            );
        }
        // A small window keeps the title readable before the secondary controls.
        let narrow = self.tiles.get() < 470.;
        let center = col()
            .child(
                row()
                    .flex_none()
                    .child(icon("songs").size(px(18.)).text_color(rgb(ACCENT)))
                    .child(
                        title(s.title.clone())
                            .text_size(px(17.))
                            .min_w_0()
                            .truncate(),
                    )
                    .when(!narrow, |el| {
                        el.child(muted(s.artist.clone()).min_w_0().truncate())
                    })
                    .child(
                        self.tool("edit", "edit", "Editar", false, Action::Edit, cx)
                            .border_0()
                            .bg(rgb(BG)),
                    )
                    .child(separator().mx_0())
                    .child(
                        self.tool(
                            "backgrounds-toggle",
                            "media",
                            "Fondo",
                            false,
                            Action::Backgrounds,
                            cx,
                        )
                        .border_0()
                        .bg(rgb(BG))
                        .when(self.show_backgrounds, |el| el.text_color(rgb(0xb9afff))),
                    )
                    .child(self.symbol(
                        "service-add",
                        "plus",
                        "Añadir al servicio",
                        false,
                        Action::Service(service::Cmd::Add),
                        cx,
                    ))
                    .children(self.selected.map(|i| {
                        self.symbol(
                            "song-remove",
                            "trash",
                            "Eliminar de la biblioteca",
                            false,
                            Action::Remove(remove::Cmd::Ask(i)),
                            cx,
                        )
                    }))
                    .child(spacer())
                    .when(!narrow, |el| el.child(sizer(&self.tile_size, 96.))),
            )
            .child(
                row()
                    .flex_none()
                    .gap_3()
                    .child(sections.flex_1().min_w_0())
                    .child(self.softness(fade::Kind::Text)),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(measure(&self.tiles))
                    .child(grid),
            );
        let idle = self.in_panel(|| {
            self.styled(
                &s.slides[self.idx.min(s.slides.len() - 1)],
                256. / 1920.,
                false,
            )
        });
        let monitor = self.live_panel(idle, Action::Project, cx);
        self.columns("songs-widths", side, center, monitor)
    }
}
impl Render for Workspace {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.timer.set(self.screens.timer());
        let editing = self.editing_full() && !self.provider.open && !self.screens.open;
        let frame = col()
            .relative()
            .size_full()
            .gap_0()
            .bg(rgb(BG))
            .text_color(rgb(0xf1f4fc))
            .text_size(px(12.))
            .line_height(px(16.));
        if editing {
            return frame.child(self.editor_view(w, cx));
        }
        frame
            .child(self.header(cx))
            .child(if self.provider.open {
                self.provider_view(cx)
            } else if self.screens.open {
                self.screen_panel(cx)
            } else if self.services.open {
                self.service_view(cx)
            } else if matches!(self.page, Page::Home | Page::Bible | Page::Media) {
                self.stage_view()
            } else {
                // The workspace stays visible behind the three steps.
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.stage_view())
                    .child(div().absolute().inset_0().child(self.pane(Part::Wizard)))
            })
            .child(self.status_bar(cx))
            .children(
                (!self.provider.open && !self.screens.open && !self.services.open)
                    .then(|| {
                        self.topic_window(cx)
                            .or_else(|| self.bibles_window(cx))
                            .or_else(|| self.look_window(f32::from(w.viewport_size().width), cx))
                    })
                    .flatten(),
            )
            .children(self.trimmer.clone())
            .children(self.remove_dialog(cx))
    }
}

fn main() -> Result<(), String> {
    let done = start();
    // A program with its own window has nowhere else to say why it did not open.
    if let (Err(error), None) = (&done, std::env::args().nth(1)) {
        alert(error);
    }
    done
}
#[cfg(windows)]
fn alert(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let (text, title) = (wide(text), wide("Adora no pudo abrir"));
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_ICONERROR,
        )
    };
}
#[cfg(target_os = "macos")]
fn alert(text: &str) {
    // The text goes as an argument, so nothing in it runs as a script.
    let _ = std::process::Command::new("osascript")
        .args(["-e", "on run a", "-e"])
        .arg("display alert \"Adora no pudo abrir\" message (item 1 of a) as critical")
        .args(["-e", "end run", "--", text])
        .status();
}
#[cfg(not(any(windows, target_os = "macos")))]
fn alert(_: &str) {}
fn start() -> Result<(), String> {
    match std::env::args().nth(1).as_deref() {
        Some("--displays") => {
            displays::scan();
            return Ok(());
        }
        Some("--cards") => {
            engine::scan();
            return Ok(());
        }
        Some("--output") => {
            output::run();
            return Ok(());
        }
        Some("--bench-output") => return projector::benchmark(),
        _ => {}
    }
    let video_test = std::env::args().any(|a| a == "--smoke-video");
    let keys = std::env::args().any(|a| a == "--smoke-keys");
    let smoke = keys || video_test || std::env::args().any(|a| a == "--smoke-test");
    let dir = if smoke {
        std::env::temp_dir().join(format!(
            "lumina-smoke-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    } else {
        std::env::var_os("LUMINA_DATA")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                // The app was called Lumina. Whoever has songs there keeps using them.
                let base = dirs::data_local_dir()?;
                let before = base.join("Lumina");
                Some(if before.join("lumina.sqlite3").exists() {
                    before
                } else {
                    base.join("Adora")
                })
            })
            .ok_or("No hay directorio de datos")?
    };
    let place = |e: String| {
        format!(
            "Adora no puede guardar sus datos en esta carpeta:\n{}\n\nRevisa que haya espacio libre y que no sea una carpeta de red o sincronizada.\n\nDetalle: {e}",
            dir.display()
        )
    };
    std::fs::create_dir_all(&dir).map_err(|e| place(e.to_string()))?;
    let db = Library::open(&dir.join("lumina.sqlite3")).map_err(place)?;
    projector::keep_log(&dir);
    let songs = db.all()?;
    if smoke {
        let test = dir.join("prueba.png");
        image::RgbImage::from_pixel(64, 36, image::Rgb([22, 70, 114]))
            .save(&test)
            .unwrap();
        let db = lumina::media::Media::open(&dir)?;
        db.add_paths(vec![test]);
        if video_test {
            for (name, pattern, duration) in [
                ("z-test1.mp4", "testsrc2=size=640x360:rate=30", "2"),
                ("z-test2.mp4", "color=blue:size=640x360:rate=30", "1"),
            ] {
                let path = dir.join(name);
                let ok = lumina::clips::ffmpeg()
                    .args([
                        "-v",
                        "error",
                        "-f",
                        "lavfi",
                        "-i",
                        pattern,
                        "-f",
                        "lavfi",
                        "-i",
                        "anullsrc=r=48000:cl=stereo",
                        "-t",
                        duration,
                        "-c:v",
                        "libx264",
                        "-c:a",
                        "aac",
                    ])
                    .arg(&path)
                    .status()
                    .map_err(|e| e.to_string())?;
                if !ok.success() || db.add_paths(vec![path]) != (1, 0) {
                    return Err("No se pudo importar el video de prueba".into());
                }
            }
        }
    }
    let media = lumina::media::Media::open(&dir)?;
    let items = media.all()?;
    let lists = media.lists()?;
    Application::new()
        .with_assets(interface::Symbols)
        .run(move |cx| {
            gpui_component::init(cx);
            Theme::change(ThemeMode::Dark, None, cx);
            interface::setup(cx);
            let bounds = Bounds::centered(None, size(px(1170.), px(730.)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(900.), px(590.))),
                    ..Default::default()
                },
                move |w, cx| {
                    w.set_window_title("Adora");
                    let view =
                        cx.new(|cx| Workspace::new(db, songs, dir, items, media, lists, w, cx));
                    #[cfg(debug_assertions)]
                    view.update(cx, |workspace, cx| workspace.review(w, cx));
                    view.update(cx, |workspace, cx| {
                        // Know from the start whether the chosen monitor is there.
                        if workspace.screens.assigned() {
                            workspace.watch_displays(cx);
                        }
                    });
                    if smoke {
                        view.update(cx, |workspace, cx| {
                            if video_test {workspace.preview_probe=Some(Default::default());}
                            cx.spawn_in(w, async move |this, cx| {
                                if keys {
                                    for key in [
                                        "f3", "j", "n", "space", "3", "space", "1", "6", "enter",
                                        "space", "left",
                                    ] {
                                        cx.background_executor()
                                            .timer(std::time::Duration::from_millis(240))
                                            .await;
                                        if matches!(key, "enter" | "left") {
                                            this.update_in(cx, |this, _, _| {
                                                if key == "enter" {
                                                    assert!(
                                                        this.page == Page::Bible
                                                            && this.output.is_none()
                                                    )
                                                } else {
                                                    assert!(
                                                        this.output
                                                            .as_ref()
                                                            .unwrap()
                                                            .scene
                                                            .visible()
                                                            .contains("Juan 3:17")
                                                    )
                                                }
                                            })
                                            .unwrap();
                                        }
                                        cx.update(|w, cx| {
                                            w.dispatch_keystroke(
                                                Keystroke::parse(key).unwrap(),
                                                cx,
                                            );
                                        })
                                        .unwrap();
                                    }
                                    cx.background_executor()
                                        .timer(std::time::Duration::from_millis(500))
                                        .await;
                                    this.update_in(cx, |this, _, cx| {
                                        let p = this.output.as_ref().unwrap();
                                        assert!(p.scene.visible().contains("Juan 3:16"));
                                        assert_eq!(p.presented, p.seq);
                                        println!("Teclado GPUI OK");
                                        cx.quit()
                                    })
                                    .unwrap();
                                    return;
                                }
                                let mut actions = vec![
                                    Action::Create,
                                    Action::Example,
                                    Action::Page(Page::Structure),
                                    Action::Generate,
                                    Action::Select(1),
                                    Action::Split,
                                    Action::Save(false),
                                    Action::Project,
                                    Action::Select(2),
                                    Action::Hide,
                                    Action::Black,
                                    Action::Black,
                                    Action::Hide,
                                    Action::Edit,
                                    Action::Page(Page::Home),
                                    Action::Bible(reader::Command::Search),
                                    Action::Bible(reader::Command::Step(true)),
                                    Action::Bible(reader::Command::Step(true)),
                                    Action::Bible(reader::Command::Step(true)),
                                    Action::Bible(reader::Command::Step(false)),
                                    Action::Page(Page::Media),
                                    Action::Gallery(gallery::Command::Select(0)),
                                    Action::Gallery(gallery::Command::Apply),
                                    Action::Gallery(gallery::Command::Project),
                                    Action::Gallery(gallery::Command::Restore),
                                ];
                                if video_test {
                                    actions.extend([
                                        Action::Gallery(gallery::Command::Select(1)),
                                        Action::Queue(queue::Cmd::Folder(1)),
                                        Action::Queue(queue::Cmd::Play(0)),
                                        Action::Queue(queue::Cmd::Pause),
                                        Action::Queue(queue::Cmd::Seek(1000)),
                                        Action::Queue(queue::Cmd::Mute),
                                        Action::Queue(queue::Cmd::Mute),
                                        Action::Queue(queue::Cmd::Pause),
                                        Action::Queue(queue::Cmd::Stop),
                                    ]);
                                }
                                actions.push(Action::CloseOutput);
                                for action in actions {
                                    cx.background_executor()
                                        .timer(std::time::Duration::from_millis(
                                            if matches!(action, Action::Queue(queue::Cmd::Stop)) {
                                                3600
                                            } else if matches!(
                                                action,
                                                Action::Queue(queue::Cmd::Mute)
                                            ) {
                                                // The first frame after a seek is sometimes reported
                                                // later than 300 ms while another output is open.
                                                1200
                                            } else {
                                                300
                                            },
                                        ))
                                        .await;
                                    this.update_in(cx, |this, w, cx| {
                                        if matches!(action, Action::CloseOutput) {
                                            let p = this.output.as_ref().unwrap();
                                            assert!(p.scene.visible().contains("Juan 4:2"));
                                            assert!(
                                                p.scene.background.is_some()
                                                    && p.scene.photo.is_none()
                                            );
                                            assert_eq!(p.seq, p.presented);
                                        }
                                        if matches!(action, Action::Queue(queue::Cmd::Stop)) {
                                            assert!(this.queue.preloaded);
                                            assert_ne!(
                                                this.queue.lists[0].clips[0],
                                                this.queue.lists[0].clips[1]
                                            );
                                            assert!(this.queue.done);
                                            assert_eq!(this.queue.frames, 30);
                                            assert_eq!(this.queue.playing, Some((0, 1)));
                                            assert_eq!(this.queue.lists[0].clips.len(), 2);
                                            let paints=this.preview_probe.as_ref().unwrap().get();
                                            assert!(paints>0,"El monitor no se dibujó");
                                            println!("Avance automático verificado · {paints} comprobaciones de encuadre en GPUI");
                                        }
                                        if matches!(action, Action::Queue(queue::Cmd::Mute)) {
                                            let p = this.output.as_ref().unwrap();
                                            assert!(p.scene.paused);
                                            assert_eq!(p.scene.offset_ms, 1000);
                                            assert_eq!(this.queue.frames, 1);
                                            assert_eq!(p.scene.volume == 0, this.queue.muted);
                                        }
                                        this.act(action, w, cx);
                                        if matches!(
                                            action,
                                            Action::Project | Action::Black | Action::Hide
                                        ) {
                                            assert!(this.output.is_some());
                                        }
                                        if matches!(action, Action::Edit) {
                                            let p = this.output.as_ref().unwrap();
                                            assert_eq!(p.seq, p.presented);
                                            assert_eq!(
                                                p.scene.visible(),
                                                this.songs[0].slides[2].text
                                            );
                                            assert!(this.page == Page::Review);
                                            assert_eq!(this.slides.len(), 6);
                                            assert_eq!(
                                                this.db.all().unwrap()[0].slides,
                                                this.slides
                                            );
                                        }
                                        if matches!(action, Action::Bible(reader::Command::Search))
                                        {
                                            assert_eq!(
                                                this.output.as_ref().unwrap().scene.visible(),
                                                this.songs[0].slides[2].text
                                            );
                                        }
                                        if matches!(
                                            action,
                                            Action::Bible(reader::Command::Step(false))
                                        ) {
                                            assert!(
                                                this.output
                                                    .as_ref()
                                                    .unwrap()
                                                    .scene
                                                    .visible()
                                                    .contains("Juan 4:2")
                                            );
                                        }
                                        if matches!(action, Action::CloseOutput) {
                                            assert!(this.output.is_none());
                                            println!("Adora smoke OK");
                                            cx.quit();
                                        }
                                    })
                                    .unwrap();
                                }
                            })
                            .detach();
                        });
                    }
                    cx.new(|cx| Root::new(view, w, cx))
                },
            )
            .unwrap();
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            cx.activate(true);
        });
    Ok(())
}

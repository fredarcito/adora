use super::*;
use crate::interface::{level, level_field};
use gpui_component::menu::ContextMenuExt;
use gpui_component::slider::{SliderEvent, SliderState};
use lumina::{
    clips::{Playlist, clock, video},
    media::Media,
};

#[derive(Clone)]
pub struct FolderDrag(pub String);
impl Render for FolderDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        card().child(self.0.clone())
    }
}
#[derive(Clone)]
pub struct Drag {
    pub from: Option<usize>,
    pub hash: String,
    pub name: String,
}
impl Render for Drag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        card().child(self.name.clone())
    }
}
pub struct Queue {
    pub store: Media,
    pub lists: Vec<Playlist>,
    active: usize,
    pub playing: Option<(usize, usize)>,
    name: Entity<InputState>,
    naming: bool,
    width: std::rc::Rc<std::cell::Cell<f32>>,
    size: Entity<SliderState>,
    pub volume: Entity<SliderState>,
    pub frames: u64,
    pub serial: u64,
    pub done: bool,
    pub muted: bool,
    pub preloaded: bool,
}
#[derive(Clone, Copy)]
pub enum Cmd {
    Name,
    New,
    Switch(usize),
    Add(usize),
    Remove(usize),
    Play(usize),
    Pause,
    Next(bool),
    Stop,
    Continuous,
    Loop,
    Volume,
    Mute,
    Seek(u64),
    RepeatOne,
    Folder(usize),
}

impl Queue {
    pub fn new(
        store: Media,
        mut lists: Vec<Playlist>,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Self {
        if lists.is_empty() {
            lists.push(Playlist::new("Domingo AM".into()))
        }
        let name = input("Nueva lista", 1, w, cx);
        let size = cx.new(|_| {
            SliderState::new()
                .max(195.)
                .min(82.)
                .step(5.)
                .default_value(102.)
        });
        cx.subscribe(&size, |_, _, _: &SliderEvent, cx| cx.notify())
            .detach();
        let volume = cx.new(|_| SliderState::new().default_value(75.));
        cx.subscribe_in(&volume, w, |this, _, _: &SliderEvent, w, cx| {
            this.act(Action::Queue(Cmd::Volume), w, cx)
        })
        .detach();
        Self {
            store,
            lists,
            active: 0,
            naming: false,
            width: Default::default(),
            playing: None,
            name,
            size,
            volume,
            frames: 0,
            serial: 0,
            done: false,
            muted: false,
            preloaded: false,
        }
    }
    pub fn gain(&self, cx: &App) -> u8 {
        if self.muted {
            0
        } else {
            self.volume.read(cx).value().start() as u8
        }
    }
    fn save(&mut self, list: Playlist) -> Result<(), String> {
        self.store.save_list(self.active, &list)?;
        self.lists[self.active] = list;
        Ok(())
    }
    fn edit(&mut self, from: Option<usize>, to: usize, hash: Option<String>) -> Result<(), String> {
        let mut list = self.lists[self.active].clone();
        let mut indices = (0..list.clips.len()).collect::<Vec<_>>();
        if let Some(from) = from {
            if from >= indices.len() {
                return Ok(());
            }
            let old = indices.remove(from);
            if hash.is_some() {
                if !list.move_to(from, to) {
                    return Ok(());
                }
                indices.insert(to.min(indices.len()), old);
            } else {
                list.clips.remove(from);
            }
        } else if let Some(hash) = hash {
            let pos = to.min(indices.len());
            list.clips.insert(pos, hash);
            indices.insert(pos, usize::MAX);
        }
        self.save(list)?;
        if let Some((id, idx)) = self.playing
            && id == self.active
        {
            self.playing = indices.iter().position(|i| *i == idx).map(|i| (id, i));
        }
        Ok(())
    }
}

impl Workspace {
    pub fn upcoming_path(&self) -> Option<std::path::PathBuf> {
        let (id, i) = self.queue.playing?;
        let list = self.queue.lists.get(id)?;
        let hash = &list.clips[list.after_end(i)?];
        self.gallery
            .items
            .iter()
            .find(|v| &v.hash == hash)
            .map(|v| v.path.clone())
    }
    /// Position of the video that is being projected.
    pub fn elapsed(&self, total: u64) -> u64 {
        let q = &self.queue;
        match &self.output {
            Some(p) if !q.done => (p.scene.offset_ms + q.frames * 1000 / 30).min(total),
            _ => total,
        }
    }
    fn sync_upcoming(&mut self) {
        let path = self.upcoming_path();
        if let Some(p) = self.output.as_mut()
            && p.scene.upcoming != path
        {
            let mut scene = p.scene.clone();
            scene.upcoming_frame = self.gallery.frame(path.as_deref());
            scene.upcoming_cut = self.gallery.cut(path.as_deref());
            scene.upcoming = path;
            p.send(scene);
        }
    }
    pub fn queue_action(&mut self, cmd: Cmd, w: &mut Window, cx: &mut Context<Self>) {
        let base = self.base_scene();
        let q = &mut self.queue;
        let mut list = q.lists[q.active].clone();
        let result = match cmd {
            Cmd::New => {
                let name = q.name.read(cx).value().trim().to_owned();
                if name.is_empty() || q.lists.iter().any(|l| l.title.eq_ignore_ascii_case(&name)) {
                    self.notice = "Escribe un nombre nuevo para la lista.".into();
                    return;
                }
                let next = Playlist::new(name);
                q.store.save_list(q.lists.len(), &next).map(|_| {
                    q.active = q.lists.len();
                    q.lists.push(next);
                    q.naming = false;
                    q.name.update(cx, |s, cx| s.set_value("", w, cx));
                })
            }
            Cmd::Name => {
                q.naming = !q.naming;
                if q.naming {
                    q.name.update(cx, |s, cx| s.focus(w, cx));
                }
                return;
            }
            Cmd::Switch(i) => {
                q.active = i;
                Ok(())
            }
            Cmd::Add(i) => q.edit(
                None,
                list.clips.len(),
                Some(self.gallery.items[i].hash.clone()),
            ),
            Cmd::Folder(i) => {
                let folder = &self.gallery.items[i].folder;
                let nested = format!("{folder} / ");
                let before = list.clips.len();
                list.clips.extend(
                    self.gallery
                        .items
                        .iter()
                        .filter(|v| {
                            video(&v.path) && (&v.folder == folder || v.folder.starts_with(&nested))
                        })
                        .map(|v| v.hash.clone()),
                );
                let added = list.clips.len() - before;
                if added == 0 {
                    self.notice = "La carpeta no contiene videos.".into();
                    return;
                }
                self.notice = format!("{added} videos añadidos a {}", list.title);
                q.save(list)
            }
            Cmd::Remove(i) => q.edit(Some(i), 0, None),
            Cmd::Continuous => {
                list.continuous = !list.continuous;
                list.repeat_one = false;
                if !list.continuous {
                    list.repeat = false;
                }
                q.save(list)
            }
            Cmd::RepeatOne => {
                list.repeat_one = !list.repeat_one;
                list.repeat = false;
                q.save(list)
            }
            Cmd::Loop => {
                list.repeat = !list.repeat;
                list.repeat_one = false;
                if list.repeat {
                    list.continuous = true;
                }
                q.save(list)
            }
            Cmd::Next(next) => {
                let index = if let Some((k, i)) = q.playing {
                    if next {
                        q.lists[k].next(i)
                    } else {
                        i.checked_sub(1)
                    }
                } else {
                    Some(0)
                };
                if let Some(i) = index {
                    let id = q.playing.map_or(q.active, |v| v.0);
                    self.start_clip(id, i, cx)
                }
                return;
            }
            Cmd::Play(i) => {
                let id = q.active;
                self.start_clip(id, i, cx);
                return;
            }
            Cmd::Pause | Cmd::Volume | Cmd::Mute | Cmd::Seek(_) | Cmd::Stop => {
                if matches!(cmd, Cmd::Mute) {
                    q.muted = !q.muted;
                }
                if self.output.is_none() {
                    return;
                }
                let mut scene = base;
                if !scene.photo.as_deref().is_some_and(video) {
                    return;
                }
                match cmd {
                    Cmd::Seek(ms) => {
                        let Some(item) = self
                            .gallery
                            .items
                            .iter()
                            .find(|v| Some(&v.path) == scene.photo.as_ref())
                        else {
                            return;
                        };
                        if item.duration == 0 {
                            return;
                        }
                        scene.offset_ms = ms
                            .min(scene.cut.end(item.duration).saturating_sub(67))
                            .max(scene.cut.from);
                        scene.paused |= q.done;
                        q.done = false;
                        q.frames = 0;
                        q.serial += 1;
                        scene.token = q.serial;
                    }
                    Cmd::Stop => {
                        scene.photo = None;
                        q.playing = None;
                    }
                    Cmd::Pause if q.done => {
                        scene.token += 1;
                        scene.offset_ms = scene.cut.from;
                        q.frames = 0;
                        scene.paused = false;
                        q.done = false;
                        q.serial = scene.token
                    }
                    Cmd::Pause => scene.paused = !scene.paused,
                    _ => {}
                }
                scene.volume = q.gain(cx);
                self.send_scene(scene, cx);
                return;
            }
        };
        if let Err(e) = result {
            self.notice = e;
        } else {
            self.sync_upcoming();
        }
    }
    fn start_clip(&mut self, id: usize, i: usize, cx: &mut Context<Self>) {
        let Some(hash) = self.queue.lists[id].clips.get(i) else {
            return;
        };
        let Some(item) = self
            .gallery
            .items
            .iter()
            .find(|item| &item.hash == hash && item.path.is_file())
        else {
            self.notice = "No se encontró el video en la biblioteca.".into();
            return;
        };
        let hash = hash.clone();
        let path = item.path.clone();
        let audio = item.audio;
        let cut = self.gallery.cut(Some(&path));
        let mut scene = self.base_scene();
        self.queue.playing = Some((id, i));
        self.queue.frames = 0;
        self.queue.done = false;
        self.queue.serial += 1;
        scene.photo = Some(path);
        scene.token = self.queue.serial;
        scene.paused = false;
        scene.audio = audio;
        scene.repeat = false;
        scene.volume = self.queue.gain(cx);
        scene.cut = cut;
        scene.offset_ms = cut.from;
        self.send_scene(scene, cx);
        self.touch_media(&hash);
    }
    pub fn video_update(&mut self, f: &projector::Frame, cx: &mut Context<Self>) {
        let Some(p) = &self.output else { return };
        if p.seq != f.seq || !p.scene.photo.as_deref().is_some_and(video) {
            return;
        }
        self.queue.frames = f.video_frames;
        self.queue.preloaded = f.preloaded;
        if f.audio_error {
            self.notice = "Sin dispositivo de audio compatible.".into()
        }
        if !f.ended || self.queue.done {
            return;
        }
        self.queue.done = true;
        if !f.missing
            && let Some((id, i)) = self.queue.playing
        {
            let list = &self.queue.lists[id];
            if let Some(next) = list.after_end(i) {
                self.start_clip(id, next, cx)
            }
        }
    }
    fn drop_clip(&mut self, d: &Drag, to: usize, cx: &mut Context<Self>) {
        if let Err(e) = self.queue.edit(d.from, to, Some(d.hash.clone())) {
            self.notice = e
        }
        self.sync_upcoming();
        cx.notify();
    }
    pub fn transport(&self, cx: &mut Context<Self>) -> Div {
        let Some(p) = self.output.as_ref() else {
            return div();
        };
        let Some(item) = self
            .gallery
            .items
            .iter()
            .find(|v| Some(&v.path) == p.scene.photo.as_ref())
        else {
            return div();
        };
        let q = &self.queue;
        // Times count from the start of the part that is used.
        let (from, end) = (p.scene.cut.from, p.scene.cut.end(item.duration));
        let total = end.saturating_sub(from);
        let elapsed = self.elapsed(end).saturating_sub(from).min(total);
        let fraction = elapsed as f32 / total.max(1) as f32;
        let bounds = std::rc::Rc::new(std::cell::Cell::new(Bounds::<Pixels>::default()));
        let measured = bounds.clone();
        let token = p.scene.token;
        let status = if q.done {
            "Finalizado"
        } else if p.scene.paused {
            "Pausado"
        } else if q.frames == 0 {
            "Cargando…"
        } else {
            "En reproducción"
        };
        let place = q.playing.map(|(id, i)| {
            let list = &q.lists[id];
            let next = list
                .after_end(i)
                .and_then(|n| self.gallery.items.iter().find(|v| v.hash == list.clips[n]))
                .map(|v| format!(" · Sigue {}", v.name))
                .unwrap_or_default();
            format!("{} / {}{next}", i + 1, list.clips.len())
        });
        col()
            .gap_1()
            .flex_none()
            .child(
                row()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(item.name.clone()),
                    )
                    .when(status == "Cargando…", |el| {
                        el.child(crate::interface::spin("video-wait", 12.))
                    })
                    .child(muted(status).flex_none()),
            )
            .child(
                div()
                    .id("seek")
                    .relative()
                    .h(px(18.))
                    .w_full()
                    .cursor_pointer()
                    .child(
                        canvas(move |b, _, _| measured.set(b), |_, _, _, _| {})
                            .absolute()
                            .size_full(),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(6.))
                            .w_full()
                            .h(px(6.))
                            .bg(rgb(EDGE))
                            .rounded_md()
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(fraction))
                                    .rounded_md()
                                    .bg(rgb(ACCENT)),
                            ),
                    )
                    .on_click(cx.listener(move |this, e: &ClickEvent, w, cx| {
                        let b = bounds.get();
                        if b.size.width > px(0.)
                            && this.output.as_ref().is_some_and(|p| p.scene.token == token)
                        {
                            let pos = ((e.position().x - b.origin.x) / b.size.width).clamp(0., 1.);
                            this.act(
                                Action::Queue(Cmd::Seek(from + (pos * total as f32) as u64)),
                                w,
                                cx,
                            )
                        }
                    })),
            )
            .child(
                row()
                    .text_size(px(10.5))
                    .child(clock(elapsed))
                    .child(
                        muted(place.unwrap_or_default())
                            .flex_1()
                            .min_w_0()
                            .text_center()
                            .truncate(),
                    )
                    .child(muted(format!("−{}", clock(total - elapsed)))),
            )
    }
    pub fn playlist_view(&self, cx: &mut Context<Self>) -> Div {
        let q = &self.queue;
        let list = &q.lists[q.active];
        let mut lists = col().id("lists").overflow_y_scroll().flex_1().gap_0();
        for (i, l) in q.lists.iter().enumerate() {
            lists = lists.child(self.entry(
                ("list", i),
                "plan",
                0xf3f5fb,
                l.title.clone(),
                q.active == i,
                Action::Queue(Cmd::Switch(i)),
                cx,
            ));
        }
        let left = studio::sidebar()
            .child(
                row()
                    .flex_none()
                    .px_1()
                    .child(
                        title("Listas de reproducción")
                            .text_size(px(12.))
                            .min_w_0()
                            .truncate(),
                    )
                    .child(spacer())
                    .child(
                        self.symbol(
                            "name-list",
                            "plus",
                            "Nueva lista",
                            q.naming,
                            Action::Queue(Cmd::Name),
                            cx,
                        )
                        .border_0()
                        .h(px(18.)),
                    ),
            )
            .when(q.naming, |el| {
                el.child(
                    row()
                        .flex_none()
                        .gap_1()
                        .child(div().flex_1().child(level_field(&q.name)))
                        .child(level(self.symbol(
                            "new-list",
                            "check",
                            "Crear lista",
                            true,
                            Action::Queue(Cmd::New),
                            cx,
                        ))),
                )
            })
            .child(rule())
            .child(lists);
        const GAP: f32 = 6.;
        let mut grid = div()
            .id(("queue", q.active))
            .size_full()
            .flex()
            .flex_wrap()
            .gap(px(GAP))
            .content_start()
            .overflow_y_scroll();
        let size = fit(q.width.get(), q.size.read(cx).value().start(), GAP);
        let mut duration = 0;
        for (idx, hash) in list.clips.iter().enumerate() {
            let Some(at) = self.gallery.items.iter().position(|v| v.hash == *hash) else {
                continue;
            };
            let item = &self.gallery.items[at];
            duration += self.gallery.length(item);
            let drag = Drag {
                from: Some(idx),
                hash: hash.clone(),
                name: item.name.clone(),
            };
            let name = item.name.clone();
            let tile =
                div()
                    .id(("clip", idx))
                    .group("clip")
                    .relative()
                    .w(px(size))
                    .h(px(size * 0.5625))
                    .rounded_md()
                    .overflow_hidden()
                    .border_2()
                    .border_color(rgb(if q.playing == Some((q.active, idx)) {
                        0xff3434
                    } else {
                        EDGE
                    }))
                    .cursor_pointer()
                    .hover(|s| s.border_color(rgb(ACCENT)))
                    .child(
                        img(item.thumb.clone())
                            .size_full()
                            .object_fit(ObjectFit::Cover),
                    )
                    .child(
                        div()
                            .absolute()
                            .top(px(3.))
                            .left(px(3.))
                            .px_1()
                            .rounded_sm()
                            .bg(rgba(0x030614cc))
                            .text_size(px(10.))
                            .line_height(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("{:02}", idx + 1)),
                    )
                    .child(gallery::time_badge(self.gallery.length(item)))
                    .child(
                        div()
                            .id(("remove", idx))
                            .absolute()
                            .top(px(3.))
                            .right(px(3.))
                            .p(px(3.))
                            .rounded_sm()
                            .bg(rgba(0x030614dd))
                            .invisible()
                            .group_hover("clip", |el| el.visible())
                            .child(icon("close").size(px(9.)))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                cx.stop_propagation();
                                this.act(Action::Queue(Cmd::Remove(idx)), w, cx)
                            })),
                    )
                    // A tooltip would cover the menu of the right click.
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .w_full()
                            .px(px(4.))
                            .bg(rgba(0x030614dd))
                            .text_size(px(10.))
                            .line_height(px(18.))
                            .truncate()
                            .invisible()
                            .group_hover("clip", |el| el.visible())
                            .child(name),
                    )
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.act(Action::Queue(Cmd::Play(idx)), w, cx)
                    }))
                    .on_drag(drag, |d, _, _, cx| cx.new(|_| d.clone()))
                    .on_drop(cx.listener(move |this, d: &Drag, _, cx| {
                        cx.stop_propagation();
                        this.drop_clip(d, idx, cx)
                    }));
            grid = grid.child(
                div()
                    .id(("clip-menu", idx))
                    .child(tile.context_menu(self.media_menu(at, Some(idx), cx))),
            );
        }
        let end = list.clips.len();
        grid = grid
            .child(
                div()
                    .h(px(size * 0.5625))
                    .px_3()
                    .flex()
                    .items_center()
                    .child(muted(if end == 0 {
                        "Arrastra aquí videos o carpetas para formar la lista"
                    } else {
                        "+ Arrastra más videos"
                    })),
            )
            .on_drop(cx.listener(move |this, d: &FolderDrag, w, cx| {
                if let Some(i) = this.gallery.items.iter().position(|v| v.folder == d.0) {
                    this.act(Action::Queue(Cmd::Folder(i)), w, cx);
                }
            }))
            .on_drop(cx.listener(move |this, d: &Drag, _, cx| this.drop_clip(d, end, cx)));
        let current = self
            .output
            .as_ref()
            .filter(|p| p.scene.photo.as_deref().is_some_and(video));
        let running = current.is_some_and(|p| !p.scene.paused && !q.done);
        let other = current.is_some() && q.playing.is_none_or(|(k, _)| k != q.active) && end > 0;
        let controls = row()
            .flex_none()
            .child(icon("film").size(px(16.)))
            .child(
                title(list.title.clone())
                    .text_size(px(14.))
                    .min_w_0()
                    .truncate(),
            )
            .child(muted(format!(
                "{end} {} · {}",
                if end == 1 { "video" } else { "videos" },
                clock(duration)
            )))
            .child(spacer())
            .child(sizer(&q.size, 80.))
            .child(self.symbol(
                "q-prev",
                "prev",
                "Video anterior",
                false,
                Action::Queue(Cmd::Next(false)),
                cx,
            ))
            .child(
                self.symbol(
                    "q-play",
                    if running { "pause" } else { "play" },
                    if running { "Pausar" } else { "Reproducir" },
                    true,
                    Action::Queue(if current.is_some() {
                        Cmd::Pause
                    } else {
                        Cmd::Play(0)
                    }),
                    cx,
                )
                .w(px(38.)),
            )
            .child(self.symbol(
                "q-next",
                "next",
                "Video siguiente",
                false,
                Action::Queue(Cmd::Next(true)),
                cx,
            ))
            .when(current.is_some(), |bar| {
                bar.child(self.symbol(
                    "q-stop",
                    "stop",
                    "Detener y volver al texto",
                    false,
                    Action::Queue(Cmd::Stop),
                    cx,
                ))
            })
            .when(other, |bar| {
                bar.child(self.tool(
                    "start-list",
                    "play",
                    "Lista",
                    false,
                    Action::Queue(Cmd::Play(0)),
                    cx,
                ))
            })
            .child(
                self.symbol(
                    "q-single",
                    "loop",
                    "Repetir este video",
                    list.repeat_one,
                    Action::Queue(Cmd::RepeatOne),
                    cx,
                )
                .gap_1()
                .child("1"),
            )
            .child(self.symbol(
                "q-loop",
                "loop",
                "Repetir la lista",
                list.repeat,
                Action::Queue(Cmd::Loop),
                cx,
            ))
            .child(separator().mx_0())
            .child(self.toggle(
                "q-auto",
                "Continuo",
                list.continuous,
                Action::Queue(Cmd::Continuous),
                cx,
            ));
        gallery::shelf(
            left,
            controls,
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(measure(&q.width))
                .child(grid),
        )
    }
}

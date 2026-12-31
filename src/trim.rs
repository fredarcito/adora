//! Window to choose where a video starts and ends, its cover and its own framing. The file is never modified.
use super::*;
use crate::playback::{Loop, still};
use crate::projector::{Cut, Framing};
use lumina::media::Item;

const SIZE: (u32, u32) = (960, 540);
/// Pictures along the time line.
const STRIP: u64 = 12;
/// The shortest result.
const LEAST: u64 = 1000;

#[derive(Clone, Copy, PartialEq)]
enum Grip {
    From,
    To,
    Head,
}
/// It redraws on its own, so a playing video does not repaint the workspace.
pub struct Trimmer {
    workspace: WeakEntity<Workspace>,
    hash: String,
    name: String,
    path: std::path::PathBuf,
    total: u64,
    cut: Cut,
    /// Moment shown in the preview.
    at: u64,
    grip: Option<Grip>,
    /// Framing of this video alone. Without it, the general one.
    own: Option<Framing>,
    usual: Framing,
    /// Moment chosen as the cover. It is saved with the rest.
    cover: Option<u64>,
    playing: bool,
    /// Changes when something else has to be shown.
    epoch: usize,
    looking: bool,
    image: Option<Entity<LiveImage>>,
    strip: Vec<std::sync::Arc<RenderImage>>,
    track: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
}
/// Minutes, seconds and tenths.
fn precise(ms: u64) -> String {
    format!("{}.{}", lumina::clips::clock(ms), ms / 100 % 10)
}
/// Move one end without crossing the other.
fn moved(cut: Cut, total: u64, grip: Grip, ms: u64) -> Cut {
    let end = cut.end(total);
    match grip {
        Grip::From => Cut {
            from: ms.min(end.saturating_sub(LEAST)),
            ..cut
        },
        Grip::To => {
            let to = ms.clamp((cut.from + LEAST).min(total), total);
            Cut {
                to: if to >= total { 0 } else { to },
                ..cut
            }
        }
        Grip::Head => cut,
    }
}
impl Trimmer {
    pub fn open(
        item: &Item,
        cut: Cut,
        own: Option<Framing>,
        usual: Framing,
        cx: &mut Context<Workspace>,
    ) -> Entity<Self> {
        let workspace = cx.entity().downgrade();
        let item = item.clone();
        cx.new(|cx| {
            let this = Self {
                workspace,
                hash: item.hash,
                name: item.name,
                path: item.path,
                total: item.duration,
                cut,
                at: cut.from,
                grip: None,
                own,
                usual,
                cover: None,
                playing: false,
                epoch: 0,
                looking: false,
                image: None,
                strip: vec![],
                track: Default::default(),
            };
            this.fill_strip(cx);
            this
        })
    }
    fn fill_strip(&self, cx: &mut Context<Self>) {
        let (path, total) = (self.path.clone(), self.total);
        cx.spawn(async move |this, cx| {
            // The large picture goes first.
            let _ = this.update(cx, |this, cx| this.look(cx));
            for i in 0..STRIP {
                let path = path.clone();
                let ms = total * (2 * i + 1) / (2 * STRIP);
                let data = cx
                    .background_executor()
                    .spawn(async move { still(&path, ms, Framing::Fill, (160, 90)) })
                    .await;
                let Some(pixels) = data.and_then(|d| image::RgbaImage::from_raw(160, 90, d)) else {
                    continue;
                };
                let picture =
                    std::sync::Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]));
                let open = this.update(cx, |this, cx| {
                    this.strip.push(picture);
                    cx.notify()
                });
                if open.is_err() {
                    return;
                }
            }
        })
        .detach();
    }
    fn show(&mut self, data: Vec<u8>, cx: &mut Context<Self>) {
        if let Some(pixels) = image::RgbaImage::from_raw(SIZE.0, SIZE.1, data) {
            LiveImage::show(&mut self.image, pixels, cx);
            cx.notify();
        }
    }
    /// Bring the still picture of the current moment. Only one is decoded at a time.
    fn look(&mut self, cx: &mut Context<Self>) {
        if self.looking || self.playing {
            return;
        }
        self.looking = true;
        cx.spawn(async move |this, cx| {
            loop {
                let now = |this: &Self| (this.at, this.frame());
                let Ok((path, (at, frame))) =
                    this.update(cx, |this, _| (this.path.clone(), now(this)))
                else {
                    return;
                };
                let data = cx
                    .background_executor()
                    .spawn(async move { still(&path, at, frame, SIZE) })
                    .await;
                let again = this.update(cx, |this, cx| {
                    if !this.playing
                        && let Some(data) = data
                    {
                        this.show(data, cx);
                    }
                    let again = !this.playing && now(this) != (at, frame);
                    this.looking = again;
                    again
                });
                if !again.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }
    /// The picture is shown as it will be projected.
    fn frame(&self) -> Framing {
        self.own.unwrap_or(self.usual)
    }
    fn set_own(&mut self, own: Option<Framing>, cx: &mut Context<Self>) {
        let playing = self.playing;
        self.stop();
        self.own = own;
        if playing {
            self.play(cx)
        } else {
            self.look(cx)
        }
        cx.notify()
    }
    fn stop(&mut self) {
        self.playing = false;
        self.epoch += 1;
    }
    /// Play from the current moment. It ends where the video would end.
    fn play(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        if self.playing {
            self.stop();
            return self.look(cx);
        }
        self.stop();
        let end = self.cut.end(self.total);
        if self.at + 100 >= self.total || (self.at + 100 >= end && self.at <= end) {
            self.at = self.cut.from;
        }
        self.playing = true;
        let (epoch, start, path) = (self.epoch, self.at, self.path.clone());
        let frame = self.frame();
        // Past the end mark the rest of the file can still be reviewed.
        let to = if start < end { self.cut.to } else { 0 };
        cx.spawn(async move |this, cx| {
            let video = Loop::once(&path, frame, Cut { from: start, to }, SIZE);
            let mut shown = 0u64;
            loop {
                cx.background_executor().timer(Loop::INTERVAL).await;
                let on = this.update(cx, |this, cx| {
                    if this.epoch != epoch {
                        return false;
                    }
                    match video.poll() {
                        Ok(Some(data)) => {
                            shown += 1;
                            this.at = (start + shown * 1000 / Loop::FPS).min(this.total);
                            this.show(data, cx);
                            true
                        }
                        Ok(None) => true,
                        Err(()) => {
                            this.stop();
                            cx.notify();
                            false
                        }
                    }
                });
                if !on.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }
    pub fn key(&mut self, key: &str, cx: &mut Context<Self>) {
        match key {
            "space" => self.play(cx),
            "left" => self.place(Grip::Head, self.at.saturating_sub(100), cx),
            "right" => self.place(Grip::Head, self.at + 100, cx),
            _ => {}
        }
    }
    fn place(&mut self, grip: Grip, ms: u64, cx: &mut Context<Self>) {
        self.stop();
        self.cut = moved(self.cut, self.total, grip, ms.min(self.total));
        self.at = match grip {
            Grip::From => self.cut.from,
            Grip::To => self.cut.end(self.total),
            Grip::Head => ms.min(self.total),
        }
        // The very last moment has no picture.
        .min(self.total.saturating_sub(67));
        self.look(cx);
        cx.notify();
    }
    fn moment(&self, x: Pixels) -> u64 {
        let b = self.track.get();
        if b.size.width <= px(0.) {
            return 0;
        }
        (((x - b.origin.x) / b.size.width).clamp(0., 1.) as f64 * self.total as f64) as u64
    }
    fn grab(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let b = self.track.get();
        let far = |ms: u64| {
            let mark = b.origin.x + b.size.width * (ms as f32 / self.total.max(1) as f32);
            f32::from(x - mark).abs()
        };
        let (from, to) = (far(self.cut.from), far(self.cut.end(self.total)));
        let grip = if from.min(to) > 12. {
            Grip::Head
        } else if from <= to {
            Grip::From
        } else {
            Grip::To
        };
        self.grip = Some(grip);
        self.place(grip, self.moment(x), cx);
    }
    /// Give back the pictures before the window goes away.
    pub fn release(&mut self, cx: &mut Context<Self>) {
        self.stop();
        if let Some(image) = self.image.take() {
            let pixels = image.read(cx).0.clone();
            cx.drop_image(pixels, None);
        }
        for picture in self.strip.drain(..) {
            cx.drop_image(picture, None);
        }
    }
    fn close(&mut self, cx: &mut Context<Self>) {
        self.release(cx);
        let _ = self.workspace.update(cx, |this, cx| {
            this.trimmer = None;
            cx.notify()
        });
    }
    fn save(&mut self, cx: &mut Context<Self>) {
        let (hash, cut, own) = (self.hash.clone(), self.cut, self.own);
        let _ = self.workspace.update(cx, |this, cx| {
            this.save_cut(hash.clone(), cut, cx);
            this.own_frame(hash, own, cx)
        });
        if let Some(ms) = self.cover {
            let (hash, path) = (self.hash.clone(), self.path.clone());
            let _ = self
                .workspace
                .update(cx, |this, cx| this.save_cover(hash, path, ms, cx));
        }
        self.close(cx);
    }
    fn button(
        &self,
        id: &'static str,
        label: &'static str,
        strong: bool,
        cx: &mut Context<Self>,
        run: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .h(px(34.))
            .px(px(14.))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded_md()
            .border_1()
            .border_color(rgb(if strong { BLUE } else { EDGE }))
            .bg(rgb(if strong { BLUE } else { BG }))
            .text_size(px(13.))
            .cursor_pointer()
            .hover(|el| el.border_color(rgb(ACCENT)))
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| run(this, cx)))
    }
    /// One end: its moment, small steps and the moment being shown.
    fn end_controls(
        &self,
        (name, back, forth, here): (&'static str, &'static str, &'static str, &'static str),
        grip: Grip,
        cx: &mut Context<Self>,
    ) -> Div {
        let ms = match grip {
            Grip::To => self.cut.end(self.total),
            _ => self.cut.from,
        };
        let step = |id, label, to: u64, cx: &mut Context<Self>| {
            self.quiet(id, label, cx, move |this, cx| this.place(grip, to, cx))
                .w(px(30.))
                .text_size(px(16.))
        };
        let time = Self::group()
            .child(step(back, "−", ms.saturating_sub(100), cx))
            .child(
                div()
                    .w(px(78.))
                    .text_center()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(precise(ms)),
            )
            .child(step(forth, "+", ms + 100, cx));
        let mark = self
            .quiet(here, "Marcar aquí", cx, move |this, cx| {
                let playing = this.playing && grip == Grip::From;
                this.place(grip, this.at, cx);
                if playing {
                    this.play(cx)
                }
            })
            .px_2()
            .text_color(rgb(ACCENT));
        let name = div().text_size(px(13.)).text_color(rgb(MUTED)).child(name);
        // Each end mirrors the other, next to its side of the time line.
        let line = row().flex_none().gap(px(10.));
        if grip == Grip::To {
            line.child(mark).child(name).child(time)
        } else {
            line.child(name).child(time).child(mark)
        }
    }
    /// A single frame around controls that belong together.
    fn group() -> Div {
        row()
            .flex_none()
            .h(px(34.))
            .p(px(2.))
            .gap(px(2.))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(EDGE))
            .bg(rgb(0x080d17))
    }
    /// A button without a frame, for what is secondary.
    fn quiet(
        &self,
        id: &'static str,
        label: &'static str,
        cx: &mut Context<Self>,
        run: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .h(px(28.))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .text_size(px(13.))
            .cursor_pointer()
            .hover(|el| el.opacity(0.75))
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| run(this, cx)))
    }
    fn framing(&self, cx: &mut Context<Self>) -> Div {
        let on = self.own.is_some();
        let choice = [Framing::Whole, Framing::Fill, Framing::Stretch]
            .into_iter()
            .zip(["own-whole", "own-fill", "own-stretch"])
            .map(|(frame, id)| {
                let chosen = self.own == Some(frame);
                self.quiet(id, frame.name(), cx, move |this, cx| {
                    this.set_own(Some(frame), cx)
                })
                .w(px(76.))
                .when(chosen, |el| el.bg(rgb(BLUE)))
                .when(!chosen, |el| el.text_color(rgb(0xb4c0d6)))
            })
            .collect::<Vec<_>>();
        row()
            .flex_none()
            .h(px(34.))
            .child(
                row()
                    .id("own-check")
                    .flex_1()
                    .min_w_0()
                    .cursor_pointer()
                    .text_size(px(13.))
                    .child(crate::interface::check_box(on))
                    .child("Encuadre propio para este video")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let own = this.own.is_none().then_some(this.usual);
                        this.set_own(own, cx)
                    })),
            )
            .map(|el| {
                if on {
                    el.child(Self::group().children(choice))
                } else {
                    el.child(muted(format!("Usa el general: {}", self.usual.name())).flex_none())
                }
            })
    }
    fn timeline(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let part = |ms: u64| relative(ms as f32 / self.total.max(1) as f32);
        let end = self.cut.end(self.total);
        let track = self.track.clone();
        let shade = || div().absolute().top_0().h_full().bg(rgba(0x02040bc8));
        let mark = |left: bool| {
            div()
                .absolute()
                .top(px(-3.))
                .bottom(px(-3.))
                .w(px(10.))
                .ml(px(if left { -10. } else { 0. }))
                .rounded(px(3.))
                .bg(rgb(ACCENT))
                .flex()
                .items_center()
                .justify_center()
                .child(div().w(px(2.)).h(px(16.)).rounded_full().bg(rgb(0xffffff)))
        };
        let track = div()
            .relative()
            .h(px(54.))
            .w_full()
            .child(
                row()
                    .size_full()
                    .gap_0()
                    .rounded_sm()
                    .overflow_hidden()
                    .bg(rgb(0x141c2d))
                    .children(self.strip.iter().map(|picture| {
                        div()
                            .w(relative(1. / STRIP as f32))
                            .h_full()
                            .flex_none()
                            .child(
                                img(picture.clone())
                                    .size_full()
                                    .object_fit(ObjectFit::Cover),
                            )
                    })),
            )
            .child(
                canvas(move |b, _, _| track.set(b), |_, _, _, _| {})
                    .absolute()
                    .inset_0()
                    .size_full(),
            )
            .child(shade().left_0().w(part(self.cut.from)))
            .child(shade().left(part(end)).right_0())
            .child(
                div()
                    .absolute()
                    .top_0()
                    .h_full()
                    .left(part(self.cut.from))
                    .w(part(end.saturating_sub(self.cut.from)))
                    .border_y_2()
                    .border_color(rgb(ACCENT)),
            )
            .child(mark(true).left(part(self.cut.from)))
            .child(mark(false).left(part(end)))
            .child(
                div()
                    .absolute()
                    .top(px(-5.))
                    .bottom(px(-5.))
                    .left(part(self.at))
                    .w(px(2.))
                    .bg(rgb(0xffffff)),
            );
        // The marks stick out of the pictures and can be taken there too.
        div()
            .id("trim-track")
            .flex_1()
            .min_w_0()
            .px(px(14.))
            .py(px(4.))
            .cursor_pointer()
            .child(track)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, _, cx| this.grab(e.position.x, cx)),
            )
    }
}
impl Render for Trimmer {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = w.viewport_size();
        let (vw, vh) = (f32::from(view.width), f32::from(view.height));
        // Everything but the picture takes a fixed height.
        let high = (vh - 420.).clamp(140., 520.);
        let width = (vw - 60.).min(900.);
        let length = self.cut.end(self.total).saturating_sub(self.cut.from);
        let chosen = self.cover == Some(self.at);
        let screen = div()
            .relative()
            .h(px(high))
            .w_full()
            .flex_none()
            .rounded_md()
            .overflow_hidden()
            // Not black, so the bars of the picture can be told from the window.
            .bg(rgb(0x141b2b))
            .children(self.image.clone())
            .when(self.image.is_none() && self.looking, |el| {
                el.flex()
                    .child(crate::interface::loading("trim-wait", "Abriendo el video…"))
            })
            .child(
                div()
                    .absolute()
                    .right(px(10.))
                    .bottom(px(10.))
                    .px_2()
                    .rounded_sm()
                    .bg(rgba(0x030614cc))
                    .text_size(px(12.))
                    .child(precise(self.at)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(10.))
                    .bottom(px(10.))
                    .child(self.button(
                        "trim-cover",
                        if chosen {
                            "✓ Esta será la portada"
                        } else {
                            "Usar como portada"
                        },
                        chosen,
                        cx,
                        |this, cx| {
                            this.stop();
                            this.cover = Some(this.at);
                            this.look(cx);
                            cx.notify()
                        },
                    )),
            );
        let panel = col()
            // Without its own barrier, the marks keep hearing the pointer.
            .id("trim-panel")
            .w(px(width))
            .p(px(24.))
            .gap(px(18.))
            .rounded_xl()
            .border_1()
            .border_color(rgb(0x3a465e))
            .bg(rgb(PANEL))
            .shadow_lg()
            .child(
                row()
                    .flex_none()
                    .gap_3()
                    .child(
                        title("Ajustar video")
                            .text_size(px(19.))
                            .line_height(px(24.))
                            .flex_none(),
                    )
                    .child(muted(self.name.clone()).flex_1().min_w_0().truncate())
                    .child(muted(format!(
                        "Dura {} de {}",
                        lumina::clips::clock(length),
                        lumina::clips::clock(self.total)
                    ))),
            )
            .child(screen)
            .child(
                row()
                    .flex_none()
                    .gap(px(8.))
                    .child(
                        self.button("trim-play", "", true, cx, |this, cx| this.play(cx))
                            .size(px(44.))
                            .px_0()
                            .child(icon(if self.playing { "pause" } else { "play" }).size(px(16.))),
                    )
                    .child(self.timeline(cx)),
            )
            .child(
                row()
                    .flex_none()
                    .child(self.end_controls(
                        ("Empieza", "from-less", "from-more", "from-here"),
                        Grip::From,
                        cx,
                    ))
                    .child(div().flex_1())
                    .child(self.end_controls(
                        ("Termina", "to-less", "to-more", "to-here"),
                        Grip::To,
                        cx,
                    )),
            )
            .child(self.framing(cx))
            .child(
                row()
                    .flex_none()
                    .gap(px(8.))
                    .pt(px(16.))
                    .border_t_1()
                    .border_color(rgb(EDGE))
                    .child(
                        muted("El archivo original no cambia. La vista previa no tiene sonido.")
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    )
                    .when(self.cut != Cut::default(), |el| {
                        el.child(
                            self.quiet("trim-clear", "Quitar recorte", cx, |this, cx| {
                                this.cut = Cut::default();
                                this.place(Grip::Head, 0, cx)
                            })
                            .h(px(34.))
                            .px(px(14.)),
                        )
                    })
                    .child(
                        self.quiet("trim-cancel", "Cancelar", cx, |this, cx| this.close(cx))
                            .h(px(34.))
                            .px(px(14.)),
                    )
                    .child(self.button("trim-save", "Guardar", true, cx, |this, cx| this.save(cx))),
            );
        div()
            .id("trim-back-drop")
            .absolute()
            .inset_0()
            .size_full()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x02040bb8))
            // The pointer may leave the time line while a mark is held.
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                let Some(grip) = this.grip else { return };
                if e.pressed_button != Some(MouseButton::Left) {
                    this.grip = None;
                    return;
                }
                this.place(grip, this.moment(e.position.x), cx)
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.grip = None),
            )
            .child(panel)
    }
}
impl Workspace {
    fn save_cover(
        &mut self,
        hash: String,
        path: std::path::PathBuf,
        ms: u64,
        cx: &mut Context<Self>,
    ) {
        let dest = self.queue.store.cover_path(&hash, ms);
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move { lumina::clips::cover(&path, ms, &dest) })
                .await;
            let _ = this.update(cx, |this, cx| {
                match done.and_then(|()| this.queue.store.set_cover(&hash, ms)) {
                    Ok(thumb) => {
                        for item in this.gallery.items.iter_mut().filter(|v| v.hash == hash) {
                            item.thumb = thumb.clone();
                        }
                        this.notice = "Portada guardada.".into();
                    }
                    Err(e) => this.notice = e,
                }
                cx.notify()
            });
        })
        .detach();
    }
    fn save_cut(&mut self, hash: String, cut: Cut, cx: &mut Context<Self>) {
        cx.notify();
        let mut cuts = self.gallery.cuts.clone();
        cuts.insert(hash.clone(), cut);
        cuts.retain(|_, v| *v != Cut::default());
        if cuts == self.gallery.cuts {
            return;
        }
        if let Err(e) = self.db.store("media_cuts", &cuts) {
            self.notice = e;
            return;
        }
        self.gallery.cuts = cuts;
        let live = self
            .output
            .as_ref()
            .and_then(|p| p.scene.photo.as_ref())
            .is_some_and(|p| {
                let mut items = self.gallery.items.iter();
                items.any(|v| v.hash == hash && &v.path == p)
            });
        self.notice = if live {
            "Recorte guardado. Se aplicará la próxima vez que proyectes este video."
        } else {
            "Recorte guardado."
        }
        .into();
    }
}
#[cfg(test)]
mod tests {
    use super::{Cut, Grip, moved};
    #[test]
    fn the_ends_never_cross() {
        let all = Cut::default();
        let cut = moved(all, 20_000, Grip::From, 5_000);
        assert_eq!((cut.from, cut.end(20_000)), (5_000, 20_000));
        let cut = moved(cut, 20_000, Grip::To, 1_000);
        assert_eq!(
            cut,
            Cut {
                from: 5_000,
                to: 6_000
            }
        );
        assert_eq!(moved(cut, 20_000, Grip::From, 9_000).from, 5_000);
        // Back at the end of the file there is nothing to remember.
        assert_eq!(moved(cut, 20_000, Grip::To, 20_000).to, 0);
    }
}

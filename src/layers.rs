use super::*;
use lumina::songs::{Content, Layer};
#[derive(Clone, Copy)]
pub enum Cmd {
    Text,
    Image(usize),
    Shape,
    Lock,
    Remove,
    Raise,
    Lower,
    Width(i8),
    Height(i8),
    Fade(i8),
    X(i8),
    Y(i8),
    Color,
    Edit,
}
#[derive(Clone)]
struct MoveLayer(usize);
impl Render for MoveLayer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        card().child(format!("Capa {}", self.0 + 1))
    }
}
impl Workspace {
    pub fn layer_action(&mut self, cmd: Cmd, cx: &mut Context<Self>) {
        if self.page != Page::Review {
            return;
        }
        let i = self.idx;
        let value = self.studio.layer_text.read(cx).value().trim().to_owned();
        let new = match cmd {
            Cmd::Text => Some(Content::Text("Nuevo texto".into())),
            Cmd::Image(index) => self
                .gallery
                .items
                .get(index)
                .filter(|m| !lumina::clips::video(&m.path))
                .map(|v| Content::Image(v.hash.clone())),
            Cmd::Shape => Some(Content::Rectangle),
            _ => None,
        };
        self.remember();
        let layers = &mut self.slides[i].layers;
        if let Some(content) = new {
            if layers.len() >= 16 {
                self.notice = "Máximo de 16 capas adicionales por diapositiva.".into();
                return;
            }
            let (width, height, color) = match content {
                Content::Image(_) => (22, 24, 0xffffff),
                Content::Text(_) => (55, 18, 0xffffff),
                Content::Rectangle => (55, 15, 0x274174),
            };
            self.studio.layer = layers.len();
            self.studio.design = true;
            // Each new layer lands a little lower so it never hides the previous one.
            let step = (layers.len() % 5) as u8 * 6;
            layers.push(Layer {
                content,
                x: 6 + step,
                y: 8 + step,
                width,
                height,
                opacity: 100,
                color,
                locked: false,
            });
        } else {
            let j = self.studio.layer;
            let Some(layer) = layers.get_mut(j) else {
                return;
            };
            if layer.locked && !matches!(cmd, Cmd::Lock) {
                self.notice = "Desbloquea la capa antes de modificarla.".into();
                return;
            }
            match cmd {
                Cmd::Lock => layer.locked = !layer.locked,
                Cmd::Edit if !value.is_empty() && matches!(layer.content, Content::Text(_)) => {
                    layer.content = Content::Text(value)
                }
                Cmd::Width(step) => {
                    layer.width = layer
                        .width
                        .saturating_add_signed(step)
                        .clamp(5, 100 - layer.x.min(95))
                }
                Cmd::Height(step) => {
                    layer.height = layer
                        .height
                        .saturating_add_signed(step)
                        .clamp(5, 100 - layer.y.min(95))
                }
                Cmd::Color => {
                    layer.color = match layer.color {
                        0xffffff => 0xffd46d,
                        0xffd46d => 0x193768,
                        0x193768 => 0x000000,
                        _ => 0xffffff,
                    }
                }
                Cmd::Fade(step) => {
                    layer.opacity = layer.opacity.saturating_add_signed(step).clamp(10, 100)
                }
                Cmd::X(step) => {
                    layer.x = layer
                        .x
                        .saturating_add_signed(step)
                        .min(100 - layer.width.min(100))
                }
                Cmd::Y(step) => {
                    layer.y = layer
                        .y
                        .saturating_add_signed(step)
                        .min(100 - layer.height.min(100))
                }
                Cmd::Remove => {
                    layers.remove(j);
                    self.studio.layer = j.saturating_sub(1);
                }
                Cmd::Raise => {
                    if j + 1 < layers.len() {
                        layers.swap(j, j + 1);
                        self.studio.layer += 1;
                    }
                }
                Cmd::Lower => {
                    if j > 0 {
                        layers.swap(j, j - 1);
                        self.studio.layer -= 1;
                    }
                }
                _ => {}
            }
        }
        self.schedule_draft(cx)
    }
    pub fn canvas_slide(&self, scale: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let bounds = std::rc::Rc::new(std::cell::Cell::new(Bounds::<Pixels>::default()));
        let measured = bounds.clone();
        let slide = &self.slides[self.idx];
        let mut frame = self
            .styled(slide, scale, false)
            .id("slide-canvas")
            .relative()
            .overflow_hidden()
            .child(
                canvas(move |b, _, _| measured.set(b), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            );
        for (i, l) in slide.layers.iter().enumerate() {
            let [x, y, w, h] = l.rect();
            frame = frame.child(
                div()
                    .id(("move-layer", i))
                    .absolute()
                    .left(relative(x))
                    .top(relative(y))
                    .w(relative(w))
                    .h(relative(h))
                    .cursor_pointer()
                    .border_1()
                    .border_color(if self.studio.layer == i {
                        rgb(ACCENT)
                    } else {
                        rgb(EDGE)
                    })
                    .when(!l.locked, |el| {
                        el.on_drag(MoveLayer(i), |d, _, _, cx| cx.new(|_| d.clone()))
                    })
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.act(Action::Studio(studio::Cmd::Layer(i)), w, cx)
                    })),
            );
        }
        frame.on_drop(cx.listener(move |this, d: &MoveLayer, w, cx| {
            let b = bounds.get();
            let m = w.mouse_position();
            if b.size.width <= px(0.) || b.size.height <= px(0.) {
                return;
            }
            this.remember();
            if let Some(layer) = this.slides[this.idx].layers.get_mut(d.0)
                && !layer.locked
            {
                let axis = |v: f32, size: u8| {
                    (v * 100. - size as f32 * 0.5)
                        .round()
                        .clamp(0., 100. - size.min(100) as f32) as u8
                };
                layer.x = axis((m.x - b.origin.x) / b.size.width, layer.width);
                layer.y = axis((m.y - b.origin.y) / b.size.height, layer.height);
                this.studio.layer = d.0;
                this.schedule_draft(cx);
                cx.notify();
            }
        }))
    }
}

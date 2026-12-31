//! Slide editor and the three step song wizard. Both share the canvas and the list.
use super::*;
use crate::controls::{Face, control, letter};
use crate::interface::{level, level_field};
use gpui_component::{
    Sizable,
    button::{Button, ButtonVariants},
    color_picker::ColorPicker,
    menu::{DropdownMenu, PopupMenuItem},
    select::Select,
    tooltip::Tooltip,
};
use lumina::songs::{Content, Style};
use studio::Cmd;

#[derive(Clone)]
struct SlideDrag(usize, String);
impl Render for SlideDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        row()
            .h(px(34.))
            .px_3()
            .rounded_md()
            .border_1()
            .border_color(rgb(ACCENT))
            .bg(rgb(0x1c2547))
            .shadow_lg()
            .text_size(px(13.))
            .text_color(rgb(0xffffff))
            .child(icon("drag").size(px(12.)))
            .child((self.0 + 1).to_string())
            .child(studio::chip(self.1.clone(), &self.1))
    }
}
/// Move one slide so that it takes the place of another.
fn reorder<T>(items: &mut Vec<T>, from: usize, to: usize) {
    if from < items.len() && to < items.len() {
        let item = items.remove(from);
        items.insert(to, item);
    }
}
/// Where a dragged slide falls: before the first one whose middle is below.
fn insertion(middles: impl Iterator<Item = f32>, y: f32) -> usize {
    middles.take_while(|middle| *middle < y).count()
}
/// Group of related controls in the properties panel.
fn group(name: &'static str) -> Div {
    col()
        .flex_none()
        .gap(px(8.))
        .pb(px(14.))
        .border_b_1()
        .border_color(rgb(EDGE))
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .child(name),
        )
}
impl From<Style> for Action {
    fn from(style: Style) -> Self {
        Action::Studio(Cmd::Style(style))
    }
}
const PLAIN: Style = Style {
    font: lumina::songs::Typeface::EMPTY,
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
};
/// Finished designs for songs. The background stays as chosen.
const PRESETS: [(&str, Style); 5] = [
    ("Clásico", PLAIN),
    (
        "Contraste, para fondos claros",
        Style {
            outline: 5,
            shadow: true,
            size: 88,
            ..PLAIN
        },
    ),
    (
        "Elegante",
        Style {
            serif: true,
            bold: false,
            spacing: 135,
            color: 0xffde86,
            ..PLAIN
        },
    ),
    (
        "A la izquierda",
        Style {
            align: -1,
            size: 76,
            spacing: 135,
            ..PLAIN
        },
    ),
    (
        "Abajo, para videos",
        Style {
            size: 60,
            vertical: 92,
            shadow: true,
            ..PLAIN
        },
    ),
];
fn radio(on: bool) -> Div {
    div()
        .size(px(15.))
        .flex_none()
        .rounded_full()
        .border_1()
        .border_color(rgb(if on { ACCENT } else { 0x5b6b88 }))
        .flex()
        .items_center()
        .justify_center()
        .when(on, |el| el.child(interface::dot(0xc6beff)))
}
// The wizard is a focused window, so its controls are larger than in the workspace.
const TALL: f32 = 38.;
fn big(el: Stateful<Div>) -> Stateful<Div> {
    el.h(px(TALL))
        .px(px(20.))
        .gap_2()
        .flex()
        .items_center()
        .justify_center()
        .rounded_lg()
        .text_size(px(14.))
        .line_height(px(20.))
}
fn medium(el: Stateful<Div>) -> Stateful<Div> {
    big(el).h(px(34.)).px(px(14.)).text_size(px(13.))
}
fn heading(s: impl Into<SharedString>) -> Div {
    title(s).text_size(px(20.)).line_height(px(26.))
}
fn subtitle(s: impl Into<SharedString>) -> Div {
    title(s).text_size(px(15.)).line_height(px(20.))
}
fn note(s: impl Into<SharedString>) -> Div {
    muted(s)
        .text_size(px(13.))
        .line_height(px(19.))
        .text_color(rgb(0xa9b5cc))
}
fn field(state: &Entity<InputState>) -> Input {
    Input::new(state)
        .min_h(px(TALL))
        .text_size(px(14.))
        .px(px(14.))
}
/// A short message with its own frame, so it never looks like one more caption.
fn banner(symbol: &'static str, color: u32, text: impl Into<SharedString>) -> Div {
    row()
        .flex_none()
        .gap_3()
        .px(px(14.))
        .py(px(10.))
        .rounded_lg()
        .border_1()
        .border_color(rgba(color << 8 | 0x66))
        .bg(rgba(color << 8 | 0x14))
        .child(icon(symbol).size(px(18.)).text_color(rgb(color)))
        .child(note(text).flex_1().min_w_0().text_color(rgb(0xdfe5f3)))
}
fn block() -> Div {
    col()
        .rounded_md()
        .border_1()
        .border_color(rgb(EDGE))
        .bg(rgb(PANEL))
        .p_3()
}

impl Workspace {
    pub fn editing_full(&self) -> bool {
        self.page == Page::Review && self.studio.full
    }
    fn saved(&self, cx: &App) -> bool {
        self.songs.iter().any(|s| {
            s.id == self.editing
                && s.slides == self.slides
                && self.name.read(cx).value().trim() == s.title
        })
    }
    fn repeated(&self, i: usize) -> bool {
        self.slides
            .iter()
            .enumerate()
            .any(|(n, s)| n != i && *s == self.slides[i])
    }
    fn overflow(&self, w: &Window) -> bool {
        !self.studio.ignore && self.obs_too_long(w, &self.slides[self.idx])
    }
    /// Reorder by dragging. The selected slide follows the one that was moved.
    /// Follow the pointer: mark the destination and scroll near the edges.
    fn drag_slide(&mut self, e: &DragMoveEvent<SlideDrag>, cx: &mut Context<Self>) {
        let from = e.drag(cx).0;
        let at = e.event.position;
        let next = e.bounds.contains(&at).then(|| {
            let list = &self.order_scroll;
            let edge = px(26.);
            let mut offset = list.offset();
            if at.y < e.bounds.top() + edge {
                offset.y = (offset.y + px(9.)).min(px(0.));
            } else if at.y > e.bounds.bottom() - edge {
                offset.y = (offset.y - px(9.)).max(-list.max_offset().height);
            }
            if offset != list.offset() {
                list.set_offset(offset);
                cx.notify();
            }
            let middles = (0..self.slides.len())
                .filter_map(|i| list.bounds_for_item(i))
                .map(|b| f32::from(b.center().y + offset.y));
            (from, insertion(middles, f32::from(at.y)))
        });
        if self.studio.drop != next {
            self.studio.drop = next;
            cx.notify();
        }
    }
    fn drop_slide(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let Some((from, before)) = self.studio.drop.take() else {
            return;
        };
        // Taking the slide out moves the ones after it.
        let to = if before > from { before - 1 } else { before };
        if from == to || from >= self.slides.len() || to >= self.slides.len() {
            return;
        }
        self.remember();
        reorder(&mut self.slides, from, to);
        self.idx = to;
        self.refresh_editor(w, cx);
    }
    /// Label of a slide. A click opens the sections to choose from.
    fn section_menu(&self, id: &'static str, i: usize, cx: &mut Context<Self>) -> Div {
        let label = self.slides[i].label.clone();
        let chip = studio::chip(label.clone(), &label).max_w_full().truncate();
        if self.studio.presentation {
            return chip;
        }
        // One more verse than the song has, and at least four.
        let verses = self
            .slides
            .iter()
            .filter_map(|s| s.label.strip_prefix("Verso ")?.trim().parse::<u8>().ok())
            .max()
            .unwrap_or(0)
            .saturating_add(1)
            .clamp(4, 12);
        let full = self.studio.full;
        let view = cx.entity().downgrade();
        let button = Button::new((id, i))
            .ghost()
            .h(px(24.))
            .px(px(3.))
            .tooltip("Cambiar la sección: verso, coro, puente…")
            .child(
                row()
                    .gap(px(3.))
                    .child(chip)
                    .child(icon("down").size(px(10.)).text_color(rgb(MUTED))),
            )
            .dropdown_menu(move |mut menu, _, _| {
                let names = (1..=verses)
                    .map(|n| (0u8, n))
                    .chain((1..studio::SECTIONS.len() as u8).map(|kind| (kind, 0)));
                for (kind, n) in names {
                    let mut name = studio::SECTIONS[kind as usize].to_owned();
                    if n > 0 {
                        name += &format!(" {n}");
                    }
                    if kind == 1 {
                        menu = menu.separator();
                    }
                    let (view, on) = (view.clone(), name == label);
                    menu = menu.item(
                        PopupMenuItem::element(move |_, _| studio::chip(name.clone(), &name))
                            .checked(on)
                            .on_click(move |_, w, cx| {
                                let a = Action::Studio(Cmd::Section(i, kind, n));
                                view.update(cx, |this, cx| this.act(a, w, cx)).ok();
                            }),
                    );
                }
                if full {
                    let view = view.clone();
                    menu = menu
                        .separator()
                        .item(
                            PopupMenuItem::new("Otro nombre…").on_click(move |_, w, cx| {
                                let a = Action::Studio(Cmd::Rename(i));
                                view.update(cx, |this, cx| this.act(a, w, cx)).ok();
                            }),
                        );
                }
                menu.min_w(px(150.))
            });
        div().flex_none().max_w_full().child(button)
    }
    fn slide_list(&self, thumbs: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let mut list = col()
            .id("order")
            .track_scroll(&self.order_scroll)
            .overflow_y_scroll()
            .flex_1()
            .gap(px(6.))
            .on_drag_move(
                cx.listener(|this, e: &DragMoveEvent<SlideDrag>, _, cx| this.drag_slide(e, cx)),
            )
            .on_drop(cx.listener(|this, _: &SlideDrag, w, cx| this.drop_slide(w, cx)));
        let moving = self.studio.drop.filter(|_| cx.has_active_drag());
        let last = self.slides.len().saturating_sub(1);
        for (i, s) in self.slides.iter().enumerate() {
            let on = self.idx == i;
            let mark = moving.and_then(|(from, to)| {
                // Around the slide itself nothing would change.
                if to == from || to == from + 1 {
                    None
                } else if to == i {
                    Some(true)
                } else if to == last + 1 && i == last {
                    Some(false)
                } else {
                    None
                }
            });
            let mut line = row()
                .id(("part", i))
                .relative()
                .when(moving.is_some_and(|v| v.0 == i), |el| el.opacity(0.35))
                .flex_none()
                .rounded_md()
                .border_2()
                .border_color(rgb(if on { ACCENT } else { BG }))
                .p_1()
                .cursor_pointer()
                .hover(|el| el.bg(rgb(0x141e31)))
                .on_drag(SlideDrag(i, s.label.clone()), |d, _, _, cx| {
                    cx.new(|_| d.clone())
                })
                .on_click(cx.listener(move |this, _, w, cx| this.act(Action::Select(i), w, cx)));
            if thumbs {
                line = line
                    .child(muted((i + 1).to_string()).w(px(14.)).text_center())
                    .child(
                        div()
                            .w(px(92.))
                            .h(px(52.))
                            .flex_none()
                            .rounded_sm()
                            .overflow_hidden()
                            .child(self.styled(s, 92. / 1920., false)),
                    )
            } else {
                line = line
                    .h(px(34.))
                    .px_2()
                    .border_1()
                    .border_color(rgb(if on { ACCENT } else { EDGE }))
                    .when(on, |el| el.bg(rgb(BLUE)))
                    .child(icon("drag").size(px(12.)))
                    .child(
                        div()
                            .w(px(22.))
                            .text_center()
                            .rounded_sm()
                            .border_1()
                            .border_color(rgb(0x4a5876))
                            .child((i + 1).to_string()),
                    )
            }
            line = line.child(
                col()
                    .gap_1()
                    .flex_1()
                    .items_start()
                    .child(self.section_menu("section", i, cx)),
            );
            if self.repeated(i) {
                line = line.child(
                    div()
                        .id(("linked", i))
                        .child(icon("link").size(px(12.)).text_color(rgb(if self.linked {
                            0xf3f5fb
                        } else {
                            0x57657f
                        })))
                        .tooltip(|w, cx| {
                            Tooltip::new("Se repite. Los cambios se copian si está vinculada")
                                .build(w, cx)
                        }),
                );
            }
            if let Some(above) = mark {
                let bar = div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .h(px(3.))
                    .rounded_full()
                    .bg(rgb(0xb0a4ff));
                line = line.child(if above {
                    bar.top(px(if i == 0 { -2. } else { -6. }))
                } else {
                    bar.bottom(px(-2.))
                });
            }
            list = list.child(line);
        }
        list
    }
    /// The slide at 16:9 and with the same proportions as the projected output.
    fn canvas_area(&self, cx: &mut Context<Self>) -> Div {
        let cell = self.studio.area.clone();
        let (aw, ah) = cell.get();
        let width = aw.min(ah * 16. / 9.).max(160.);
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                canvas(
                    move |b, w, _| {
                        let size = (f32::from(b.size.width), f32::from(b.size.height));
                        let old = cell.get();
                        if (old.0 - size.0).abs() > 1. || (old.1 - size.1).abs() > 1. {
                            cell.set(size);
                            w.on_next_frame(|w, _| w.refresh());
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(
                div()
                    .w(px(width))
                    .h(px(width * 9. / 16.))
                    .flex_none()
                    .rounded_md()
                    .overflow_hidden()
                    .child(self.canvas_slide(width / 1920., cx)),
            )
    }
    fn overflow_notice(&self, cx: &mut Context<Self>) -> Div {
        row()
            .flex_none()
            .px_3()
            .py(px(5.))
            .rounded_md()
            .border_1()
            .border_color(rgb(0x9a6d1c))
            .bg(rgb(0x21190b))
            .text_color(rgb(0xf7cb71))
            .child(icon("warn").text_color(rgb(0xf7cb71)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child("El texto no cabe en OBS Lower Thirds"),
            )
            .child(self.studio_btn("ignore", "Ignorar", false, Cmd::Ignore, cx))
            .child(self.tool(
                "fit-obs",
                "split",
                "Dividir diapositiva",
                false,
                Action::Studio(Cmd::FitObs),
                cx,
            ))
    }
    /// Save, or resolve a song that already exists with the same title and artist.
    fn save_buttons(&self, label: &'static str, tall: bool, cx: &mut Context<Self>) -> Div {
        let bar = row().flex_none();
        let fit = |el: Stateful<Div>| if tall { big(el) } else { el };
        if self.editing == 0
            && let Some(i) = self.duplicate_index(cx)
        {
            return bar
                .child(muted("Ya existe").text_color(rgb(0xf7cb71)))
                .child(fit(self.studio_btn(
                    "existing",
                    "Usar existente",
                    false,
                    Cmd::UseSong(i),
                    cx,
                )))
                .child(fit(self.studio_btn(
                    "update",
                    "Actualizar",
                    false,
                    Cmd::Update(i),
                    cx,
                )))
                .child(fit(self.button(
                    "copy",
                    "Guardar otra versión",
                    true,
                    Action::Save(true),
                    cx,
                )));
        }
        bar.child(fit(self
            .tool("save", "check", label, true, Action::Save(false), cx)
            .px_4()
            .py(px(5.))))
    }

    pub fn editor_view(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let st = &self.studio;
        let deck = st.presentation;
        let bar = row()
            .h(px(42.))
            .px_3()
            .flex_none()
            .border_b_1()
            .border_color(rgb(EDGE))
            .child(interface::logo())
            .child(title("Adora").text_size(px(16.)))
            .child(separator())
            .child(
                self.tool(
                    "leave",
                    "back",
                    "Volver",
                    false,
                    Action::Page(Page::Home),
                    cx,
                )
                .border_0()
                .bg(rgb(BG)),
            )
            .child(separator())
            .child(
                div()
                    .w(px(250.))
                    .child(Input::new(&self.name).appearance(false).h(px(28.))),
            )
            .child(if self.saved(cx) {
                row()
                    .gap_1()
                    .child(icon("check").size(px(11.)))
                    .child(muted("Guardado"))
            } else {
                row().child(muted("Borrador guardado en este equipo"))
            })
            .child(spacer())
            .child(self.symbol(
                "undo",
                "undo",
                "Deshacer",
                false,
                Action::Studio(Cmd::Undo),
                cx,
            ))
            .child(self.symbol(
                "redo",
                "redo",
                "Rehacer",
                false,
                Action::Studio(Cmd::Redo),
                cx,
            ))
            .child(self.tool(
                "preview",
                "play",
                "Vista previa",
                false,
                Action::Studio(Cmd::Preview),
                cx,
            ))
            .child(self.save_buttons("Listo", false, cx));
        let tools = row()
            .h(px(40.))
            .px_3()
            .gap_3()
            .flex_none()
            .border_b_1()
            .border_color(rgb(EDGE))
            .child(
                Self::segments()
                    .w(px(188.))
                    .child(self.segment(
                        "mode-text",
                        "Letra",
                        !st.design,
                        Action::Studio(Cmd::Design(false)),
                        cx,
                    ))
                    .child(self.segment(
                        "mode-design",
                        "Diseño",
                        st.design,
                        Action::Studio(Cmd::Design(true)),
                        cx,
                    )),
            )
            .child(separator())
            .children(
                [
                    (
                        "add-text",
                        "type",
                        "Texto",
                        Action::Layer(layers::Cmd::Text),
                    ),
                    ("add-image", "media", "Imagen", Action::Studio(Cmd::Images)),
                    (
                        "add-shape",
                        "shape",
                        "Forma",
                        Action::Layer(layers::Cmd::Shape),
                    ),
                    (
                        "load-theme",
                        "theme",
                        "Aplicar tema",
                        Action::Studio(Cmd::Theme(false)),
                    ),
                    (
                        "save-theme",
                        "check",
                        "Guardar tema",
                        Action::Studio(Cmd::Theme(true)),
                    ),
                ]
                .into_iter()
                .map(|(id, symbol, label, action)| {
                    self.tool(id, symbol, label, false, action, cx)
                        .border_0()
                        .bg(rgb(BG))
                }),
            );
        let left = studio::sidebar()
            .child(
                row()
                    .flex_none()
                    .gap_1()
                    .child(
                        title(if deck { "Diapositivas" } else { "Estructura" })
                            .text_size(px(12.))
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    )
                    .children(
                        [
                            ("earlier", "up", "Mover antes", Action::Move(-1)),
                            ("later", "down", "Mover después", Action::Move(1)),
                            (
                                "dupe",
                                "deck",
                                "Duplicar la diapositiva",
                                Action::Studio(Cmd::Duplicate),
                            ),
                            (
                                "remove",
                                "close",
                                "Eliminar la diapositiva",
                                Action::Studio(Cmd::Remove),
                            ),
                        ]
                        .into_iter()
                        .map(|(id, symbol, hint, action)| {
                            self.symbol(id, symbol, hint, false, action, cx).px(px(4.))
                        }),
                    ),
            )
            .child(self.slide_list(true, cx))
            .child(
                self.tool(
                    "add-slide",
                    "plus",
                    "Diapositiva",
                    true,
                    Action::Studio(Cmd::Add),
                    cx,
                )
                .w_full()
                .py(px(5.)),
            );
        let slide = &self.slides[self.idx];
        let act = |id: &'static str, label: &'static str, action, cx: &mut Context<Self>| {
            medium(self.button(id, label, false, action, cx))
                .h(px(28.))
                .px(px(8.))
                .text_size(px(12.))
                .rounded_md()
                .flex_none()
        };
        let case = |name, i: u8| (Face::Word(name), false, Action::Studio(Cmd::Case(i)));
        let words = block()
            .size_full()
            .p(px(10.))
            .gap(px(8.))
            .child(
                row()
                    .id("text-tools")
                    .flex_none()
                    .overflow_x_scroll()
                    .gap(px(6.))
                    .child(self.section_menu("section-text", self.idx, cx))
                    .child(act("split", "Dividir", Action::Split, cx))
                    .child(act("cut", "Cortar aquí", Action::Studio(Cmd::Cut), cx))
                    .child(act("merge", "Unir", Action::Studio(Cmd::Join), cx))
                    .child(spacer())
                    .child(row().w(px(352.)).flex_none().child(self.options(
                        "case",
                        &[
                            case("MAYÚSCULAS", 0),
                            case("minúsculas", 1),
                            case("Frase", 2),
                            case("Cada Palabra", 3),
                        ],
                        cx,
                    ))),
            )
            .child(
                div().flex_1().min_h_0().child(
                    Input::new(&st.body)
                        .h_full()
                        .text_size(px(17.))
                        .line_height(px(26.))
                        .p(px(12.)),
                ),
            );
        // The operator drags the border to give more room to the text or the slide.
        let center = col().pb_2().child(
            div().flex_1().min_h_0().child(
                v_resizable("editor-heights")
                    .child(
                        resizable_panel().size_range(px(160.)..px(10000.)).child(
                            col()
                                .size_full()
                                .pb_2()
                                .child(self.canvas_area(cx))
                                .when(self.overflow(w), |el| el.child(self.overflow_notice(cx))),
                        ),
                    )
                    .child(
                        resizable_panel()
                            .size(px(230.))
                            .size_range(px(140.)..px(560.))
                            .child(div().size_full().pt_2().child(words)),
                    ),
            ),
        );
        let right = self.properties(w, cx);
        let foot = row()
            .h(px(25.))
            .px_3()
            .flex_none()
            .border_t_1()
            .border_color(rgb(EDGE))
            .text_size(px(10.5))
            .child(interface::dot(if self.output.is_some() {
                0x20dd63
            } else {
                0x3a465a
            }))
            .child(if self.output.is_some() {
                "Proyección sin cambios"
            } else {
                "Sin proyección"
            })
            .child(spacer())
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(rgb(0xffce83))
                    .child(self.notice.clone()),
            )
            .child(muted("1920 × 1080"));
        let mut view = col()
            .relative()
            .size_full()
            .gap_0()
            .child(bar)
            .child(tools)
            .child(div().flex_1().min_h_0().child(self.columns(
                "studio-widths",
                left,
                center,
                right,
            )))
            .child(foot);
        if st.preview {
            let size = w.viewport_size();
            let width = f32::from(size.width).min(f32::from(size.height) * 16. / 9.);
            view = view.child(
                div()
                    .id("preview-full")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .bg(rgb(0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .child(
                        div()
                            .w(px(width))
                            .h(px(width * 9. / 16.))
                            .child(self.styled(slide, width / 1920., false)),
                    )
                    .child(
                        muted("Pulsa para volver. La proyección no cambia.")
                            .absolute()
                            .bottom_2(),
                    )
                    .on_click(
                        cx.listener(|this, _, w, cx| this.act(Action::Studio(Cmd::Preview), w, cx)),
                    ),
            );
        }
        view
    }

    fn properties(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let st = &self.studio;
        let slide = &self.slides[self.idx];
        let t = slide.style;
        let set = |s: Style| Action::Studio(Cmd::Style(s));
        let mut panel = col()
            .id("properties")
            .w_full()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(px(12.))
            .when(st.design, |el| el.child(title("Diseño")).child(rule()));
        if st.design {
            panel = panel.child(self.layer_panel(cx));
            return col().p_3().bg(rgb(BG)).child(panel);
        }
        let ink = |color: u32| (color, t.color == color, Style { color, ..t });
        let rim = |outline_color: u32| {
            let on = t.outline_color == outline_color;
            (outline_color, on, Style { outline_color, ..t })
        };
        let fill = |color: u32| {
            let background = Some(color);
            (color, t.background == background, Style { background, ..t })
        };
        let align = |name, hint, align: i8| {
            (
                Face::Icon(name, hint),
                t.align == align,
                Style { align, ..t },
            )
        };
        let place = |name, hint, vertical: u8| {
            let on = t.vertical == vertical;
            (Face::Icon(name, hint), on, Style { vertical, ..t })
        };
        let edge = |name, outline: u8| {
            let on = t.outline == outline;
            (Face::Word(name), on, Style { outline, ..t })
        };
        let long = self.obs_too_long(w, slide);
        let field = |state| Input::new(state).min_h(px(34.)).text_size(px(13.));
        let mut presets = row().flex_none().gap(px(6.));
        for (i, (name, preset)) in PRESETS.into_iter().enumerate() {
            let choice = Style {
                background: t.background,
                ..preset
            };
            let sample = Slide {
                layers: vec![],
                style: Style {
                    size: 620,
                    ..choice
                },
                label: String::new(),
                text: "Aa".into(),
            };
            presets = presets.child(
                div()
                    .id(("song-preset", i))
                    .flex_1()
                    .h(px(34.))
                    .rounded_md()
                    .overflow_hidden()
                    .cursor_pointer()
                    .border_2()
                    .border_color(rgb(if choice == t { ACCENT } else { EDGE }))
                    .hover(|el| el.border_color(rgb(ACCENT)))
                    .child(self.styled(&sample, 46. / 1920., false))
                    .tooltip(move |w, cx| Tooltip::new(name).build(w, cx))
                    .on_click(cx.listener(move |this, _, w, cx| this.act(choice.into(), w, cx))),
            );
        }
        let head = col()
            .flex_none()
            .gap(px(12.))
            .child(self.tabs(
                "slide-tab",
                [
                    ("Texto", !st.about, Action::Studio(Cmd::About(false))),
                    ("Diapositiva", st.about, Action::Studio(Cmd::About(true))),
                ],
                cx,
            ))
            .child(control(
                "Aplicar a",
                self.options(
                    "scope",
                    &[
                        (
                            Face::Word("Esta"),
                            !st.all,
                            Action::Studio(Cmd::Scope(false)),
                        ),
                        (
                            Face::Word("Todas"),
                            st.all,
                            Action::Studio(Cmd::Scope(true)),
                        ),
                    ],
                    cx,
                ),
            ))
            .child(rule());
        if !st.about {
            panel = panel
                .gap(px(8.))
                .child(presets)
                .child(
                    // The menu grows with its parent, so the parent has a height.
                    div().h(px(34.)).flex_none().child(
                        Select::new(&st.fonts)
                            .w_full()
                            .min_h(px(34.))
                            .search_placeholder("Buscar fuente"),
                    ),
                )
                .child(
                    row()
                        .flex_none()
                        .gap(px(8.))
                        .child(self.step(
                            "slide-size",
                            t.size.to_string(),
                            [
                                Style {
                                    size: t.size.saturating_sub(4).max(20),
                                    ..t
                                },
                                Style {
                                    size: (t.size + 4).min(180),
                                    ..t
                                },
                            ],
                            cx,
                        ))
                        .child(letter(self.button(
                            "bold",
                            "B",
                            t.bold,
                            set(Style { bold: !t.bold, ..t }),
                            cx,
                        )))
                        .child(
                            letter(self.button(
                                "italic",
                                "I",
                                t.italic,
                                set(Style {
                                    italic: !t.italic,
                                    ..t
                                }),
                                cx,
                            ))
                            .italic(),
                        ),
                )
                .child(row().flex_none().child(self.options(
                    "align",
                    &[
                        align("align-left", "Alinear a la izquierda", -1),
                        align("align-center", "Centrar", 0),
                        align("align-right", "Alinear a la derecha", 1),
                    ],
                    cx,
                )))
                .child(control(
                    "Posición",
                    self.options(
                        "vertical",
                        &[
                            place("top", "Arriba", 8),
                            place("middle", "En medio", 50),
                            place("bottom", "Abajo", 92),
                        ],
                        cx,
                    ),
                ))
                .child(control(
                    "Interlineado",
                    self.step(
                        "spacing",
                        format!("{}%", t.spacing),
                        [
                            Style {
                                spacing: t.spacing.saturating_sub(5).max(80),
                                ..t
                            },
                            Style {
                                spacing: (t.spacing + 5).min(200),
                                ..t
                            },
                        ],
                        cx,
                    ),
                ))
                .child(rule())
                .child(control(
                    "Color",
                    self.swatches("ink", &[ink(0xffffff), ink(0xffde86), ink(0x92d9ff)], cx)
                        .child(ColorPicker::new(&st.ink).small()),
                ))
                .child(muted("Borde").text_size(px(12.5)))
                .child(row().flex_none().child(self.options(
                    "outline",
                    &[
                        edge("No", 0),
                        edge("Fino", 3),
                        edge("Medio", 5),
                        edge("Grueso", 8),
                    ],
                    cx,
                )))
                .when(t.outline > 0, |el| {
                    el.child(control(
                        "Color borde",
                        self.swatches(
                            "outline-ink",
                            &[rim(0x000000), rim(0xffffff), rim(0x14245c)],
                            cx,
                        )
                        .child(ColorPicker::new(&st.rim).small()),
                    ))
                })
                .child(self.switch(
                    "shadow",
                    "Sombra",
                    t.shadow,
                    Style {
                        shadow: !t.shadow,
                        ..t
                    },
                    cx,
                ));
            return col()
                .p_3()
                .gap(px(12.))
                .bg(rgb(BG))
                .child(head)
                .child(panel);
        }
        panel = panel
            .child(
                group("Fondo")
                    .child(row().child(self.options(
                        "fill",
                        &[
                            (
                                Face::Word("El elegido"),
                                t.background.is_none(),
                                Style {
                                    background: None,
                                    ..t
                                },
                            ),
                            (
                                Face::Word("Color fijo"),
                                t.background.is_some(),
                                Style {
                                    background: t.background.or(Some(0)),
                                    ..t
                                },
                            ),
                        ],
                        cx,
                    )))
                    .when(t.background.is_some(), |el| {
                        el.child(
                            self.swatches(
                                "bg-color",
                                &[
                                    fill(0x000000),
                                    fill(0x102543),
                                    fill(0x351844),
                                    fill(0x164343),
                                    fill(0xffffff),
                                ],
                                cx,
                            )
                            .child(ColorPicker::new(&st.fill).small()),
                        )
                        .child(
                            muted("Sustituye al fondo elegido, también si es un video.")
                                .whitespace_normal(),
                        )
                    }),
            )
            .child(
                group("Sección")
                    .child(field(&st.label))
                    .when(self.repeated(self.idx), |el| {
                        el.child(self.toggle(
                            "link",
                            "Vincular repeticiones",
                            self.linked,
                            Action::Link,
                            cx,
                        ))
                    }),
            )
            .child(
                group("Rótulo de OBS")
                    .child(
                        div()
                            .p_2()
                            .min_h(px(50.))
                            .rounded_md()
                            .bg(rgb(0x1b2436))
                            .flex()
                            .flex_col()
                            .justify_center()
                            .text_center()
                            .text_size(px(11.))
                            .line_height(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(slide.text.clone()),
                    )
                    .when(long, |el| {
                        el.child(
                            muted("El texto excede dos líneas o el ancho seguro.")
                                .text_color(rgb(0xf7cb71))
                                .whitespace_normal(),
                        )
                    }),
            )
            .child(
                group("Buscar y reemplazar").child(field(&st.find)).child(
                    row().child(div().flex_1().child(field(&st.replace))).child(
                        medium(self.studio_btn("replace", "Cambiar", false, Cmd::Replace, cx))
                            .h(px(34.))
                            .rounded_md()
                            .px(px(12.)),
                    ),
                ),
            )
            .child(
                group("Organizar el canto")
                    .border_b_0()
                    .child(field(&st.folder))
                    .child(field(&st.tags)),
            );
        col()
            .p_3()
            .gap(px(12.))
            .bg(rgb(BG))
            .child(head)
            .child(panel)
    }

    pub fn wizard(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let at = match self.page {
            Page::Origin => 0,
            Page::Structure => 1,
            _ => 2,
        };
        let size = w.viewport_size();
        let wide = f32::from(size.width) > 860.;
        let mut steps = row().flex_none().gap(px(8.));
        for (i, label) in ["Origen", "Estructura", "Revisión"].into_iter().enumerate() {
            if i > 0 {
                steps = steps.child(div().w(px(22.)).h(px(1.)).bg(rgb(if i <= at {
                    ACCENT
                } else {
                    0x3a465e
                })));
            }
            let mark = div()
                .size(px(20.))
                .text_size(px(11.5))
                .line_height(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(rgb(if i <= at { 0xb0a4ff } else { 0x4c5a76 }))
                .font_weight(FontWeight::SEMIBOLD);
            steps = steps
                .child(if i < at {
                    mark.bg(rgb(0xb0a4ff))
                        .child(icon("check").size(px(11.)).text_color(rgb(0x14182b)))
                } else if i == at {
                    mark.bg(rgb(0xb0a4ff))
                        .text_color(rgb(0x14182b))
                        .child((i + 1).to_string())
                } else {
                    mark.text_color(rgb(MUTED)).child((i + 1).to_string())
                })
                .when(wide || i == at, |el| {
                    el.child(
                        div()
                            .text_size(px(13.))
                            .when(i == at, |el| el.font_weight(FontWeight::SEMIBOLD))
                            .text_color(rgb(if i == at { 0xffffff } else { MUTED }))
                            .child(label),
                    )
                });
        }
        // Title and steps share one line. The height belongs to the content.
        let head = row()
            .flex_none()
            .h(px(48.))
            .px(px(18.))
            .border_b_1()
            .border_color(rgb(EDGE))
            .child(icon("spark").size(px(18.)).text_color(rgb(0xc6beff)))
            .child(
                title(if self.editing == 0 {
                    "Nuevo canto"
                } else {
                    "Editar origen"
                })
                .text_size(px(16.)),
            )
            .child(spacer())
            .child(steps)
            .child(spacer())
            .child(
                self.symbol(
                    "cancel",
                    "close",
                    "Cerrar",
                    false,
                    Action::Page(Page::Home),
                    cx,
                )
                .border_0()
                .bg(rgb(0x0a101c))
                .size(px(30.)),
            );
        let back = |id, label, action, cx: &mut Context<Self>| {
            big(self.button(id, label, false, action, cx))
        };
        let go = |id, symbol, label, action, cx: &mut Context<Self>| {
            big(self.tool(id, symbol, label, true, action, cx))
        };
        let (body, foot) = match self.page {
            Page::Origin => (
                self.origin_view(w, cx),
                row()
                    .child(back(
                        "cancel-song",
                        "Cancelar",
                        Action::Page(Page::Home),
                        cx,
                    ))
                    .child(spacer())
                    .child(go(
                        "continue",
                        "forward",
                        "Continuar",
                        Action::Page(Page::Structure),
                        cx,
                    )),
            ),
            Page::Structure => (
                self.structure_view(cx),
                row()
                    .child(back("back", "Atrás", Action::Page(Page::Origin), cx))
                    .child(spacer())
                    .when(self.working, |el| {
                        el.child(back(
                            "cancel-job",
                            "Cancelar análisis",
                            Action::Studio(Cmd::Cancel),
                            cx,
                        ))
                    })
                    .when(self.engine != Engine::Offline && !self.working, |el| {
                        el.child(back(
                            "fallback",
                            "Generar sin IA",
                            Action::UseParagraphs,
                            cx,
                        ))
                    })
                    .child(go(
                        "generate",
                        if self.working { "wait" } else { "spark" },
                        if self.working {
                            "Analizando…"
                        } else {
                            "Generar diapositivas"
                        },
                        Action::Generate,
                        cx,
                    )),
            ),
            _ => (
                self.review_view(w, cx),
                row()
                    .child(back("back", "Atrás", Action::Page(Page::Structure), cx))
                    .child(spacer())
                    .child(big(self.tool(
                        "open-editor",
                        "edit",
                        "Abrir en editor",
                        false,
                        Action::Studio(Cmd::Full),
                        cx,
                    )))
                    .child(self.save_buttons("Guardar canto", true, cx)),
            ),
        };
        div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x03060dcc))
            .child(
                col()
                    .w(px((f32::from(size.width) - 48.).min(900.)))
                    .h(px((f32::from(size.height) - 100.).min(740.)))
                    .gap_0()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .rounded_xl()
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(0x3a465e))
                    .bg(rgb(0x0a101c))
                    .shadow_lg()
                    .child(head)
                    .child(
                        col()
                            .flex_1()
                            .min_h_0()
                            .px(px(18.))
                            .py(px(14.))
                            .gap(px(12.))
                            .child(body.flex_1().min_h_0())
                            .when(!self.notice.is_empty(), |el| {
                                el.child(banner("warn", 0xffce83, self.notice.clone()).when(
                                    self.notice == crate::studio::NO_LYRICS,
                                    |el| {
                                        el.child(medium(self.button(
                                            "lyrics-web",
                                            "Buscar en el navegador",
                                            true,
                                            Action::Studio(Cmd::Web),
                                            cx,
                                        )))
                                    },
                                ))
                            }),
                    )
                    .child(
                        foot.flex_none()
                            .h(px(58.))
                            .px(px(18.))
                            .border_t_1()
                            .border_color(rgb(EDGE)),
                    ),
            )
    }

    fn hit_row(
        &self,
        id: (&'static str, usize),
        name: &str,
        artist: &str,
        why: &str,
        state: &'static str,
        ready: bool,
        action: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let chosen = self.name.read(cx).value().as_str() == name
            && self.artist.read(cx).value().as_str() == artist;
        row()
            .id(id)
            .flex_none()
            .h(px(52.))
            .px(px(10.))
            .gap(px(12.))
            .rounded_md()
            .when(chosen, |el| el.bg(rgb(0x1c2547)))
            .cursor_pointer()
            .hover(|el| el.bg(rgb(0x151e33)))
            .child(
                div()
                    .size(px(36.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_md()
                    .bg(rgb(0x1c2547))
                    .child(icon("songs").size(px(17.)).text_color(rgb(0xb0a4ff))),
            )
            .child(
                col()
                    .flex_1()
                    .min_w_0()
                    .gap_0()
                    .when(why.is_empty(), |el| {
                        el.child(subtitle(name.to_owned()).truncate())
                            .child(note(artist.to_owned()).truncate())
                    })
                    .when(!why.is_empty(), |el| {
                        el.child(
                            row()
                                .child(
                                    subtitle(name.to_owned())
                                        .flex_none()
                                        .max_w(relative(0.6))
                                        .truncate(),
                                )
                                .child(note(artist.to_owned()).min_w_0().truncate()),
                        )
                        .child(note(why.to_owned()).truncate())
                    }),
            )
            .when(ready, |el| {
                el.child(icon("check").size(px(15.)).text_color(rgb(0x2ee071)))
            })
            .child(note(state).flex_none())
            .child(icon("right").size(px(15.)).text_color(rgb(MUTED)))
            .on_click(cx.listener(move |this, _, w, cx| this.act(action, w, cx)))
    }
    fn origin_view(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        use lumina::catalog::contains_words;
        let st = &self.studio;
        let mut view = col().gap(px(12.)).child(
            Self::segments().w(px(430.)).children(
                ["Buscar", "Escribir o pegar", "Importar archivo"]
                    .into_iter()
                    .enumerate()
                    .map(|(i, label)| {
                        medium(self.segment(
                            ("origin", i),
                            label,
                            st.origin == i,
                            Action::Studio(Cmd::Origin(i)),
                            cx,
                        ))
                        .h(px(30.))
                    }),
            ),
        );
        if st.origin == 2 {
            return view.child(
                col()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(EDGE))
                    .rounded_lg()
                    .px(px(60.))
                    .child(icon("import").size(px(44.)).text_color(rgb(ACCENT)))
                    .child(heading("Elige el archivo de la letra").text_size(px(17.)))
                    .child(note(
                        "Texto (.txt) o descargado de CCLI SongSelect (.txt, .usr, .bin)",
                    ))
                    .child(
                        big(self.button("import", "Elegir archivo", true, Action::Import, cx))
                            .my_2(),
                    )
                    .child(
                        note("Funciona sin internet y no necesitas cuenta en SongSelect.")
                            .text_color(rgb(MUTED)),
                    ),
            );
        }
        if st.origin == 1 {
            let online = &st.lyrics;
            let brought = online.current(&self.lyrics.read(cx).value());
            return view
                .child(
                    row()
                        .flex_none()
                        .child(div().flex_1().child(field(&self.name)))
                        .child(div().flex_1().child(field(&self.artist)))
                        .child(
                            big(self.tool(
                                "bring",
                                if online.busy { "wait" } else { "import" },
                                if online.busy {
                                    "Buscando…"
                                } else {
                                    "Traer letra"
                                },
                                false,
                                Action::Studio(Cmd::Bring),
                                cx,
                            )),
                        ),
                )
                .when(online.asking, |el| {
                    el.child(
                        col()
                            .flex_none()
                            .gap_2()
                            .p_4()
                            .rounded_lg()
                            .border_1()
                            .border_color(rgb(ACCENT))
                            .bg(rgb(PANEL))
                            .child(subtitle("Traer letras de LRCLIB"))
                            .child(note(
                                "Es un servicio gratuito en internet con letras aportadas por usuarios. Pueden tener errores. Tu iglesia necesita permiso para proyectarlas, por ejemplo una licencia CCLI. Se envían solo el título y el artista.",
                            ))
                            .child(
                                row()
                                    .child(medium(self.button(
                                        "bring-on",
                                        "Activar",
                                        true,
                                        Action::Studio(Cmd::Online(true)),
                                        cx,
                                    )))
                                    .child(medium(self.button(
                                        "bring-no",
                                        "Ahora no",
                                        false,
                                        Action::Studio(Cmd::Bring),
                                        cx,
                                    ))),
                            ),
                    )
                })
                .when_some(brought, |el, v| {
                    el.child(
                        banner(
                            "warn",
                            0xffce83,
                            format!(
                                "Letra de LRCLIB, «{}» de {}. La aportan usuarios. Revísala y confirma que tu iglesia tiene licencia.",
                                v.title, v.artist
                            ),
                        )
                        .when(online.versions.len() > 1, |el| {
                            el.child(medium(self.button(
                                "bring-next",
                                format!(
                                    "Otra versión ({} de {})",
                                    online.shown + 1,
                                    online.versions.len()
                                ),
                                false,
                                Action::Studio(Cmd::OtherLyrics),
                                cx,
                            )))
                        }),
                    )
                })
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .child(Input::new(&self.lyrics).h_full().text_size(px(14.)).p(px(10.)))
                        .when(online.busy, |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .flex()
                                    .child(crate::interface::loading("lyrics-wait", "Buscando la letra en LRCLIB…")),
                            )
                        }),
                )
                .child(note(
                    "Deja una línea vacía entre estrofas. Si quieres, escribe [Coro] o [Verso 1] encima.",
                ));
        }
        // One search box: the text and both ways of searching live inside it.
        let focused = st.query.focus_handle(cx).is_focused(w);
        view = view.child(
            row()
                .flex_none()
                .h(px(48.))
                .pl(px(14.))
                .pr(px(7.))
                .gap(px(6.))
                .rounded_lg()
                .border_1()
                .border_color(rgb(if focused { ACCENT } else { 0x3a465e }))
                .bg(rgb(0x111929))
                .child(icon("search").size(px(18.)).text_color(rgb(if focused {
                    0xb0a4ff
                } else {
                    MUTED
                })))
                .child(
                    div().flex_1().min_w_0().child(
                        Input::new(&st.query)
                            .appearance(false)
                            .cleanable(true)
                            .text_size(px(15.)),
                    ),
                )
                .child(
                    medium(self.tool(
                        "ai-query",
                        "spark",
                        "Con IA",
                        false,
                        Action::Studio(Cmd::Ask),
                        cx,
                    ))
                    // Without a box of its own there are not two of them to compare.
                    .border_0()
                    .bg(rgba(0))
                    .text_color(rgb(0xb0a4ff)),
                )
                .child(
                    div()
                        .w(px(1.))
                        .h(px(20.))
                        .flex_none()
                        .mr(px(8.))
                        .bg(rgb(0x3a465e)),
                )
                .child(
                    medium(self.button(
                        "online-query",
                        "Buscar",
                        true,
                        Action::Studio(Cmd::Catalog),
                        cx,
                    ))
                    .border_0(),
                ),
        );
        let q = st.query.read(cx).value().trim().to_owned();
        let mut results = col().id("hits").flex_1().gap(px(2.)).overflow_y_scroll();
        if let Some(e) = &st.catalog_error {
            results = results.child(note(e.clone()));
        }
        if q.is_empty() {
            results = results
                .items_center()
                .justify_center()
                .child(icon("songs").size(px(44.)).text_color(rgb(0x3a465e)))
                .child(subtitle("Escribe el título o describe el canto"))
                .child(note(
                    "Buscar mira en internet. Con IA entiende lo que describes, por ejemplo «la que habla de las ofrendas».",
                ))
                .child(note(
                    "¿Ya tienes la letra o estás sin internet? Usa «Escribir o pegar».",
                ));
        }
        let section = |label: &'static str| {
            note(label)
                .flex_none()
                .px(px(10.))
                .pt(px(6.))
                .pb(px(2.))
                .text_color(rgb(MUTED))
        };
        if !q.is_empty() {
            let mut first = true;
            for (i, s) in self
                .songs
                .iter()
                .enumerate()
                .filter(|(_, v)| !v.info.presentation && v.matches(&q))
                .take(8)
            {
                if std::mem::take(&mut first) {
                    results = results.child(section("Ya están en tu biblioteca"));
                }
                results = results.child(self.hit_row(
                    ("existing", i),
                    &s.title,
                    &s.artist,
                    "",
                    "",
                    true,
                    Action::Studio(Cmd::UseSong(i)),
                    cx,
                ));
            }
            for (i, h) in st
                .catalog
                .iter()
                .enumerate()
                .filter(|(_, h)| contains_words(&format!("{} {}", h.title, h.artist), &q))
                .take(12)
            {
                let ready = !h.lyrics.is_empty();
                results = results.child(self.hit_row(
                    ("catalog", i),
                    &h.title,
                    &h.artist,
                    "",
                    if ready {
                        "Letra en tu catálogo"
                    } else {
                        "Solo referencia"
                    },
                    ready,
                    Action::Studio(Cmd::Use(true, i)),
                    cx,
                ));
            }
        }
        if st.searching {
            results = results.child(crate::interface::loading(
                "search-wait",
                if st.smart {
                    "La IA está buscando cantos que encajen…"
                } else {
                    "Buscando en internet…"
                },
            ));
        }
        // Told before trying, and again if the operator asks the AI anyway.
        if q.is_empty() || st.search_error == crate::studio::NEEDS_AI {
            view = view.children(self.ai_invite(
                "ai-setup",
                self.provider.preferred,
                "«Con IA» encuentra un canto por lo que dice o por su tema. «Buscar» funciona sin IA.",
                cx,
            ));
        }
        if !st.search_error.is_empty() && st.search_error != crate::studio::NEEDS_AI {
            results = results.child(banner("warn", 0xffce83, st.search_error.clone()));
        }
        if !st.understood.is_empty() {
            results = results.child(banner("spark", 0xb0a4ff, st.understood.clone()));
        }
        if !st.results.is_empty() {
            results = results.child(section(if st.understood.is_empty() {
                "En línea"
            } else {
                "Sugeridos por la IA"
            }));
        }
        for (i, h) in st.results.iter().enumerate() {
            results = results.child(self.hit_row(
                ("online", i),
                &h.title,
                &h.artist,
                &h.why,
                if st.lyrics.on {
                    "Traer letra"
                } else {
                    "Usar título"
                },
                false,
                Action::Studio(Cmd::Use(false, i)),
                cx,
            ));
        }
        view.child(results)
    }
    fn structure_view(&self, cx: &mut Context<Self>) -> Div {
        let lyrics = self.lyrics.read(cx).value();
        let parts = lumina::songs::sections(&lyrics);
        let mut once = std::collections::HashSet::new();
        let again = parts.iter().filter(|v| !once.insert(&v.text)).count();
        let effect = match (again, self.repeat) {
            (0, _) => "En esta letra no se repite ninguna.".into(),
            (1, true) => "Se incluirá 1 repetición.".into(),
            (1, false) => "Se quitará 1 repetición.".into(),
            (n, true) => format!("Se incluirán {n} repeticiones."),
            (n, false) => format!("Se quitarán {n} repeticiones."),
        };
        let mut settings = block()
            .id("settings")
            .w(px(330.))
            .p_4()
            .gap(px(12.))
            .h_full()
            .flex_none()
            .overflow_y_scroll()
            .child(subtitle("Estructura"))
            .child(note("Una diapositiva por estrofa o coro."))
            .child(
                row()
                    .id("repeat")
                    .cursor_pointer()
                    .items_start()
                    .gap(px(10.))
                    .child(crate::interface::check_box(self.repeat))
                    .child(
                        col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(div().line_height(px(18.)).child("Incluir partes repetidas"))
                            .child(note(effect).whitespace_normal()),
                    )
                    .on_click(cx.listener(|this, _, w, cx| this.act(Action::Repeat, w, cx))),
            )
            .child(rule())
            .child(subtitle("Cómo separar la letra"));
        for (i, (engine, symbol, label, hint)) in [
            (Engine::Offline, "plan", "Sin IA", "Separa por párrafos"),
            (Engine::Cloud, "cloud", "Nube", "Envía la letra al servicio"),
            (Engine::Local, "screen", "Local", "Ollama, sin conexión"),
        ]
        .into_iter()
        .enumerate()
        {
            settings = settings.child(
                row()
                    .id(("engine", i))
                    .flex_none()
                    .cursor_pointer()
                    .gap_3()
                    .px(px(12.))
                    .py(px(9.))
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(if self.engine == engine { ACCENT } else { EDGE }))
                    .when(self.engine == engine, |el| el.bg(rgb(0x171f42)))
                    .hover(|el| el.border_color(rgb(ACCENT)))
                    .child(radio(self.engine == engine).size(px(18.)))
                    .child(icon(symbol).size(px(20.)))
                    .child(col().flex_1().min_w_0().gap_0().child(label).child(note(
                        if engine != Engine::Offline && self.ai_missing(engine).is_some() {
                            "Sin configurar"
                        } else {
                            hint
                        },
                    )))
                    .on_click(
                        cx.listener(move |this, _, w, cx| this.act(Action::Choose(engine), w, cx)),
                    ),
            );
        }
        let state = match self.engine {
            Engine::Offline => None,
            Engine::Local => Some(
                self.studio
                    .model
                    .clone()
                    .unwrap_or_else(|| "Falta elegir un modelo".into()),
            ),
            Engine::Cloud => Some(self.provider.summary()),
        };
        if let Some(state) = state {
            settings = settings
                .child(note(state).whitespace_normal())
                .child(medium(self.button(
                    "configure-cloud",
                    "Configurar IA",
                    false,
                    Action::Provider(provider::Cmd::Tab(self.engine)),
                    cx,
                )));
        }
        col()
            .gap_3()
            .child(
                col()
                    .flex_none()
                    .gap_0()
                    .child(heading(self.name.read(cx).value()))
                    .child(note(self.artist.read(cx).value())),
            )
            .children(
                (self.engine != Engine::Offline)
                    .then(|| {
                        self.ai_invite(
                            "structure-ai",
                            self.engine,
                            "O elige «Sin IA» para separar la letra por párrafos.",
                            cx,
                        )
                    })
                    .flatten(),
            )
            .when(self.working, |el| {
                el.child(crate::interface::waiting(
                    "analysis-wait",
                    if self.engine == Engine::Offline {
                        "Separando la letra en diapositivas…"
                    } else {
                        "La IA está separando la letra en diapositivas. Puede tardar unos segundos."
                    },
                ))
            })
            .child(
                row()
                    .flex_1()
                    .min_h_0()
                    .gap_3()
                    .items_start()
                    .child(
                        block()
                            .flex_1()
                            .h_full()
                            .p_4()
                            .child(subtitle("Letra original"))
                            .child(
                                col()
                                    .flex_1()
                                    .id("source")
                                    .overflow_y_scroll()
                                    .text_size(px(14.))
                                    .line_height(px(22.))
                                    .child(lyrics),
                            )
                            .child(note("Se conservará la letra original.")),
                    )
                    .child(settings),
            )
    }
    fn review_view(&self, w: &Window, cx: &mut Context<Self>) -> Div {
        let count = self.slides.len();
        col()
            .gap_3()
            .child(
                row()
                    .flex_none()
                    .child(heading(self.name.read(cx).value()))
                    .child(note(self.artist.read(cx).value()))
                    .child(spacer())
                    .child(note("Aplicar a"))
                    .child(
                        Self::segments()
                            .w(px(170.))
                            .child(medium(self.segment(
                                "scope-all",
                                "Todas",
                                self.studio.all,
                                Action::Studio(Cmd::Scope(true)),
                                cx,
                            )))
                            .child(medium(self.segment(
                                "scope-one",
                                "Solo esta",
                                !self.studio.all,
                                Action::Studio(Cmd::Scope(false)),
                                cx,
                            ))),
                    )
                    .child(icon("deck").size(px(18.)))
                    .child(if count == 1 {
                        "1 diapositiva".to_owned()
                    } else {
                        format!("{count} diapositivas")
                    }),
            )
            .child(
                row()
                    .flex_1()
                    .min_h_0()
                    .gap_3()
                    .items_start()
                    .child(
                        block()
                            .w(px(236.))
                            .h_full()
                            .flex_none()
                            .p_3()
                            .child(subtitle("Estructura"))
                            .child(self.slide_list(false, cx)),
                    )
                    .child(
                        col()
                            .flex_1()
                            .h_full()
                            .gap(px(10.))
                            .child(self.format_bar(cx))
                            .child(self.canvas_area(cx))
                            .when(self.overflow(w), |el| el.child(self.overflow_notice(cx))),
                    ),
            )
    }
    /// Everyday formatting, without opening the full editor.
    fn format_bar(&self, cx: &mut Context<Self>) -> Div {
        let st = &self.studio;
        let Some(t) = self.slides.get(self.idx).map(|s| s.style) else {
            return div();
        };
        let set = |s: Style| Action::Studio(Cmd::Style(s));
        let align = |name, hint, align: i8| {
            (
                Face::Icon(name, hint),
                t.align == align,
                Style { align, ..t },
            )
        };
        let ink = |color: u32| (color, t.color == color, Style { color, ..t });
        let case = |name, i: u8| (Face::Word(name), false, Action::Studio(Cmd::Case(i)));
        let first = row()
            .flex_none()
            .gap(px(8.))
            .child(
                div().flex_1().min_w(px(150.)).h(px(34.)).child(
                    Select::new(&st.fonts)
                        .w_full()
                        .min_h(px(34.))
                        .search_placeholder("Buscar fuente"),
                ),
            )
            .child(row().w(px(116.)).flex_none().child(self.step(
                "size",
                t.size.to_string(),
                [
                    Style {
                        size: t.size.saturating_sub(4).max(20),
                        ..t
                    },
                    Style {
                        size: (t.size + 4).min(180),
                        ..t
                    },
                ],
                cx,
            )))
            .child(letter(self.button(
                "bold",
                "B",
                t.bold,
                set(Style { bold: !t.bold, ..t }),
                cx,
            )))
            .child(
                letter(self.button(
                    "italic",
                    "I",
                    t.italic,
                    set(Style {
                        italic: !t.italic,
                        ..t
                    }),
                    cx,
                ))
                .italic(),
            )
            .child(row().w(px(126.)).flex_none().child(self.options(
                "align",
                &[
                    align("align-left", "Alinear a la izquierda", -1),
                    align("align-center", "Centrar", 0),
                    align("align-right", "Alinear a la derecha", 1),
                ],
                cx,
            )));
        let second = row()
            .flex_none()
            .gap(px(8.))
            .child(row().w(px(352.)).flex_none().child(self.options(
                "case",
                &[
                    case("MAYÚSCULAS", 0),
                    case("minúsculas", 1),
                    case("Frase", 2),
                    case("Cada Palabra", 3),
                ],
                cx,
            )))
            .child(
                medium(self.button(
                    "outline",
                    "Borde",
                    t.outline > 0,
                    set(Style {
                        outline: if t.outline > 0 { 0 } else { 5 },
                        ..t
                    }),
                    cx,
                ))
                .px(px(10.)),
            )
            .child(spacer())
            .child(self.swatches("ink", &[ink(0xffffff), ink(0xffde86), ink(0x92d9ff)], cx))
            .child(ColorPicker::new(&st.ink).small());
        col().flex_none().gap(px(8.)).child(first).child(second)
    }
    pub fn layer_panel(&self, cx: &mut Context<Self>) -> Div {
        let st = &self.studio;
        let layers = &self.slides[self.idx].layers;
        let act = Action::Layer;
        let mut panel = col().gap_2().flex_none();
        if st.images {
            const GAP: f32 = 4.;
            let g = &self.gallery;
            let pictures: Vec<_> = (0..g.items.len())
                .filter(|&i| !lumina::clips::video(&g.items[i].path))
                .collect();
            let count = pictures.len();
            let size = fit(g.picker_width.get(), 74., GAP);
            let columns = thumbs::columns(g.picker_width.get(), size, GAP);
            let height = (count.div_ceil(columns) as f32 * (size * 0.5625 + GAP)).min(130.);
            g.picker_thumbs.update(cx, |t, _| t.begin());
            let images = thumbs::tiles(
                "layer-media",
                count,
                columns,
                GAP,
                move |this, n, cx| {
                    let i = pictures[n];
                    let item = &this.gallery.items[i];
                    let name = item.name.clone();
                    div()
                        .id(("image-layer", i))
                        .w(px(size))
                        .h(px(size * 0.5625))
                        .rounded_sm()
                        .overflow_hidden()
                        .cursor_pointer()
                        .border_1()
                        .border_color(rgb(EDGE))
                        .hover(|el| el.border_color(rgb(ACCENT)))
                        .child(
                            img(item.thumb.clone())
                                .image_cache(&this.gallery.picker_thumbs)
                                .size_full()
                                .object_fit(ObjectFit::Cover),
                        )
                        .tooltip(move |w, cx| Tooltip::new(name.clone()).build(w, cx))
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.act(act(layers::Cmd::Image(i)), w, cx)
                        }))
                        .into_any_element()
                },
                cx,
            );
            panel = panel
                .child(muted("Imágenes de Multimedia"))
                .child(if count > 0 {
                    div()
                        .relative()
                        .w_full()
                        .h(px(height))
                        .child(measure(&g.picker_width))
                        .child(images.size_full())
                } else {
                    muted("Importa imágenes en Multimedia.")
                })
                .child(rule());
        }
        if let Some(layer) = layers.get(st.layer) {
            let step = |id: &'static str, label, value: u8, less, more, cx: &mut Context<Self>| {
                self.stepper(id, label, value as u16, act(less), act(more), cx)
            };
            panel = panel
                .child(muted("Posición y tamaño en porcentaje"))
                .child(
                    row()
                        .justify_between()
                        .child(step(
                            "layer-x",
                            "X",
                            layer.x,
                            layers::Cmd::X(-2),
                            layers::Cmd::X(2),
                            cx,
                        ))
                        .child(step(
                            "layer-y",
                            "Y",
                            layer.y,
                            layers::Cmd::Y(-2),
                            layers::Cmd::Y(2),
                            cx,
                        )),
                )
                .child(
                    row()
                        .justify_between()
                        .child(step(
                            "layer-w",
                            "An",
                            layer.width,
                            layers::Cmd::Width(-5),
                            layers::Cmd::Width(5),
                            cx,
                        ))
                        .child(step(
                            "layer-h",
                            "Al",
                            layer.height,
                            layers::Cmd::Height(-5),
                            layers::Cmd::Height(5),
                            cx,
                        )),
                )
                .child(step(
                    "layer-opacity",
                    "Opacidad",
                    layer.opacity,
                    layers::Cmd::Fade(-10),
                    layers::Cmd::Fade(10),
                    cx,
                ))
                .child(
                    row()
                        .gap_1()
                        .child(self.button(
                            "tint",
                            "Cambiar color",
                            false,
                            act(layers::Cmd::Color),
                            cx,
                        ))
                        .child(self.symbol(
                            "raise",
                            "up",
                            "Subir una capa",
                            false,
                            act(layers::Cmd::Raise),
                            cx,
                        ))
                        .child(self.symbol(
                            "lower",
                            "down",
                            "Bajar una capa",
                            false,
                            act(layers::Cmd::Lower),
                            cx,
                        ))
                        .child(self.symbol(
                            "del-layer",
                            "close",
                            "Quitar la capa",
                            false,
                            act(layers::Cmd::Remove),
                            cx,
                        )),
                )
                .when(matches!(layer.content, Content::Text(_)), |el| {
                    el.child(
                        row()
                            .child(div().flex_1().child(level_field(&st.layer_text)))
                            .child(level(self.symbol(
                                "edit-layer",
                                "check",
                                "Aplicar el texto",
                                true,
                                act(layers::Cmd::Edit),
                                cx,
                            ))),
                    )
                })
                .child(rule());
        }
        panel = panel.child(title("Capas"));
        for (i, l) in layers.iter().enumerate().rev() {
            let (symbol, name) = match &l.content {
                Content::Text(t) => ("type", t.clone()),
                Content::Image(hash) => (
                    "media",
                    self.gallery
                        .items
                        .iter()
                        .find(|m| &m.hash == hash)
                        .map(|m| m.name.clone())
                        .unwrap_or_else(|| "Imagen no disponible".into()),
                ),
                Content::Rectangle => ("shape", "Forma".into()),
            };
            let locked = l.locked;
            panel = panel.child(
                self.entry(
                    ("pick-layer", i),
                    symbol,
                    0xf3f5fb,
                    name,
                    i == st.layer,
                    Action::Studio(Cmd::Layer(i)),
                    cx,
                )
                .h(px(26.))
                .border_1()
                .border_color(rgb(EDGE))
                .child(
                    div()
                        .id(("lock-layer", i))
                        .child(icon(if locked { "lock" } else { "unlock" }).size(px(12.)))
                        .tooltip(move |w, cx| {
                            Tooltip::new(if locked { "Desbloquear" } else { "Bloquear" })
                                .build(w, cx)
                        })
                        .on_click(cx.listener(move |this, _, w, cx| {
                            cx.stop_propagation();
                            this.act(Action::Studio(Cmd::Layer(i)), w, cx);
                            this.act(act(layers::Cmd::Lock), w, cx)
                        })),
                ),
            );
        }
        // These two always exist and are edited from the lyrics tab.
        for (symbol, name) in [("letter", "Letra"), ("scene", "Fondo")] {
            panel = panel.child(
                row()
                    .h(px(26.))
                    .px_2()
                    .rounded_sm()
                    .border_1()
                    .border_color(rgb(EDGE))
                    .text_color(rgb(MUTED))
                    .child(icon(symbol).size(px(13.)).text_color(rgb(MUTED)))
                    .child(name),
            );
        }
        panel.child(
            muted("Arrastra una capa en el lienzo para moverla. La letra siempre queda delante.")
                .whitespace_normal(),
        )
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn dragged_slide_takes_the_target_place() {
        let mut v = vec![0, 1, 2, 3];
        super::reorder(&mut v, 0, 2);
        assert_eq!(v, [1, 2, 0, 3]);
        super::reorder(&mut v, 3, 0);
        assert_eq!(v, [3, 1, 2, 0]);
        super::reorder(&mut v, 9, 0);
        assert_eq!(v.len(), 4);
    }
    #[test]
    fn dragged_slide_falls_between() {
        let at = |y| super::insertion([10., 30., 50.].into_iter(), y);
        // Above the first, in a gap, and below the last.
        assert_eq!([at(0.), at(20.), at(40.), at(90.)], [0, 1, 2, 3]);
    }
}

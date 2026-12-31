//! How Bible passages look when projected. One design for every version and verse.
use super::*;
use crate::controls::{Face, control, palette};
use crate::reader::{Command, Picker};
use crate::studio::{Families, Family};
use gpui_component::{
    IndexPath, Sizable,
    color_picker::{ColorPicker, ColorPickerState},
    select::{SearchableVec, Select, SelectEvent, SelectState},
};
use lumina::songs::{Cite, JUSTIFIED, Style, Typeface};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub style: Style,
    pub reference: bool,
    pub version: bool,
    /// Which slide of a long verse is shown, as in 1/2.
    pub part: bool,
    /// Long verses take several slides instead of shrinking to fit in one.
    pub split: bool,
    pub cite: Cite,
    pub caps: bool,
}
impl Default for Look {
    fn default() -> Self {
        Self {
            style: Style::default(),
            reference: true,
            version: true,
            part: false,
            split: false,
            cite: Cite::default(),
            caps: false,
        }
    }
}
impl Look {
    fn tagged(&self) -> bool {
        self.reference || self.version || self.part
    }
    /// The slides of a verse.
    pub fn pages<'a>(&self, verse: &'a str) -> Vec<&'a str> {
        if self.split {
            lumina::bible::pages(verse)
        } else {
            vec![verse.trim()]
        }
    }
    /// The design as the projection needs it.
    pub fn projected(&self) -> Style {
        Style {
            cite: self.tagged().then_some(self.cite),
            ..self.style
        }
    }
    /// `part` is empty when the verse fits in one slide.
    pub fn text(&self, verse: &str, reference: &str, version: &str, part: &str) -> String {
        let verse = if self.caps {
            verse.to_uppercase()
        } else {
            verse.to_owned()
        };
        let mut tag = vec![];
        if self.reference {
            tag.push(reference);
        }
        if self.version {
            tag.push(version);
        }
        if self.part && !part.is_empty() {
            tag.push(part);
        }
        match (tag.is_empty(), self.cite.above) {
            (true, _) => verse,
            (_, true) => format!("{}\n\n{verse}", tag.join("  ·  ")),
            (_, false) => format!("{verse}\n\n{}", tag.join("  ·  ")),
        }
    }
}
/// The projection shrinks what does not fit. The preview only estimates it.
fn fitted(text: &str, mut style: Style) -> Style {
    let (verse, tag) = style.split(text);
    let cite = tag.map(|t| t.1);
    loop {
        let size = style.size as f32;
        let across = 1920. * 0.88 / (size * 0.5);
        let lines: f32 = verse
            .lines()
            .map(|l| (l.chars().count() as f32 / across).ceil().max(1.))
            .sum();
        if style.height(lines, size, cite) <= 1080. * 0.85 || size <= 24. {
            return style;
        }
        style.size = (size * 0.86) as u16;
    }
}
impl From<Look> for Action {
    fn from(look: Look) -> Self {
        Action::Bible(Command::Look(look))
    }
}
pub struct Fields {
    pub fonts: Entity<Families>,
    ink: Entity<ColorPickerState>,
    rim: Entity<ColorPickerState>,
}
impl Fields {
    pub fn new(w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let list = SearchableVec::new(vec![Family("".into())]);
        let fonts =
            cx.new(|cx| SelectState::new(list, Some(IndexPath::default()), w, cx).searchable(true));
        cx.subscribe_in(
            &fonts,
            w,
            |this, _, event: &SelectEvent<SearchableVec<Family>>, w, cx| {
                if let SelectEvent::Confirm(Some(name)) = event {
                    let mut look = this.reader.look;
                    look.style.font = Typeface::new(name);
                    look.style.serif = false;
                    this.act(Action::Bible(Command::Look(look)), w, cx);
                }
            },
        )
        .detach();
        let recolor = |edit: fn(&mut Style, u32)| {
            move |this: &mut Workspace, color, w: &mut Window, cx: &mut Context<Workspace>| {
                let mut look = this.reader.look;
                edit(&mut look.style, color);
                if look.style != this.reader.look.style {
                    this.act(look.into(), w, cx);
                }
            }
        };
        let ink = palette(w, cx, recolor(|s, color| s.color = color));
        let rim = palette(w, cx, recolor(|s, color| s.outline_color = color));
        Self { fonts, ink, rim }
    }
}
impl Workspace {
    /// Shows in the controls what the design holds.
    pub fn sync_look(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let style = self.reader.look.style;
        let fields = &self.reader.fields;
        let name = match style.font.name() {
            "" if style.serif => SERIF,
            name => name,
        };
        fields
            .fonts
            .update(cx, |v, cx| v.set_selected_value(&name.into(), w, cx));
        fields
            .ink
            .update(cx, |v, cx| v.set_value(rgb(style.color), w, cx));
        fields
            .rim
            .update(cx, |v, cx| v.set_value(rgb(style.outline_color), w, cx));
    }
    pub fn set_look(&mut self, look: Look, w: &mut Window, cx: &mut Context<Self>) {
        let before = self.reader.live_text();
        if let Err(e) = self.db.store("bible-look", &look) {
            self.notice = e;
            return;
        }
        self.reader.look = look;
        if !look.split {
            self.reader.part = 0;
        }
        self.sync_look(w, cx);
        // What is on screen changes too, unless it is hidden or is something else.
        let mut scene = self.base_scene();
        if self.output.is_some()
            && self.live_song.is_none()
            && before.is_some_and(|text| scene.visible() == text)
            && let Some(text) = self.reader.live_text()
        {
            scene.text = text;
            scene.style = look.projected();
            self.send_scene(scene, cx);
        }
    }
    /// The chosen verse as it will be projected.
    pub fn passage_preview(&self, scale: f32) -> Div {
        self.passage_as(&self.reader.look, scale)
    }
    fn passage_as(&self, look: &Look, scale: f32) -> Div {
        let text = self.reader.content_as(look, self.reader.cursor);
        let slide = Slide {
            layers: vec![],
            style: fitted(&text, look.projected()),
            label: String::new(),
            text,
        };
        self.styled(&slide, scale, false)
    }
    pub fn look_window(&self, width: f32, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let r = &self.reader;
        if self.page != Page::Bible || r.picker != Some(Picker::Look) {
            return None;
        }
        let look = r.look;
        // Everything is measured from the preview, which takes the free width.
        let whole = (width - 48.).clamp(760., 1120.);
        let side = 330.;
        let wide = whole - side - 20. * 3.;
        let live = self.output.is_some() && self.live_song.is_none() && r.live_index().is_some();
        let count = PRESETS.len() as f32;
        let thumb = (wide - 10. * (count - 1.)) / count;
        let mut presets = row().flex_none().gap(px(10.));
        for (i, (name, preset)) in PRESETS.iter().enumerate() {
            let choice = preset(look);
            let on = choice == look;
            presets = presets.child(
                col()
                    .id(("look-preset", i))
                    .w(px(thumb))
                    .flex_none()
                    .gap(px(6.))
                    .cursor_pointer()
                    .child(
                        div()
                            .w_full()
                            .h(px(thumb * 9. / 16.))
                            .rounded_md()
                            .overflow_hidden()
                            .border_2()
                            .border_color(rgb(if on { ACCENT } else { EDGE }))
                            .hover(|el| el.border_color(rgb(ACCENT)))
                            .child(self.passage_as(&choice, thumb / 1920.)),
                    )
                    .child(
                        div()
                            .text_center()
                            .text_size(px(12.))
                            .text_color(rgb(if on { 0xffffff } else { MUTED }))
                            .child(*name),
                    )
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.act(Action::Bible(Command::Look(choice)), w, cx)
                    })),
            );
        }
        let sample = col()
            .w(px(wide))
            .flex_none()
            .gap(px(14.))
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(wide * 9. / 16.))
                    .flex_none()
                    .rounded_lg()
                    .overflow_hidden()
                    .bg(rgb(0))
                    .child(self.passage_as(&look, wide / 1920.))
                    .when(live, |el| {
                        el.child(
                            row()
                                .absolute()
                                .top(px(10.))
                                .left(px(10.))
                                .px_2()
                                .py(px(3.))
                                .gap(px(6.))
                                .rounded_full()
                                .bg(rgba(0x05070dcc))
                                .text_size(px(11.))
                                .child(crate::interface::dot(0xef4444).size(px(7.)))
                                .child("En pantalla"),
                        )
                    }),
            )
            .child(presets);
        let inspector = col()
            .w(px(side))
            .flex_none()
            .h_full()
            .gap_0()
            .child(self.tabs(
                "look-tab",
                [
                    (
                        "Versículo",
                        !r.tag_tab,
                        Action::Bible(Command::LookTab(false)),
                    ),
                    ("Cita", r.tag_tab, Action::Bible(Command::LookTab(true))),
                ],
                cx,
            ))
            .child(
                col()
                    .id(("look-options", r.tag_tab as usize))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .pt(px(14.))
                    .gap(px(10.))
                    .child(if r.tag_tab {
                        self.look_tag(cx)
                    } else {
                        self.look_verse(cx)
                    }),
            );
        let close = Action::Bible(Command::Pick(Picker::Look));
        // Room for the header, the preview, the presets and the margins.
        let height = 20. + 32. + 18. + wide * 9. / 16. + 14. + thumb * 9. / 16. + 24. + 20.;
        let panel = col()
            .id("look-panel")
            .occlude()
            .w(px(whole))
            .h(px(height.max(560.)))
            .max_h_full()
            .p(px(20.))
            .gap(px(18.))
            .rounded_xl()
            .border_1()
            .border_color(rgb(0x3a465e))
            .bg(rgb(PANEL))
            .shadow_lg()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                row()
                    .flex_none()
                    .h(px(32.))
                    .gap_3()
                    .child(
                        title("Personalizar la Biblia")
                            .text_size(px(19.))
                            .line_height(px(24.)),
                    )
                    .child(
                        muted(if self.notice.is_empty() {
                            "Vale para todas las versiones. Se guarda solo.".into()
                        } else {
                            self.notice.clone()
                        })
                        .flex_1()
                        .min_w_0()
                        .truncate(),
                    )
                    .when(look != Look::default(), |el| {
                        el.child(
                            div()
                                .id("look-reset")
                                .cursor_pointer()
                                .px_2()
                                .text_size(px(13.))
                                .text_color(rgb(MUTED))
                                .hover(|el| el.text_color(rgb(0xffffff)))
                                .child("Restablecer")
                                .on_click(cx.listener(|this, _, w, cx| {
                                    this.act(Action::Bible(Command::Look(Look::default())), w, cx)
                                })),
                        )
                    })
                    .child(
                        self.symbol("look-close", "close", "Cerrar", false, close, cx)
                            .size(px(32.))
                            .px_0(),
                    ),
            )
            .child(
                row()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .gap(px(20.))
                    .child(sample)
                    .child(inspector),
            );
        Some(
            div()
                .id("look-back-drop")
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
    fn look_verse(&self, cx: &mut Context<Self>) -> Div {
        let r = &self.reader;
        let look = r.look;
        let t = look.style;
        let with = |style: Style| Look { style, ..look };
        let edge = |outline: u8| with(Style { outline, ..t });
        let ink = |color: u32| (color, t.color == color, with(Style { color, ..t }));
        let rim = |outline_color: u32| {
            (
                outline_color,
                t.outline_color == outline_color,
                with(Style { outline_color, ..t }),
            )
        };
        let align = |name, hint, align: i8| {
            (
                Face::Icon(name, hint),
                t.align == align,
                with(Style { align, ..t }),
            )
        };
        let place = |name, hint, vertical: u8| {
            (
                Face::Icon(name, hint),
                t.vertical == vertical,
                with(Style { vertical, ..t }),
            )
        };
        let letter =
            |i: usize, label: &'static str, on: bool, look: Look, cx: &mut Context<Self>| {
                self.press(
                    ("look-letter", i),
                    on,
                    Action::Bible(Command::Look(look)),
                    cx,
                )
                .size(px(34.))
                .p_0()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(14.))
                .child(label)
            };
        col()
            .gap(px(7.))
            .child(
                div().h(px(34.)).flex_none().child(
                    Select::new(&r.fields.fonts)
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
                        "look-size",
                        t.size.to_string(),
                        [
                            with(Style {
                                size: t.size.saturating_sub(4).max(20),
                                ..t
                            }),
                            with(Style {
                                size: (t.size + 4).min(180),
                                ..t
                            }),
                        ],
                        cx,
                    ))
                    .child(letter(
                        0,
                        "B",
                        t.bold,
                        with(Style { bold: !t.bold, ..t }),
                        cx,
                    ))
                    .child(
                        letter(
                            1,
                            "I",
                            t.italic,
                            with(Style {
                                italic: !t.italic,
                                ..t
                            }),
                            cx,
                        )
                        .italic(),
                    ),
            )
            .child(row().flex_none().child(self.options(
                "look-align",
                &[
                    align("align-left", "Alinear a la izquierda", -1),
                    align("align-center", "Centrar", 0),
                    align("align-right", "Alinear a la derecha", 1),
                    align(
                        "align-justify",
                        "Justificar: las líneas llenan el ancho",
                        JUSTIFIED,
                    ),
                ],
                cx,
            )))
            .child(control(
                "Posición",
                self.options(
                    "look-place",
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
                    "look-spacing",
                    format!("{}%", t.spacing),
                    [
                        with(Style {
                            spacing: t.spacing.saturating_sub(5).max(80),
                            ..t
                        }),
                        with(Style {
                            spacing: (t.spacing + 5).min(200),
                            ..t
                        }),
                    ],
                    cx,
                ),
            ))
            .child(rule())
            .child(self.switch(
                "look-split",
                "Dividir versículos largos",
                look.split,
                Look {
                    split: !look.split,
                    ..look
                },
                cx,
            ))
            .child(
                muted(if look.split {
                    "Salen en varias pantallas. Pasa a la siguiente con las flechas."
                } else {
                    "La letra se reduce hasta que el versículo quepa entero."
                })
                .whitespace_normal()
                .text_size(px(11.5)),
            )
            .child(rule())
            .child(control(
                "Color",
                self.swatches(
                    "look-ink",
                    &[ink(0xffffff), ink(0xffde86), ink(0x92d9ff), ink(0x111827)],
                    cx,
                )
                .child(ColorPicker::new(&r.fields.ink).small()),
            ))
            .child(control(
                "Borde",
                self.options(
                    "look-outline",
                    &[
                        (Face::Word("No"), t.outline == 0, edge(0)),
                        (Face::Word("Fino"), t.outline == 3, edge(3)),
                        (Face::Word("Medio"), t.outline == 5, edge(5)),
                        (Face::Word("Grueso"), t.outline == 8, edge(8)),
                    ],
                    cx,
                ),
            ))
            .when(t.outline > 0, |el| {
                el.child(control(
                    "Color borde",
                    self.swatches(
                        "look-rim",
                        &[rim(0x000000), rim(0xffffff), rim(0x14245c), rim(0x5c1420)],
                        cx,
                    )
                    .child(ColorPicker::new(&r.fields.rim).small()),
                ))
            })
            .child(self.switch(
                "look-shadow",
                "Sombra",
                t.shadow,
                with(Style {
                    shadow: !t.shadow,
                    ..t
                }),
                cx,
            ))
            .child(self.switch(
                "look-caps",
                "Mayúsculas",
                look.caps,
                Look {
                    caps: !look.caps,
                    ..look
                },
                cx,
            ))
    }
    fn look_tag(&self, cx: &mut Context<Self>) -> Div {
        let look = self.reader.look;
        let c = look.cite;
        let with = |cite: Cite| Look { cite, ..look };
        let align = |name, hint, align: i8| {
            (
                Face::Icon(name, hint),
                c.align == align,
                with(Cite { align, ..c }),
            )
        };
        col()
            .gap(px(10.))
            .child(self.switch(
                "look-reference",
                "Mostrar la cita",
                look.reference,
                Look {
                    reference: !look.reference,
                    ..look
                },
                cx,
            ))
            .child(self.switch(
                "look-version",
                "Mostrar la versión",
                look.version,
                Look {
                    version: !look.version,
                    ..look
                },
                cx,
            ))
            .when(look.split, |el| {
                el.child(self.switch(
                    "look-part",
                    "Mostrar la parte (1/2)",
                    look.part,
                    Look {
                        part: !look.part,
                        ..look
                    },
                    cx,
                ))
            })
            .when(look.tagged(), |el| {
                el.child(rule())
                    .child(control(
                        "Tamaño",
                        self.step(
                            "look-tag-size",
                            format!("{}%", c.size),
                            [
                                with(Cite {
                                    size: c.size.saturating_sub(5).max(20),
                                    ..c
                                }),
                                with(Cite {
                                    size: (c.size + 5).min(150),
                                    ..c
                                }),
                            ],
                            cx,
                        ),
                    ))
                    .child(control(
                        "Separación",
                        self.step(
                            "look-tag-gap",
                            format!("{}%", c.gap),
                            [
                                with(Cite {
                                    gap: c.gap.saturating_sub(20),
                                    ..c
                                }),
                                with(Cite {
                                    gap: (c.gap + 20).min(400),
                                    ..c
                                }),
                            ],
                            cx,
                        ),
                    ))
                    .child(control(
                        "Alineación",
                        self.options(
                            "look-tag-align",
                            &[
                                align("align-left", "Alinear a la izquierda", -1),
                                align("align-center", "Centrar", 0),
                                align("align-right", "Alinear a la derecha", 1),
                            ],
                            cx,
                        ),
                    ))
                    .child(control(
                        "Lugar",
                        self.options(
                            "look-order",
                            &[
                                (
                                    Face::Word("Debajo"),
                                    !c.above,
                                    with(Cite { above: false, ..c }),
                                ),
                                (
                                    Face::Word("Encima"),
                                    c.above,
                                    with(Cite { above: true, ..c }),
                                ),
                            ],
                            cx,
                        ),
                    ))
                    .child(
                        muted("El tamaño y la separación se miden sobre la letra del versículo.")
                            .whitespace_normal()
                            .text_size(px(11.5)),
                    )
            })
    }
}
type Preset = (&'static str, fn(Look) -> Look);
/// Finished designs. What to show and how to split long verses stay as chosen.
const PRESETS: [Preset; 5] = [
    ("Clásico", |now| {
        dressed(now, Style::default(), Cite::default())
    }),
    ("Contraste", |now| {
        let style = Style {
            outline: 5,
            shadow: true,
            size: 88,
            ..Style::default()
        };
        dressed(now, style, Cite::default())
    }),
    ("Elegante", |now| {
        let style = Style {
            serif: true,
            bold: false,
            spacing: 135,
            color: 0xffde86,
            ..Style::default()
        };
        let cite = Cite {
            size: 50,
            gap: 80,
            ..Cite::default()
        };
        dressed(now, style, cite)
    }),
    ("Lectura", |now| {
        let style = Style {
            align: -1,
            size: 76,
            spacing: 135,
            ..Style::default()
        };
        let cite = Cite {
            size: 65,
            gap: 40,
            align: -1,
            above: true,
        };
        dressed(now, style, cite)
    }),
    ("Inferior", |now| {
        let style = Style {
            size: 60,
            vertical: 92,
            shadow: true,
            ..Style::default()
        };
        let cite = Cite {
            size: 65,
            gap: 30,
            ..Cite::default()
        };
        dressed(now, style, cite)
    }),
];
fn dressed(now: Look, style: Style, cite: Cite) -> Look {
    Look {
        style,
        cite,
        caps: false,
        ..now
    }
}
#[cfg(test)]
mod tests {
    use super::{Cite, Look};
    #[test]
    fn what_is_shown_with_a_verse() {
        let all = Look::default();
        let text = |look: Look, part| look.text("Lloró Jesús.", "Juan 11:35", "RVG", part);
        assert_eq!(text(all, ""), "Lloró Jesús.\n\nJuan 11:35  ·  RVG");
        assert_eq!(text(all, "1/2"), text(all, ""));
        let parts = Look { part: true, ..all };
        assert_eq!(
            text(parts, "1/2"),
            "Lloró Jesús.\n\nJuan 11:35  ·  RVG  ·  1/2"
        );
        let plain = Look {
            version: false,
            ..all
        };
        assert_eq!(text(plain, ""), "Lloró Jesús.\n\nJuan 11:35");
        let above = Look {
            cite: Cite {
                above: true,
                ..Cite::default()
            },
            caps: true,
            ..all
        };
        assert_eq!(text(above, ""), "Juan 11:35  ·  RVG\n\nLLORÓ JESÚS.");
        let bare = Look {
            reference: false,
            ..plain
        };
        assert_eq!(text(bare, "1/2"), "Lloró Jesús.");
        assert!(bare.projected().cite.is_none());
    }
    #[test]
    fn the_border_follows_the_text_size() {
        let mut style = lumina::songs::Style::default();
        assert!(style.ring(100., 8).is_empty());
        style.outline = 5;
        let ring = style.ring(100., 8);
        assert_eq!(ring.len(), 8);
        assert!(ring.iter().all(|(x, y)| (x.hypot(*y) - 5.).abs() < 0.01));
    }
}

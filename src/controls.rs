//! Controls shared by the panels that change a design. All have the same height.
use super::*;
use gpui_component::color_picker::{ColorPickerEvent, ColorPickerState};

/// Panel with every color. `change` gets each one that is chosen.
pub fn palette(
    w: &mut Window,
    cx: &mut Context<Workspace>,
    change: impl Fn(&mut Workspace, u32, &mut Window, &mut Context<Workspace>) + 'static,
) -> Entity<ColorPickerState> {
    let state = cx.new(|cx| ColorPickerState::new(w, cx));
    cx.subscribe_in(
        &state,
        w,
        move |this, _, event: &ColorPickerEvent, w, cx| {
            let ColorPickerEvent::Change(Some(color)) = event else {
                return;
            };
            let c = color.to_rgb();
            let part = |v: f32| (v.clamp(0., 1.) * 255.).round() as u32;
            change(this, part(c.r) << 16 | part(c.g) << 8 | part(c.b), w, cx)
        },
    )
    .detach();
    state
}

/// Box shared by joined options and steppers.
pub fn strip() -> Div {
    div()
        .flex()
        .items_center()
        .flex_1()
        .min_w_0()
        .h(px(34.))
        .p(px(2.))
        .gap(px(2.))
        .rounded(px(8.))
        .border_1()
        .border_color(rgb(EDGE))
        .bg(rgb(0x080d17))
}
/// Name on the left and its control on the rest of the line.
pub fn control(name: &'static str, el: Div) -> Div {
    row()
        .flex_none()
        .min_h(px(34.))
        .gap(px(8.))
        .child(
            div()
                .w(px(92.))
                .flex_none()
                .text_size(px(13.))
                .text_color(rgb(0xb4c0d6))
                .child(name),
        )
        .child(el)
}
#[derive(Clone, Copy)]
pub enum Face {
    Word(&'static str),
    Icon(&'static str, &'static str),
}
/// Tabs of a side panel.
fn tab_style(el: Stateful<Div>, on: bool) -> Stateful<Div> {
    el.flex_1()
        .h(px(36.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .border_b_2()
        .border_color(rgb(if on { ACCENT } else { EDGE }))
        .text_size(px(13.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(if on { 0xffffff } else { MUTED }))
        .hover(|el| el.text_color(rgb(0xffffff)))
}
/// Button of one letter, as for bold.
pub fn letter(el: Stateful<Div>) -> Stateful<Div> {
    el.size(px(34.))
        .p_0()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(14.))
}
impl Workspace {
    pub fn tabs(
        &self,
        id: &'static str,
        items: [(&'static str, bool, Action); 2],
        cx: &mut Context<Self>,
    ) -> Div {
        row()
            .flex_none()
            .gap_0()
            .children(items.into_iter().enumerate().map(|(i, (name, on, a))| {
                tab_style(div().id((id, i)), on)
                    .child(name)
                    .on_click(cx.listener(move |this, _, w, cx| this.act(a, w, cx)))
            }))
    }
    /// Joined options of the same height as every other control of the panel.
    pub fn options<A: Copy + Into<Action>>(
        &self,
        id: &'static str,
        items: &[(Face, bool, A)],
        cx: &mut Context<Self>,
    ) -> Div {
        let mut bar = strip();
        let even = items.len() < 4 || items.iter().all(|v| matches!(v.0, Face::Icon(..)));
        for (i, (face, on, a)) in items.iter().enumerate() {
            let a: Action = (*a).into();
            let on = *on;
            let el = div()
                .id((id, i))
                .map(|el| {
                    if even {
                        el.flex_1()
                    } else {
                        el.flex_auto().px(px(5.))
                    }
                })
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.))
                .cursor_pointer()
                .text_size(px(12.5))
                .text_color(rgb(if on { 0xffffff } else { 0xb4c0d6 }))
                .when(on, |el| el.bg(rgb(BLUE)))
                .when(!on, |el| el.hover(|el| el.bg(rgb(0x1a2338))))
                .on_click(cx.listener(move |this, _, w, cx| this.act(a, w, cx)));
            bar = bar.child(match *face {
                Face::Word(text) => el.child(text),
                Face::Icon(name, hint) => el
                    .child(icon(name).size(px(15.)))
                    .tooltip(move |w, cx| gpui_component::tooltip::Tooltip::new(hint).build(w, cx)),
            });
        }
        bar
    }
    /// A value between its two buttons, in a single box.
    pub fn step<A: Copy + Into<Action>>(
        &self,
        id: &'static str,
        value: String,
        [less, more]: [A; 2],
        cx: &mut Context<Self>,
    ) -> Div {
        let end = |i: usize, name: &'static str, a: Action, cx: &mut Context<Self>| {
            div()
                .id((id, i))
                .w(px(34.))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.))
                .cursor_pointer()
                .hover(|el| el.bg(rgb(0x1a2338)))
                .child(icon(name).size(px(12.)))
                .on_click(cx.listener(move |this, _, w, cx| this.act(a, w, cx)))
        };
        strip()
            .child(end(0, "minus", less.into(), cx))
            .child(
                div()
                    .flex_1()
                    .text_center()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(value),
            )
            .child(end(1, "plus", more.into(), cx))
    }
    pub fn swatches<A: Copy + Into<Action>>(
        &self,
        id: &'static str,
        items: &[(u32, bool, A)],
        cx: &mut Context<Self>,
    ) -> Div {
        let mut line = row().gap(px(8.));
        for (i, (color, on, a)) in items.iter().enumerate() {
            line = line.child(
                self.press((id, i), *on, (*a).into(), cx)
                    .p_0()
                    .size(px(26.))
                    .rounded_full()
                    .bg(rgb(*color))
                    .border_2()
                    .border_color(rgb(if *on { ACCENT } else { 0x3a465e })),
            );
        }
        line
    }
    pub fn switch(
        &self,
        id: &'static str,
        name: &'static str,
        on: bool,
        a: impl Into<Action>,
        cx: &mut Context<Self>,
    ) -> Div {
        row()
            .flex_none()
            .h(px(32.))
            .child(div().flex_1().text_size(px(13.)).child(name))
            .child(self.toggle(id, "", on, a.into(), cx).gap_0())
    }
}

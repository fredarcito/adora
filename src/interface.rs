use super::*;
use gpui_component::{slider::Slider, tooltip::Tooltip};
use std::{borrow::Cow, cell::Cell, rc::Rc};

// Small monochrome symbols stay sharp at the display's native scale.
pub struct Symbols;
impl AssetSource for Symbols {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        // Controls from the component library ask for these names.
        let path = match path {
            "icons/chevron-down.svg" => "down",
            "icons/search.svg" => "search",
            "icons/check.svg" => "check",
            "icons/trash.svg" => "trash",
            "icons/close.svg" | "icons/circle-x.svg" => "close",
            path => path,
        };
        let solid = matches!(
            path,
            "logo-head"
                | "logo-left"
                | "logo-right"
                | "star-on"
                | "play"
                | "stop"
                | "prev"
                | "next"
                | "drag"
        );
        let d = match path {
            "logo-head" => "M8.6 5.39a3.4 3.4 0 1 0 6.8 0a3.4 3.4 0 1 0-6.8 0Z",
            "logo-left" => {
                "M0 6.69C0 5.29 .6 5.1 1.74 5.93L10.1 11.85Q11.02 12.51 11.02 13.72V20.93C11.02 22.2 10.45 22.26 9.34 21.47L.85 15.36Q0 14.73 0 13.59Z"
            }
            "logo-right" => {
                "M24 6.69C24 5.29 23.4 5.1 22.26 5.93L13.9 11.85Q12.98 12.51 12.98 13.72V20.93C12.98 22.2 13.55 22.26 14.66 21.47L23.15 15.36Q24 14.73 24 13.59Z"
            }
            "songs" => {
                "M9 17V5l12-2v12M9 17a3.5 2.7 0 1 1-7 0 3.5 2.7 0 1 1 7 0M21 15a3.5 2.7 0 1 1-7 0 3.5 2.7 0 1 1 7 0"
            }
            "media" => {
                "M3 4h18v16H3zM3 16l5-5 5 5 3-3 5 5M16 9a1.5 1.5 0 1 1-3 0 1.5 1.5 0 0 1 3 0"
            }
            "scene" => "M3 18h18M4 18l5-8 4 5 2-3 5 6M17 7a2 2 0 1 1-4 0 2 2 0 0 1 4 0",
            "film" => "M3 4h18v16H3zM7 4v16M17 4v16M3 9h4M3 15h4M17 9h4M17 15h4",
            "deck" => "M3 4h18v12H3zM12 16v4M8 20h8M8 8h8M8 12h5",
            "bible" => "M12 6Q7 3 2 5v14q5-2 10 1 5-3 10-1V5q-5-2-10 1v14",
            "screen" => "M2 4h20v13H2zM12 17v4M8 21h8",
            "folder" => "M2 5h8l2 3h10v12H2z",
            "folder-add" => "M14 20H2V5h8l2 3h10v5M19 15v7M15.500 18.500h7",
            "edit" => "M4 16 17 3l4 4-13 13-5 1zM14 6l4 4",
            "spark" => "M10 3Q10 12 1 12Q10 12 10 21Q10 12 19 12Q10 12 10 3ZM19 2v6m-3-3h6",
            "volume" => "M3 9h4l6-5v16l-6-5H3zM16 8q4 4 0 8M19 5q7 7 0 14",
            "mute" => "M3 9h4l6-5v16l-6-5H3zM17 9l5 6M22 9l-5 6",
            "layers" => "M2 8l10-5 10 5-10 5zM2 12l10 5 10-5M2 16l10 5 10-5",
            "plan" => "M8 6h13M8 12h13M8 18h13M3 6h1M3 12h1M3 18h1",
            "grid" => "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z",
            "search" => {
                "M17 10.500a6.500 6.500 0 1 1-13 0 6.500 6.500 0 0 1 13 0M15.500 15.500 21 21"
            }
            "star" | "star-on" => {
                "M12 3l2.800 5.800 6.300.9-4.600 4.400 1.100 6.300L12 17.400l-5.600 3 1.100-6.300L2.900 9.700l6.300-.9z"
            }
            "clock" => "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0M12 7v5l4 2",
            "timer" => "M20 13.500a8 8 0 1 1-16 0 8 8 0 0 1 16 0M12 9v5M9 2h6M12 2v3",
            "right" => "M9 5l7 7-7 7",
            "left" => "M15 5l-7 7 7 7",
            "down" => "M5 9l7 7 7-7",
            "up" => "M5 15l7-7 7 7",
            "back" => "M20 12H4M10 5l-7 7 7 7",
            "forward" => "M4 12h16M14 5l7 7-7 7",
            "wait" => "M12 3a9 9 0 0 1 9 9",
            "ring" => "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0",
            "plus" => "M12 4v16M4 12h16",
            "minus" => "M4 12h16",
            "close" => "M5 5l14 14M19 5L5 19",
            "trash" => "M4 6h16M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7M14 10v7",
            "check" => "M4 12.500l5.500 5.500L20 6.500",
            "calendar" => "M4 6h16v15H4zM4 11h16M8 3v5M16 3v5",
            "eye" => "M2 12Q7 5 12 5t10 7q-5 7-10 7T2 12M15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0",
            "eye-off" => "M4 9q8 9 16 0M7 12.500l-2 3M12 14v3.500M17 12.500l2 3",
            "gear" => {
                "M15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0M10.300 2.500h3.400l.6 2.700 1.900 1.100 2.700-.8 1.700 2.900-2 1.900v2.400l2 1.900-1.700 2.900-2.700-.8-1.900 1.100-.6 2.700h-3.400l-.6-2.700-1.900-1.100-2.700.8-1.700-2.900 2-1.900v-2.400l-2-1.900 1.700-2.900 2.700.8 1.900-1.100z"
            }
            "snow" => {
                "M12 2v20M3.300 7l17.400 10M3.300 17 20.700 7M9 3.500l3 2.500 3-2.500M9 20.500l3-2.500 3 2.500"
            }
            "letter" => "M5 18 12 4l7 14M7.500 13h9M3 21.500h18",
            "type" => "M4 7V4h16v3M12 4v16M9 20h6",
            "square" => "M4 5h16v14H4z",
            "small" => "M8 8h8v8H8z",
            "large" => "M3 3h18v18H3z",
            "pin" => "M9 3h6l-1 7 4 4H6l4-4zM12 14v7",
            "play" => "M7 4l13 8-13 8z",
            "scissors" => {
                "M8.500 8.500L20 20M8.500 15.500L20 4M6 3a3 3 0 1 0 .1 0M6 15a3 3 0 1 0 .1 0"
            }
            "pause" => "M8 5v14M16 5v14",
            "stop" => "M6 6h12v12H6z",
            "prev" => "M19 5v14L8 12zM5 5h2v14H5z",
            "next" => "M5 5v14l11-7zM17 5h2v14h-2z",
            "loop" => "M4 11V9q0-3 3-3h13M17 3l3 3-3 3M20 13v2q0 3-3 3H4M7 21l-3-3 3-3",
            "import" => "M12 3v12M7 10l5 5 5-5M4 16v5h16v-5",
            "link" => {
                "M10 14q-3-3 0-6l3-3q3-2 6 0 2 3 0 6l-2 2M14 10q3 3 0 6l-3 3q-3 2-6 0-2-3 0-6l2-2"
            }
            "undo" => "M8 4 3 9l5 5M3 9h11q7 0 7 5.500T14 20h-3",
            "redo" => "M16 4l5 5-5 5M21 9H10q-7 0-7 5.500T10 20h3",
            "warn" => "M12 3 1.500 21h21zM12 10v5M12 18v.200",
            "split" => "M3 5h18v14H3zM12 3v18",
            "theme" => {
                "M12 3a9 9 0 1 0 0 18q2 0 1.500-2.500T16 16h2q3-1 3-4 0-9-9-9M8 9v.200M12 7v.200M16 9v.200M7 13v.200"
            }
            "shape" => "M12 2l10 10-10 10L2 12z",
            "lock" => "M5 11h14v10H5zM8 11V8q0-4 4-4t4 4v3",
            "unlock" => "M5 11h14v10H5zM8 11V8q0-4 4-4 3 0 4 2",
            "drag" => {
                "M8 4h3v3H8zM14 4h3v3h-3zM8 10.500h3v3H8zM14 10.500h3v3h-3zM8 17h3v3H8zM14 17h3v3h-3z"
            }
            "cloud" => "M7 19q-5 0-5-4.500T7 10q1-5 6-5 5 0 6 5 4 0 4 4.500T18 19z",
            "info" => "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0M12 11v6M12 7v.200",
            "align-left" => "M4 5h16M4 10h10M4 15h16M4 20h10",
            "align-center" => "M4 5h16M7 10h10M4 15h16M7 20h10",
            "align-justify" => "M4 5h16M4 10h16M4 15h16M4 20h16",
            "align-right" => "M4 5h16M10 10h10M4 15h16M10 20h10",
            "top" => "M4 4h16M12 21V8M8 12l4-4 4 4",
            "middle" => "M4 12h16M12 2v6M12 16v6",
            "bottom" => "M4 20h16M12 3v13M8 12l4 4 4-4",
            _ => return Ok(None),
        };
        let paint = if solid {
            r#"fill="white""#
        } else {
            r#"fill="none" stroke="white" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round""#
        };
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><path d="{d}" {paint}/></svg>"#
        );
        Ok(Some(Cow::Owned(svg.into_bytes())))
    }
    fn list(&self, _: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
pub fn icon(name: &'static str) -> Svg {
    svg()
        .path(name)
        .size(px(14.))
        .text_color(rgb(0xd5dbee))
        .flex_none()
}
/// Turns while something is on its way. It moves in steps, twelve times a second at most, so
/// waiting costs little, and it stops by itself when it is no longer drawn.
#[derive(IntoElement)]
pub struct Spin {
    id: ElementId,
    size: f32,
}
pub fn spin(id: impl Into<ElementId>, size: f32) -> Spin {
    Spin {
        id: id.into(),
        size,
    }
}
struct Turn(u8);
impl RenderOnce for Spin {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let turn = w.use_keyed_state(self.id, cx, |_, cx| {
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(83))
                        .await;
                    let moved = this.update(cx, |t: &mut Turn, cx| {
                        t.0 = (t.0 + 1) % 12;
                        cx.notify()
                    });
                    if moved.is_err() {
                        return;
                    }
                }
            })
            .detach();
            Turn(0)
        });
        let angle = f32::from(turn.read(cx).0) / 12. * std::f32::consts::TAU;
        let part = |name| icon(name).absolute().inset_0().size(px(self.size));
        div()
            .relative()
            .flex_none()
            .size(px(self.size))
            .child(part("ring").text_color(rgb(0x3a465e)))
            .child(
                part("wait")
                    .text_color(rgb(0xb0a4ff))
                    .with_transformation(Transformation::rotate(radians(angle))),
            )
    }
}
pub fn check_box(on: bool) -> Div {
    div()
        .size(px(18.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .border_color(rgb(if on { BLUE } else { 0x4a5876 }))
        .bg(rgb(if on { BLUE } else { BG }))
        .when(on, |el| el.child(icon("check").size(px(12.))))
}
/// Middle of an area whose content is on its way.
pub fn loading(id: &'static str, text: impl Into<SharedString>) -> Div {
    col()
        .flex_1()
        .min_h(px(120.))
        .items_center()
        .justify_center()
        .gap_3()
        .child(spin(id, 30.))
        .child(
            muted(text)
                .text_size(px(13.))
                .max_w(px(420.))
                .text_center()
                .whitespace_normal(),
        )
}
/// The same in one line, next to content that is still useful.
pub fn waiting(id: &'static str, text: impl Into<SharedString>) -> Div {
    row()
        .flex_none()
        .gap_3()
        .px_3()
        .py_2()
        .rounded_md()
        .border_1()
        .border_color(rgb(EDGE))
        .bg(rgb(0x131b2e))
        .child(spin(id, 16.))
        .child(div().text_size(px(12.5)).child(text.into()))
}
pub fn logo() -> Div {
    let part = |name| icon(name).absolute().size_full();
    div()
        .relative()
        .size(px(24.))
        .flex_none()
        .child(part("logo-head").text_color(rgb(0xffffff)))
        .child(part("logo-left").text_color(rgb(0xffffff)))
        .child(part("logo-right").text_color(rgb(0xaba7ff)))
}
pub fn setup(cx: &mut App) {
    let theme = Theme::global_mut(cx);
    theme.font_size = px(14.);
    theme.colors.background = rgb(FIELD).into();
    theme.colors.foreground = rgb(0xf3f5fb).into();
    theme.colors.slider_bar = rgb(0x9785ff).into();
    theme.colors.slider_thumb = rgb(0xffffff).into();
    theme.colors.primary = rgb(0x7b77f0).into();
    theme.colors.ring = rgb(ACCENT).into();
    theme.colors.border = rgb(EDGE).into();
    theme.colors.input = rgb(EDGE).into();
    theme.colors.secondary = rgb(0x182236).into();
    theme.colors.muted = rgb(0x182236).into();
}
pub fn dot(color: u32) -> Div {
    div().size(px(7.)).rounded_full().bg(rgb(color)).flex_none()
}
pub fn separator() -> Div {
    div().h(px(18.)).w(px(1.)).flex_none().bg(rgb(EDGE)).mx_2()
}
pub fn rule() -> Div {
    div().h(px(1.)).w_full().flex_none().bg(rgb(EDGE))
}
pub fn eyebrow(label: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(MUTED))
        .child(label.into())
}
/// Height shared by a text field and the buttons next to it.
const LEVEL: f32 = 32.;
/// Text field for a row with buttons. `Input::h` only works with several lines.
pub fn level_field(state: &Entity<InputState>) -> Input {
    Input::new(state).min_h(px(LEVEL))
}
/// Button as tall as the field at its side.
pub fn level(el: Stateful<Div>) -> Stateful<Div> {
    el.h(px(LEVEL))
        .px(px(12.))
        .flex()
        .items_center()
        .justify_center()
}
/// Search field with the same height and magnifier in every library.
pub fn finder(state: &Entity<InputState>) -> Input {
    Input::new(state)
        .h(px(28.))
        .prefix(icon("search").size(px(12.)).text_color(rgb(MUTED)))
}
/// Slider between a small and a large square, as in the approved layout.
pub fn sizer(state: &Entity<gpui_component::slider::SliderState>, width: f32) -> Div {
    row()
        .flex_none()
        .child(muted("Tamaño"))
        .child(icon("small").size(px(16.)))
        .child(div().w(px(width)).child(Slider::new(state)))
        .child(icon("large").size(px(16.)))
}
/// Remembers the width a grid received so that its cards fill complete rows.
pub fn measure(cell: &Rc<Cell<f32>>) -> impl IntoElement {
    let cell = cell.clone();
    canvas(
        move |b, w, _| {
            let width = f32::from(b.size.width);
            if (cell.get() - width).abs() > 1. {
                cell.set(width);
                w.on_next_frame(|w, _| w.refresh());
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}
/// Space between the slides of the grid.
pub const GRID_GAP: f32 = 8.;
pub fn fit(width: f32, wanted: f32, gap: f32) -> f32 {
    if width <= wanted {
        return if width > 60. { width } else { wanted };
    }
    let columns = ((width + gap) / (wanted + gap)).floor().max(1.);
    ((width - gap * (columns - 1.)) / columns).floor()
}
/// Wall clock or running timer. It repaints alone once per second.
pub struct Clock(Option<Timer>);
/// Epoch second and whether it is a countdown.
pub type Timer = Rc<Cell<Option<(i64, bool)>>>;
impl Clock {
    pub fn new(timer: Option<Timer>, cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(1))
                    .await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }
        })
        .detach();
        Self(timer)
    }
}
impl Render for Clock {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let now = chrono::Local::now();
        div().child(match &self.0 {
            None => now.format("%H:%M:%S").to_string(),
            Some(timer) => {
                let s = timer.get().map_or(0, |(at, down)| {
                    if down {
                        at - now.timestamp()
                    } else {
                        now.timestamp() - at
                    }
                    .max(0)
                });
                format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
            }
        })
    }
}

/// What a button does, for the ones whose label does not say it all.
fn hint(id: &ElementId) -> Option<&'static str> {
    let name = match id {
        ElementId::Name(name) | ElementId::NamedInteger(name, _) => name.as_ref(),
        _ => return None,
    };
    if let ElementId::NamedInteger(_, n) = id
        && name == "case"
    {
        return ["caps", "small", "sentence", "words"]
            .get(*n as usize)
            .and_then(|v| hint(&ElementId::Name((*v).into())));
    }
    Some(match name {
        "bible-template" => "Guarda un ejemplo del formato para preparar tu propia Biblia",
        "bible-import" => "Añade una Biblia desde un archivo de este equipo",
        "bible-look" => "Tipografía, tamaño, color y qué se muestra al proyectar la Biblia",
        "look-part" => {
            "Los versículos largos se reparten en varias pantallas. 1/2 es la primera de dos"
        }
        "look-reset" => "Vuelve al diseño original",
        "bible-fetch" => "Descarga esta Biblia y la guarda en el equipo",
        "bring" => "Busca en LRCLIB la letra de este título y artista",
        "bring-on" => "Permite consultar LRCLIB. Se apaga en Ajustes, con el engranaje",
        "bring-no" => "Sigue sin LRCLIB. Puedes pegar la letra",
        "bring-next" => "Cambia a otra letra publicada para este canto",
        "song-topic" => "Encuentra cantos de tu biblioteca que hablen de la prédica",
        "ai-query" => "Describe el canto con tus palabras y la IA lo encuentra",
        "online-query" => "Busca el título y el artista en internet",
        "lookup" => "Busca este canto en internet para crearlo",
        "fallback" => "Separa por párrafos, sin enviar la letra",
        "generate" => "Crea las diapositivas. Podrás revisarlas antes de guardar",
        "open-editor" => "Edita con capas, fondo, sombra e interlineado",
        "split" => "Divide esta diapositiva en dos",
        "cut" => "Corta el texto donde está el cursor y crea otra diapositiva",
        "merge" => "Une esta diapositiva con la siguiente",
        "fit-obs" => "Reparte el texto en diapositivas que caben en el rótulo de OBS",
        "ignore" => "Oculta este aviso y deja el texto como está",
        "caps" => "Pasa el texto a mayúsculas",
        "small" => "Pasa el texto a minúsculas",
        "sentence" => "Mayúscula al empezar cada frase",
        "words" => "Mayúscula al empezar cada palabra",
        "bold" => "Negrita",
        "italic" => "Cursiva",
        "use-live" => "Usa la imagen o el video elegido en Fondos",
        "outline" => "Contorno de las letras, para leerlas sobre fondos claros",
        "outline-ink" => "Color del borde",
        "shadow" => "Sombra detrás del texto para leerlo mejor",
        "link" => "Al editar una sección repetida cambian todas sus copias",
        "preview" => "Muestra la diapositiva en grande. No proyecta",
        "replace" => "Reemplaza el texto buscado",
        "existing" => "Abre el canto que ya tienes y no guarda este",
        "update" => "Reemplaza el canto que ya tienes con este",
        "copy" => "Conserva el anterior y guarda este aparte",
        "resume" => "Abre el último canto que quedó sin guardar",
        "new" => "Busca un canto, escríbelo o impórtalo",
        "backgrounds-toggle" => "Muestra u oculta la franja de fondos",
        "filter-motion" => "Muestra solo los fondos de video",
        "project" => "Muestra esto a la congregación en la pantalla indicada debajo",
        "destination" => "Elige en qué monitor se proyecta",
        "stop-output" => "Cierra la proyección y las demás salidas",
        "live-text" => "Oculta la letra y deja el fondo. Otro clic la devuelve",
        "live-background" => {
            "Quita el fondo, la foto o el video y deja negro. Otro clic lo devuelve"
        }
        "live-media" => "Lo oculta sin quitarlo. Otro clic lo devuelve",
        "live-logo" => "Pone el logo en toda la pantalla. Otro clic regresa a lo que estaba",
        "screen-logo" => {
            "Elige una imagen o un video. Si el logo se está viendo, cambia al momento"
        }
        "screen-logo-usual" => "Quita el tuyo y vuelve al de Adora. El archivo sigue en Multimedia",
        "pick-logo" => "La imagen que se ve al abrir Adora y que puedes proyectar",
        "live-black" => "Pone todo en negro por un momento. Otro clic lo devuelve igual que estaba",
        "live-freeze" => "La iglesia sigue viendo esto mientras preparas otra cosa",
        "detect" => "Busca los modelos de Ollama en este equipo",
        "bind" => "Confirma a qué dirección se enviará la clave",
        "get-key" => "Abre la web del servicio para crear una clave",
        "scan" => "Vuelve a buscar los monitores conectados",
        "identify" => "Muestra su número en ese monitor",
        "trim" => "Recorte, portada y encuadre propio. El archivo original no cambia",
        "frame-whole" => "Respeta la proporción original, sin recortar. Puede dejar franjas negras",
        "frame-fill" => {
            "Cubre la pantalla recortando los bordes. Vale para todas las fotos y videos"
        }
        "frame-stretch" => "Cubre la pantalla sin recortar, pero deforma la imagen",
        "moving-preview" => {
            "Mueve el video en esta vista previa. Apágalo en equipos modestos. La proyección no cambia"
        }
        "private" => "El mensaje se ve solo en Retorno, no en Congregación",
        "lower-up" => "Sube el rótulo de OBS para no tapar otros gráficos",
        "save-routes" => "Guarda los cambios sin tocar las salidas abiertas",
        "apply-routes" => "Guarda y aplica los cambios a las salidas",
        "close-output" => "Deja de proyectar en todas las pantallas",
        _ => return None,
    })
}
/// Shows the explanation of a button when the pointer rests on it.
pub fn explain(el: Stateful<Div>, id: &ElementId) -> Stateful<Div> {
    match hint(id) {
        Some(text) => el.tooltip(move |w, cx| Tooltip::new(text).build(w, cx)),
        None => el,
    }
}
pub const OUTPUTS: [&str; 3] = ["Congregación", "Retorno", "OBS Lower Thirds"];
impl Workspace {
    /// Icon and label. Without a label the hint explains the symbol.
    pub fn tool(
        &self,
        id: impl Into<ElementId>,
        symbol: &'static str,
        label: &'static str,
        selected: bool,
        a: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let id = id.into();
        explain(self.press(id.clone(), selected, a, cx), &id)
            .flex()
            .items_center()
            .justify_center()
            .gap_1()
            .map(|el| match symbol {
                "wait" => el.gap_2().child(spin("wait", 13.)),
                _ => el.child(icon(symbol).size(px(12.))),
            })
            .child(label)
    }
    pub fn symbol(
        &self,
        id: impl Into<ElementId>,
        symbol: &'static str,
        hint: &'static str,
        selected: bool,
        a: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.press(id, selected, a, cx)
            .flex()
            .items_center()
            .justify_center()
            .h(px(24.))
            .child(icon(symbol).size(px(13.)))
            .tooltip(move |w, cx| Tooltip::new(hint).build(w, cx))
    }
    pub fn toggle(
        &self,
        id: impl Into<ElementId>,
        label: &'static str,
        on: bool,
        a: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let id = id.into();
        explain(row().id(id.clone()), &id)
            .flex_none()
            .cursor_pointer()
            .child(
                div()
                    .w(px(28.))
                    .h(px(16.))
                    .p(px(2.))
                    .flex()
                    .when(on, |el| el.justify_end())
                    .rounded_full()
                    .bg(rgb(if on { 0x7b77f0 } else { 0x2c374d }))
                    .child(div().size(px(12.)).rounded_full().bg(rgb(0xffffff))),
            )
            .child(label)
            .on_click(cx.listener(move |this, _, w, cx| this.act(a, w, cx)))
    }
    /// Compact row used by libraries, folders and playlists.
    pub fn entry(
        &self,
        id: impl Into<ElementId>,
        symbol: &'static str,
        tint: u32,
        label: impl Into<SharedString>,
        selected: bool,
        a: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        row()
            .id(id)
            .w_full()
            .h(px(22.))
            .px_2()
            .rounded_sm()
            .flex_none()
            .cursor_pointer()
            .when(selected, |el| el.bg(rgb(BLUE)))
            .hover(|el| el.bg(rgb(if selected { BLUE } else { 0x172136 })))
            .child(icon(symbol).size(px(13.)).text_color(rgb(tint)))
            .child(div().flex_1().min_w_0().truncate().child(label.into()))
            .on_click(cx.listener(move |this, _, w, cx| this.act(a, w, cx)))
    }
    pub fn segment(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        selected: bool,
        a: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.button(id, label, selected, a, cx)
            .flex_1()
            .h(px(24.))
            .min_w(px(62.))
            .py_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.))
            .border_0()
            .when(!selected, |el| el.bg(rgba(0)).text_color(rgb(0xb4c0d6)))
    }
    pub fn segments() -> Div {
        row()
            .gap(px(2.))
            .p(px(2.))
            .w_full()
            .flex_none()
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(EDGE))
            .bg(rgb(0x080d17))
    }
    fn nav(
        &self,
        id: &'static str,
        label: &'static str,
        hint: &'static str,
        selected: bool,
        a: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        row()
            .id(id)
            .relative()
            .gap_2()
            .px_3()
            .h_full()
            .flex_none()
            .cursor_pointer()
            .text_size(px(12.5))
            .text_color(rgb(if selected { 0xffffff } else { 0xd5dbee }))
            .font_weight(FontWeight::MEDIUM)
            .hover(|e| e.bg(rgb(0x141e30)))
            .child(icon(id).size(px(16.)))
            .child(label)
            .when(selected, |el| {
                el.child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left(px(8.))
                        .right(px(8.))
                        .h(px(3.))
                        .rounded_sm()
                        .bg(rgb(ACCENT)),
                )
            })
            .tooltip(move |w, cx| Tooltip::new(hint).build(w, cx))
            .on_click(cx.listener(move |this, _, w, cx| this.act(a, w, cx)))
    }
    pub fn header(&self, cx: &mut Context<Self>) -> Div {
        let plain = !self.provider.open && !self.screens.open && !self.services.open;
        let timing = self.timer.get().is_some();
        row()
            .h(px(42.))
            .px_3()
            .flex_none()
            .bg(rgb(BG))
            .border_b_1()
            .border_color(rgb(EDGE))
            .gap_1()
            .child(logo())
            .child(title("Adora").text_size(px(16.)).ml_1().mr_4())
            .child(separator())
            .child(self.nav(
                "songs",
                "Cantos",
                "F1",
                plain && !matches!(self.page, Page::Bible | Page::Media),
                Action::Page(Page::Home),
                cx,
            ))
            .child(self.nav(
                "media",
                "Multimedia",
                "F2",
                plain && self.page == Page::Media,
                Action::Page(Page::Media),
                cx,
            ))
            .child(self.nav(
                "bible",
                "Biblia",
                "F3",
                plain && self.page == Page::Bible,
                Action::Bible(reader::Command::Search),
                cx,
            ))
            .child(spacer())
            .child(
                row()
                    .id("timer")
                    .h_full()
                    .px_2()
                    .cursor_pointer()
                    .hover(|e| e.bg(rgb(0x141e30)))
                    .child(icon("timer").text_color(rgb(if timing { 0x71deb8 } else { 0xd5dbee })))
                    .child(self.timer_view.clone())
                    .tooltip(move |w, cx| {
                        Tooltip::new(if timing {
                            "Detener el cronómetro del retorno"
                        } else {
                            "Iniciar cronómetro. También se ve en el retorno"
                        })
                        .build(w, cx)
                    })
                    .on_click(cx.listener(move |this, _, w, cx| {
                        let cmd = if timing {
                            screens::Cmd::Timer(0)
                        } else {
                            screens::Cmd::Stopwatch
                        };
                        this.act(Action::Screens(cmd), w, cx)
                    })),
            )
            .child(separator())
            .child(self.nav(
                "gear",
                "",
                "Configuración: logo e inteligencia artificial",
                self.provider.open,
                Action::Provider(provider::Cmd::Panel),
                cx,
            ))
            .child(separator())
            .child(self.nav(
                "screen",
                "Pantallas",
                "Monitores, retorno y OBS",
                self.screens.open,
                Action::Screens(screens::Cmd::Panel),
                cx,
            ))
    }
    pub fn library_tabs(&self, cx: &mut Context<Self>) -> Div {
        let side = self.services.side;
        Self::segments()
            .child(self.segment(
                "tab-library",
                "Biblioteca",
                !side,
                Action::Service(service::Cmd::Side(false)),
                cx,
            ))
            .child(self.segment(
                "tab-service",
                "Servicio",
                side,
                Action::Service(service::Cmd::Side(true)),
                cx,
            ))
    }
    fn monitor_title(&self, cx: &mut Context<Self>) -> Div {
        let view = self.monitor;
        let shown = match view {
            0 => self.output.as_ref(),
            n => self.screens.extras[n - 1].as_ref(),
        };
        let (color, label) = match shown {
            None if view == 0 => (MUTED, "VISTA PREVIA"),
            None => (MUTED, "INACTIVA"),
            Some(p) if p.presented != p.seq => (0xf2b65c, "ENVIANDO"),
            Some(p) if p.scene.black => (0xf2b65c, "NEGRO"),
            Some(p) if p.scene.frozen => (0x7cc7ff, "CONGELADO"),
            Some(_) => (0xff3b3b, "EN VIVO"),
        };
        let mut bar = row()
            .relative()
            .flex_none()
            .child(dot(color).size(px(9.)))
            .child(title(label))
            .child(spacer())
            .child(
                self.press("pick-output", self.menu, Action::Menu, cx)
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(OUTPUTS[view])
                    .child(icon("down").size(px(10.))),
            );
        if self.menu {
            let mut list = col()
                .w(px(196.))
                .p_1()
                .gap_0()
                .rounded_md()
                .bg(rgb(0x131c2e))
                .border_1()
                .border_color(rgb(0x3a4866))
                .shadow_lg()
                .occlude()
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    // The click that follows on the trigger must not open it again.
                    this.menu = false;
                    this.menu_closed = std::time::Instant::now();
                    cx.notify();
                }));
            for (i, name) in OUTPUTS.into_iter().enumerate() {
                list = list.child(self.entry(
                    ("output-view", i),
                    "screen",
                    0xd5dbee,
                    name,
                    view == i,
                    Action::Monitor(i),
                    cx,
                ));
            }
            list = list.child(rule().my_1()).child(self.entry(
                "menu-screens",
                "gear",
                0xd5dbee,
                "Configurar pantallas",
                false,
                Action::Screens(screens::Cmd::Panel),
                cx,
            ));
            if self.output.is_some() {
                list = list.child(self.entry(
                    "menu-close",
                    "close",
                    0xff8b8b,
                    "Cerrar todas las salidas",
                    false,
                    Action::CloseOutput,
                    cx,
                ));
            }
            bar = bar.child(
                deferred(div().absolute().top(px(28.)).right_0().child(list)).with_priority(2),
            );
        }
        bar
    }
    fn song_position(&self) -> Option<(usize, usize)> {
        if self.output.is_some()
            && let Some((id, idx)) = self.live_song
        {
            let i = self.songs.iter().position(|s| s.id == id)?;
            return Some((i, idx));
        }
        self.selected.map(|i| (i, self.idx))
    }
    fn follows_bible(&self) -> bool {
        if self.output.is_some() && (self.live_song.is_some() || self.reader.live_index().is_some())
        {
            self.live_song.is_none()
        } else {
            self.page == Page::Bible
        }
    }
    /// Advance what is projected without leaving the page being prepared.
    pub fn step_live(&mut self, forward: bool, w: &mut Window, cx: &mut Context<Self>) {
        if self.follows_bible() {
            let page = self.page;
            self.act(Action::Bible(reader::Command::Step(forward)), w, cx);
            self.page = page;
            return;
        }
        let Some((i, idx)) = self.song_position() else {
            return;
        };
        let next = idx.saturating_add_signed(if forward { 1 } else { -1 });
        if next == idx || next >= self.songs[i].slides.len() {
            return;
        }
        if self.selected == Some(i) {
            self.idx = next;
            self.section = None;
        }
        if self.output.is_some() {
            self.project_song(i, next, cx);
        }
    }
    /// Arrows, space and clicker keys move through the slides of a song.
    pub fn song_key(&mut self, key: &str, w: &mut Window, cx: &mut Context<Self>) {
        if self.provider.open || self.screens.open || self.services.open || self.topic.open {
            return;
        }
        let rows = match self.page {
            // As many as fit in one line of the grid.
            Page::Home => {
                let wide = self.tiles.get();
                let tile = fit(wide, self.tile_size.read(cx).value().start(), GRID_GAP);
                (((wide + GRID_GAP) / (tile + GRID_GAP)) as isize).max(1)
            }
            Page::Review => 1,
            _ => return,
        };
        let delta = match key {
            "right" | "space" | "pagedown" => 1,
            "left" | "pageup" => -1,
            "down" => rows,
            "up" => -rows,
            _ => return,
        };
        if self.page == Page::Review {
            let next = self.idx.saturating_add_signed(delta);
            if next != self.idx && next < self.slides.len() {
                self.act(Action::Select(next), w, cx);
                self.order_scroll.scroll_to_item(next);
            }
            return;
        }
        let media = self
            .output
            .as_ref()
            .is_some_and(|p| p.scene.photo.is_some());
        let live = self.output.is_some()
            && self.live_song.map(|v| v.0) != self.selected.map(|i| self.songs[i].id);
        if live && !media && (self.live_song.is_some() || self.follows_bible()) {
            // Something else is being projected. Advance that, like the monitor arrows.
            if delta.abs() == 1 {
                self.act(Action::Step(delta > 0), w, cx);
            }
            return;
        }
        let Some(count) = self.selected.map(|i| self.songs[i].slides.len()) else {
            return;
        };
        let next = self.idx.saturating_add_signed(delta);
        if next == self.idx || next >= count || (delta < -1 && self.idx < rows as usize) {
            return;
        }
        if media {
            // Never cut a photo or a video from the keyboard. Only prepare.
            self.idx = next;
            self.section = None;
            cx.notify();
        } else {
            self.section = None;
            self.act(Action::Select(next), w, cx);
        }
        self.grid_scroll.scroll_to_item(next);
    }
    /// How long a change takes, beside the size of what it changes.
    pub fn softness(&self, kind: crate::fade::Kind) -> Stateful<Div> {
        let ms = crate::fade::chosen(kind);
        let hint = match kind {
            crate::fade::Kind::Text => {
                "Cuánto tarda la letra en pasar de una diapositiva a otra. En cero cambia de golpe"
            }
            crate::fade::Kind::Media => {
                "Cuánto tarda en cambiar un fondo, una foto o un video. En cero cambia de golpe"
            }
        };
        row()
            .id(kind.key())
            .flex_none()
            .tooltip(move |w, cx| Tooltip::new(hint).build(w, cx))
            .child(muted("Transición"))
            .child(
                div()
                    .w(px(78.))
                    .pl_2()
                    .child(Slider::new(&self.fades[kind as usize])),
            )
            .child(
                muted(if ms == 0 {
                    "No".into()
                } else {
                    format!("{},{} s", ms / 1000, ms % 1000 / 100)
                })
                .w(px(28.)),
            )
    }
    pub fn logo_live(&self) -> bool {
        self.output
            .as_ref()
            .and_then(|p| p.scene.photo.as_deref())
            .is_some_and(|p| self.gallery.is_logo(p))
    }
    fn live_nav(&self, cx: &mut Context<Self>) -> Div {
        // The logo covers the song for a while, so the arrows of the song stay.
        let logo = self.logo_live();
        let photo = self.output.as_ref().and_then(|p| p.scene.photo.as_ref());
        if let Some(path) = photo.filter(|_| !logo) {
            return if lumina::clips::video(path) {
                self.transport(cx)
            } else {
                let name = self
                    .gallery
                    .items
                    .iter()
                    .find(|v| &v.path == path)
                    .map_or_else(|| "Logo".into(), |v| v.name.clone());
                col().child(div().text_center().truncate().child(name))
            };
        }
        // Before projecting, Multimedia shows a file. The slides belong to a song.
        if self.page == Page::Media && self.output.is_none() {
            let g = &self.gallery;
            let Some(item) = g.selected.and_then(|i| g.items.get(i)) else {
                return div()
                    .flex_none()
                    .h(px(24.))
                    .line_height(px(24.))
                    .text_size(px(13.))
                    .text_center()
                    .child("Logo");
            };
            let video = lumina::clips::video(&item.path);
            let t = &self.trailer;
            let playing = (t.on || t.asked) && !t.held;
            return row()
                .flex_none()
                .when(video, |el| {
                    el.child(self.symbol(
                        "hold-preview",
                        if playing { "pause" } else { "play" },
                        if playing {
                            "Pausar la vista previa"
                        } else {
                            "Ver el video aquí, sin proyectarlo"
                        },
                        false,
                        Action::HoldPreview,
                        cx,
                    ))
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.))
                        .text_center()
                        .truncate()
                        .child(item.name.clone()),
                )
                .when(video, |el| {
                    el.child(muted(lumina::clips::clock(g.length(item))))
                })
                .child(self.symbol(
                    "let-go",
                    "close",
                    "Quitar la selección",
                    false,
                    Action::Gallery(gallery::Command::Unselect),
                    cx,
                ));
        }
        if (logo || self.output.is_none())
            && !self.follows_bible()
            && self.song_position().is_none()
        {
            return div()
                .flex_none()
                // As tall as the arrows of a song: the buttons below never move.
                .h(px(24.))
                .line_height(px(24.))
                .text_size(px(13.))
                .text_center()
                .child("Logo");
        }
        let label = if self.follows_bible() {
            self.reader.position()
        } else {
            self.song_position()
                .map(|(i, idx)| format!("{} / {}", idx + 1, self.songs[i].slides.len()))
                .unwrap_or_else(|| "Sin canto".into())
        };
        let arrow = |id, name, hint, forward, cx: &mut Context<Self>| {
            self.symbol(id, name, hint, false, Action::Step(forward), cx)
                .w(px(34.))
        };
        row()
            .flex_none()
            .justify_center()
            .gap_4()
            .child(arrow("prev", "left", "Anterior", false, cx))
            .child(
                div()
                    .min_w(px(64.))
                    .text_size(px(13.))
                    .text_center()
                    .child(label),
            )
            .child(arrow("next", "right", "Siguiente", true, cx))
    }
    /// The same operator monitor on every page. `idle` is shown before projecting.
    pub fn live_panel(&self, idle: Div, open: Action, cx: &mut Context<Self>) -> Div {
        let scene = self.output.as_ref().map(|p| &p.scene);
        let on = |f: fn(&Scene) -> bool| scene.is_some_and(f);
        let playing = on(|s| s.photo.as_deref().is_some_and(lumina::clips::video));
        let picture = match self.monitor {
            0 if self.live_image.is_some() => self.live_picture(),
            0 if on(|s| s.black) => div().size_full().bg(rgb(0)),
            0 => idle,
            n => self.screens.picture(n - 1),
        };
        let probe = self
            .preview_probe
            .clone()
            .filter(|_| playing && self.live_image.is_some());
        let mut panel = card()
            .size_full()
            .border_0()
            .bg(rgb(BG))
            .rounded_none()
            .child(self.monitor_title(cx))
            // Only the controls scroll. The monitor never shrinks or gets clipped.
            .child(
                div()
                    .relative()
                    .w_full()
                    // The shape of the screen at any width of the panel, so nothing is cut.
                    .min_h(px(143.))
                    .map(|mut el| {
                        el.style().aspect_ratio = Some(16. / 9.);
                        el
                    })
                    .flex_none()
                    .overflow_hidden()
                    .rounded_md()
                    .bg(rgb(0))
                    .child(picture)
                    .when_some(probe, |el, probe| {
                        el.child(
                            canvas(
                                move |bounds, window, _| {
                                    let visible = window.content_mask().bounds.intersect(&bounds);
                                    assert_eq!(bounds, visible, "El monitor está recortado");
                                    assert!(
                                        bounds.size.width >= px(255.)
                                            && bounds.size.height >= px(143.),
                                        "Monitor comprimido: {bounds:?}"
                                    );
                                    probe.set(probe.get() + 1);
                                },
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .inset_0()
                            .size_full(),
                        )
                    }),
            );
        let mut controls = col()
            .id("live-controls")
            .flex_1()
            .overflow_y_scroll()
            .gap_2()
            .child(self.live_nav(cx));
        // Only where it changes something: a video chosen and not projected yet.
        // A file of Multimedia has its own play button.
        let own = self.own_preview();
        let moving = self.trailer_source().filter(|_| !own).map(|_| {
            self.toggle(
                "moving-preview",
                "Video en movimiento",
                self.trailer.on,
                Action::Moving,
                cx,
            )
            .px_2()
        });
        // In live it goes below, so that Black and Freeze never change place.
        let (before, after) = if scene.is_none() {
            (moving, None)
        } else {
            (None, moving)
        };
        controls = controls.children(before);
        if scene.is_none() {
            // Says what will happen and on which monitor before it happens.
            let absent = self
                .screens
                .absent()
                .map(|d| format!("{} no está conectado", d.title()));
            controls = controls
                .child(
                    self.tool("project", "screen", "Proyectar", true, open, cx)
                        .w_full()
                        .h(px(38.))
                        .flex_none()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD),
                )
                .child(
                    self.press(
                        "destination",
                        false,
                        Action::Screens(screens::Cmd::Panel),
                        cx,
                    )
                    .w_full()
                    .h(px(30.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .when(absent.is_some(), |el| el.text_color(rgb(0xffdc9c)))
                            .child(absent.unwrap_or_else(|| self.screens.saved.destination())),
                    )
                    .child(muted("Cambiar").flex_none()),
                );
        } else {
            // Each button stays lit while it acts, so an empty screen explains itself.
            let big = |id: &'static str, symbol, label, active, action, cx: &mut Context<Self>| {
                self.press(id, false, action, cx)
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .h(px(36.))
                    .gap(px(6.))
                    .px_1()
                    .text_size(px(12.))
                    .when(active, |el| {
                        el.bg(rgb(0x3d2c0f))
                            .border_color(rgb(0xf2b65c))
                            .text_color(rgb(0xffdc9c))
                    })
                    .child(icon(symbol).size(px(13.)).text_color(rgb(if active {
                        0xffdc9c
                    } else {
                        0xf3f5fb
                    })))
                    .child(label)
            };
            let photo = on(|s| s.photo.is_some());
            let pictures = on(|s| {
                s.layers
                    .iter()
                    .any(|l| !matches!(l.content, lumina::songs::Content::Text(_)))
            });
            let logo = self.logo_live();
            // Always the same buttons in the same place, whatever is projected.
            controls = controls
                .child(
                    row()
                        .flex_none()
                        .gap_2()
                        .child(big(
                            "live-text",
                            "letter",
                            "Ocultar letra",
                            !photo && on(|s| s.hidden),
                            Action::Hide,
                            cx,
                        ))
                        .child(big(
                            "live-background",
                            "scene",
                            "Ocultar fondo",
                            on(|s| {
                                if s.photo.is_some() {
                                    s.no_media
                                } else {
                                    s.no_background
                                }
                            }),
                            Action::LayerEye(if photo { 1 } else { 2 }),
                            cx,
                        )),
                )
                .child(
                    row()
                        .flex_none()
                        .gap_2()
                        .child(big(
                            "live-black",
                            "square",
                            "Pantalla negra",
                            on(|s| s.black),
                            Action::Black,
                            cx,
                        ))
                        .child(big(
                            "live-freeze",
                            "snow",
                            "Congelar",
                            on(|s| s.frozen),
                            Action::Freeze,
                            cx,
                        )),
                )
                .child(row().flex_none().gap_2().child(big(
                    "live-logo",
                    "media",
                    "Mostrar logo",
                    logo,
                    Action::Gallery(if logo {
                        gallery::Command::HideLogo
                    } else {
                        gallery::Command::ShowLogo
                    }),
                    cx,
                )))
                // Only for slides with pictures of their own.
                .children((!photo && (pictures || on(|s| s.no_media))).then(|| {
                    row().flex_none().child(big(
                        "live-media",
                        "media",
                        "Ocultar imágenes",
                        on(|s| s.no_media),
                        Action::LayerEye(1),
                        cx,
                    ))
                }));
        }
        // Framing of the photo or video that this panel is showing.
        let framed = match scene {
            Some(s) => s
                .photo
                .as_ref()
                .filter(|_| !self.logo_live())
                .and_then(|p| self.gallery.items.iter().position(|v| &v.path == p)),
            None => self.gallery.selected.filter(|_| self.page == Page::Media),
        };
        if let Some(i) = framed {
            use crate::projector::Framing;
            let path = &self.gallery.items[i].path;
            let logo = self.gallery.is_logo(path);
            let own = self.gallery.own(path).filter(|_| !logo);
            let now = if logo {
                self.gallery.frame(Some(path))
            } else {
                self.gallery.usual_frame(path)
            };
            let mut choice = Self::segments().flex_none();
            for (id, frame) in [
                ("frame-whole", Framing::Whole),
                ("frame-fill", Framing::Fill),
                ("frame-stretch", Framing::Stretch),
            ] {
                choice = choice.child(self.segment(
                    id,
                    frame.name(),
                    now == frame,
                    Action::Gallery(gallery::Command::Frame(i, frame)),
                    cx,
                ));
            }
            controls = controls.child(
                row()
                    .flex_none()
                    .gap_2()
                    .child(muted("Encuadre").flex_none())
                    .child(choice.flex_1()),
            );
            // Otherwise the buttons above would seem broken.
            controls = controls.children(own.map(|frame| {
                row()
                    .id("own-frame")
                    .flex_none()
                    .cursor_pointer()
                    .text_size(px(11.5))
                    .child(
                        muted(format!("Este video usa el suyo: {}", frame.name()))
                            .flex_1()
                            .min_w_0()
                            .truncate(),
                    )
                    .child(div().flex_none().text_color(rgb(ACCENT)).child("Cambiar"))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.act(Action::Gallery(gallery::Command::Trim(i)), w, cx)
                    }))
            }));
        }
        let mut levels = col()
            .flex_none()
            .gap_0()
            .px_2()
            .py(px(2.))
            .rounded_md()
            .border_1()
            .border_color(rgb(EDGE));
        levels = levels.child(
            row()
                .h(px(28.))
                .child(
                    div()
                        .id("mute")
                        .cursor_pointer()
                        .child(icon(if self.queue.muted { "mute" } else { "volume" }))
                        .tooltip(|w, cx| Tooltip::new("Silenciar los videos").build(w, cx))
                        .on_click(cx.listener(|this, _, w, cx| {
                            this.act(Action::Queue(queue::Cmd::Mute), w, cx)
                        })),
                )
                .child(div().flex_1().child(Slider::new(&self.queue.volume)))
                .child(muted(format!("{}%", self.queue.gain(cx)))),
        );
        controls = controls.child(levels);
        controls = controls.children(after);
        panel = panel.child(controls);
        // Fixed at the foot: always whole, and apart from the rest.
        if scene.is_some() {
            panel = panel.child(
                self.press("stop-output", false, Action::CloseOutput, cx)
                    .w_full()
                    .h(px(32.))
                    .flex_none()
                    .mt_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .bg(rgb(BG))
                    .border_color(rgb(0x5a2630))
                    .text_color(rgb(0xf0a3a3))
                    .child(icon("close").size(px(11.)).text_color(rgb(0xf0a3a3)))
                    .child("Dejar de proyectar"),
            );
        }
        panel
    }
    pub fn status_bar(&self, cx: &mut Context<Self>) -> Div {
        let confirmed = |o: &Option<Projector>| {
            o.as_ref()
                .is_some_and(|p| p.seq > 0 && p.presented == p.seq)
        };
        let waiting = self.screens.waiting();
        let mut bar = row()
            .h(px(25.))
            .px_3()
            .flex_none()
            .gap_1()
            .border_t_1()
            .border_color(rgb(EDGE))
            .bg(rgb(BG))
            .text_size(px(10.5));
        for (i, (label, active, lost, hint)) in [
            (
                "Congregación",
                confirmed(&self.output),
                waiting[0],
                "Salida principal",
            ),
            (
                "Retorno",
                confirmed(&self.screens.extras[0]),
                waiting[1],
                "Monitor de músicos",
            ),
            (
                "OBS Full Screen",
                confirmed(&self.output),
                waiting[0],
                "Verde indica que la ventana está lista para capturar. Adora no detecta si OBS la usa",
            ),
            (
                "OBS Lower Thirds",
                confirmed(&self.screens.extras[1]),
                false,
                "Verde indica que la ventana está lista para capturar. Adora no detecta si OBS la usa",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            bar = bar.when(i > 0, |el| el.child(separator().h(px(12.)))).child(
                row()
                    .id(("output-state", i))
                    .gap_2()
                    .flex_none()
                    .cursor_pointer()
                    .child(dot(if lost {
                        0xf2b65c
                    } else if active {
                        0x20dd63
                    } else {
                        0x3a465a
                    }))
                    .child(label)
                    .tooltip(move |w, cx| Tooltip::new(hint).build(w, cx))
                    .on_click(cx.listener(|this, _, w, cx| {
                        if !this.screens.open {
                            this.act(Action::Screens(screens::Cmd::Panel), w, cx)
                        }
                    })),
            );
        }
        bar.child(spacer())
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(rgb(0xffce83))
                    .child(self.notice.clone()),
            )
            .child(div().ml_3().flex_none().child(self.clock_view.clone()))
    }
}
#[cfg(test)]
mod tests {
    use super::fit;
    #[test]
    fn cards_fill_rows_without_overflow() {
        for width in [0., 90., 408., 678., 1500.] {
            for wanted in [75., 160., 300.] {
                let card = fit(width, wanted, 6.);
                assert!(card >= 60.);
                if width >= wanted {
                    let n = ((width + 6.) / (card + 6.)).floor();
                    assert!(card >= wanted && n * card + (n - 1.) * 6. <= width);
                }
            }
        }
        assert_eq!(((678. + 6.) / (fit(678., 160., 6.) + 6.)) as i32, 4);
    }
}

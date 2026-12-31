//! Songs of the library that speak about the topic of a sermon.
use super::*;
use crate::interface::{level, level_field, loading};
use gpui_component::input::InputEvent;
use lumina::theme::{self, Match};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy)]
pub enum Cmd {
    Window,
    Find,
    Example(usize),
    Open(i64),
    Add(i64),
}
const EXAMPLES: [&str; 8] = [
    "Pasión por Cristo",
    "Gratitud",
    "La cruz y el perdón",
    "Esperanza en la prueba",
    "Fidelidad de Dios",
    "Espíritu Santo",
    "Santidad y entrega",
    "Santa Cena",
];
pub struct Topic {
    pub open: bool,
    query: Entity<InputState>,
    /// Topic of the results that are shown.
    asked: String,
    found: Vec<Match>,
    /// The results come from matching words and not from the AI.
    words: bool,
    error: String,
    /// Set to stop the search in progress.
    stop: Option<Arc<AtomicBool>>,
}
impl Topic {
    pub fn forget(&mut self, id: i64) {
        self.found.retain(|m| m.id != id);
    }
    pub fn new(w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let query = input("¿De qué trata la prédica?", 1, w, cx);
        cx.observe(&query, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(&query, w, |this, _, e: &InputEvent, w, cx| {
            if matches!(e, InputEvent::PressEnter { .. }) {
                this.act(Action::Topic(Cmd::Find), w, cx)
            }
        })
        .detach();
        Self {
            open: false,
            query,
            asked: String::new(),
            found: vec![],
            words: false,
            error: String::new(),
            stop: None,
        }
    }
    fn cancel(&mut self) {
        if let Some(stop) = self.stop.take() {
            stop.store(true, Ordering::Relaxed);
        }
    }
}
impl Workspace {
    pub fn topic_action(&mut self, cmd: Cmd, w: &mut Window, cx: &mut Context<Self>) {
        match cmd {
            Cmd::Window => {
                let t = &mut self.topic;
                t.open = !t.open;
                if t.open {
                    t.query.update(cx, |v, cx| v.focus(w, cx));
                } else {
                    t.cancel();
                    w.blur();
                }
            }
            Cmd::Example(i) => {
                self.topic
                    .query
                    .update(cx, |v, cx| v.set_value(EXAMPLES[i], w, cx));
                self.find_topic(cx);
            }
            Cmd::Find => {
                if self.topic.stop.is_some() {
                    self.topic.cancel();
                } else {
                    self.find_topic(cx)
                }
            }
            Cmd::Open(id) => {
                if let Some(i) = self.songs.iter().position(|s| s.id == id) {
                    self.topic.open = false;
                    self.topic.cancel();
                    self.act(Action::Open(i), w, cx);
                }
            }
            Cmd::Add(id) => self.act(Action::Service(service::Cmd::Song(id)), w, cx),
        }
    }
    fn find_topic(&mut self, cx: &mut Context<Self>) {
        let topic = self.topic.query.read(cx).value().trim().to_string();
        self.topic.cancel();
        self.topic.error.clear();
        if topic.chars().count() < 3 {
            self.topic.error = "Escribe el tema de la prédica.".into();
            return;
        }
        // Until the AI is ready, similar words are better than an error.
        let engine = match self.provider.preferred {
            engine if self.ai_missing(engine).is_some() => Engine::Offline,
            engine => engine,
        };
        let songs: Vec<_> = self.songs.iter().map(theme::Lyric::new).collect();
        self.topic.asked = topic.clone();
        self.topic.found.clear();
        let access = (engine == Engine::Cloud)
            .then(|| self.provider.active.clone())
            .flatten()
            .map(|p| crate::provider::access(p, cx));
        let model = self.studio.model.clone();
        let stop = Arc::new(AtomicBool::new(false));
        self.topic.stop = Some(stop.clone());
        cx.spawn(async move |this, cx| {
            let credential = match access {
                Some(task) => task.await.map(Some),
                None => Ok(None),
            };
            let halt = stop.clone();
            // Reading a large library never holds the window.
            let (found, result) = cx
                .background_executor()
                .spawn(async move {
                    let found = theme::by_words(&topic, &songs);
                    let result = match engine {
                        Engine::Offline => None,
                        _ if songs.is_empty() => None,
                        _ => Some(credential.and_then(|key| {
                            theme::recommend(engine, &topic, &songs, model, key, &halt)
                        })),
                    };
                    (found, result)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                // Another search, or the window was closed.
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                let t = &mut this.topic;
                t.stop = None;
                // What matched by words stays if the AI fails, so there is always something.
                (t.found, t.words) = (found, true);
                match result {
                    Some(Ok(found)) => (t.found, t.words) = (found, false),
                    Some(Err(e)) => t.error = e,
                    None => {}
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub fn topic_window(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let t = &self.topic;
        if !t.open || self.page != Page::Home {
            return None;
        }
        let engine = self.provider.preferred;
        let busy = t.stop.is_some();
        let mut list = col()
            .id("topic-results")
            .flex_1()
            .min_h_0()
            .gap(px(6.))
            .overflow_y_scroll();
        if t.asked.is_empty() {
            let mut chips = row().flex_wrap().gap_2();
            for (i, name) in EXAMPLES.iter().enumerate() {
                chips = chips.child(
                    self.press(
                        ("topic-example", i),
                        false,
                        Action::Topic(Cmd::Example(i)),
                        cx,
                    )
                    .px_3()
                    .py(px(6.))
                    .rounded_full()
                    .text_size(px(12.5))
                    .child(*name),
                );
            }
            list = list.child(eyebrow("TEMAS FRECUENTES")).child(chips);
        } else if busy {
            list = list.child(loading(
                "topic-wait",
                format!(
                    "Buscando entre {} cantos los que hablan de «{}»…",
                    self.songs.len(),
                    t.asked
                ),
            ));
        } else {
            let heading = match (t.found.len(), t.words) {
                (0, _) => format!("Ningún canto de tu biblioteca habla de «{}».", t.asked),
                (n, true) => format!("{n} con palabras parecidas a «{}»", t.asked),
                (1, false) => format!("1 canto para «{}»", t.asked),
                (n, false) => format!("{n} cantos para «{}»", t.asked),
            };
            list = list.child(muted(heading).text_size(px(13.)).whitespace_normal());
            for (n, m) in t.found.iter().enumerate() {
                let Some(song) = self.songs.iter().find(|s| s.id == m.id) else {
                    continue;
                };
                let id = m.id;
                let there = self.in_service(id);
                list = list.child(
                    row()
                        .id(("topic-song", n))
                        .flex_none()
                        .gap_3()
                        .px_3()
                        .py(px(9.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(rgb(EDGE))
                        .cursor_pointer()
                        .hover(|el| el.bg(rgb(0x141d30)))
                        .child(
                            col()
                                .flex_1()
                                .min_w_0()
                                .gap(px(2.))
                                .child(
                                    row()
                                        .child(
                                            title(song.title.clone())
                                                .text_size(px(14.))
                                                .min_w_0()
                                                .truncate(),
                                        )
                                        .child(muted(song.artist.clone()).min_w_0().truncate())
                                        .when(m.fit == 3 && !t.words, |el| {
                                            el.child(
                                                div()
                                                    .flex_none()
                                                    .px_2()
                                                    .rounded_full()
                                                    .bg(rgb(0x123524))
                                                    .text_size(px(11.))
                                                    .text_color(rgb(0x7ee2a8))
                                                    .child("Muy afín"),
                                            )
                                        }),
                                )
                                .child(
                                    muted(m.reason.clone())
                                        .text_size(px(12.5))
                                        .line_height(px(17.))
                                        .whitespace_normal(),
                                ),
                        )
                        // The button must not open the song too.
                        .child(
                            div()
                                .id(("topic-add-box", n))
                                .flex_none()
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .child(level(
                                    self.tool(
                                        ("topic-add", n),
                                        if there { "check" } else { "plus" },
                                        if there {
                                            "En el servicio"
                                        } else {
                                            "Al servicio"
                                        },
                                        false,
                                        Action::Topic(Cmd::Add(id)),
                                        cx,
                                    )
                                    .when(there, |el| el.text_color(rgb(0x7ee2a8))),
                                )),
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.act(Action::Topic(Cmd::Open(id)), w, cx)
                        })),
                );
            }
        }
        let close = Action::Topic(Cmd::Window);
        let missing = self.ai_missing(engine).is_some();
        let foot = match engine {
            _ if missing => "La búsqueda se hace en este equipo. No sale nada.".to_owned(),
            Engine::Offline => String::new(),
            Engine::Local => "La IA lee tus letras en este equipo. No sale nada.".to_owned(),
            Engine::Cloud => format!(
                "Este equipo repasa toda la biblioteca. A {} solo se envían el tema y un extracto de {} cantos como máximo.",
                self.provider.place(),
                self.songs.len().min(theme::reading(engine))
            ),
        };
        let panel = col()
            .id("topic-panel")
            .occlude()
            .w(px(660.))
            .max_w_full()
            .h(px(560.))
            .max_h_full()
            .p(px(20.))
            .gap_4()
            .rounded_lg()
            .border_1()
            .border_color(rgb(EDGE))
            .bg(rgb(PANEL))
            .shadow_lg()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                row()
                    .flex_none()
                    .items_start()
                    .child(
                        col()
                            .flex_1()
                            .gap(px(2.))
                            .child(
                                title("Cantos para la prédica")
                                    .text_size(px(18.))
                                    .line_height(px(24.)),
                            )
                            .child(
                                muted("Busca en tu biblioteca los que hablan del mismo tema.")
                                    .text_size(px(12.5)),
                            ),
                    )
                    .child(
                        self.symbol("topic-close", "close", "Cerrar", false, close, cx)
                            .h(px(30.)),
                    ),
            )
            .child(
                row()
                    .flex_none()
                    .child(div().flex_1().child(level_field(&t.query).cleanable(true)))
                    .child(level(self.button(
                        "topic-find",
                        if busy { "Cancelar" } else { "Buscar" },
                        !busy,
                        Action::Topic(Cmd::Find),
                        cx,
                    ))),
            )
            .children(self.ai_invite(
                "topic-ai",
                engine,
                "Mientras tanto se buscan palabras parecidas. Con IA también entiende el mensaje de cada canto.",
                cx,
            ))
            .when(!t.error.is_empty(), |el| {
                el.child(
                    div()
                        .flex_none()
                        .whitespace_normal()
                        .text_color(rgb(0xffce83))
                        .child(t.error.clone()),
                )
            })
            .child(list)
            .child(
                row()
                    .flex_none()
                    .gap_3()
                    .child(muted(foot).flex_1().min_w_0().whitespace_normal()),
            );
        Some(
            div()
                .id("topic-back-drop")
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
}

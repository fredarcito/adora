//! Deleting from the library: it is asked first, and nothing keeps pointing at it.
use super::*;
use crate::projector::Scene;
use crate::service::Entry;
use crate::studio::Draft;
use gpui_component::menu::{PopupMenu, PopupMenuItem};

#[derive(Clone, Copy)]
pub enum Cmd {
    Ask(usize),
    AskFile(usize),
    Keep,
    Confirm,
}
/// Kept by identity: positions change while the question is on screen.
#[derive(Clone)]
pub enum Target {
    Song(i64),
    File { hash: String, folder: String },
}
const LIVE_FILE: &str = "Se está proyectando. Muestra otra cosa antes de eliminarlo.";
/// «1 lista, 2 servicios y 1 canto».
fn joined(parts: Vec<String>) -> String {
    match parts.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} y {last}", rest.join(", ")),
    }
}
fn counted(n: usize, one: &str, many: &str) -> Option<String> {
    (n > 0).then(|| format!("{n} {}", if n == 1 { one } else { many }))
}
/// Where the selection stays when an element of the list goes away.
fn shifted(selected: Option<usize>, gone: usize) -> Option<usize> {
    match selected {
        Some(i) if i == gone => None,
        Some(i) if i > gone => Some(i - 1),
        other => other,
    }
}
impl Workspace {
    pub fn remove_action(&mut self, cmd: Cmd, cx: &mut Context<Self>) {
        cx.notify();
        match cmd {
            Cmd::Ask(i) => {
                let Some(song) = self.songs.get(i) else {
                    return;
                };
                if self.on_screen(song.id) {
                    self.notice =
                        "Este canto se está proyectando. Muestra otro antes de eliminarlo.".into();
                    return;
                }
                self.removing = Some(Target::Song(song.id));
            }
            Cmd::AskFile(i) => {
                let Some(item) = self.gallery.items.get(i).cloned() else {
                    return;
                };
                if self.file_on_screen(&item) {
                    self.notice = LIVE_FILE.into();
                    return;
                }
                self.removing = Some(Target::File {
                    hash: item.hash,
                    folder: item.folder,
                });
            }
            Cmd::Keep => self.removing = None,
            Cmd::Confirm => match self.removing.take() {
                Some(Target::Song(id)) => self.remove_song(id),
                Some(Target::File { hash, folder }) => self.remove_file(&hash, &folder, cx),
                None => {}
            },
        }
    }
    fn on_screen(&self, id: i64) -> bool {
        self.live_song.is_some_and(|v| v.0 == id)
            && self
                .output
                .as_ref()
                .is_some_and(|p| p.scene.photo.is_none() && !p.scene.text.is_empty())
    }
    /// Also what waits behind a frozen screen.
    fn file_on_screen(&self, item: &lumina::media::Item) -> bool {
        use lumina::songs::Content;
        let uses = |s: &Scene| {
            s.photo.as_ref() == Some(&item.path)
                || s.background.as_ref() == Some(&item.path)
                || s.layers
                    .iter()
                    .any(|l| matches!(&l.content, Content::Image(h) if *h == item.hash))
        };
        self.output.as_ref().is_some_and(|p| uses(&p.scene)) || self.held.as_ref().is_some_and(uses)
    }
    fn remove_file(&mut self, hash: &str, folder: &str, cx: &mut Context<Self>) {
        let mut items = self.gallery.items.iter();
        let Some(i) = items.position(|v| v.hash == hash && v.folder == folder) else {
            return;
        };
        let item = self.gallery.items[i].clone();
        if self.file_on_screen(&item) {
            self.notice = LIVE_FILE.into();
            return;
        }
        if let Err(e) = self.queue.store.remove(hash, folder) {
            self.notice = e;
            return;
        }
        self.notice = format!("Se eliminó «{}».", item.name);
        self.forget_file(i, cx);
    }
    /// What else changes when this file goes away.
    fn file_effect(&self, item: &lumina::media::Item) -> String {
        use lumina::songs::Content;
        let hash = &item.hash;
        let copies = self.gallery.items.iter().filter(|v| &v.hash == hash);
        if copies.count() > 1 {
            return "Está en más de una carpeta: solo se quitará de esta.".into();
        }
        let shows = |s: &&Song| {
            let mut layers = s.slides.iter().flat_map(|v| &v.layers);
            layers.any(|l| matches!(&l.content, Content::Image(h) if h == hash))
        };
        let places = [
            counted(
                self.lists_with(hash),
                "lista de reproducción",
                "listas de reproducción",
            ),
            counted(
                self.services_with(&Entry::Media(hash.clone())),
                "servicio",
                "servicios",
            ),
            counted(
                self.songs.iter().filter(shows).count(),
                "canto o presentación",
                "cantos o presentaciones",
            ),
        ];
        let places = joined(places.into_iter().flatten().collect());
        let mut text = String::new();
        if self.gallery.logo_index().is_some() && self.gallery.is_logo(&item.path) {
            text += "Es el logo de tu iglesia: volverá el de Adora. ";
        }
        if self.is_background(&item.path) {
            text += "Es el fondo actual. ";
        }
        if !places.is_empty() {
            text += &format!("También desaparecerá de {places}. ");
        }
        text + "Tu archivo original no se borra, solo la copia de Adora."
    }
    fn remove_song(&mut self, id: i64) {
        let Some(i) = self.songs.iter().position(|s| s.id == id) else {
            return;
        };
        if self.on_screen(id) {
            self.notice =
                "Este canto se está proyectando. Muestra otro antes de eliminarlo.".into();
            return;
        }
        if let Err(e) = self.db.remove_song(id) {
            self.notice = e;
            return;
        }
        let song = self.songs.remove(i);
        self.notice = format!("Se eliminó «{}».", song.title);
        // The database may give the same number to another song later.
        self.forget_entry(&Entry::Song(id));
        self.topic.forget(id);
        if self.live_song.is_some_and(|v| v.0 == id) {
            self.live_song = None;
        }
        if self.editing == id {
            self.editing = 0;
        }
        // A draft of this song can still be recovered, as a new one.
        if let Ok(Some(Some(mut draft))) = self.db.setting::<Option<Draft>>("draft")
            && draft.id == id
        {
            draft.id = 0;
            if let Err(e) = self.db.store("draft", &Some(draft)) {
                self.notice = e;
            }
        }
        if self.selected == Some(i) {
            self.section = None;
            self.idx = 0;
        }
        self.selected = shifted(self.selected, i);
        let folder = &mut self.studio.in_folder;
        if folder
            .as_ref()
            .is_some_and(|f| !self.songs.iter().any(|s| &s.info.folder == f))
        {
            *folder = None;
        }
    }
    /// Right click on a song or a presentation.
    pub fn song_menu(
        &self,
        i: usize,
        cx: &mut Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static + use<>
    {
        let song = &self.songs[i];
        let (name, favorite) = (SharedString::from(song.title.clone()), song.info.favorite);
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
            let open = Action::Studio(studio::Cmd::UseSong(i));
            menu.min_w(px(200.))
                .max_w(px(320.))
                .label(name.clone())
                .item(item("Editar", vec![open, Action::Edit]))
                .item(item(
                    if favorite {
                        "Quitar de favoritos"
                    } else {
                        "Añadir a favoritos"
                    },
                    vec![Action::Studio(studio::Cmd::Favorite(i))],
                ))
                .item(item(
                    "Añadir al servicio",
                    vec![open, Action::Service(service::Cmd::Add)],
                ))
                .separator()
                .item(item("Eliminar…", vec![Action::Remove(Cmd::Ask(i))]))
        }
    }
    pub fn remove_dialog(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let (name, effect) = match self.removing.as_ref()? {
            Target::Song(id) => {
                let song = self.songs.iter().find(|s| s.id == *id)?;
                let services = self.services_with(&Entry::Song(*id));
                let effect = match counted(services, "servicio", "servicios") {
                    Some(n) => format!("También se quitará de {n}. No se puede deshacer."),
                    None => "No se puede deshacer.".into(),
                };
                (&song.title, effect)
            }
            Target::File { hash, folder } => {
                let mut items = self.gallery.items.iter();
                let item = items.find(|v| &v.hash == hash && &v.folder == folder)?;
                (&item.name, self.file_effect(item))
            }
        };
        let panel = col()
            .id("remove-panel")
            .w(px(400.))
            .p(px(24.))
            .gap(px(10.))
            .rounded_xl()
            .border_1()
            .border_color(rgb(0x3a465e))
            .bg(rgb(PANEL))
            .shadow_lg()
            .child(
                title(format!("¿Eliminar «{name}»?"))
                    .text_size(px(17.))
                    .line_height(px(23.))
                    .whitespace_normal(),
            )
            .child(muted(effect).text_size(px(13.)).whitespace_normal())
            .child(
                row()
                    .pt(px(12.))
                    .gap(px(8.))
                    .child(div().flex_1())
                    .child(
                        self.button(
                            "remove-no",
                            "Cancelar",
                            false,
                            Action::Remove(Cmd::Keep),
                            cx,
                        )
                        .px(px(16.))
                        .py(px(8.)),
                    )
                    .child(
                        self.button(
                            "remove-yes",
                            "Eliminar",
                            false,
                            Action::Remove(Cmd::Confirm),
                            cx,
                        )
                        .px(px(16.))
                        .py(px(8.))
                        .bg(rgb(0xb3364a))
                        .border_color(rgb(0xb3364a)),
                    ),
            );
        Some(
            div()
                .id("remove-back-drop")
                .absolute()
                .inset_0()
                .size_full()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x02040bb8))
                .child(panel),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::{joined, shifted};
    #[test]
    fn places_read_as_a_sentence() {
        let parts = |v: &[&str]| joined(v.iter().map(|s| s.to_string()).collect());
        assert_eq!(parts(&[]), "");
        assert_eq!(parts(&["1 lista"]), "1 lista");
        assert_eq!(
            parts(&["1 lista", "2 servicios", "1 canto"]),
            "1 lista, 2 servicios y 1 canto"
        );
    }
    #[test]
    fn the_selection_follows_its_song() {
        assert_eq!(shifted(Some(3), 3), None);
        assert_eq!(shifted(Some(3), 1), Some(2));
        assert_eq!(shifted(Some(3), 5), Some(3));
        assert_eq!(shifted(None, 0), None);
    }
}

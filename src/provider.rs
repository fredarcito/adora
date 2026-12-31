use super::*;
use crate::controls::Face;
use crate::interface::{level, level_field};
use lumina::cloud::{self, Access, Profile};
use std::collections::BTreeMap;
use zeroize::Zeroizing;
#[derive(Clone, Copy)]
pub enum Cmd {
    Panel,
    /// Settings of one engine. Opens the panel when needed.
    Tab(Engine),
    Preset(usize),
    GetKey,
    GetOllama,
    CopyPull,
    /// Write a model by hand or see every one of the service.
    More,
    Use,
    Bind,
    Change,
    List,
    Pick(usize),
    /// One of the three models of Claude.
    Name(usize),
    Save,
    Delete,
}
/// Name, base URL and page to get a key. Any other compatible service can be typed.
const SERVICES: [(&str, &str, &str); 5] = [
    (
        "Claude",
        cloud::CLAUDE_BASE,
        "https://platform.claude.com/settings/keys",
    ),
    (
        "OpenAI",
        cloud::DEFAULT_BASE,
        "https://platform.openai.com/api-keys",
    ),
    ("Grok", "https://api.x.ai/v1", "https://console.x.ai"),
    (
        "OpenRouter",
        "https://openrouter.ai/api/v1",
        "https://openrouter.ai/keys",
    ),
    (
        "Groq",
        "https://api.groq.com/openai/v1",
        "https://console.groq.com/keys",
    ),
];
const READY: &str = "Listo. Los cantos nuevos se prepararán así.";
const PULL: &str = "ollama pull llama3.2";
/// «claude-haiku-5-5» is «Haiku 5.5» for a person. Other names stay as they are.
fn friendly(model: &str) -> String {
    let Some(rest) = model.strip_prefix("claude-") else {
        return model.into();
    };
    let (words, numbers): (Vec<_>, Vec<_>) = rest
        .split('-')
        .filter(|v| v.len() < 8)
        .partition(|v| v.starts_with(char::is_alphabetic));
    let Some((first, tail)) = words.first().and_then(|w| w.split_at_checked(1)) else {
        return model.into();
    };
    format!("{}{tail} {}", first.to_uppercase(), numbers.join("."))
        .trim()
        .into()
}
fn service(base: &str) -> Option<&'static str> {
    SERVICES.iter().find(|v| v.1 == base).map(|v| v.0)
}
fn name(engine: Engine) -> &'static str {
    match engine {
        Engine::Offline => "offline",
        Engine::Local => "local",
        Engine::Cloud => "cloud",
    }
}
pub struct Provider {
    /// Engine used by every new song.
    pub preferred: Engine,
    tab: Engine,
    pub open: bool,
    pub active: Option<Profile>,
    busy: bool,
    listing: bool,
    request: u64,
    base: Entity<InputState>,
    bound: Option<String>,
    key: Entity<InputState>,
    model: Entity<InputState>,
    filter: Entity<InputState>,
    models: Vec<String>,
    /// The last list that each service gave, by its address.
    lists: BTreeMap<String, Vec<String>>,
    confirm: bool,
    more: bool,
}
fn key_input(saved: bool, w: &mut Window, cx: &mut App) -> Entity<InputState> {
    cx.new(|cx| {
        InputState::new(w, cx).masked(true).placeholder(if saved {
            "Guardada en este equipo. Pega otra solo para cambiarla"
        } else {
            "Pega aquí tu clave (API key)"
        })
    })
}
impl Provider {
    pub fn new(db: &Library, w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let active = db
            .setting::<Option<Profile>>("cloud-profile")
            .ok()
            .flatten()
            .flatten();
        let filter = input("Filtrar modelos", 1, w, cx);
        cx.observe(&filter, |_, _, cx| cx.notify()).detach();
        let preferred = match db.setting::<String>("engine").ok().flatten().as_deref() {
            Some("local") => Engine::Local,
            Some("cloud") if active.is_some() => Engine::Cloud,
            _ => Engine::Offline,
        };
        Self {
            preferred,
            tab: preferred,
            open: false,
            active,
            busy: false,
            listing: false,
            request: 0,
            base: input("URL base HTTPS del proveedor", 1, w, cx),
            bound: None,
            key: key_input(false, w, cx),
            model: input("Conecta y elige uno de la lista", 1, w, cx),
            filter,
            models: vec![],
            lists: db
                .setting("cloud-models")
                .ok()
                .flatten()
                .unwrap_or_default(),
            confirm: false,
            more: false,
        }
    }
    /// Haiku, Sonnet and Opus, the newest that Claude has announced.
    fn claude(&self) -> [String; 3] {
        cloud::newest(self.known(cloud::CLAUDE_BASE))
    }
    fn known(&self, base: &str) -> &[String] {
        self.lists.get(base).map_or(&[], Vec::as_slice)
    }
    pub fn ready(&self) -> bool {
        self.active.is_some() || Profile::environment().is_some()
    }
    /// Name of the service that receives the texts.
    pub fn place(&self) -> String {
        let profile = self.active.clone().or_else(Profile::environment);
        profile.map_or_else(
            || "la nube".into(),
            |p| service(&p.base).map_or(p.base.clone(), String::from),
        )
    }
    pub fn summary(&self) -> String {
        let profile = self.active.clone().or_else(Profile::environment);
        profile.map_or_else(
            || "Falta configurar el proveedor".into(),
            |p| {
                let place = service(&p.base).unwrap_or(&p.base);
                format!("{place} · {}", friendly(&p.model))
            },
        )
    }
    fn clear(&mut self, w: &mut Window, cx: &mut Context<Workspace>) {
        self.key = key_input(false, w, cx);
        self.more = false;
        self.models.clear();
        self.confirm = false;
        self.filter.update(cx, |s, cx| s.set_value("", w, cx));
    }
    fn bind(&mut self, base: String, w: &mut Window, cx: &mut Context<Workspace>) {
        self.clear(w, cx);
        let current = self
            .active
            .as_ref()
            .filter(|p| p.base == base)
            .map(|p| p.model.clone())
            .unwrap_or_else(|| {
                if cloud::is_claude(&base) {
                    self.claude()[0].clone()
                } else {
                    String::new()
                }
            });
        if self.active.as_ref().is_some_and(|p| p.base == base) {
            self.key = key_input(true, w, cx);
        }
        self.models = self.known(&base).to_vec();
        self.model.update(cx, |s, cx| s.set_value(current, w, cx));
        self.base
            .update(cx, |s, cx| s.set_value(base.clone(), w, cx));
        self.bound = Some(base);
    }
}
// Reading is lazy. Simply opening settings never retrieves or renders a stored key.
fn stored(base: &str, cx: &App) -> Task<Result<Zeroizing<String>, String>> {
    let read = cx.read_credentials(&cloud::vault_id(base));
    cx.background_executor().spawn(async move {
        let (owner, bytes) = read
            .await
            .map_err(|_| "No se pudo acceder a las contraseñas guardadas del sistema.")?
            .ok_or("Falta una API key para este proveedor.")?;
        let bytes = Zeroizing::new(bytes);
        if owner != cloud::OWNER {
            return Err("Credencial de otro usuario.".into());
        }
        cloud::secret(std::str::from_utf8(&bytes).map_err(|_| "Credencial inválida.")?)
    })
}
pub fn access(profile: Profile, cx: &App) -> Task<Result<Access, String>> {
    let read = stored(&profile.base, cx);
    cx.background_executor().spawn(async move {
        Ok(Access {
            profile,
            key: read.await?,
        })
    })
}
impl Workspace {
    pub fn provider_action(&mut self, cmd: Cmd, w: &mut Window, cx: &mut Context<Self>) {
        let p = &mut self.provider;
        if p.busy {
            if !p.open || !matches!(cmd, Cmd::Panel) {
                return;
            }
            // A query can be discarded. Keychain writes must finish.
            if p.listing {
                p.request += 1;
                p.listing = false;
                p.busy = false;
            }
        }
        if !matches!(cmd, Cmd::Delete) {
            p.confirm = false;
        }
        match cmd {
            Cmd::Panel => {
                p.open = !p.open;
                if p.open {
                    p.tab = p.preferred;
                    self.screens.open = false;
                    let base = p
                        .active
                        .as_ref()
                        .map(|v| v.base.clone())
                        .unwrap_or_else(|| cloud::CLAUDE_BASE.into());
                    p.bind(base, w, cx);
                } else {
                    p.clear(w, cx);
                }
                return;
            }
            Cmd::Tab(engine) => {
                if !p.open {
                    self.provider_action(Cmd::Panel, w, cx);
                }
                self.provider.tab = engine;
                if engine == Engine::Local {
                    self.studio_action(studio::Cmd::Models, w, cx);
                }
                return;
            }
            Cmd::Preset(i) => {
                p.bind(SERVICES[i].1.into(), w, cx);
                return;
            }
            Cmd::GetKey => {
                if let Some(v) = SERVICES.iter().find(|v| p.bound.as_deref() == Some(v.1)) {
                    cx.open_url(v.2);
                }
                return;
            }
            Cmd::GetOllama => {
                cx.open_url("https://ollama.com/download");
                return;
            }
            Cmd::More => {
                p.more = true;
                let saved = p.active.as_ref().map(|v| &v.base) == p.bound.as_ref();
                if saved || !p.key.read(cx).value().is_empty() {
                    self.provider_action(Cmd::List, w, cx);
                }
                return;
            }
            Cmd::CopyPull => {
                cx.write_to_clipboard(ClipboardItem::new_string(PULL.into()));
                self.notice = "Comando copiado. Pégalo en Terminal.".into();
                return;
            }
            Cmd::Use => {
                let engine = p.tab;
                if engine == Engine::Local && self.studio.model.is_none() {
                    self.notice = "Elige primero un modelo de la lista.".into();
                    return;
                }
                self.prefer(engine);
                return;
            }
            Cmd::Change => {
                p.clear(w, cx);
                p.bound = None;
                p.base.update(cx, |s, cx| s.set_value("", w, cx));
                return;
            }
            Cmd::Bind => {
                let result = cloud::endpoint(&p.base.read(cx).value());
                match result {
                    Ok(base) => p.bind(base, w, cx),
                    Err(e) => self.notice = e,
                }
                return;
            }
            Cmd::Name(i) => {
                let id = p.claude()[i].clone();
                p.model.update(cx, |s, cx| s.set_value(id, w, cx));
                return;
            }
            Cmd::Pick(i) => {
                if let Some(id) = p.models.get(i).cloned() {
                    p.model.update(cx, |s, cx| s.set_value(id, w, cx));
                }
                return;
            }
            _ => {}
        }
        let Some(base) = p.bound.clone() else { return };
        if matches!(cmd, Cmd::Delete) {
            if !p.confirm {
                p.confirm = true;
                return;
            }
            let task = cx.delete_credentials(&cloud::vault_id(&base));
            p.busy = true;
            cx.spawn_in(w, async move |this, cx| {
                let result = task.await;
                let _ = this.update_in(cx, |this, w, cx| {
                    let p = &mut this.provider;
                    p.busy = false;
                    p.confirm = false;
                    if result.is_ok() {
                        p.clear(w, cx);
                        if p.active.as_ref().is_some_and(|v| v.base == base) {
                            p.active = None;
                            p.preferred = Engine::Offline;
                            this.engine = Engine::Offline;
                            if let Err(e) = this.db.store("cloud-profile", &p.active) {
                                this.notice = e;
                                cx.notify();
                                return;
                            }
                        }
                        this.notice = "Clave eliminada de este equipo.".into();
                    } else {
                        this.notice =
                            "No se pudo eliminar la clave guardada en este equipo.".into();
                    }
                    cx.notify()
                });
            })
            .detach();
            return;
        }
        let model = p.model.read(cx).value();
        let profile = if matches!(cmd, Cmd::Save) && !model.trim().is_empty() {
            match Profile::new(&base, &model) {
                Ok(v) => Some(v),
                Err(e) => {
                    self.notice = e;
                    return;
                }
            }
        } else {
            None
        };
        let entered = p.key.read(cx).value();
        let typed = if entered.is_empty() {
            None
        } else {
            match cloud::secret(&entered) {
                Ok(v) => Some(v),
                Err(e) => {
                    self.notice = e;
                    return;
                }
            }
        };
        let read = typed.is_none().then(|| stored(&base, cx));
        p.busy = true;
        p.listing = profile.is_none();
        p.request += 1;
        let request = p.request;
        cx.spawn_in(w, async move |this, cx| {
            let result: Result<Vec<String>, String> = async {
                let fresh = typed.is_some();
                let key = match (typed, read) {
                    (Some(k), _) => k,
                    (_, Some(task)) => task.await?,
                    _ => return Err("Falta la API key.".into()),
                };
                // The key is tried before keeping it. Asking for the list costs nothing.
                // An unknown service may not have one.
                let mut models = vec![];
                if profile.is_none() || service(&base).is_some() {
                    let (base, key) = (base.clone(), key.clone());
                    models = cx
                        .background_executor()
                        .spawn(async move { cloud::models(&base, &key) })
                        .await?;
                }
                if profile.is_some() && fresh {
                    let denied = "El sistema no permitió guardar la clave en este equipo.";
                    cx.update(|_, cx| {
                        cx.write_credentials(&cloud::vault_id(&base), cloud::OWNER, key.as_bytes())
                    })
                    .map_err(|_| denied)?
                    .await
                    .map_err(|_| denied)?;
                }
                Ok(models)
            }
            .await;
            let _ = this.update_in(cx, |this, w, cx| {
                let p = &mut this.provider;
                if request != p.request {
                    return;
                }
                p.busy = false;
                p.listing = false;
                match result {
                    Ok(models) => {
                        if let Some(base) = p.bound.clone().filter(|_| !models.is_empty()) {
                            p.models = models.clone();
                            p.lists.insert(base, models.clone());
                            // Only a copy for the next time. Failing to keep it breaks nothing.
                            let _ = this.db.store("cloud-models", &p.lists);
                        }
                        if let Some(selected) = profile {
                            p.key = key_input(true, w, cx);
                            match this.db.store("cloud-profile", &selected) {
                                Ok(()) => {
                                    p.active = Some(selected);
                                    this.prefer(Engine::Cloud);
                                    if this.notice == READY {
                                        let using = this.provider.summary();
                                        this.notice = format!("Conectado: {using}.");
                                    }
                                }
                                Err(e) => this.notice = e,
                            }
                        } else {
                            this.notice = format!(
                                "La clave funciona. {} modelos, los más nuevos primero.",
                                models.len()
                            );
                        }
                    }
                    Err(e) => {
                        this.notice = e;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    /// Remember the engine for this song and for the next ones.
    fn prefer(&mut self, engine: Engine) {
        self.engine = engine;
        self.provider.preferred = engine;
        let saved = self
            .db
            .store("engine", &name(engine).to_owned())
            .and_then(|_| {
                if engine == Engine::Local {
                    self.db.store("local-model", &self.studio.model)
                } else {
                    Ok(())
                }
            });
        self.notice = match saved {
            Ok(()) => READY.into(),
            Err(e) => e,
        };
    }
    /// What is missing before this AI can be used.
    pub fn ai_missing(&self, engine: Engine) -> Option<&'static str> {
        match engine {
            Engine::Offline => Some("Para usar la IA, configúrala primero"),
            Engine::Cloud if !self.provider.ready() => Some("Falta conectar la IA en la nube"),
            Engine::Local if self.studio.model.is_none() => {
                Some("Falta preparar la IA de este equipo")
            }
            _ => None,
        }
    }
    /// Where the missing AI is set up. Without a choice, the cloud is the shortest way.
    pub fn ai_setup(engine: Engine) -> Action {
        Action::Provider(Cmd::Tab(match engine {
            Engine::Offline => Engine::Cloud,
            engine => engine,
        }))
    }
    /// Invitation to set up the AI, shown before the operator tries and fails.
    pub fn ai_invite(
        &self,
        id: &'static str,
        engine: Engine,
        text: &'static str,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let missing = self.ai_missing(engine)?;
        Some(
            row()
                .flex_none()
                .gap_3()
                .px(px(14.))
                .py(px(10.))
                .rounded_lg()
                .border_1()
                .border_color(rgba(0xb0a4ff66))
                .bg(rgba(0xb0a4ff14))
                .child(icon("spark").size(px(18.)).text_color(rgb(0xb0a4ff)))
                .child(
                    col()
                        .flex_1()
                        .gap(px(2.))
                        .child(title(missing).text_size(px(13.5)).line_height(px(18.)))
                        .child(
                            muted(text)
                                .text_size(px(12.5))
                                .line_height(px(17.))
                                .whitespace_normal(),
                        ),
                )
                .child(level(self.button(
                    id,
                    "Configurar IA",
                    true,
                    Self::ai_setup(engine),
                    cx,
                ))),
        )
    }
    fn local_form(&self, cx: &mut Context<Self>) -> Div {
        let st = &self.studio;
        let check = self.tool(
            "detect",
            if self.working { "wait" } else { "screen" },
            if self.working {
                "Buscando…"
            } else {
                "Volver a comprobar"
            },
            false,
            Action::Provider(Cmd::Tab(Engine::Local)),
            cx,
        );
        if st.models.is_empty() {
            let step = |n: &'static str, text: &'static str| {
                row()
                    .min_h(px(34.))
                    .gap_3()
                    .child(
                        div()
                            .w(px(12.))
                            .flex_none()
                            .text_color(rgb(ACCENT))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(n),
                    )
                    .child(div().flex_1().text_size(px(13.)).child(text))
            };
            return col()
                .gap_1()
                .child(
                    step("1", "Instala Ollama, es gratis, y déjala abierta.").child(level(
                        self.button(
                            "get-ollama",
                            "Descargar Ollama",
                            false,
                            Action::Provider(Cmd::GetOllama),
                            cx,
                        ),
                    )),
                )
                .child(
                    step(
                        "2",
                        "Pega este comando en la app Terminal, solo la primera vez.",
                    )
                    .child(
                        div()
                            .h(px(32.))
                            .px_3()
                            .flex()
                            .items_center()
                            .rounded_md()
                            .bg(rgb(BG))
                            .child(PULL),
                    )
                    .child(level(self.button(
                        "copy-pull",
                        "Copiar",
                        false,
                        Action::Provider(Cmd::CopyPull),
                        cx,
                    ))),
                )
                .child(step("3", "Vuelve aquí cuando termine.").child(level(check)));
        }
        let mut models = col()
            .id("local-models")
            .flex_1()
            .max_h(px(170.))
            .gap_1()
            .overflow_y_scroll();
        for (i, m) in st.models.iter().enumerate() {
            models = models.child(
                self.entry(
                    ("local-model", i),
                    "screen",
                    0xf3f5fb,
                    m.clone(),
                    st.model.as_ref() == Some(m),
                    Action::Studio(studio::Cmd::Model(i)),
                    cx,
                )
                .h(px(30.)),
            );
        }
        col()
            .gap_3()
            .child(field("Modelo", div().flex_1().min_w_0().child(models)))
            .child(field("", row().child(check)))
    }
    fn cloud_form(&self, cx: &mut Context<Self>) -> Div {
        let p = &self.provider;
        let known = SERVICES
            .iter()
            .position(|v| p.bound.as_deref() == Some(v.1));
        let mut services: Vec<_> = SERVICES
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let a = Action::Provider(Cmd::Preset(i));
                (Face::Word(v.0), known == Some(i), a)
            })
            .collect();
        services.push((
            Face::Word("Otro"),
            known.is_none(),
            Action::Provider(Cmd::Change),
        ));
        let mut form = col()
            .gap_3()
            .child(field("Servicio", self.options("service", &services, cx)));
        if known.is_none() {
            form = form.child(field(
                "Dirección",
                col()
                    .flex_1()
                    .gap_1()
                    .child(
                        row()
                            .child(div().flex_1().child(level_field(&p.base)))
                            .child(level(self.button(
                                "bind",
                                "Continuar",
                                p.bound.is_none(),
                                Action::Provider(Cmd::Bind),
                                cx,
                            ))),
                    )
                    .child(note(
                        "La que te da tu servicio, compatible con Chat Completions.",
                    )),
            ));
        }
        let Some(base) = &p.bound else { return form };
        let saved = p.active.as_ref().is_some_and(|v| &v.base == base);
        let aside = if saved {
            Some(self.button(
                "delete-key",
                if p.confirm {
                    "Confirmar: borrar"
                } else {
                    "Borrar clave"
                },
                false,
                Action::Provider(Cmd::Delete),
                cx,
            ))
        } else {
            known.map(|_| {
                self.button(
                    "get-key",
                    "Conseguir una",
                    false,
                    Action::Provider(Cmd::GetKey),
                    cx,
                )
            })
        };
        form = form.child(field(
            "Clave",
            col()
                .flex_1()
                .gap_1()
                .child(
                    row()
                        .child(div().flex_1().child(level_field(&p.key)))
                        .children(aside.map(level)),
                )
                .when(!saved, |el| {
                    el.child(note(match known {
                        Some(i) => format!(
                            "La creas en la web de {}. Se guarda protegida en este equipo.",
                            SERVICES[i].0
                        ),
                        None => "Se guarda protegida en este equipo.".into(),
                    }))
                }),
        ));
        let chosen = p.model.read(cx).value();
        let claude = cloud::is_claude(base);
        let best = p.claude();
        if claude {
            let mut cards = div().flex().flex_1().min_w_0().gap_2();
            for (i, detail) in ["Rápido y económico", "Más preciso", "El más capaz y caro"]
                .into_iter()
                .enumerate()
            {
                let id = &best[i];
                let on = chosen.as_ref() == id.as_str();
                cards = cards.child(
                    col()
                        .id(("claude-model", i))
                        .flex_1()
                        .gap(px(2.))
                        .p_3()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(rgb(if on { ACCENT } else { EDGE }))
                        .bg(rgb(if on { 0x1a2140 } else { 0x080d17 }))
                        .cursor_pointer()
                        .when(!on, |el| el.hover(|el| el.border_color(rgb(0x4a5876))))
                        .child(
                            row()
                                .child(title(friendly(id)).text_size(px(13.5)))
                                .child(spacer())
                                .when(i == 0, |el| {
                                    el.child(muted("Recomendado").text_color(rgb(0x61dab4)))
                                }),
                        )
                        .child(note(detail))
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.act(Action::Provider(Cmd::Name(i)), w, cx)
                        })),
                );
            }
            form = form.child(field("Modelo", cards));
        }
        // For Claude the three cards are enough. The rest waits behind one link.
        let odd = !best.iter().any(|v| v == chosen.as_ref());
        if claude && !p.more && !odd {
            return form.child(field(
                "",
                div()
                    .id("more-models")
                    .cursor_pointer()
                    .text_color(rgb(MUTED))
                    .hover(|el| el.text_color(rgb(0xffffff)))
                    .child("Buscar modelos nuevos")
                    .on_click(
                        cx.listener(|this, _, w, cx| this.act(Action::Provider(Cmd::More), w, cx)),
                    ),
            ));
        }
        let q = p.filter.read(cx).value().to_lowercase();
        let mut models = col()
            .id("available-models")
            .max_h(px(140.))
            .gap(px(2.))
            .overflow_y_scroll();
        let listed = !p.models.is_empty();
        for (i, id) in p
            .models
            .iter()
            .enumerate()
            .filter(|(_, m)| m.to_lowercase().contains(&q))
            .take(80)
        {
            models = models.child(
                self.entry(
                    ("cloud-model", i),
                    "cloud",
                    0xf3f5fb,
                    id.clone(),
                    id == chosen.as_ref(),
                    Action::Provider(Cmd::Pick(i)),
                    cx,
                )
                .h(px(26.)),
            );
        }
        form.child(field(
            if claude { "" } else { "Modelo" },
            col()
                .flex_1()
                .min_w_0()
                .gap_2()
                .child(
                    row()
                        .child(div().flex_1().child(level_field(&p.model)))
                        .child(level(self.tool(
                            "get-models",
                            if p.listing { "wait" } else { "search" },
                            if p.listing {
                                "Consultando…"
                            } else {
                                "Buscar modelos"
                            },
                            false,
                            Action::Provider(Cmd::List),
                            cx,
                        ))),
                )
                .when(listed && p.models.len() > 8, |el| {
                    el.child(level_field(&p.filter))
                })
                .when(listed, |el| el.child(models)),
        ))
    }
    /// The same letter and the slides that come out of it.
    fn offline_form(&self) -> Div {
        let slide = |text: &'static str, label: &'static str| {
            col()
                .gap_1()
                .child(
                    div()
                        .w(px(168.))
                        .h(px(94.))
                        .rounded_md()
                        .bg(rgb(0))
                        .border_1()
                        .border_color(rgb(EDGE))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_center()
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text),
                )
                .child(row().child(studio::chip(label.into(), label)))
        };
        col()
            .gap_3()
            .child(
                row()
                    .gap_4()
                    .child(
                        div()
                            .flex_1()
                            .h(px(120.))
                            .p_3()
                            .rounded_md()
                            .bg(rgb(BG))
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .child("[Verso 1]\nPrimera estrofa\nde tu letra\n\n[Coro]\nLo que se repite"),
                    )
                    .child(icon("right").text_color(rgb(MUTED)))
                    .child(slide("Primera estrofa\nde tu letra", "Verso 1"))
                    .child(slide("Lo que se repite", "Coro")),
            )
            .child(note(
                "Cada párrafo es una diapositiva. Deja una línea vacía entre estrofas y, si quieres, escribe el nombre entre corchetes.",
            ))
    }
    pub fn provider_view(&self, cx: &mut Context<Self>) -> Div {
        let p = &self.provider;
        let mut choices = div().flex().flex_none().gap_3();
        for (engine, symbol, label, detail) in [
            (
                Engine::Offline,
                "plan",
                "Sin IA",
                "Por párrafos. Nada que configurar.",
            ),
            (
                Engine::Local,
                "screen",
                "En este equipo",
                "Gratis y privada, con Ollama.",
            ),
            (
                Engine::Cloud,
                "cloud",
                "En la nube",
                "La más precisa. Se paga por uso.",
            ),
        ] {
            let on = p.tab == engine;
            choices = choices.child(
                col()
                    .id(name(engine))
                    .flex_1()
                    .gap_1()
                    .p_4()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(if on { ACCENT } else { EDGE }))
                    .bg(rgb(if on { 0x1a2140 } else { PANEL }))
                    .cursor_pointer()
                    .when(!on, |el| el.hover(|el| el.border_color(rgb(0x4a5876))))
                    .child(
                        row()
                            .h(px(20.))
                            .child(icon(symbol).size(px(18.)).text_color(rgb(ACCENT)))
                            .child(spacer())
                            .when(p.preferred == engine, |el| {
                                el.child(
                                    row()
                                        .gap_1()
                                        .px_2()
                                        .rounded_full()
                                        .bg(rgb(0x123524))
                                        .text_size(px(11.))
                                        .text_color(rgb(0x7ee2a8))
                                        .child(
                                            icon("check").size(px(10.)).text_color(rgb(0x7ee2a8)),
                                        )
                                        .child("En uso"),
                                )
                            }),
                    )
                    .child(title(label).text_size(px(14.5)).mt_1())
                    .child(note(detail))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.act(Action::Provider(Cmd::Tab(engine)), w, cx)
                    })),
            );
        }
        let cloud = p.tab == Engine::Cloud;
        let current = p.preferred == p.tab;
        let body = match p.tab {
            Engine::Offline => self.offline_form(),
            Engine::Local => self.local_form(cx),
            Engine::Cloud => self.cloud_form(cx),
        };
        let connected = cloud
            && current
            && p.active.as_ref().map(|v| &v.base) == p.bound.as_ref()
            && p.active
                .as_ref()
                .is_some_and(|v| v.model == p.model.read(cx).value().trim())
            && p.key.read(cx).value().is_empty();
        let ready = match p.tab {
            Engine::Offline => !current,
            Engine::Local => self.studio.model.is_some() && !self.studio.models.is_empty(),
            Engine::Cloud => p.bound.is_some() && !connected,
        };
        let foot = row()
            .flex_none()
            .min_h(px(34.))
            .gap_4()
            .child(
                note(if self.notice.is_empty() {
                    if cloud {
                        "Solo se envía la letra que tú mandes a preparar, o lo que escribas al buscar.".into()
                    } else {
                        "La letra no sale de este equipo.".to_owned()
                    }
                } else {
                    self.notice.clone()
                })
                .flex_1()
                .when(!self.notice.is_empty(), |el| el.text_color(rgb(0xffce83))),
            )
            .when(ready, |el| {
                el.child(
                    self.tool(
                        "use-engine",
                        if cloud && p.busy && !p.listing { "wait" } else { "check" },
                        if cloud && p.busy && !p.listing {
                            "Comprobando…"
                        } else if cloud {
                            "Conectar"
                        } else {
                            "Usar esta opción"
                        },
                        true,
                        Action::Provider(if cloud { Cmd::Save } else { Cmd::Use }),
                        cx,
                    )
                    .h(px(34.))
                    .px(px(20.))
                    .flex()
                    .items_center()
                    .text_size(px(13.)),
                )
            });
        let lyrics = self.studio.lyrics.on;
        let page = col()
            .w(px(760.))
            .flex_none()
            .gap_4()
            .child(
                row()
                    .flex_none()
                    .items_start()
                    .child(
                        title("Configuración")
                            .flex_1()
                            .text_size(px(20.))
                            .line_height(px(32.)),
                    )
                    .child(level(self.button(
                        "exit-cloud",
                        if p.listing { "Cancelar" } else { "Cerrar" },
                        false,
                        Action::Provider(Cmd::Panel),
                        cx,
                    ))),
            )
            .child(
                row()
                    .flex_none()
                    .gap_4()
                    .p(px(14.))
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(EDGE))
                    .bg(rgb(PANEL))
                    .child(
                        div()
                            .w(px(144.))
                            .h(px(81.))
                            .flex_none()
                            .rounded_md()
                            .overflow_hidden()
                            .border_1()
                            .border_color(rgb(EDGE))
                            .child(self.logo_preview()),
                    )
                    .child(
                        col()
                            .flex_1()
                            .gap(px(2.))
                            .child(title("Logo de la iglesia").text_size(px(14.5)))
                            .child(note(
                                "Se ve al abrir Adora y con «Mostrar logo». Puede ser imagen o video.",
                            )),
                    )
                    .children(self.gallery.logo_index().map(|i| {
                        level(self.button(
                            "screen-logo-usual",
                            "Usar el de Adora",
                            false,
                            Action::Gallery(crate::gallery::Command::Logo(i)),
                            cx,
                        ))
                    }))
                    .child(level(self.button(
                        "screen-logo",
                        "Cambiar logo",
                        true,
                        Action::Gallery(crate::gallery::Command::PickLogo),
                        cx,
                    ))),
            )
            .child(
                col()
                    .flex_none()
                    .gap(px(2.))
                    .mt_2()
                    .child(title("Inteligencia artificial").text_size(px(16.)).line_height(px(22.)))
                    .child(note(
                        "Separa la letra en versos y coros, y entiende qué canto buscas. Es opcional.",
                    )),
            )
            .child(choices)
            .child(
                col()
                    .flex_none()
                    .gap_4()
                    .p(px(20.))
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(EDGE))
                    .bg(rgb(PANEL))
                    .child(body)
                    .child(rule())
                    .child(foot),
            )
            .child(
                row()
                    .flex_none()
                    .gap_4()
                    .px(px(20.))
                    .py_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(EDGE))
                    .child(
                        col()
                            .flex_1()
                            .gap(px(2.))
                            .child(title("Letras en línea").text_size(px(13.5)))
                            .child(note(
                                "Busca la letra en LRCLIB al elegir un canto. Solo envía el título y el artista. No usa IA.",
                            )),
                    )
                    .child(self.toggle(
                        "lyrics-source",
                        "",
                        lyrics,
                        Action::Studio(studio::Cmd::Online(!lyrics)),
                        cx,
                    )),
            );
        col().flex_1().min_h_0().child(
            div().id("ai-page").size_full().overflow_y_scroll().child(
                row()
                    .w_full()
                    .justify_center()
                    .items_start()
                    .py(px(28.))
                    .child(page),
            ),
        )
    }
}
/// Name on the left and its control, which may have several lines.
fn field(name: &'static str, el: impl IntoElement) -> Div {
    row()
        .flex_none()
        .items_start()
        .gap_3()
        .child(
            div()
                .w(px(76.))
                .flex_none()
                .when(!name.is_empty(), |el| el.line_height(px(32.)))
                .text_size(px(13.))
                .text_color(rgb(0xb4c0d6))
                .child(name),
        )
        .child(el)
}
/// Help text at a comfortable reading size.
fn note(s: impl Into<SharedString>) -> Div {
    muted(s)
        .text_size(px(12.5))
        .line_height(px(18.))
        .whitespace_normal()
}
#[cfg(test)]
mod tests {
    use super::friendly;
    #[test]
    fn models_have_readable_names() {
        assert_eq!(friendly("claude-haiku-5-5"), "Haiku 5.5");
        assert_eq!(friendly("claude-opus-5-6"), "Opus 5.6");
        assert_eq!(friendly("claude-haiku-4-5-20251001"), "Haiku 4.5");
        assert_eq!(friendly("claude-"), "claude-");
        assert_eq!(friendly("llama3.2:latest"), "llama3.2:latest");
    }
}

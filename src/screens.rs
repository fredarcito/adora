use super::*;
use crate::controls::Face;
use crate::displays::{Display, Role, Route};
use crate::engine::{Attempt, Card};
use crate::interface::{level, level_field};
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    house: Option<Display>,
    stage: Option<Display>,
    stage_on: bool,
    lower: bool,
    hd: bool,
    #[serde(default)]
    text: OutputText,
    /// Graphics card that draws the outputs. Automatic without one.
    #[serde(default)]
    pub card: Option<Card>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct OutputText {
    stage_size: u16,
    lower_size: u16,
    raised: bool,
    shadow: bool,
}
impl Default for OutputText {
    fn default() -> Self {
        Self {
            stage_size: 142,
            lower_size: 54,
            raised: false,
            shadow: true,
        }
    }
}
impl Config {
    /// Where the congregation output will appear, in words.
    pub fn destination(&self) -> String {
        match &self.house {
            Some(d) => format!("Se verá en {}", d.title()),
            None => "Se verá en una ventana".into(),
        }
    }
    pub fn lower_size(&self) -> u16 {
        self.text.lower_size.clamp(32, 84)
    }
    fn output_style(&self, stage: bool) -> lumina::songs::Style {
        if stage {
            lumina::songs::Style {
                size: self.text.stage_size.clamp(90, 180),
                ..Default::default()
            }
        } else {
            lumina::songs::Style {
                size: self.lower_size(),
                vertical: if self.text.raised { 82 } else { 94 },
                shadow: self.text.shadow,
                ..Default::default()
            }
        }
    }

    pub fn route(&self, role: Role) -> Route {
        Route {
            role,
            display: match role {
                Role::House => self.house.clone(),
                Role::Stage => self.stage.clone(),
                _ => None,
            },
            hd: self.hd,
            preview: role != Role::Identify,
        }
    }
    fn validate(&self, devices: &[Display]) -> Result<(), String> {
        if self.stage_on && self.house.is_some() && self.house == self.stage {
            return Err("Elige monitores distintos para congregación y retorno.".into());
        }
        for d in self
            .house
            .iter()
            .chain(self.stage.iter().filter(|_| self.stage_on))
        {
            if d.resolve(devices).is_none() {
                return Err(format!("Pantalla desconectada o ambigua · {}", d.label()));
            }
        }
        Ok(())
    }
}
pub struct Screens {
    pub open: bool,
    pub saved: Config,
    draft: Config,
    devices: Vec<Display>,
    scanning: bool,
    cards: Vec<Card>,
    /// What automatic mode found and is already stored.
    pub way: Option<Attempt>,
    pub extras: [Option<Projector>; 2],
    epochs: [u64; 2],
    confirmed: [bool; 2],
    message: Entity<InputState>,
    sent: String,
    countdown: Option<i64>,
    stopwatch: Option<i64>,
    minutes: Entity<InputState>,
    pub dimensions: Option<(u32, u32)>,
    images: [Option<Entity<LiveImage>>; 2],
    /// Scene to restore when the assigned congregation monitor returns.
    lost_house: Option<Scene>,
    lost_stage: bool,
    /// The assigned monitor was not there, so the projection opened in a window.
    pub windowed: bool,
    watching: bool,
}
impl Screens {
    pub fn new(db: &Library, w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let saved: Config = db.setting("screens").ok().flatten().unwrap_or_default();
        let way: Option<Attempt> = db.setting("output-engine").ok().flatten();
        if let Some(way) = &way {
            crate::projector::remember(way.clone());
        }
        Self {
            open: false,
            cards: vec![],
            way,
            draft: saved.clone(),
            saved,
            devices: vec![],
            scanning: false,
            extras: [None, None],
            epochs: [0; 2],
            confirmed: [false; 2],
            message: input("Mensaje privado para músicos", 1, w, cx),
            sent: String::new(),
            countdown: None,
            stopwatch: None,
            minutes: input("Minutos", 1, w, cx),
            dimensions: None,
            images: [None, None],
            lost_house: None,
            lost_stage: false,
            windowed: false,
            watching: false,
        }
    }
    /// Congregation and return monitors that disappeared during the projection.
    pub fn waiting(&self) -> [bool; 2] {
        [self.lost_house.is_some(), self.lost_stage]
    }
    /// Cards to choose from, with the chosen one even if it is not there now.
    fn choices(&self) -> Vec<Card> {
        let mut cards = self.cards.clone();
        for card in [&self.saved.card, &self.draft.card].into_iter().flatten() {
            if !cards.iter().any(|c| c.same(card)) {
                cards.push(card.clone());
            }
        }
        cards
    }
    pub fn assigned(&self) -> bool {
        self.saved.house.is_some()
    }
    /// The assigned monitor, when it is known not to be connected.
    pub fn absent(&self) -> Option<&Display> {
        self.missing(&self.saved.house)
    }
    fn missing<'a>(&self, display: &'a Option<Display>) -> Option<&'a Display> {
        display
            .as_ref()
            .filter(|d| !self.devices.is_empty() && d.resolve(&self.devices).is_none())
    }
    pub fn house_route(&self) -> displays::Route {
        let mut route = self.saved.route(Role::House);
        if self.windowed {
            route.display = None;
        }
        route
    }
    pub fn forget(&mut self) {
        self.windowed = false;
        self.lost_house = None;
        self.lost_stage = false;
    }
    /// Start second of the running timer, or its end when it counts down.
    pub fn timer(&self) -> Option<(i64, bool)> {
        self.countdown
            .map(|end| (end, true))
            .or(self.stopwatch.map(|start| (start, false)))
    }
    fn idle(&self) -> Div {
        div()
            .size_full()
            .bg(rgb(0))
            .flex()
            .items_center()
            .justify_center()
            .child(muted("Salida inactiva"))
    }
    /// Real image of the return or lower thirds window.
    pub fn picture(&self, i: usize) -> Div {
        let frame = div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(rgb(if i == 0 { 0 } else { 0x222c40 }));
        match (&self.images[i], &self.extras[i]) {
            (Some(image), Some(_)) => frame.child(image.clone()),
            (_, extra) => frame
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .when(extra.is_some(), |el| {
                    el.child(crate::interface::spin(("output-wait", i), 13.))
                })
                .child(muted(if extra.is_some() {
                    "Abriendo…"
                } else {
                    "Salida inactiva"
                })),
        }
    }
    pub fn close(&mut self) {
        self.extras = [None, None];
        self.confirmed = [false; 2];
        self.dimensions = None;
        self.images = [None, None];
        self.sent.clear();
        self.countdown = None;
        self.stopwatch = None;
        for epoch in &mut self.epochs {
            *epoch += 1;
        }
    }
}
#[derive(Clone, Copy)]
pub enum Cmd {
    Panel,
    Scan,
    Identify(usize),
    PickStage(Option<usize>),
    Stage,
    StageSize(i16),
    LowerSize(i16),
    PickHouse(Option<usize>),
    Raised,
    Shadow,
    Lower,
    Hd(bool),
    /// Row of the graphics card. The first one is automatic.
    Card(usize),
    Apply(bool),
    Message(bool),
    Timer(i64),
    CustomTimer,
    Stopwatch,
}
fn auxiliary(scene: &Scene, stage: bool, message: &str) -> Scene {
    let mut view = Scene::default();
    view.text = scene.visible().into();
    if stage && !view.text.is_empty() {
        view.next_text = scene.next_text.clone();
        view.section = scene.section.clone();
    }
    if stage && !message.is_empty() {
        if view.text.is_empty() {
            view.text = message.into()
        } else {
            view.next_text = format!("◆ {message}\n{}", view.next_text);
        }
    }
    view
}
impl Workspace {
    pub fn sync_extras(&mut self) {
        if let Some(p) = &self.output {
            for (i, aux) in self.screens.extras.iter_mut().enumerate() {
                if let Some(aux) = aux {
                    let mut next = auxiliary(&p.scene, i == 0, &self.screens.sent);
                    next.style = self.screens.saved.output_style(i == 0);
                    if i == 0 {
                        next.countdown = self.screens.countdown;
                        next.stopwatch = self.screens.stopwatch;
                    }
                    if aux.seq == 0 || aux.scene != next {
                        aux.send(next);
                    }
                }
            }
        }
    }
    pub fn start_extras(&mut self, cx: &mut Context<Self>) {
        for (i, role) in [Role::Stage, Role::Lower].into_iter().enumerate() {
            let enabled = if i == 0 {
                self.screens.saved.stage_on
            } else {
                self.screens.saved.lower
            };
            if !enabled || self.screens.extras[i].is_some() {
                continue;
            }
            if i == 0 && self.screens.missing(&self.screens.saved.stage).is_some() {
                self.stage_closed(cx);
                continue;
            }
            let (p, frames) = match Projector::routed(
                &self.screens.saved.route(role),
                self.screens.saved.card.clone(),
            ) {
                Ok(pair) => pair,
                Err(e) => {
                    self.notice = format!("{} · {e}", role.title());
                    continue;
                }
            };
            self.screens.extras[i] = Some(p);
            self.screens.epochs[i] += 1;
            let epoch = self.screens.epochs[i];
            cx.spawn(async move |this, cx| {
                while let Ok(mut frame) = frames.recv().await {
                    if this
                        .update(cx, |this, cx| {
                            let s = &mut this.screens;
                            if s.epochs[i] == epoch
                                && let Some(p) = &mut s.extras[i]
                                && p.seq == frame.seq
                            {
                                let changed = p.presented != frame.seq || s.images[i].is_none();
                                p.presented = frame.seq;
                                s.confirmed[i] = true;
                                if let Some(pixels) = frame.pixels.take() {
                                    LiveImage::show(&mut s.images[i], pixels, cx);
                                }
                                if changed {
                                    cx.notify()
                                }
                            }
                        })
                        .is_err()
                    {
                        return;
                    }
                }
                let _ = this.update(cx, |this, cx| {
                    let s = &mut this.screens;
                    if s.epochs[i] == epoch {
                        s.extras[i] = None;
                        s.confirmed[i] = false;
                        if i == 0 && s.saved.stage.is_some() {
                            this.stage_closed(cx);
                            return;
                        }
                        this.notice = format!(
                            "{} se cerró. Revisa la conexión o la compatibilidad de la salida.",
                            role.title()
                        );
                        cx.notify()
                    }
                });
            })
            .detach();
        }
    }
    /// The congregation process ended. Tell a missing monitor from a closed window.
    pub fn house_closed(
        &mut self,
        mut scene: Scene,
        shown: bool,
        failed: bool,
        cx: &mut Context<Self>,
    ) {
        let closed = if failed {
            crate::projector::failure()
        } else {
            "La ventana de Congregación se cerró.".into()
        };
        let assigned = self.screens.saved.house.clone();
        let Some(display) = assigned.filter(|_| !self.screens.windowed) else {
            self.end_projection(closed, cx);
            return;
        };
        if !scene.repeat && scene.photo.as_deref().is_some_and(lumina::clips::video) {
            scene.offset_ms += self.queue.frames * 1000 / 30;
        }
        let playing = self.queue.playing;
        self.notice = format!("Comprobando {}…", display.title());
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async { displays::discover() })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.output.is_some() {
                    return;
                }
                if let Ok(found) = found {
                    let present = display.resolve(&found).is_some();
                    this.screens.devices = found;
                    if present {
                        this.end_projection(closed, cx);
                        return;
                    }
                }
                this.queue.playing = playing;
                if !shown {
                    // It never appeared: the operator has just asked for it and must see it.
                    this.screens.lost_house = None;
                    this.screens.windowed = true;
                    this.send_scene(scene, cx);
                    this.notice = this.windowed_notice(&display);
                    this.watch_displays(cx);
                    cx.notify();
                    return;
                }
                this.screens.lost_house = Some(scene);
                this.notice = format!(
                    "{} desconectado. La proyección vuelve sola al reconectarlo.",
                    display.title()
                );
                this.watch_displays(cx);
                cx.notify();
            });
        })
        .detach();
    }
    pub fn windowed_notice(&self, display: &Display) -> String {
        format!(
            "{} no está conectado. Se proyecta en una ventana y pasará a él al conectarlo.",
            display.title()
        )
    }
    fn end_projection(&mut self, notice: String, cx: &mut Context<Self>) {
        self.screens.close();
        self.screens.forget();
        self.queue.playing = None;
        self.live_song = None;
        self.held = None;
        self.monitor = 0;
        self.notice = notice;
        cx.notify();
    }
    fn stage_closed(&mut self, cx: &mut Context<Self>) {
        self.screens.lost_stage = true;
        self.notice = match self.screens.saved.house.clone() {
            // The projection matters more than the return.
            Some(d) if self.screens.windowed => self.windowed_notice(&d),
            _ => "El retorno se cerró. Vuelve solo al reconectar su monitor.".into(),
        };
        self.watch_displays(cx);
        cx.notify();
    }
    /// Poll monitors only while the panel is open or one of them is missing.
    pub fn watch_displays(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.screens.watching, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            let mut pause = 2500;
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(pause))
                    .await;
                let needed = this.update(cx, |this, _| {
                    let s = &mut this.screens;
                    let now = s.open || s.waiting() != [false; 2] || s.windowed;
                    // With nothing on screen there is no hurry, and looking has a cost.
                    pause = if now { 2500 } else { 10_000 };
                    let unknown = s.saved.house.is_some() && s.devices.is_empty();
                    s.watching = now || unknown || s.absent().is_some();
                    s.watching
                });
                if !needed.unwrap_or(false) {
                    return;
                }
                let found = cx
                    .background_executor()
                    .spawn(async { displays::discover() })
                    .await;
                let Ok(devices) = found else { continue };
                let _ = this.update(cx, |this, cx| {
                    let present = |d: &Option<Display>| {
                        d.as_ref().is_some_and(|d| d.resolve(&devices).is_some())
                    };
                    let house = present(&this.screens.saved.house);
                    let stage = present(&this.screens.saved.stage);
                    let changed = this.screens.devices != devices;
                    this.screens.devices = devices;
                    if house && std::mem::take(&mut this.screens.windowed) {
                        let route = this.screens.house_route();
                        this.screens.dimensions = None;
                        if let Some(p) = &mut this.output {
                            p.route = route;
                            p.send(p.scene.clone());
                            this.notice = "Monitor conectado. La proyección ya está en él.".into();
                        }
                        cx.notify();
                    }
                    if house && let Some(scene) = this.screens.lost_house.take() {
                        this.notice = "Monitor reconectado. Proyección restaurada.".into();
                        if this.output.is_none() {
                            this.send_scene(scene, cx);
                        }
                        cx.notify();
                    }
                    if stage && this.screens.lost_stage && this.output.is_some() {
                        this.screens.lost_stage = false;
                        this.start_extras(cx);
                        this.sync_extras();
                        this.notice = "Retorno reconectado.".into();
                        cx.notify();
                    }
                    if changed {
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }
    pub fn screen_action(&mut self, cmd: Cmd, cx: &mut Context<Self>) {
        let s = &mut self.screens;
        match cmd {
            Cmd::Panel | Cmd::Scan => {
                if matches!(cmd, Cmd::Panel) {
                    s.open = !s.open;
                    if !s.open {
                        return;
                    }
                    s.draft = s.saved.clone();
                    self.watch_displays(cx);
                }
                let s = &mut self.screens;
                if s.scanning {
                    return;
                }
                s.scanning = true;
                // Apart from the monitors, which must not wait for the drivers.
                cx.spawn(async move |this, cx| {
                    let cards = cx
                        .background_executor()
                        .spawn(async { crate::engine::discover() })
                        .await;
                    let _ = this.update(cx, |this, cx| {
                        if this.screens.cards != cards {
                            this.screens.cards = cards;
                            cx.notify()
                        }
                    });
                })
                .detach();
                cx.spawn(async move |this, cx| {
                    let result = cx
                        .background_executor()
                        .spawn(async { displays::discover() })
                        .await;
                    let _ = this.update(cx, |this, cx| {
                        this.screens.scanning = false;
                        match result {
                            Ok(v) => this.screens.devices = v,
                            Err(e) => {
                                this.screens.devices.clear();
                                this.notice = e;
                            }
                        }
                        cx.notify()
                    });
                })
                .detach()
            }
            Cmd::Identify(i) => {
                let Some(d) = s.devices.get(i).cloned() else {
                    return;
                };
                if self.output.is_some()
                    && [s.saved.house.as_ref(), s.saved.stage.as_ref()].contains(&Some(&d))
                {
                    self.notice="Esa pantalla está asignada en vivo. Cierra la salida antes de identificarla.".into();
                    return;
                }
                let route = Route {
                    role: Role::Identify,
                    preview: false,
                    display: Some(d.clone()),
                    hd: false,
                };
                match Projector::routed(&route, s.draft.card.clone()) {
                    Ok((mut p, frames)) => {
                        p.send(Scene {
                            text: format!("ADORA   ·   {}\n{}", i + 1, d.label()),
                            ..Default::default()
                        });
                        cx.spawn(async move |this, cx| {
                            // The four seconds count once it is seen: a slow computer
                            // or a second engine takes a while.
                            let clock = cx.background_executor().clone();
                            let wait = |ms| clock.timer(std::time::Duration::from_millis(ms));
                            let mut drew = false;
                            for _ in 0..200 {
                                drew = frames.try_recv().is_ok();
                                if drew || frames.is_closed() {
                                    break;
                                }
                                wait(100).await;
                            }
                            if drew {
                                if let Some(text) = p.warning() {
                                    let _ = this.update(cx, |this, cx| {
                                        this.notice = text;
                                        cx.notify()
                                    });
                                }
                                wait(4000).await;
                            } else if p.failed() || !frames.is_closed() {
                                let _ = this.update(cx, |this, cx| {
                                    this.notice = crate::projector::failure();
                                    cx.notify()
                                });
                            }
                            drop(p);
                        })
                        .detach()
                    }
                    Err(e) => self.notice = e.to_string(),
                }
            }
            Cmd::PickHouse(i) => {
                s.draft.house = i.and_then(|n| s.devices.get(n).cloned());
            }
            Cmd::PickStage(i) => {
                s.draft.stage = i.and_then(|n| s.devices.get(n).cloned());
                s.draft.stage_on = true;
            }
            Cmd::StageSize(delta) => {
                s.draft.text.stage_size = s
                    .draft
                    .text
                    .stage_size
                    .saturating_add_signed(delta)
                    .clamp(90, 180)
            }
            Cmd::LowerSize(delta) => {
                s.draft.text.lower_size = s
                    .draft
                    .lower_size()
                    .saturating_add_signed(delta)
                    .clamp(32, 84)
            }
            Cmd::Raised => s.draft.text.raised = !s.draft.text.raised,
            Cmd::Shadow => s.draft.text.shadow = !s.draft.text.shadow,
            Cmd::Stage => s.draft.stage_on = !s.draft.stage_on,
            Cmd::Lower => s.draft.lower = !s.draft.lower,
            Cmd::Hd(on) => s.draft.hd = on,
            Cmd::Card(i) => {
                s.draft.card = i.checked_sub(1).and_then(|i| s.choices().get(i).cloned())
            }
            Cmd::Timer(_) | Cmd::CustomTimer | Cmd::Stopwatch => {
                let now = chrono::Local::now().timestamp();
                let minutes = match cmd {
                    Cmd::Timer(min) => min,
                    Cmd::CustomTimer => match s.minutes.read(cx).value().trim().parse::<i64>() {
                        Ok(min @ 1..=1440) => min,
                        _ => {
                            self.notice = "Escribe una duración de 1 a 1440 minutos.".into();
                            return;
                        }
                    },
                    _ => 0,
                };
                s.stopwatch = matches!(cmd, Cmd::Stopwatch).then_some(now);
                s.countdown = (minutes > 0).then_some(now + minutes * 60);
                self.sync_extras();
            }
            Cmd::Message(send) => {
                s.sent = if send {
                    s.message
                        .read(cx)
                        .value()
                        .trim()
                        .chars()
                        .take(140)
                        .collect()
                } else {
                    String::new()
                };
                self.sync_extras();
            }
            Cmd::Apply(start) => {
                if let Err(e) = s
                    .draft
                    .validate(&s.devices)
                    .and_then(|_| self.db.store("screens", &s.draft))
                {
                    self.notice = e;
                    return;
                }
                if s.saved.card != s.draft.card && self.output.is_some() {
                    // Never cut the picture of a service.
                    self.notice =
                        "Guardado. La tarjeta gráfica cambia al volver a abrir la proyección."
                            .into();
                }
                s.saved = s.draft.clone();
                s.lost_stage = false;
                s.windowed = false;
                let resume = s.lost_house.take();
                if let Some(p) = &mut self.output {
                    let next = s.saved.route(Role::House);
                    if next != p.route {
                        p.route = next;
                        s.dimensions = None;
                        p.send(p.scene.clone());
                    }
                }
                for (i, role) in [Role::Stage, Role::Lower].into_iter().enumerate() {
                    let enabled = if i == 0 {
                        s.saved.stage_on
                    } else {
                        s.saved.lower
                    };
                    if !enabled {
                        s.extras[i] = None;
                        s.epochs[i] += 1;
                        s.confirmed[i] = false;
                        if i == 0 {
                            s.sent.clear();
                            s.stopwatch = None;
                            s.countdown = None;
                        }
                    } else if let Some(p) = s.extras[i].as_mut() {
                        let next = s.saved.route(role);
                        if next != p.route {
                            p.route = next;
                            s.confirmed[i] = false;
                            p.send(p.scene.clone());
                        }
                    }
                }
                if self.output.is_some() {
                    self.start_extras(cx);
                    self.sync_extras();
                } else if start {
                    self.send_scene(
                        resume.unwrap_or(Scene {
                            hidden: true,
                            ..Default::default()
                        }),
                        cx,
                    );
                }
                if self.notice.is_empty() {
                    self.notice = "Configuración de pantallas guardada.".into()
                }
            }
        }
    }
    /// Only for computers with more than one graphics card.
    fn card_picker(&self, cx: &mut Context<Self>) -> Option<Div> {
        let s = &self.screens;
        let cards = s.choices();
        if cards.len() < 2 && s.draft.card.is_none() && s.saved.card.is_none() {
            return None;
        }
        let used = self.output.as_ref().and_then(|p| p.card());
        let row = |i: usize, name: String, on: bool, tag: &'static str, cx: &mut Context<Self>| {
            row()
                .id(("card", i))
                .h(px(32.))
                .px_2()
                .gap_2()
                .rounded_md()
                .border_1()
                .border_color(rgb(if on { ACCENT } else { EDGE }))
                .when(on, |el| el.bg(rgba(0x9d90ff2e)))
                .cursor_pointer()
                .child(interface::dot(if on { ACCENT } else { 0x3a465a }))
                .child(div().flex_1().truncate().child(name))
                .child(muted(tag).flex_none())
                .on_click(cx.listener(move |this, _, w, cx| {
                    this.act(Action::Screens(Cmd::Card(i)), w, cx);
                    cx.notify()
                }))
        };
        let chosen = s.draft.card.as_ref();
        let mut list = col().gap_1().child(row(
            0,
            "Automática".into(),
            chosen.is_none(),
            "Recomendada",
            cx,
        ));
        for (i, card) in cards.iter().enumerate() {
            let tag = if used.as_ref().is_some_and(|u| u.same(card)) {
                "En uso"
            } else if !s.cards.is_empty() && !s.cards.iter().any(|c| c.same(card)) {
                "No está"
            } else {
                ""
            };
            let on = chosen.is_some_and(|c| c.same(card));
            list = list.child(row(i + 1, card.name.clone(), on, tag, cx));
        }
        Some(
            col()
                .gap_2()
                .child(rule())
                .child(title("Tarjeta gráfica"))
                .child(list)
                .child(
                    muted("Cámbiala solo si la proyección falla. Pruébala con Identificar.")
                        .whitespace_normal(),
                ),
        )
    }
    /// Scaled drawing of the desktop with the role of every monitor.
    fn display_map(&self, cx: &mut Context<Self>) -> Div {
        const W: f32 = 330.;
        const H: f32 = 150.;
        let s = &self.screens;
        let mut map = div()
            .relative()
            .w(px(W))
            .h(px(H))
            .flex_none()
            .rounded_md()
            .bg(rgb(0x05080f))
            .border_1()
            .border_color(rgb(EDGE));
        if s.devices.is_empty() {
            return map
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .when(s.scanning, |el| {
                    el.child(crate::interface::spin("map-wait", 14.))
                })
                .child(muted(if s.scanning {
                    "Buscando monitores…"
                } else {
                    "Sin monitores detectados"
                }));
        }
        let areas: Vec<_> = s.devices.iter().map(Display::area).collect();
        let low = |i: usize| areas.iter().map(|a| a[i]).fold(f32::MAX, f32::min);
        let high = |i: usize| {
            areas
                .iter()
                .map(|a| a[i] + a[i + 2])
                .fold(f32::MIN, f32::max)
        };
        let (x0, y0, x1, y1) = (low(0), low(1), high(0), high(1));
        let k = ((W - 24.) / (x1 - x0).max(1.)).min((H - 24.) / (y1 - y0).max(1.));
        let (dx, dy) = ((W - (x1 - x0) * k) / 2., (H - (y1 - y0) * k) / 2.);
        for (i, (m, [x, y, w, h])) in s.devices.iter().zip(areas).enumerate() {
            let house = s.draft.house.as_ref() == Some(m);
            let stage = s.draft.stage_on && s.draft.stage.as_ref() == Some(m);
            let (role, edge, fill) = if house {
                ("Congregación", ACCENT, 0x2f3479)
            } else if stage {
                ("Retorno", 0x4fc79b, 0x14402f)
            } else {
                ("Sin asignar", 0x3a4866, 0x121a2a)
            };
            map = map.child(
                col()
                    .id(("map-display", i))
                    .absolute()
                    .left(px(dx + (x - x0) * k + 1.))
                    .top(px(dy + (y - y0) * k + 1.))
                    .w(px(w * k - 2.))
                    .h(px(h * k - 2.))
                    .gap_0()
                    .items_center()
                    .justify_center()
                    .overflow_hidden()
                    .rounded_sm()
                    .border_2()
                    .border_color(rgb(edge))
                    .bg(rgb(fill))
                    .cursor_pointer()
                    .hover(|el| el.border_color(rgb(0xffffff)))
                    .child(
                        title((i + 1).to_string())
                            .text_size(px(17.))
                            .line_height(px(20.)),
                    )
                    .child(div().text_size(px(9.)).line_height(px(12.)).child(role))
                    .tooltip(|w, cx| {
                        gpui_component::tooltip::Tooltip::new("Identificar este monitor")
                            .build(w, cx)
                    })
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.act(Action::Screens(Cmd::Identify(i)), w, cx)
                    })),
            );
        }
        map
    }
    /// Rehearsal window or one of the connected monitors.
    fn destinations(&self, stage: bool, cx: &mut Context<Self>) -> Div {
        let s = &self.screens;
        let chosen = if stage {
            &s.draft.stage
        } else {
            &s.draft.house
        };
        let used = !stage || s.draft.stage_on;
        let id = if stage { "to-stage" } else { "to-house" };
        let cmd = move |i| {
            Action::Screens(if stage {
                Cmd::PickStage(i)
            } else {
                Cmd::PickHouse(i)
            })
        };
        let mut list = div().flex().flex_wrap().gap_1().child(self.button(
            (id, 99usize),
            "Ventana",
            used && chosen.is_none(),
            cmd(None),
            cx,
        ));
        for (i, m) in s.devices.iter().enumerate() {
            list = list.child(self.button(
                (id, i),
                format!("{} · {}", i + 1, m.title()),
                used && chosen.as_ref() == Some(m),
                cmd(Some(i)),
                cx,
            ));
        }
        if let Some(m) = chosen
            && !s.scanning
            && m.resolve(&s.devices).is_none()
        {
            list = list.child(
                row()
                    .gap_1()
                    .px_2()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(0x8a6420))
                    .text_color(rgb(0xf7cb71))
                    .child(icon("warn").size(px(11.)).text_color(rgb(0xf7cb71)))
                    .child(format!("{} no está conectado", m.title())),
            );
        }
        list
    }
    fn output_card(
        &self,
        i: usize,
        hint: &'static str,
        switch: Option<(bool, Cmd)>,
        settings: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        let s = &self.screens;
        let on = switch.is_none_or(|v| v.0);
        let (live, picture) = if i == 0 {
            (
                self.output.is_some(),
                if self.live_image.is_some() {
                    self.live_picture()
                } else {
                    s.idle()
                },
            )
        } else {
            (s.extras[i - 1].is_some(), s.picture(i - 1))
        };
        let lost = i < 2 && s.waiting()[i];
        let (color, state) = if lost {
            (0xf2b65c, "Esperando monitor".to_owned())
        } else if live {
            (
                0x20dd63,
                match s.dimensions.filter(|_| i == 0) {
                    Some((w, h)) => format!("Activa · {w}×{h}"),
                    None => "Activa".into(),
                },
            )
        } else {
            (0x3a465a, "Inactiva".into())
        };
        card()
            .flex_none()
            .rounded_md()
            .p_3()
            .child(
                row()
                    .child(title(interface::OUTPUTS[i]))
                    .child(interface::dot(color))
                    .child(muted(state))
                    .child(spacer())
                    .when_some(switch, |el, (on, cmd)| {
                        el.child(self.toggle(
                            ("output-on", i),
                            if on { "Activada" } else { "Desactivada" },
                            on,
                            Action::Screens(cmd),
                            cx,
                        ))
                    }),
            )
            .child(
                row()
                    .items_start()
                    .gap_3()
                    .child(
                        div()
                            .w(px(176.))
                            .h(px(99.))
                            .flex_none()
                            .rounded_md()
                            .overflow_hidden()
                            .border_1()
                            .border_color(rgb(EDGE))
                            .child(picture),
                    )
                    .child(
                        col()
                            .flex_1()
                            .when(!on, |el| el.opacity(0.5))
                            .child(settings)
                            .child(muted(hint).whitespace_normal()),
                    ),
            )
    }
    pub fn stepper(
        &self,
        id: &'static str,
        label: &'static str,
        value: u16,
        less: Action,
        more: Action,
        cx: &mut Context<Self>,
    ) -> Div {
        row()
            .gap_2()
            .child(muted(label))
            .child(row().w(px(124.)).flex_none().child(self.step(
                id,
                value.to_string(),
                [less, more],
                cx,
            )))
    }
    pub fn screen_panel(&self, cx: &mut Context<Self>) -> Div {
        let s = &self.screens;
        let d = &s.draft;
        let btn = |id: &'static str,
                   label: &'static str,
                   active: bool,
                   cmd: Cmd,
                   cx: &mut Context<Self>| {
            self.button(id, label, active, Action::Screens(cmd), cx)
        };
        let mut monitors = col().gap_1();
        for (i, m) in s.devices.iter().enumerate() {
            monitors = monitors.child(
                row()
                    .h(px(34.))
                    .px_2()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(EDGE))
                    .child(title((i + 1).to_string()).w(px(14.)))
                    .child(
                        col()
                            .flex_1()
                            .gap_0()
                            .child(div().truncate().child(m.title().to_owned()))
                            .child(
                                muted(format!("{} × {}", m.width, m.height))
                                    .text_size(px(9.5))
                                    .line_height(px(12.)),
                            ),
                    )
                    .child(self.button(
                        ("identify", i),
                        "Identificar",
                        false,
                        Action::Screens(Cmd::Identify(i)),
                        cx,
                    )),
            );
        }
        let left = card()
            .w(px(356.))
            .h_full()
            .flex_none()
            .rounded_md()
            .p_3()
            .id("monitors")
            .overflow_y_scroll()
            .child(
                row()
                    .child(title("Monitores"))
                    .child(muted(format!("{} conectados", s.devices.len())))
                    .child(spacer())
                    .child(btn(
                        "scan",
                        if s.scanning { "Buscando…" } else { "Detectar" },
                        false,
                        Cmd::Scan,
                        cx,
                    )),
            )
            .child(self.display_map(cx))
            .child(monitors)
            .child(muted(
                "Identificar muestra el número durante 4 segundos. Los monitores se vuelven a detectar solos mientras este panel está abierto.",
            ))
            .child(rule())
            .child(
                row()
                    .child(muted("Ventanas de ensayo y OBS"))
                    .child(spacer())
                    .child(row().w(px(130.)).flex_none().child(self.options(
                        "hd",
                        &[
                            (Face::Word("1080p"), !d.hd, Action::Screens(Cmd::Hd(false))),
                            (Face::Word("720p"), d.hd, Action::Screens(Cmd::Hd(true))),
                        ],
                        cx,
                    ))),
            )
            .child(muted(
                "En un monitor asignado se usa su resolución completa.",
            ))
            .children(self.card_picker(cx));
        let house = self.output_card(
            0,
            "Para la escena completa de OBS, captura la ventana «Adora · Congregación». Es la misma imagen y no duplica el audio.",
            None,
            self.destinations(false, cx),
            cx,
        );
        let timing = s.timer().is_some();
        let stage = self.output_card(
            1,
            "Muestra la letra actual en blanco, la siguiente en azul, el reloj y tus mensajes privados.",
            Some((d.stage_on, Cmd::Stage)),
            col().child(self.destinations(true, cx)).child(self.stepper(
                "stage-size",
                "Tamaño de letra",
                d.text.stage_size,
                Action::Screens(Cmd::StageSize(-8)),
                Action::Screens(Cmd::StageSize(8)),
                cx,
            )),
            cx,
        )
        .when(s.extras[0].is_some(), |el| {
            el.child(rule())
                .child(
                    row()
                        .child(muted("Cuenta regresiva"))
                        .children([5i64, 10, 15].map(|min| {
                            level(self.button(
                                ("countdown", min as usize),
                                format!("{min} min"),
                                false,
                                Action::Screens(Cmd::Timer(min)),
                                cx,
                            ))
                        }))
                        .child(
                            div()
                                .w(px(74.))
                                .child(level_field(&s.minutes)),
                        )
                        .child(level(btn("custom-time", "Iniciar", false, Cmd::CustomTimer, cx)))
                        .child(level(btn(
                            "stopwatch",
                            "Cronómetro",
                            s.stopwatch.is_some(),
                            Cmd::Stopwatch,
                            cx,
                        )))
                        .when(timing, |el| {
                            el.child(level(btn("no-timer", "Quitar", false, Cmd::Timer(0), cx)))
                        }),
                )
                .child(
                    row()
                        .child(
                            div()
                                .flex_1()
                                .child(level_field(&s.message)),
                        )
                        .child(level(btn(
                            "private",
                            "Enviar al retorno",
                            true,
                            Cmd::Message(true),
                            cx,
                        )))
                        .when(!s.sent.is_empty(), |el| {
                            el.child(level(btn(
                                "private-off",
                                "Quitar mensaje",
                                false,
                                Cmd::Message(false),
                                cx,
                            )))
                        }),
                )
        });
        let lower = self.output_card(
            2,
            "Captura la ventana «Adora · OBS Lower Thirds» con transparencia activada. Depende de que la GPU y la captura admitan alfa.",
            Some((d.lower, Cmd::Lower)),
            div()
                .flex()
                .flex_wrap()
                .gap_3()
                .child(self.stepper(
                    "lower-size",
                    "Tamaño de letra",
                    d.lower_size(),
                    Action::Screens(Cmd::LowerSize(-2)),
                    Action::Screens(Cmd::LowerSize(2)),
                    cx,
                ))
                .child(self.toggle(
                    "lower-up",
                    "Elevar texto",
                    d.text.raised,
                    Action::Screens(Cmd::Raised),
                    cx,
                ))
                .child(self.toggle(
                    "lower-shadow",
                    "Sombra",
                    d.text.shadow,
                    Action::Screens(Cmd::Shadow),
                    cx,
                )),
            cx,
        );
        let pending = s.draft != s.saved;
        col()
            .flex_1()
            .p_3()
            .gap_3()
            .child(
                row()
                    .flex_none()
                    .child(icon("screen").size(px(20.)).text_color(rgb(ACCENT)))
                    .child(title("Pantallas").text_size(px(17.)))
                    .child(muted("Elige qué se ve en cada monitor y en OBS"))
                    .child(spacer())
                    .child(self.symbol(
                        "back-out",
                        "close",
                        "Volver",
                        false,
                        Action::Screens(Cmd::Panel),
                        cx,
                    )),
            )
            .child(
                row()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .gap_3()
                    .child(left)
                    .child(
                        col()
                            .id("outputs")
                            .flex_1()
                            .h_full()
                            .overflow_y_scroll()
                            .child(house)
                            .child(stage)
                            .child(lower),
                    ),
            )
            .child(
                row()
                    .flex_none()
                    .when(self.output.is_some(), |el| {
                        el.child(self.button(
                            "close-output",
                            "Cerrar todas las salidas",
                            false,
                            Action::CloseOutput,
                            cx,
                        ))
                    })
                    .child(spacer())
                    .when(pending, |el| {
                        el.child(muted("Cambios sin aplicar").text_color(rgb(0xf7cb71)))
                    })
                    .child(level(btn(
                        "save-routes",
                        "Guardar",
                        false,
                        Cmd::Apply(false),
                        cx,
                    )))
                    .when(self.output.is_none() || pending, |el| {
                        el.child(level(btn(
                            "apply-routes",
                            if self.output.is_some() {
                                "Aplicar salidas"
                            } else {
                                "Guardar y abrir"
                            },
                            true,
                            Cmd::Apply(true),
                            cx,
                        )))
                    }),
            )
    }
}
#[cfg(test)]
mod tests {
    use super::{Config, Display, Scene, auxiliary};

    #[test]
    fn require_unique_connected_outputs() {
        let screen = Display {
            name: "Monitor".into(),
            width: 1920,
            height: 1080,
            x: -1920,
            y: 0,
            ..Default::default()
        };
        let devices = std::slice::from_ref(&screen);
        let mut config = Config {
            house: Some(screen.clone()),
            stage: Some(screen.clone()),
            stage_on: true,
            ..Config::default()
        };
        assert!(config.validate(devices).is_err());
        config.stage_on = false;
        assert!(config.validate(devices).is_ok());
        assert!(config.validate(&[]).is_err());
        assert!(config.validate(&[screen.clone(), screen]).is_err());
    }
    #[test]
    fn legacy_screens_get_independent_output_styles() {
        let mut c: Config =
            serde_json::from_str(r#"{"stage_on":true,"lower":true,"hd":false}"#).unwrap();
        assert_eq!(c.output_style(false).size, 54);
        c.text.raised = true;
        c.text.lower_size = 64;
        assert_eq!(c.output_style(false).vertical, 82);
        assert_eq!(c.output_style(true).size, 142);
        assert_eq!(c.output_style(true).vertical, 50);
    }
    #[test]
    fn private_messages_are_isolated() {
        let source = Scene {
            text: "Actual".into(),
            next_text: "Después".into(),
            audio: true,
            ..Default::default()
        };
        let lower = auxiliary(&source, false, "Privado");
        assert_eq!(lower.text, "Actual");
        assert!(lower.next_text.is_empty() && !lower.audio);
        assert!(
            auxiliary(&source, true, "Privado")
                .next_text
                .contains("Privado")
        );
        assert!(
            auxiliary(
                &Scene {
                    hidden: true,
                    ..source
                },
                false,
                "Privado"
            )
            .visible()
            .is_empty()
        );
    }
}

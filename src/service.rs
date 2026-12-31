use super::*;
use crate::interface::{level, level_field};
use chrono::{Datelike, Days, Months, NaiveDate};
use gpui_component::{
    button::{Button, ButtonVariants},
    input::InputEvent,
    menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem},
    tooltip::Tooltip,
};
use lumina::catalog::normalized;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub enum Entry {
    Song(i64),
    Media(String),
    Verse(usize),
    Heading(String),
}
#[derive(Clone, Default, Serialize, Deserialize)]
struct Plan {
    name: String,
    date: String,
    entries: Vec<Entry>,
}
#[derive(Clone, Serialize, Deserialize)]
struct Plans {
    active: usize,
    items: Vec<Plan>,
}
impl Default for Plans {
    fn default() -> Self {
        Self {
            active: 0,
            items: vec![Plan::named("Domingo")],
        }
    }
}
impl Plan {
    fn named(name: &str) -> Self {
        Self {
            name: name.into(),
            ..Default::default()
        }
    }
    /// The same content for the following week.
    fn repeated(&self) -> Self {
        let date = parse(&self.date).and_then(|d| d.checked_add_days(Days::new(7)));
        Self {
            date: date.map(|d| d.to_string()).unwrap_or_default(),
            ..self.clone()
        }
    }
}
impl Plans {
    fn plan(&self) -> &Plan {
        &self.items[self.active]
    }
    fn change(&mut self) -> &mut Plan {
        &mut self.items[self.active]
    }
    /// Leaves what is dragged where the line shows it: before the row `to`.
    fn insert_before(&mut self, from: usize, to: usize) {
        let single = !matches!(self.plan().entries.get(from), Some(Entry::Heading(_)));
        self.reposition(from, if single && from < to { to - 1 } else { to })
    }
    /// Where the row `at` ends after a change of order.
    fn follow(&self, at: Option<usize>, change: impl FnOnce(&mut Self)) -> Option<usize> {
        let at = at?;
        let mut marks = self.clone();
        for (i, v) in marks.change().entries.iter_mut().enumerate() {
            *v = match v {
                Entry::Heading(_) => Entry::Heading(i.to_string()),
                _ => Entry::Verse(i),
            }
        }
        change(&mut marks);
        marks
            .plan()
            .entries
            .iter()
            .position(|v| *v == Entry::Verse(at))
    }
    /// What comes first, then those without a date and the past ones.
    fn ordered(&self, today: &str) -> Vec<usize> {
        let mut order: Vec<_> = (0..self.items.len()).collect();
        order.sort_by(|&a, &b| {
            let (a, b) = (&self.items[a].date, &self.items[b].date);
            let rank = |d: &str| match d {
                "" => 1,
                d if d >= today => 0,
                _ => 2,
            };
            rank(a)
                .cmp(&rank(b))
                .then_with(|| if rank(a) == 2 { b.cmp(a) } else { a.cmp(b) })
        });
        order
    }
    fn reposition(&mut self, from: usize, to: usize) {
        let entries = &mut self.change().entries;
        if from >= entries.len() || from == to {
            return;
        }
        let heading = matches!(entries[from], Entry::Heading(_));
        let count = if heading {
            1 + entries[from + 1..]
                .iter()
                .take_while(|v| !matches!(v, Entry::Heading(_)))
                .count()
        } else {
            1
        };
        if (from..from + count).contains(&to) {
            return;
        }
        let block: Vec<_> = entries.drain(from..from + count).collect();
        let pos = if to > from && heading { to - count } else { to }.min(entries.len());
        entries.splice(pos..pos, block);
    }
}
#[derive(Clone)]
struct Drag {
    entry: Entry,
    from: Option<usize>,
    label: String,
}
impl Render for Drag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        card().child(self.label.clone())
    }
}
#[derive(Clone, Copy)]
pub enum Cmd {
    /// Put a song at the end of the service, or take it out.
    Song(i64),
    Toggle,
    /// Show the active service beside the workspace.
    Side(bool),
    Period(Period),
    New,
    Duplicate,
    /// Write the name over the title. It is saved with Enter or on leaving.
    Name,
    SaveName,
    Calendar,
    Month(bool),
    Day(u32),
    NoDate,
    Select(usize),
    Add,
    Launch(usize),
    Remove(usize),
    Section,
    RenameSection(usize),
    SaveSection,
    Move(usize, isize),
    Collapse(usize),
    Delete(bool),
    Keep,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Period {
    All,
    Upcoming,
    Past,
}
impl Period {
    fn includes(self, date: &str, today: &str) -> bool {
        match self {
            Self::All => true,
            Self::Upcoming => date >= today,
            Self::Past => !date.is_empty() && date < today,
        }
    }
}
pub struct Services {
    period: Period,
    pub open: bool,
    pub side: bool,
    plans: Plans,
    name: Entity<InputState>,
    naming: bool,
    /// First day of the month on screen while a date is chosen.
    month: Option<NaiveDate>,
    /// Heading whose name is being written.
    heading: Option<usize>,
    scroll: ScrollHandle,
    /// Row that was opened. The same song can be several times in a service.
    at: Option<usize>,
    section: Entity<InputState>,
    query: Entity<InputState>,
    search: Entity<InputState>,
    collapsed: Vec<usize>,
    confirm: bool,
}
impl Services {
    pub fn new(db: &Library, w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let plans = db
            .setting::<Plans>("services")
            .ok()
            .flatten()
            .filter(|p| p.active < p.items.len())
            .unwrap_or_default();
        let query = input("Buscar canto, medio o cita", 1, w, cx);
        let search = input("Nombre o fecha", 1, w, cx);
        cx.observe(&search, |_, _, cx| cx.notify()).detach();
        cx.observe(&query, |_, _, cx| cx.notify()).detach();
        let name = input("Nombre del servicio", 1, w, cx);
        let section = input("Nombre de la sección", 1, w, cx);
        for (field, cmd) in [(&name, Cmd::SaveName), (&section, Cmd::SaveSection)] {
            cx.subscribe_in(field, w, move |this, _, e: &InputEvent, w, cx| {
                if matches!(e, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.act(Action::Service(cmd), w, cx)
                }
            })
            .detach();
        }
        Self {
            open: false,
            side: false,
            period: Period::All,
            plans,
            name,
            naming: false,
            month: None,
            heading: None,
            scroll: ScrollHandle::new(),
            at: None,
            section,
            query,
            search,
            collapsed: vec![],
            confirm: false,
        }
    }
}
const DAYS: [&str; 7] = [
    "Domingo",
    "Lunes",
    "Martes",
    "Miércoles",
    "Jueves",
    "Viernes",
    "Sábado",
];
const MONTHS: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];
fn parse(date: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()
}
fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}
/// The year only appears when it is not the current one.
fn spoken(date: &str, today: NaiveDate, short: bool) -> String {
    let Some(d) = parse(date) else {
        return date.into();
    };
    let month = MONTHS[d.month0() as usize];
    let mut text = if short {
        format!("{} {}", d.day(), &month[..3])
    } else {
        let day = DAYS[d.weekday().num_days_from_sunday() as usize];
        format!("{day} {} de {month}", d.day())
    };
    if d.year() != today.year() {
        text += &format!("{} {}", if short { "" } else { " de" }, d.year());
    }
    text
}
impl Workspace {
    fn current_entry(&self) -> Option<Entry> {
        match self.page {
            Page::Home => self.selected.map(|i| Entry::Song(self.songs[i].id)),
            Page::Bible => Some(Entry::Verse(self.reader.cursor)),
            Page::Media => self
                .gallery
                .selected
                .map(|i| Entry::Media(self.gallery.items[i].hash.clone())),
            _ => None,
        }
    }
    fn entry_name(&self, v: &Entry) -> String {
        match v {
            Entry::Song(id) => self
                .songs
                .iter()
                .find(|s| s.id == *id)
                .map(|s| s.title.clone()),
            Entry::Media(hash) => self
                .gallery
                .items
                .iter()
                .find(|m| m.hash == *hash)
                .map(|m| m.name.clone()),
            Entry::Verse(i) => self
                .reader
                .bible
                .verses
                .get(*i)
                .map(|_| self.reader.bible.reference(*i)),
            Entry::Heading(name) => Some(name.clone()),
        }
        .unwrap_or_else(|| "Recurso no disponible".into())
    }
    pub fn in_service(&self, id: i64) -> bool {
        let song = Entry::Song(id);
        self.services.plans.plan().entries.contains(&song)
    }
    /// How many services have this element.
    pub fn services_with(&self, entry: &Entry) -> usize {
        let plans = self.services.plans.items.iter();
        plans.filter(|p| p.entries.contains(entry)).count()
    }
    pub fn forget_entry(&mut self, entry: &Entry) {
        if self.services_with(entry) == 0 {
            return;
        }
        let mut plans = self.services.plans.clone();
        for plan in &mut plans.items {
            plan.entries.retain(|v| v != entry);
        }
        self.services.at = None;
        self.commit_plans(plans);
    }
    fn commit_plans(&mut self, plans: Plans) {
        if let Err(e) = self.db.store("services", &plans) {
            self.notice = e;
            return;
        }
        let service = &mut self.services;
        if service.plans.active != plans.active
            || service.plans.plan().entries != plans.plan().entries
        {
            service.collapsed.clear();
        }
        if service.plans.active != plans.active {
            service.at = None;
        }
        service.plans = plans;
        service.confirm = false;
    }
    /// Keeps what was being written before doing anything else.
    fn settle_names(&mut self, cx: &mut Context<Self>) {
        let service = &mut self.services;
        let naming = std::mem::take(&mut service.naming);
        let heading = service.heading.take();
        let mut plans = service.plans.clone();
        let mut changed = false;
        if naming {
            let name = service.name.read(cx).value().trim().to_owned();
            changed = !name.is_empty() && name != plans.plan().name;
            if changed {
                plans.change().name = name;
            }
        }
        if let Some(i) = heading {
            let name = service.section.read(cx).value().trim().to_owned();
            if let Some(Entry::Heading(old)) = plans.change().entries.get_mut(i)
                && !name.is_empty()
                && *old != name
            {
                *old = name;
                changed = true;
            }
        }
        if changed {
            self.commit_plans(plans);
        }
    }
    fn write_name(&mut self, empty: bool, w: &mut Window, cx: &mut Context<Self>) {
        let value = if empty {
            String::new()
        } else {
            self.services.plans.plan().name.clone()
        };
        self.services.naming = true;
        self.services.month = None;
        self.services.name.update(cx, |v, cx| {
            v.set_value(value, w, cx);
            v.focus(w, cx)
        });
    }
    fn write_heading(&mut self, i: usize, value: String, w: &mut Window, cx: &mut Context<Self>) {
        self.services.heading = Some(i);
        self.services.section.update(cx, |v, cx| {
            v.set_value(value, w, cx);
            v.focus(w, cx)
        });
    }
    fn drop_service(&mut self, d: &Drag, to: usize, cx: &mut Context<Self>) {
        self.settle_names(cx);
        let mut plans = self.services.plans.clone();
        if let Some(from) = d.from {
            self.services.at = plans.follow(self.services.at, |p| p.insert_before(from, to));
            plans.insert_before(from, to)
        } else {
            let entries = &mut plans.change().entries;
            let to = to.min(entries.len());
            entries.insert(to, d.entry.clone());
            if let Some(at) = self.services.at.as_mut().filter(|at| **at >= to) {
                *at += 1;
            }
        }
        self.commit_plans(plans);
        cx.notify();
    }
    pub fn service_action(&mut self, cmd: Cmd, w: &mut Window, cx: &mut Context<Self>) {
        self.settle_names(cx);
        let mut plans = self.services.plans.clone();
        self.services.confirm = false;
        match cmd {
            Cmd::Period(period) => {
                self.services.period = period;
                return;
            }
            Cmd::Side(on) => {
                self.services.side = on;
                return;
            }
            Cmd::Toggle => {
                self.services.open = !self.services.open;
                self.services.month = None;
                return;
            }
            Cmd::SaveName | Cmd::SaveSection | Cmd::Keep => return,
            Cmd::Name => {
                self.write_name(false, w, cx);
                return;
            }
            Cmd::New | Cmd::Duplicate => {
                plans.items.push(if matches!(cmd, Cmd::New) {
                    Plan::named("Servicio nuevo")
                } else {
                    plans.plan().repeated()
                });
                plans.active = plans.items.len() - 1;
                self.commit_plans(plans);
                self.services.month = None;
                self.services.side = true;
                self.write_name(matches!(cmd, Cmd::New), w, cx);
                return;
            }
            Cmd::Calendar => {
                self.services.month = match self.services.month {
                    Some(_) => None,
                    None => parse(&plans.plan().date).unwrap_or_else(today).with_day(1),
                };
                return;
            }
            Cmd::Month(next) => {
                let one = Months::new(1);
                self.services.month = self.services.month.and_then(|m| {
                    if next {
                        m.checked_add_months(one)
                    } else {
                        m.checked_sub_months(one)
                    }
                });
                return;
            }
            Cmd::Day(day) => {
                let Some(date) = self.services.month.and_then(|m| m.with_day(day)) else {
                    return;
                };
                plans.change().date = date.to_string();
                self.services.month = None;
            }
            Cmd::NoDate => {
                plans.change().date.clear();
                self.services.month = None;
            }
            Cmd::Delete(sure) => {
                if !sure {
                    self.services.confirm = true;
                    return;
                }
                let gone = plans.items.remove(plans.active);
                if plans.items.is_empty() {
                    plans = Plans::default();
                }
                let now = today().to_string();
                plans.active = plans.ordered(&now)[0];
                self.services.month = None;
                self.notice = format!(
                    "Se eliminó «{}». Los cantos y videos siguen ahí.",
                    gone.name
                );
            }
            Cmd::Select(i) => {
                plans.active = i;
                self.services.month = None;
            }
            Cmd::Add => {
                if let Some(v) = self.current_entry() {
                    plans.change().entries.push(v);
                    self.notice = format!("Añadido a {}", plans.plan().name);
                } else {
                    self.notice = "Selecciona un elemento primero.".into();
                    return;
                }
            }
            Cmd::Song(id) => {
                // The same button takes it out again.
                let song = Entry::Song(id);
                let entries = &mut plans.change().entries;
                if let Some(i) = entries.iter().rposition(|e| *e == song) {
                    entries.remove(i);
                } else {
                    entries.push(song);
                }
            }
            Cmd::Section => {
                let at = plans.plan().entries.len();
                plans
                    .change()
                    .entries
                    .push(Entry::Heading("Sección".into()));
                self.commit_plans(plans);
                self.services.scroll.scroll_to_bottom();
                self.write_heading(at, String::new(), w, cx);
                return;
            }
            Cmd::RenameSection(i) => {
                if let Some(Entry::Heading(name)) = plans.plan().entries.get(i) {
                    self.write_heading(i, name.clone(), w, cx);
                }
                return;
            }
            Cmd::Collapse(i) => {
                let c = &mut self.services.collapsed;
                if c.contains(&i) {
                    c.retain(|v| *v != i)
                } else {
                    c.push(i)
                }
                return;
            }
            Cmd::Move(i, delta) => {
                let items = &plans.plan().entries;
                let target = if matches!(items[i], Entry::Heading(_)) {
                    if delta < 0 {
                        (0..i)
                            .rev()
                            .find(|&k| matches!(items[k], Entry::Heading(_)))
                            .unwrap_or(0)
                    } else {
                        (i + 1..items.len())
                            .filter(|&k| matches!(items[k], Entry::Heading(_)))
                            .nth(1)
                            .unwrap_or(items.len())
                    }
                } else {
                    i.saturating_add_signed(delta)
                };
                self.services.at = plans.follow(self.services.at, |p| p.reposition(i, target));
                plans.reposition(i, target)
            }
            Cmd::Remove(i) => {
                let name = self.entry_name(&plans.plan().entries[i]);
                plans.change().entries.remove(i);
                self.services.at = match self.services.at {
                    Some(at) if at == i => None,
                    Some(at) if at > i => Some(at - 1),
                    at => at,
                };
                self.notice = format!("Se quitó «{name}» del servicio.");
            }
            Cmd::Launch(i) => {
                let action = match &plans.plan().entries[i] {
                    Entry::Song(id) => self
                        .songs
                        .iter()
                        .position(|s| s.id == *id)
                        .map(Action::Open),
                    Entry::Media(hash) => self
                        .gallery
                        .items
                        .iter()
                        .position(|m| m.hash == *hash)
                        .map(|n| Action::Gallery(gallery::Command::Select(n))),
                    Entry::Verse(n) if *n < self.reader.bible.verses.len() => {
                        Some(Action::Bible(reader::Command::Browse(*n)))
                    }
                    _ => None,
                };
                let Some(action) = action else {
                    self.notice = "Recurso no disponible.".into();
                    return;
                };
                self.services.at = Some(i);
                self.services.open = false;
                self.services.side = true;
                self.page = match action {
                    Action::Open(_) => Page::Home,
                    Action::Gallery(_) => Page::Media,
                    _ => Page::Bible,
                };
                self.act(action, w, cx);
                return;
            }
        }
        self.commit_plans(plans);
    }
    /// Menu that does its things on the workspace.
    fn chooser(
        cx: &mut Context<Self>,
    ) -> impl Fn(SharedString, Cmd) -> PopupMenuItem + 'static + use<> {
        let view = cx.entity().downgrade();
        move |label, cmd| {
            let view = view.clone();
            PopupMenuItem::new(label).on_click(move |_, w, cx| {
                view.update(cx, |this, cx| this.act(Action::Service(cmd), w, cx))
                    .ok();
            })
        }
    }
    fn services_menu(
        &self,
        cx: &mut Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static + use<>
    {
        let plans = &self.services.plans;
        let now = today();
        let list: Vec<(usize, SharedString, bool)> = plans
            .ordered(&now.to_string())
            .into_iter()
            .map(|i| {
                let p = &plans.items[i];
                let label = if p.date.is_empty() {
                    p.name.clone()
                } else {
                    format!("{} · {}", p.name, spoken(&p.date, now, true))
                };
                (i, label.into(), i == plans.active)
            })
            .collect();
        let item = Self::chooser(cx);
        move |menu, _, _| {
            // The rest are in Organizar, with a search field.
            let mut menu = menu.min_w(px(210.)).max_w(px(320.)).label("Servicios");
            for (i, label, on) in list.iter().take(10) {
                menu = menu.item(item(label.clone(), Cmd::Select(*i)).checked(*on));
            }
            if list.len() > 10 {
                menu = menu.item(item("Ver todos…".into(), Cmd::Toggle));
            }
            menu.separator()
                .item(item("Nuevo servicio".into(), Cmd::New))
                .item(item("Duplicar este servicio".into(), Cmd::Duplicate))
                .separator()
                .item(item("Cambiar el nombre".into(), Cmd::Name))
                .item(item("Eliminar…".into(), Cmd::Delete(false)))
        }
    }
    fn entry_menu(
        &self,
        i: usize,
        cx: &mut Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static + use<>
    {
        let entries = &self.services.plans.plan().entries;
        let heading = matches!(entries[i], Entry::Heading(_));
        let name = self.entry_name(&entries[i]);
        let last = if heading {
            !entries[i + 1..]
                .iter()
                .any(|v| matches!(v, Entry::Heading(_)))
        } else {
            i + 1 == entries.len()
        };
        let item = Self::chooser(cx);
        move |menu, _, _| {
            let menu = menu.min_w(px(200.)).max_w(px(320.)).label(name.clone());
            let menu = if heading {
                menu.item(item("Cambiar el nombre".into(), Cmd::RenameSection(i)))
            } else {
                menu.item(item("Abrir".into(), Cmd::Launch(i)))
            };
            menu.separator()
                .item(item("Subir".into(), Cmd::Move(i, -1)).disabled(i == 0))
                .item(item("Bajar".into(), Cmd::Move(i, 1)).disabled(last))
                .separator()
                .item(item(
                    if heading {
                        "Quitar el título de la sección"
                    } else {
                        "Quitar del servicio"
                    }
                    .into(),
                    Cmd::Remove(i),
                ))
        }
    }
    fn calendar(&self, month: NaiveDate, cx: &mut Context<Self>) -> Div {
        let chosen = parse(&self.services.plans.plan().date);
        let now = today();
        let name = MONTHS[month.month0() as usize];
        let title = format!(
            "{}{} {}",
            name[..1].to_uppercase(),
            &name[1..],
            month.year()
        );
        let cell = || div().flex_1().flex().items_center().justify_center();
        let mut view = col()
            .flex_none()
            .w_full()
            .max_w(px(260.))
            .gap(px(2.))
            .p(px(6.))
            .rounded_md()
            .border_1()
            .border_color(rgb(EDGE))
            .bg(rgb(0x0e1523))
            .child(
                row()
                    .child(self.symbol(
                        "month-prev",
                        "left",
                        "Mes anterior",
                        false,
                        Action::Service(Cmd::Month(false)),
                        cx,
                    ))
                    .child(div().flex_1().text_center().child(title))
                    .child(self.symbol(
                        "month-next",
                        "right",
                        "Mes siguiente",
                        false,
                        Action::Service(Cmd::Month(true)),
                        cx,
                    )),
            )
            .child(row().gap_0().children(DAYS.map(|d| {
                cell()
                    .text_size(px(10.))
                    .text_color(rgb(MUTED))
                    .child(d.chars().next().unwrap_or_default().to_string())
            })));
        let first = month.weekday().num_days_from_sunday() as i64;
        let count = month
            .checked_add_months(Months::new(1))
            .map_or(31, |next| (next - month).num_days());
        for week in 0..(first + count + 6) / 7 {
            view = view.child(row().gap_0().children((0..7).map(|day| {
                let n = week * 7 + day - first + 1;
                if n < 1 || n > count {
                    return cell().into_any_element();
                }
                let date = month.with_day(n as u32);
                let on = date == chosen && date.is_some();
                cell()
                    .id(("day", n as usize))
                    .h(px(24.))
                    .rounded_sm()
                    .cursor_pointer()
                    .border_1()
                    .border_color(if date == Some(now) {
                        rgb(ACCENT)
                    } else {
                        rgba(0)
                    })
                    .when(on, |el| el.bg(rgb(BLUE)))
                    .hover(|el| el.bg(rgb(if on { BLUE } else { 0x172136 })))
                    .child(n.to_string())
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.act(Action::Service(Cmd::Day(n as u32)), w, cx)
                    }))
                    .into_any_element()
            })));
        }
        if chosen.is_some() {
            view = view.child(
                self.button(
                    "no-date",
                    "Dejar sin fecha",
                    false,
                    Action::Service(Cmd::NoDate),
                    cx,
                )
                .mt_1()
                .text_center(),
            );
        }
        view
    }
    /// Name, date and menu of the service, the same in the column and in Organizar.
    fn service_header(&self, cx: &mut Context<Self>) -> Div {
        let service = &self.services;
        let plan = service.plans.plan();
        let menu = Button::new("service-menu")
            .ghost()
            .h(px(28.))
            .px(px(6.))
            .child(icon("down").size(px(12.)))
            .dropdown_menu(self.services_menu(cx));
        let name = if service.naming {
            div()
                .flex_1()
                .min_w_0()
                .child(level_field(&service.name))
                .into_any_element()
        } else {
            row()
                .id("service-name")
                .flex_1()
                .min_w_0()
                .h(px(32.))
                .px_1()
                .rounded_sm()
                .cursor_pointer()
                .group("name")
                .hover(|el| el.bg(rgb(0x172136)))
                .tooltip(|w, cx| Tooltip::new("Cambiar el nombre").build(w, cx))
                .on_click(cx.listener(|this, _, w, cx| this.act(Action::Service(Cmd::Name), w, cx)))
                .child(title(plan.name.clone()).min_w_0().truncate())
                .child(
                    icon("edit")
                        .size(px(11.))
                        .text_color(rgb(MUTED))
                        .invisible()
                        .group_hover("name", |el| el.visible()),
                )
                .into_any_element()
        };
        let mut head =
            col()
                .flex_none()
                .gap_1()
                .child(row().gap_1().child(name).child(menu))
                .child(
                    row()
                        .id("service-date")
                        .h(px(24.))
                        .px_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .hover(|el| el.bg(rgb(0x172136)))
                        .on_click(cx.listener(|this, _, w, cx| {
                            this.act(Action::Service(Cmd::Calendar), w, cx)
                        }))
                        .child(icon("calendar").size(px(12.)).text_color(rgb(MUTED)))
                        .child(
                            muted(if plan.date.is_empty() {
                                "Poner fecha".into()
                            } else {
                                spoken(&plan.date, today(), false)
                            })
                            .min_w_0()
                            .truncate(),
                        ),
                );
        if let Some(month) = service.month {
            head = head.child(self.calendar(month, cx));
        }
        if service.confirm {
            head = head.child(
                col()
                    .p_2()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(0x7a3340))
                    .child(
                        div()
                            .whitespace_normal()
                            .child(format!("¿Eliminar «{}»?", plan.name)),
                    )
                    .child(
                        row()
                            .child(self.button(
                                "delete-yes",
                                "Eliminar",
                                false,
                                Action::Service(Cmd::Delete(true)),
                                cx,
                            ))
                            .child(self.button(
                                "delete-no",
                                "Cancelar",
                                false,
                                Action::Service(Cmd::Keep),
                                cx,
                            )),
                    ),
            );
        }
        head
    }
    /// Rows of the active service: click opens, drag sorts, right click has the rest.
    fn service_rows(&self, full: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let service = &self.services;
        let plan = service.plans.plan();
        let current = self.current_entry();
        // Only one row: the one that was opened or, failing that, the first copy.
        let current = current.and_then(|v| {
            service
                .at
                .filter(|&i| plan.entries.get(i) == Some(&v))
                .or_else(|| plan.entries.iter().position(|e| *e == v))
        });
        let line = |el: StyleRefinement| el.border_t_2().border_color(rgb(ACCENT));
        let mut list = col()
            .id("service-rows")
            .track_scroll(&service.scroll)
            .overflow_y_scroll()
            .flex_1()
            .min_h_0()
            .gap(px(if full { 2. } else { 0. }));
        let mut hidden = false;
        for (i, v) in plan.entries.iter().enumerate() {
            let heading = matches!(v, Entry::Heading(_));
            if heading {
                hidden = service.collapsed.contains(&i);
            } else if hidden {
                continue;
            }
            if service.heading == Some(i) {
                list = list.child(
                    div()
                        .flex_none()
                        .py_1()
                        .child(level_field(&service.section)),
                );
                continue;
            }
            let symbol = match v {
                Entry::Heading(_) if hidden => "right",
                Entry::Heading(_) => "down",
                Entry::Song(_) => "songs",
                Entry::Media(_) => "film",
                Entry::Verse(_) => "bible",
            };
            let label = self.entry_name(v);
            let drag = Drag {
                entry: v.clone(),
                from: Some(i),
                label: label.clone(),
            };
            let el = self
                .entry(
                    ("service-row", i),
                    symbol,
                    if heading { MUTED } else { 0xf3f5fb },
                    label,
                    !full && !heading && current == Some(i),
                    Action::Service(if heading {
                        Cmd::Collapse(i)
                    } else {
                        Cmd::Launch(i)
                    }),
                    cx,
                )
                .group("row")
                .when(full, |el| el.h(px(30.)).bg(rgb(BG)))
                .when(heading, |el| {
                    el.mt_1().font_weight(FontWeight::SEMIBOLD).bg(rgb(if full {
                        0x172136
                    } else {
                        BG
                    }))
                })
                .when(full, |el| {
                    el.child(
                        div()
                            .id(("row-remove", i))
                            .flex_none()
                            .p_1()
                            .rounded_sm()
                            .invisible()
                            .group_hover("row", |el| el.visible())
                            .hover(|el| el.bg(rgb(EDGE)))
                            .tooltip(|w, cx| Tooltip::new("Quitar del servicio").build(w, cx))
                            .child(icon("close").size(px(11.)))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                cx.stop_propagation();
                                this.act(Action::Service(Cmd::Remove(i)), w, cx)
                            })),
                    )
                })
                .on_drag(drag, |d, _, _, cx| cx.new(|_| d.clone()))
                .drag_over::<Drag>(move |el, _, _, _| line(el))
                .on_drop(cx.listener(move |this, d: &Drag, _, cx| {
                    cx.stop_propagation();
                    this.drop_service(d, i, cx)
                }));
            list = list.child(
                div()
                    .flex_none()
                    .w_full()
                    .child(el.context_menu(self.entry_menu(i, cx))),
            );
        }
        let end = plan.entries.len();
        list.child(
            div()
                .id("service-end")
                .flex_1()
                .min_h(px(28.))
                .drag_over::<Drag>(move |el, _, _, _| line(el))
                .on_drop(cx.listener(move |this, d: &Drag, _, cx| this.drop_service(d, end, cx)))
                .when(end == 0, |el| {
                    el.child(
                        muted(if full {
                            "Haz clic en algo de la Biblioteca o arrástralo hasta aquí."
                        } else {
                            "Elige un canto, un video o una cita y pulsa «Añadir»."
                        })
                        .p_2()
                        .whitespace_normal(),
                    )
                }),
        )
    }
    /// Active service in the left column. A click prepares, it never projects.
    pub fn service_side(&self, cx: &mut Context<Self>) -> Div {
        studio::sidebar()
            .child(self.library_tabs(cx))
            .child(self.service_header(cx))
            .child(rule())
            .child(self.service_rows(false, cx))
            .child(
                row()
                    .flex_none()
                    .child(
                        self.tool(
                            "side-add",
                            "plus",
                            "Añadir",
                            true,
                            Action::Service(Cmd::Add),
                            cx,
                        )
                        .flex_1()
                        .py(px(5.)),
                    )
                    .child(
                        self.tool(
                            "side-plan",
                            "plan",
                            "Organizar",
                            false,
                            Action::Service(Cmd::Toggle),
                            cx,
                        )
                        .flex_1()
                        .py(px(5.)),
                    ),
            )
    }
    pub fn service_view(&self, cx: &mut Context<Self>) -> Div {
        let service = &self.services;
        let plans = &service.plans;
        let plan = plans.plan();
        let mut left = col()
            .id("saved-services")
            .overflow_y_scroll()
            .gap_1()
            .flex_1();
        let needle = normalized(&service.search.read(cx).value());
        let now = today();
        let today = now.to_string();
        let mut empty = true;
        for i in plans.ordered(&today) {
            let p = &plans.items[i];
            let date = spoken(&p.date, now, true);
            let long = spoken(&p.date, now, false);
            if !service.period.includes(&p.date, &today)
                || !normalized(&format!("{} {date} {long} {}", p.name, p.date)).contains(&needle)
            {
                continue;
            }
            empty = false;
            left = left.child(
                self.entry(
                    ("service", i),
                    "plan",
                    0xf3f5fb,
                    p.name.clone(),
                    plans.active == i,
                    Action::Service(Cmd::Select(i)),
                    cx,
                )
                .h(px(28.))
                .child(
                    div()
                        .flex_none()
                        .text_size(px(11.))
                        .text_color(rgb(0xb4c0d6))
                        .child(date),
                ),
            )
        }
        if empty {
            left = left.child(muted("Sin servicios en esta vista"));
        }
        let left = card()
            .w(px(238.))
            .h_full()
            .gap_2()
            .child(
                row()
                    .flex_none()
                    .child(title("Servicios"))
                    .child(spacer())
                    .child(self.tool(
                        "new-service",
                        "plus",
                        "Nuevo",
                        false,
                        Action::Service(Cmd::New),
                        cx,
                    )),
            )
            .child(level_field(&service.search))
            .child(
                Self::segments().children(
                    [
                        ("all", "Todos", Period::All),
                        ("next", "Próximos", Period::Upcoming),
                        ("past", "Pasados", Period::Past),
                    ]
                    .into_iter()
                    .map(|(id, label, period)| {
                        self.segment(
                            id,
                            label,
                            service.period == period,
                            Action::Service(Cmd::Period(period)),
                            cx,
                        )
                    }),
                ),
            )
            .child(left);
        let q = normalized(&service.query.read(cx).value());
        let mut sources = Vec::new();
        if !q.is_empty() {
            sources.extend(
                self.reader
                    .bible
                    .search(&q)
                    .into_iter()
                    // Leaves room for the songs and files that follow.
                    .take(60)
                    .map(Entry::Verse),
            );
        }
        sources.extend(
            self.songs
                .iter()
                .filter(|s| s.matches(&q))
                .map(|s| Entry::Song(s.id)),
        );
        sources.extend(
            self.gallery
                .items
                .iter()
                .filter(|m| normalized(&m.name).contains(&q))
                .map(|m| Entry::Media(m.hash.clone())),
        );
        let mut library = col()
            .id("service-library")
            .overflow_y_scroll()
            .flex_1()
            .gap_1();
        for (i, entry) in sources.into_iter().take(150).enumerate() {
            let label = self.entry_name(&entry);
            let symbol = match entry {
                Entry::Song(_) => "songs",
                Entry::Media(_) => "film",
                _ => "bible",
            };
            let drag = Drag {
                entry,
                label: label.clone(),
                from: None,
            };
            let add = drag.clone();
            library = library.child(
                row()
                    .id(("source-item", i))
                    .flex_none()
                    .h(px(28.))
                    .px_2()
                    .rounded_md()
                    .bg(rgb(BG))
                    .cursor_pointer()
                    .hover(|el| el.bg(rgb(0x172136)))
                    .child(icon(symbol).size(px(13.)).text_color(rgb(MUTED)))
                    .child(div().flex_1().min_w_0().truncate().child(label))
                    .child(icon("plus").size(px(11.)).text_color(rgb(MUTED)))
                    .on_drag(drag, |d, _, _, cx| cx.new(|_| d.clone()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let end = this.services.plans.plan().entries.len();
                        this.drop_service(&add, end, cx)
                    })),
            );
        }
        let mid = card()
            .w(px(258.))
            .h_full()
            .child(title("Biblioteca"))
            .child(level_field(&service.query))
            .child(muted("Haz clic o arrastra para añadir"))
            .child(library);
        let count = plan
            .entries
            .iter()
            .filter(|v| !matches!(v, Entry::Heading(_)))
            .count();
        let right = card()
            .h_full()
            .flex_1()
            .min_w_0()
            .child(
                row()
                    .flex_none()
                    .items_start()
                    .child(self.service_header(cx).flex_1().min_w_0())
                    .child(level(self.button(
                        "section",
                        "+ Sección",
                        false,
                        Action::Service(Cmd::Section),
                        cx,
                    )))
                    .child(level(self.button(
                        "plan-done",
                        "Listo",
                        true,
                        Action::Service(Cmd::Toggle),
                        cx,
                    ))),
            )
            .child(rule())
            .child(self.service_rows(true, cx))
            .child(
                muted(format!(
                    "{count} {} · Arrastra para ordenar, clic derecho para más opciones. Todo se guarda solo.",
                    if count == 1 { "elemento" } else { "elementos" }
                ))
                .flex_none()
                .truncate(),
            );
        row()
            .flex_1()
            .min_h_0()
            .p_2()
            .child(left)
            .child(mid)
            .child(right)
    }
}
#[cfg(test)]
mod tests {
    use super::{Entry, Plan, Plans, parse, spoken};
    #[test]
    fn empty_heading_moves_without_taking_the_following_section() {
        let mut plans = Plans::default();
        let a = Entry::Heading("A".into());
        let b = Entry::Heading("B".into());
        let c = Entry::Heading("C".into());
        plans.change().entries = vec![a.clone(), b.clone(), Entry::Song(1), c.clone()];
        plans.reposition(0, 3);
        assert_eq!(plans.plan().entries, vec![b, Entry::Song(1), a, c]);
    }
    #[test]
    fn service_dates() {
        let today = "2027-01-01";
        assert!(super::Period::Upcoming.includes(today, today));
        assert!(super::Period::Past.includes("2026-12-31", today));
        assert!(!super::Period::Past.includes("", today));
        assert!(super::Period::All.includes("", today));
    }
    #[test]
    fn service_order() {
        assert!(parse("2028-02-29").is_some());
        assert!(parse("2027-02-29").is_none());
        let mut plans = Plans::default();
        plans.change().entries = vec![
            Entry::Heading("A".into()),
            Entry::Song(1),
            Entry::Heading("B".into()),
            Entry::Verse(2),
        ];
        plans.reposition(0, 4);
        assert_eq!(plans.plan().entries[0], Entry::Heading("B".into()));
        assert_eq!(plans.plan().entries[3], Entry::Song(1));
    }
    #[test]
    fn a_row_lands_where_the_line_was() {
        let mut plans = Plans::default();
        plans.change().entries = (1..=4).map(Entry::Song).collect();
        plans.insert_before(0, 2);
        let ids = |p: &Plans| p.plan().entries.clone();
        assert_eq!(ids(&plans), [2, 1, 3, 4].map(Entry::Song));
        plans.insert_before(0, 4);
        assert_eq!(ids(&plans), [1, 3, 4, 2].map(Entry::Song));
        plans.insert_before(3, 0);
        assert_eq!(ids(&plans), [2, 1, 3, 4].map(Entry::Song));
        plans.insert_before(1, 2);
        assert_eq!(ids(&plans), [2, 1, 3, 4].map(Entry::Song));
    }
    #[test]
    fn the_opened_copy_keeps_its_mark() {
        let mut plans = Plans::default();
        plans.change().entries = vec![Entry::Song(9); 4];
        assert_eq!(plans.follow(Some(2), |p| p.insert_before(2, 0)), Some(0));
        assert_eq!(plans.follow(Some(2), |p| p.insert_before(0, 4)), Some(1));
        assert_eq!(plans.follow(None, |p| p.insert_before(0, 4)), None);
    }
    #[test]
    fn dates_are_spoken_sorted_and_repeated() {
        let now = parse("2026-12-30").unwrap();
        assert_eq!(spoken("2026-12-27", now, false), "Domingo 27 de diciembre");
        assert_eq!(
            spoken("2027-01-03", now, false),
            "Domingo 3 de enero de 2027"
        );
        assert_eq!(spoken("2027-01-03", now, true), "3 ene 2027");
        assert_eq!(spoken("", now, true), "");
        let plan = |date: &str| Plan {
            date: date.into(),
            ..Plan::named("A")
        };
        assert_eq!(plan("2026-12-27").repeated().date, "2027-01-03");
        assert_eq!(plan("").repeated().date, "");
        let plans = Plans {
            active: 0,
            items: ["2026-12-20", "", "2027-01-10", "2026-12-27", "2027-01-03"]
                .map(plan)
                .into(),
        };
        assert_eq!(plans.ordered("2026-12-30"), [4, 2, 1, 3, 0]);
    }
}

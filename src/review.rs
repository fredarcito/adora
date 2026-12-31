//! Debug only. Drives the real window from a text file to capture and review it.
//! Every line appended to the file named by LUMINA_REVIEW runs one action.
use super::*;

fn parse(line: &str) -> Option<Action> {
    let mut words = line.split_whitespace();
    let name = words.next()?;
    let n = words.next().and_then(|v| v.parse::<usize>().ok());
    let i = n.unwrap_or(0);
    Some(match name {
        "songs" => Action::Page(Page::Home),
        "media" => Action::Page(Page::Media),
        "trim" => Action::Gallery(gallery::Command::Trim(i)),
        "bible" => Action::Bible(reader::Command::Search),
        "open" => Action::Open(i),
        "select" => Action::Select(i),
        "section" => Action::Section(n),
        "project" => Action::Project,
        "step" => Action::Step(i == 0),
        "close" => Action::CloseOutput,
        "black" => Action::Black,
        "hide" => Action::Hide,
        "freeze" => Action::Freeze,
        "moving" => Action::Moving,
        "eye" => Action::LayerEye(i as u8),
        "menu" => Action::Menu,
        "logo" => Action::Gallery(gallery::Command::Logo(i)),
        "show-logo" => Action::Gallery(gallery::Command::ShowLogo),
        "hide-logo" => Action::Gallery(gallery::Command::HideLogo),
        "monitor" => Action::Monitor(i),
        "verse" => Action::Bible(reader::Command::Project(i)),
        "rename-version" => Action::Bible(reader::Command::Rename(i)),
        "save-name" => Action::Bible(reader::Command::SaveName),
        "choose" => Action::Bible(reader::Command::Choose(i)),
        "versions" => Action::Bible(reader::Command::Pick(reader::Picker::Version)),
        "remove-version" => Action::Bible(reader::Command::Remove(i)),
        "books" => Action::Bible(reader::Command::Pick(reader::Picker::Book)),
        "chapters" => Action::Bible(reader::Command::Pick(reader::Picker::Chapter)),
        "verses" => Action::Bible(reader::Command::Pick(reader::Picker::Verse)),
        "tab" => Action::Bible(reader::Command::LookTab(i > 0)),
        "look" => Action::Bible(reader::Command::Pick(reader::Picker::Look)),
        "fetch" => Action::Bible(reader::Command::Fetch(i)),
        "version" => Action::Bible(reader::Command::Version(i)),
        "browse" => Action::Bible(reader::Command::Browse(i)),
        "testament" => Action::Bible(reader::Command::Testament(i > 0)),
        "file" => Action::Gallery(gallery::Command::Select(i)),
        "frame" => Action::Gallery(gallery::Command::Frame(
            i,
            match words.next() {
                Some("fill") => crate::projector::Framing::Fill,
                Some("stretch") => crate::projector::Framing::Stretch,
                _ => Default::default(),
            },
        )),
        "folder" => Action::Gallery(gallery::Command::Folder(i)),
        "table" => Action::Gallery(gallery::Command::Table(i > 0)),
        "show" => Action::Gallery(gallery::Command::Project),
        "scene" => Action::Gallery(gallery::Command::Landscape(i)),
        "text" => Action::Gallery(gallery::Command::Restore),
        "play" => Action::Queue(queue::Cmd::Play(i)),
        "rows" => Action::Queue(queue::Cmd::Table(i > 0)),
        "pick" => Action::Queue(queue::Cmd::Pick(i)),
        "next-clip" => Action::Queue(queue::Cmd::Next(true)),
        "hold" => Action::HoldPreview,
        "unselect" => Action::Gallery(gallery::Command::Unselect),
        "pictures" => Action::Studio(studio::Cmd::Images),
        "mute" => Action::Queue(queue::Cmd::Mute),
        "back" => Action::Gallery(gallery::Command::Background(i)),
        "queue-folder" => Action::Queue(queue::Cmd::Folder(i)),
        "screens" => Action::Screens(screens::Cmd::Panel),
        "house" => Action::Screens(screens::Cmd::PickHouse(n)),
        "return" => Action::Screens(screens::Cmd::PickStage(n)),
        "return-off" => Action::Screens(screens::Cmd::Stage),
        "lower" => Action::Screens(screens::Cmd::Lower),
        "identify" => Action::Screens(screens::Cmd::Identify(i)),
        "card" => Action::Screens(screens::Cmd::Card(i)),
        "apply" => Action::Screens(screens::Cmd::Apply(true)),
        "stopwatch" => Action::Screens(screens::Cmd::Stopwatch),
        "topic" => Action::Topic(topic::Cmd::Window),
        "ai" => Action::Provider(provider::Cmd::Panel),
        "engine" => Action::Provider(provider::Cmd::Tab(match i {
            0 => Engine::Offline,
            1 => Engine::Local,
            _ => Engine::Cloud,
        })),
        "preset" => Action::Provider(provider::Cmd::Preset(i)),
        "connect" => Action::Provider(provider::Cmd::Save),
        "other" => Action::Provider(provider::Cmd::Change),
        "use-engine" => Action::Provider(provider::Cmd::Use),
        "hit" => Action::Studio(studio::Cmd::Use(false, i)),
        "bring" => Action::Studio(studio::Cmd::Bring),
        "online" => Action::Studio(studio::Cmd::Online(i > 0)),
        "other-lyrics" => Action::Studio(studio::Cmd::OtherLyrics),
        "find" => Action::Studio(studio::Cmd::Catalog),
        "case" => Action::Studio(studio::Cmd::Case(i as u8)),
        "full" => Action::Studio(studio::Cmd::Full),
        "filter" => Action::Studio(studio::Cmd::Filter(i)),
        "remove" => Action::Remove(remove::Cmd::Ask(i)),
        "remove-file" => Action::Remove(remove::Cmd::AskFile(i)),
        "remove-yes" => Action::Remove(remove::Cmd::Confirm),
        "service" => Action::Service(service::Cmd::Side(i > 0)),
        "plan" => Action::Service(service::Cmd::Toggle),
        "add" => Action::Service(service::Cmd::Add),
        "create" => Action::CreateFrom(i),
        "example" => Action::Example,
        "structure" => Action::Page(Page::Structure),
        "generate" => Action::Generate,
        "edit" => Action::Edit,
        "design" => Action::Studio(studio::Cmd::Design(i > 0)),
        "deck" => Action::Studio(studio::Cmd::Presentation),
        "preview" => Action::Studio(studio::Cmd::Preview),
        "layer-text" => Action::Layer(layers::Cmd::Text),
        "shape" => Action::Layer(layers::Cmd::Shape),
        "save" => Action::Save(false),
        _ => return None,
    })
}
/// Processor time of the whole app, in milliseconds.
fn busy() -> f64 {
    unsafe extern "C" {
        fn clock() -> std::ffi::c_ulong;
    }
    // Always microseconds on macOS, where this tool runs.
    unsafe { clock() as f64 / 1000. }
}
/// Redraws one area per frame, which is what scrolling inside it does.
fn scroll(
    left: u32,
    total: u32,
    pane: Entity<Pane>,
    start: std::time::Instant,
    cpu: f64,
    w: &mut Window,
    cx: &mut App,
) {
    if left == 0 {
        println!(
            "bench · {:.1} ms por fotograma · {:.1} ms de procesador",
            start.elapsed().as_secs_f64() * 1000. / total as f64,
            (busy() - cpu) / total as f64
        );
        return;
    }
    pane.update(cx, |_, cx| cx.notify());
    w.on_next_frame(move |w, cx| scroll(left - 1, total, pane, start, cpu, w, cx));
}
/// Moves a long collection one step per frame, as the wheel does.
fn wheel(
    left: u32,
    total: u32,
    list: UniformListScrollHandle,
    step: f32,
    start: std::time::Instant,
    cpu: f64,
    w: &mut Window,
) {
    if left == 0 {
        println!(
            "rueda · {:.1} ms por fotograma · {:.1} ms de procesador",
            start.elapsed().as_secs_f64() * 1000. / total as f64,
            (busy() - cpu) / total as f64
        );
        return;
    }
    let base = list.0.borrow().base_handle.clone();
    let at = base.offset();
    base.set_offset(point(at.x, at.y + px(step)));
    w.refresh();
    w.on_next_frame(move |w, _| wheel(left - 1, total, list, step, start, cpu, w));
}
/// The same for a collection whose rows have different heights.
fn roll(
    left: u32,
    total: u32,
    list: ListState,
    step: Pixels,
    start: std::time::Instant,
    cpu: f64,
    w: &mut Window,
) {
    if left == 0 {
        println!(
            "rueda · {:.1} ms por fotograma · {:.1} ms de procesador · fila {}",
            start.elapsed().as_secs_f64() * 1000. / total as f64,
            (busy() - cpu) / total as f64,
            list.logical_scroll_top().item_ix
        );
        return;
    }
    list.scroll_by(step);
    w.refresh();
    w.on_next_frame(move |w, _| roll(left - 1, total, list, step, start, cpu, w));
}
/// Redraws the window for some frames and prints what each one costs.
fn bench(left: u32, total: u32, start: std::time::Instant, cpu: f64, w: &mut Window) {
    if left == 0 {
        println!(
            "bench · {:.1} ms por fotograma · {:.1} ms de procesador",
            start.elapsed().as_secs_f64() * 1000. / total as f64,
            (busy() - cpu) / total as f64
        );
        return;
    }
    w.refresh();
    w.on_next_frame(move |w, _| bench(left - 1, total, start, cpu, w));
}
impl Workspace {
    pub fn review(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = std::env::var_os("LUMINA_REVIEW") else {
            return;
        };
        cx.spawn_in(w, async move |this, cx| {
            let mut done = 0;
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(150))
                    .await;
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                for line in text.lines().skip(done) {
                    done += 1;
                    // A real keystroke, delivered to whatever has the focus.
                    if let Some(key) = line.strip_prefix("key ") {
                        let mut key = Keystroke::parse(key).unwrap();
                        if key.key == "enter" {
                            // The simulation would type a newline, which macOS never does.
                            key.key_char = Some(String::new());
                        }
                        let _ = cx.update(|w, cx| w.dispatch_keystroke(key, cx));
                        continue;
                    }
                    let result = this.update_in(cx, |this, w, cx| {
                        if let Some(ms) = line.strip_prefix("fade ") {
                            crate::fade::choose(crate::fade::Kind::Text, ms.parse().unwrap_or(0));
                        } else if let Some(size) = line.strip_prefix("size ") {
                            let v: Vec<f32> =
                                size.split('x').filter_map(|v| v.parse().ok()).collect();
                            if let [a, b] = v[..] {
                                w.resize(gpui::size(px(a), px(b)));
                            }
                        } else if let Some((field, text)) =
                            line.strip_prefix("type ").and_then(|v| v.split_once(' '))
                        {
                            let input = match field {
                                "library" => &this.search,
                                "files" => &this.gallery.query,
                                "backgrounds" => &this.gallery.bg_query,
                                "verse" => &this.reader.search,
                                "query" => &this.studio.query,
                                "title" => &this.name,
                                "sigla" => &this.reader.initials,
                                "artist" => &this.artist,
                                _ => &this.lyrics,
                            };
                            input.update(cx, |v, cx| {
                                v.set_value(text.replace('|', "\n"), w, cx);
                                v.focus(w, cx)
                            });
                        } else if let Some(path) = line.strip_prefix("lyrics-file ") {
                            this.import_lyrics(path.into(), w, cx);
                        } else if let Some(path) = line.strip_prefix("bible-file ") {
                            this.import_bibles(vec![path.into()], cx);
                        } else if let Some(name) = line.strip_prefix("font ") {
                            let style = lumina::songs::Style {
                                font: lumina::songs::Typeface::new(name),
                                ..this.slides[this.idx].style
                            };
                            this.act(Action::Studio(studio::Cmd::Style(style)), w, cx);
                        } else if line == "where" {
                            println!("posición · {} · foco {}", this.idx, w.focused(cx).is_some());
                        } else if line == "search" {
                            this.search.update(cx, |v, cx| v.focus(w, cx));
                        } else if line == "fonts" {
                            println!("fuentes · {}", this.studio.installed.len());
                            this.studio.fonts.update(cx, |v, cx| v.focus(w, cx));
                        } else if let Some(at) = line.strip_prefix("scroll ") {
                            let pane = this.panes[at.parse::<usize>().unwrap_or(0)].clone();
                            scroll(120, 120, pane, std::time::Instant::now(), busy(), w, cx);
                        } else if let Some(v) = line.strip_prefix("wheel ") {
                            let (list, step) = v.split_once(' ').unwrap_or((v, "-260"));
                            let list = match list {
                                "songs" => this.studio.scroll.clone(),
                                _ => this.gallery.scroll.clone(),
                            };
                            let step = step.parse().unwrap_or(0.);
                            wheel(120, 120, list, step, std::time::Instant::now(), busy(), w);
                        } else if let Some(step) = line.strip_prefix("wheel-verses ") {
                            let list = this.reader.matches.clone();
                            let step = px(step.parse().unwrap_or(0.));
                            roll(120, 120, list, step, std::time::Instant::now(), busy(), w);
                        } else if line == "bench" {
                            bench(120, 120, std::time::Instant::now(), busy(), w);
                        } else if line == "ask" {
                            this.act(Action::Studio(studio::Cmd::Ask), w, cx);
                        } else if let Some(path) = line.strip_prefix("import ") {
                            let root = this.gallery.root.clone();
                            let media = lumina::media::Media::open(&root).unwrap();
                            println!("{:?}", media.add_paths(vec![path.into()]));
                            this.gallery.items = media.all().unwrap();
                        } else if let Some(action) = parse(line) {
                            this.act(action, w, cx);
                        } else {
                            eprintln!("Orden desconocida · {line}");
                        }
                        println!(
                            "{line} · aviso «{}» · en línea {} · salida {:?}",
                            this.notice,
                            this.studio.results.len(),
                            this.output.as_ref().map(|p| (p.seq, p.presented))
                        );
                    });
                    if result.is_err() {
                        return;
                    }
                }
            }
        })
        .detach();
    }
}

use crate::displays::{Role, Route};
use crate::projector::{Frame, Request, Scene};
use glyphon::{
    Attrs, Buffer, Cache, Color, FontSystem, Metrics, Resolution, Shaping, SwashCache, TextArea,
    TextAtlas, TextBounds, TextRenderer, Viewport, Weight, cosmic_text::Align,
};
use lumina::songs::{Content, Layer, Style};
use std::{
    io::{self, BufRead},
    sync::Arc,
    time::Instant,
};
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{Key, NamedKey},
    window::{Fullscreen, Window, WindowId},
};

struct Layout {
    buffer: Buffer,
    top: f32,
    /// Vertical range and text size of each part, for the border.
    zones: Vec<(f32, f32, f32)>,
}
fn fonts() -> FontSystem {
    let mut fonts = FontSystem::new();
    // Without this the engine falls back per glyph and accents change weight.
    for (serif, family) in [(false, crate::SANS), (true, crate::SERIF)] {
        let found = fonts
            .db()
            .faces()
            .any(|f| f.families.iter().any(|(name, _)| name == family));
        if found && serif {
            fonts.db_mut().set_serif_family(family);
        } else if found {
            fonts.db_mut().set_sans_serif_family(family);
        }
    }
    fonts
}
/// Families that can write Spanish, for the font menu.
pub fn families() -> Vec<String> {
    use glyphon::cosmic_text::ttf_parser::Face;
    let fonts = FontSystem::new();
    let db = fonts.db();
    let mut names = std::collections::BTreeMap::new();
    for face in db.faces() {
        let Some((name, _)) = face.families.first() else {
            continue;
        };
        if name.starts_with('.') || names.contains_key(name) {
            continue;
        }
        let spanish = db
            .with_face_data(face.id, |data, i| {
                Face::parse(data, i)
                    .is_ok_and(|f| "aZñÁü¿¡".chars().all(|c| f.glyph_index(c).is_some()))
            })
            .unwrap_or(false);
        names.insert(name.clone(), spanish);
    }
    names.into_iter().filter(|v| v.1).map(|v| v.0).collect()
}
/// The engine drops a family when it lacks the exact weight. Ask for one it has.
fn attrs(fonts: &FontSystem, style: Style) -> glyphon::cosmic_text::AttrsOwned {
    use glyphon::cosmic_text::{AttrsOwned, Family, Style as Slant};
    let fallback = if style.serif {
        crate::SERIF
    } else {
        crate::SANS
    };
    let wanted = if style.bold { 600u16 } else { 400 };
    for name in [style.font.name(), fallback] {
        let best = fonts
            .db()
            .faces()
            .filter(|f| f.families.iter().any(|(n, _)| n == name))
            .min_by_key(|f| {
                (
                    f.stretch.to_number().abs_diff(5),
                    (f.style != Slant::Normal) != style.italic,
                    f.weight.0.abs_diff(wanted),
                )
            });
        if let Some(face) = best {
            return AttrsOwned::new(
                Attrs::new()
                    .family(Family::Name(name))
                    .weight(face.weight)
                    .style(face.style)
                    .stretch(face.stretch),
            );
        }
    }
    AttrsOwned::new(
        Attrs::new()
            .family(if style.serif {
                Family::Serif
            } else {
                Family::SansSerif
            })
            .weight(if style.bold {
                Weight::SEMIBOLD
            } else {
                Weight::NORMAL
            }),
    )
}
fn layout(fonts: &mut FontSystem, text: &str, w: f32, h: f32, style: Style) -> Layout {
    let mut font_size = (h / 1080.).min(w / 1450.) * style.size.clamp(20, 180) as f32;
    font_size = font_size.max(1.);
    let leading = style.leading();
    let face = attrs(fonts, style);
    let mut buffer = Buffer::new(fonts, Metrics::new(font_size, font_size * leading));
    buffer.set_size(fonts, Some(w * 0.88), None);
    let side = |align: i8| match align {
        -1 => Align::Left,
        1 => Align::Right,
        lumina::songs::JUSTIFIED => Align::Justified,
        _ => Align::Center,
    };
    let (verse, tag) = style.split(text);
    loop {
        buffer.set_metrics(fonts, Metrics::new(font_size, font_size * leading));
        let plain = face.as_attrs();
        if let Some((tag, cite)) = tag {
            let small = font_size * cite.size.clamp(20, 150) as f32 / 100.;
            let main = plain.metrics(Metrics::new(font_size, font_size * leading));
            let tagged = plain.metrics(Metrics::new(small, small * leading));
            // A thin line of its own height keeps both apart.
            let gap = (font_size * cite.gap.min(400) as f32 / 100.).max(1.);
            let gap = plain.metrics(Metrics::new(1., gap));
            let (first, last) = if cite.above {
                ((tag, tagged), (verse, main))
            } else {
                ((verse, main), (tag, tagged))
            };
            let spans = [first, ("\n", plain), ("\u{a0}", gap), ("\n", plain), last];
            buffer.set_rich_text(fonts, spans, plain, Shaping::Advanced);
        } else {
            buffer.set_text(fonts, text, plain, Shaping::Advanced);
        }
        let of_tag = tag.map(|(tag, cite)| {
            let count = tag.lines().count().max(1);
            let start = if cite.above {
                0
            } else {
                buffer.lines.len().saturating_sub(count)
            };
            (start..start + count, cite)
        });
        for (i, line) in buffer.lines.iter_mut().enumerate() {
            let align = match &of_tag {
                Some((range, cite)) if range.contains(&i) => cite.align,
                _ => style.align,
            };
            line.set_align(Some(side(align)));
        }
        buffer.shape_until_scroll(fonts, false);
        let content_height = buffer
            .layout_runs()
            .map(|line| line.line_height)
            .sum::<f32>();
        if content_height <= h * 0.85 || font_size <= 1. {
            let top = ((h - content_height) * style.vertical.min(100) as f32 / 100.).max(0.);
            let mut zones = vec![(f32::MIN, f32::MAX, font_size)];
            if let Some((range, cite)) = of_tag {
                let gap = if cite.above {
                    range.end
                } else {
                    range.start.saturating_sub(1)
                };
                let cut = buffer
                    .layout_runs()
                    .find(|run| run.line_i == gap)
                    .map_or(0., |run| run.line_top + run.line_height / 2.);
                let small = font_size * cite.size.clamp(20, 150) as f32 / 100.;
                let (up, down) = if cite.above {
                    (small, font_size)
                } else {
                    (font_size, small)
                };
                zones = vec![(f32::MIN, cut, up), (cut, f32::MAX, down)];
            }
            return Layout { buffer, top, zones };
        }
        font_size = (font_size * 0.86).max(1.);
    }
}

struct Renderer {
    mirror: Option<crate::monitor::Mirror>,
    last_preview: Option<(u64, u64)>,
    role: Role,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    photo_pipeline: wgpu::RenderPipeline,
    overlay_pipeline: wgpu::RenderPipeline,
    graphics: Vec<(Layer, crate::picture::Picture)>,
    layer_key: Vec<Layer>,
    layer_failed: bool,
    picture: Option<crate::picture::Picture>,
    converter: crate::video::Converter,
    player: Option<crate::playback::Player>,
    upcoming: Option<crate::playback::Player>,
    prepared_for: Option<std::path::PathBuf>,
    fonts: FontSystem,
    cache: SwashCache,
    viewport: Viewport,
    atlas: TextAtlas,
    renderer: TextRenderer,
    fade: crate::fade::Fade,
    dissolve: crate::fade::Dissolve,
    base: Option<Base>,
    /// Text on screen: its words, its layers and whether it can be mixed with another.
    shown: Option<(String, Vec<Layer>, bool)>,
    drawn: bool,
    layouts: std::collections::VecDeque<(String, Style, Layout)>,
    window: Arc<Window>,
}
/// What fills the screen behind the lyrics.
#[derive(Clone, PartialEq)]
enum Base {
    Empty,
    Solid(u32),
    Gradient,
    Picture(std::path::PathBuf),
}
impl Base {
    /// Nothing for the outputs without a background, or in black, which is immediate.
    fn of(scene: &Scene, role: Role) -> Option<Self> {
        if role != Role::House || scene.black {
            return None;
        }
        let (hidden, path) = match &scene.photo {
            Some(path) => (scene.no_media, Some(path)),
            None => (scene.no_background, scene.background.as_ref()),
        };
        Some(if hidden {
            Self::Empty
        } else if let Some(c) = scene.style.background.filter(|_| scene.photo.is_none()) {
            Self::Solid(c)
        } else {
            path.map_or(Self::Gradient, |p| Self::Picture(p.clone()))
        })
    }
    fn clear(&self) -> wgpu::Color {
        let Self::Solid(c) = self else {
            return wgpu::Color::BLACK;
        };
        let ch = |v: u32| (((v & 255) as f64) / 255.).powf(2.2);
        wgpu::Color {
            r: ch(c >> 16),
            g: ch(c >> 8),
            b: ch(*c),
            a: 1.,
        }
    }
}
impl Renderer {
    async fn new(window: Arc<Window>, role: Role) -> Result<Self, String> {
        use crate::engine::{Card, Engine};
        let attempt = crate::engine::current();
        #[cfg(debug_assertions)]
        {
            let number = |name| std::env::var(name).ok()?.parse::<usize>().ok();
            if number("LUMINA_FAIL_ENGINES") > Some(number("LUMINA_OUTPUT_TURN").unwrap_or(0)) {
                return Err("fallo simulado".into());
            }
        }
        let backends = attempt.engine.backends();
        let processor = attempt.engine == Engine::Processor;
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends,
            ..Default::default()
        });
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| e.to_string())?;
        let adapter = if let Some(card) = &attempt.card {
            instance
                .enumerate_adapters(backends)
                .into_iter()
                .find(|a| card.same(&Card::of(&a.get_info())) && a.is_surface_supported(&surface))
                .ok_or_else(|| format!("{} no está o no puede usar esta ventana", card.name))?
        } else {
            instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    compatible_surface: Some(&surface),
                    force_fallback_adapter: processor,
                    ..Default::default()
                })
                .await
                .ok_or("No hay GPU compatible")?
        };
        let info = adapter.get_info();
        // Windows offers its own drawing with the processor among the cards. It is only
        // for the last engine, once every way to use the real card has failed.
        if cfg!(windows) && !processor && info.device_type == wgpu::DeviceType::Cpu {
            return Err(format!("{} dibuja con el procesador", info.name));
        }
        let (device, queue) = match adapter.request_device(&Default::default(), None).await {
            Ok(pair) => pair,
            // Old cards do not reach the usual limits. Nothing here needs them.
            Err(_) => adapter
                .request_device(
                    &wgpu::DeviceDescriptor {
                        required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                            .using_resolution(adapter.limits()),
                        ..Default::default()
                    },
                    None,
                )
                .await
                .map_err(|e| format!("{} {:?}: {e}", info.name, info.backend))?,
        };
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("La tarjeta no puede dibujar en esta ventana")?;
        if role == Role::Lower {
            let modes = surface.get_capabilities(&adapter).alpha_modes;
            let Some(alpha) = [
                wgpu::CompositeAlphaMode::PreMultiplied,
                wgpu::CompositeAlphaMode::Inherit,
                wgpu::CompositeAlphaMode::PostMultiplied,
            ]
            .into_iter()
            .find(|m| {
                // Metal reports PostMultiplied for a layer that is not opaque, but
                // Core Animation composites it as premultiplied, which is what we draw.
                modes.contains(m)
                    && (*m != wgpu::CompositeAlphaMode::PostMultiplied
                        || info.backend == wgpu::Backend::Metal)
            }) else {
                eprintln!("OBS: la superficie no admite transparencia");
                std::process::exit(crate::engine::OPAQUE);
            };
            config.alpha_mode = alpha;
        }
        config.present_mode = wgpu::PresentMode::Fifo;
        eprintln!(
            "Adora · {} {:?} {}×{} · controlador {} {}",
            info.name, info.backend, config.width, config.height, info.driver, info.driver_info
        );
        eprintln!(
            "{}{}",
            crate::projector::CARD,
            serde_json::to_string(&Card::of(&info)).unwrap()
        );
        let module = device.create_shader_module(wgpu::include_wgsl!("slide.wgsl"));
        let make_pipeline = |entry| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: None,
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: config.format,
                        blend: if entry == "overlay" {
                            Some(wgpu::BlendState::ALPHA_BLENDING)
                        } else {
                            None
                        },
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
                cache: None,
            })
        };
        let pipeline = make_pipeline("fs");
        let photo_pipeline = make_pipeline("picture");
        let overlay_pipeline = make_pipeline("overlay");
        let shared = Cache::new(&device);
        let viewport = Viewport::new(&device, &shared);
        let mut atlas = TextAtlas::new(&device, &queue, &shared, config.format);
        let renderer = TextRenderer::new(&mut atlas, &device, Default::default(), None);
        let fade = crate::fade::Fade::new(&device, config.format);
        let dissolve = crate::fade::Dissolve::new(&device, config.format);
        let converter = crate::video::Converter::new(&device);
        let mut state = Self {
            fade,
            dissolve,
            base: None,
            shown: None,
            drawn: false,
            mirror: None,
            last_preview: None,
            role,
            surface,
            config,
            device,
            queue,
            pipeline,
            photo_pipeline,
            overlay_pipeline,
            graphics: vec![],
            layer_key: vec![],
            layer_failed: false,
            picture: None,
            converter,
            player: None,
            upcoming: None,
            prepared_for: None,
            fonts: fonts(),
            cache: SwashCache::new(),
            viewport,
            atlas,
            renderer,
            layouts: Default::default(),
            window,
        };
        state.resize();
        Ok(state)
    }
    fn resize(&mut self) {
        let size = self.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.config.width = size.width;
        self.config.height = size.height;
        self.surface.configure(&self.device, &self.config);
        self.viewport.update(
            &self.queue,
            Resolution {
                width: size.width,
                height: size.height,
            },
        );
        self.layouts.clear();
        self.fade.stop();
        self.dissolve.stop();
        self.shown = None;
        self.mirror = None;
        self.last_preview = None;
    }
    fn draw(
        &mut self,
        scene: &Scene,
        seq: u64,
        preview: bool,
    ) -> Result<Frame, wgpu::SurfaceError> {
        let start = Instant::now();
        let (width, height) = (self.config.width, self.config.height);
        // Before anything changes, keep the picture that is on screen.
        let base = Base::of(scene, self.role);
        if base != self.base {
            match &self.base {
                Some(old) if base.is_some() && scene.dissolve > 0 => self.dissolve.leave(
                    &self.device,
                    &self.queue,
                    (width, height),
                    scene.dissolve,
                    old.clear(),
                    |pass| {
                        match (old, &self.picture) {
                            (Base::Empty | Base::Solid(_), _) => return,
                            (Base::Picture(_), Some(p)) => {
                                pass.set_pipeline(&self.photo_pipeline);
                                pass.set_bind_group(0, &p.group, &[]);
                            }
                            _ => pass.set_pipeline(&self.pipeline),
                        }
                        pass.draw(0..3, 0..1);
                    },
                ),
                _ => self.dissolve.stop(),
            }
            self.base = base;
        }
        let path = scene.photo.as_ref().or(scene.background.as_ref());
        let failed;
        if let Some(path) = path.filter(|path| lumina::clips::video(path)) {
            let background = scene.photo.is_none();
            let token = if background { 0 } else { scene.token };
            let part = if background {
                scene.background_cut
            } else {
                crate::projector::Cut {
                    from: scene.offset_ms,
                    to: scene.cut.to,
                }
            };
            if !self.player.as_ref().is_some_and(|p| {
                p.path == *path && p.token == token && (!background || p.part == part)
            }) {
                // Keep the previous video texture visible until the first new frame arrives.
                if self.player.take().is_none() {
                    self.picture = None;
                }
                let warm = if !background
                    && self.upcoming.as_ref().is_some_and(|p| {
                        p.path == *path && p.frame == scene.frame && p.part == part
                    }) {
                    self.prepared_for = None;
                    self.upcoming.take()
                } else {
                    None
                };
                self.player = if let Some(p) = warm {
                    Some(p.activate(token, scene.audio))
                } else {
                    Some(crate::playback::Player::new(
                        path,
                        token,
                        background || scene.repeat,
                        // Motion backgrounds always fill the screen.
                        if background {
                            crate::projector::Framing::Fill
                        } else {
                            scene.frame
                        },
                        scene.audio,
                        part,
                    ))
                };
            }
            // Only one queued decoder, without an audio device. Backpressure limits read-ahead.
            let next = scene
                .upcoming
                .as_ref()
                .filter(|v| !background && lumina::clips::video(v));
            if self.prepared_for.as_ref() != next {
                self.upcoming = None;
                self.prepared_for = next.cloned();
                self.upcoming = next.map(|v| {
                    crate::playback::Player::new(
                        v,
                        0,
                        false,
                        scene.upcoming_frame,
                        false,
                        scene.upcoming_cut,
                    )
                });
            }
            if let Some(player) = self.player.as_mut() {
                player.controls(scene.paused && !background || scene.frozen, scene.volume);
                if let Some(data) = player.poll() {
                    let shape = player.shape();
                    let planes = self.picture.as_ref().and_then(|p| p.planes.as_ref());
                    if planes.is_none_or(|p| p.shape != shape) {
                        self.picture = Some(self.converter.open(
                            &self.device,
                            &self.queue,
                            &self.photo_pipeline,
                            path,
                            shape,
                        ));
                    }
                    if let Some(p) = self.picture.as_ref().and_then(|p| p.planes.as_ref()) {
                        self.converter.upload(&self.device, &self.queue, p, &data);
                    }
                }
                failed = player.failed;
            } else {
                failed = true;
            }
        } else {
            self.player = None;
            self.prepared_for = None;
            self.upcoming = None;
            if let Some(path) = path
                && !self.picture.as_ref().is_some_and(|p| p.matches(path))
            {
                self.picture = crate::picture::Picture::load(
                    &self.device,
                    &self.queue,
                    &self.photo_pipeline,
                    path,
                );
            }
            if path.is_none() {
                self.picture = None;
            }
            failed = path.is_some() && self.picture.is_none();
        }
        let layers: &[Layer] =
            if self.role == Role::House && (scene.photo.is_none() || scene.no_media) {
                &scene.layers[..scene.layers.len().min(16)]
            } else {
                &[]
            };
        if self.layer_key.as_slice() != layers {
            self.graphics.clear();
            self.layer_failed = false;
            for layer in layers {
                let picture = match &layer.content {
                    Content::Text(_) => continue,
                    Content::Rectangle => {
                        let c = layer.color;
                        crate::picture::Picture::rgba(
                            &self.device,
                            &self.queue,
                            &self.overlay_pipeline,
                            std::path::Path::new("rectangle"),
                            1,
                            1,
                            &[(c >> 16) as u8, (c >> 8) as u8, c as u8, 255],
                        )
                    }
                    Content::Image(hash) => scene
                        .media_root
                        .as_ref()
                        .filter(|_| hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit()))
                        .and_then(|root| {
                            crate::picture::Picture::load(
                                &self.device,
                                &self.queue,
                                &self.overlay_pipeline,
                                &root.join(format!("{hash}.image")),
                            )
                        }),
                };
                if let Some(pic) = picture {
                    self.graphics.push((layer.clone(), pic))
                } else {
                    self.layer_failed = true;
                }
            }
            self.layer_key = layers.to_vec();
        }
        let picture = self.picture.as_ref().filter(|_| path.is_some());
        if let Some(p) = picture {
            p.set_view(
                &self.queue,
                width as f32 / height as f32,
                if scene.photo.is_none() {
                    crate::projector::Framing::Fill
                } else {
                    scene.frame
                },
                scene.photo.is_none(),
            );
        }
        let text = scene.visible();
        let stage = self.role == Role::Stage;
        let has_text = !text.is_empty()
            || stage
            || (!scene.hidden
                && !scene.black
                && layers.iter().any(|v| matches!(v.content, Content::Text(_))));
        // Black stays immediate, and musicians always read the new text at once.
        let mixable = !stage && !scene.black;
        let soft = scene.fade > 0 && mixable;
        let words: Vec<Layer> = layers
            .iter()
            .filter(|v| !scene.hidden && matches!(v.content, Content::Text(_)))
            .cloned()
            .collect();
        let same = self
            .shown
            .as_ref()
            .is_some_and(|(t, l, _)| t == text && *l == words);
        let mixing = soft && !same && self.shown.as_ref().is_some_and(|v| v.2);
        if mixing {
            // The text of the last frame is still prepared.
            self.fade
                .leave(&self.device, &self.queue, (width, height), |pass| {
                    if self.drawn {
                        self.renderer
                            .render(&self.atlas, &self.viewport, pass)
                            .unwrap()
                    }
                });
        } else if !soft || !same {
            self.fade.stop();
        }
        if !same || self.shown.as_ref().is_some_and(|v| v.2 != mixable) {
            self.shown = Some((text.to_owned(), words, mixable));
        }
        self.drawn = has_text;
        if has_text {
            let (w, h) = (width as f32, height as f32);

            let style = scene.style;
            let idx = if let Some(idx) = self
                .layouts
                .iter()
                .position(|(key, s, _)| key == text && *s == style)
            {
                idx
            } else {
                let l = layout(
                    &mut self.fonts,
                    text,
                    w,
                    if stage { h * 0.53 } else { h },
                    style,
                );
                self.layouts.push_front((text.to_owned(), style, l));
                self.layouts.truncate(16);
                0
            };
            let l = &self.layouts[idx].2;
            let boxes: Vec<_> = layers
                .iter()
                .filter_map(|layer| {
                    let Content::Text(value) = &layer.content else {
                        return None;
                    };
                    let [x, y, bw, bh] = layer.rect();
                    let content = layout(
                        &mut self.fonts,
                        value,
                        w * bw,
                        h * bh,
                        Style {
                            size: 180,
                            ..Default::default()
                        },
                    );
                    Some((content, (x + bw * 0.06) * w, y * h, layer))
                })
                .collect();
            let mut areas = Vec::with_capacity(4 + boxes.len());
            let header;
            if stage {
                let now = chrono::Local::now();
                let timer = scene
                    .countdown
                    .map(|end| {
                        let seconds = (end - now.timestamp()).max(0);
                        format!("     ·     −{:02}:{:02}", seconds / 60, seconds % 60)
                    })
                    .or_else(|| {
                        scene.stopwatch.map(|start| {
                            let seconds = (now.timestamp() - start).max(0);
                            format!("     ·     +{:02}:{:02}", seconds / 60, seconds % 60)
                        })
                    })
                    .unwrap_or_default();
                let title = format!("{}     {}{}", scene.section, now.format("%H:%M:%S"), timer);
                header = layout(
                    &mut self.fonts,
                    &title,
                    w,
                    h * 0.23,
                    Style {
                        size: 160,
                        vertical: 10,
                        ..Default::default()
                    },
                );
                areas.push(TextArea {
                    buffer: &header.buffer,
                    left: w * 0.06,
                    top: header.top + h * 0.03,
                    scale: 1.,
                    bounds: TextBounds::default(),
                    default_color: Color::rgb(113, 222, 184),
                    custom_glyphs: &[],
                });
            }
            for (content, left, y, layer) in &boxes {
                let c = layer.color;
                areas.push(TextArea {
                    buffer: &content.buffer,
                    left: *left,
                    top: *y + content.top,
                    scale: 1.,
                    bounds: TextBounds::default(),
                    default_color: Color::rgba(
                        (c >> 16) as u8,
                        (c >> 8) as u8,
                        c as u8,
                        ((layer.opacity.min(100) as u16) * 255 / 100) as u8,
                    ),
                    custom_glyphs: &[],
                });
            }
            let top = l.top + if stage { h * 0.09 } else { 0. };
            if style.shadow {
                areas.push(TextArea {
                    buffer: &l.buffer,
                    left: w * 0.06 + 2.,
                    top: top + 3.,
                    scale: 1.,
                    bounds: TextBounds::default(),
                    default_color: Color::rgba(0, 0, 0, 210),
                    custom_glyphs: &[],
                });
            }
            let c = style.outline_color;
            // The border of each part follows its own size.
            for (from, to, size) in &l.zones {
                for (x, y) in style.ring(*size, 20) {
                    areas.push(TextArea {
                        buffer: &l.buffer,
                        left: w * 0.06 + x,
                        top: top + y,
                        scale: 1.,
                        bounds: TextBounds {
                            top: (top + from) as i32,
                            bottom: (top + to) as i32,
                            ..Default::default()
                        },
                        default_color: Color::rgb((c >> 16) as u8, (c >> 8) as u8, c as u8),
                        custom_glyphs: &[],
                    });
                }
            }
            let c = style.color;
            areas.push(TextArea {
                buffer: &l.buffer,
                left: w * 0.06,
                top,
                scale: 1.,
                bounds: TextBounds::default(),
                default_color: Color::rgb((c >> 16) as u8, (c >> 8) as u8, c as u8),
                custom_glyphs: &[],
            });
            let next;
            if stage && !scene.next_text.is_empty() {
                next = layout(
                    &mut self.fonts,
                    &scene.next_text,
                    w,
                    h * 0.35,
                    Style {
                        size: style.size.saturating_add(3).min(180),
                        ..Default::default()
                    },
                );
                areas.push(TextArea {
                    buffer: &next.buffer,
                    left: w * 0.06,
                    top: h * 0.64 + next.top,
                    scale: 1.,
                    bounds: TextBounds::default(),
                    default_color: Color::rgb(147, 199, 255),
                    custom_glyphs: &[],
                });
            }
            self.renderer
                .prepare(
                    &self.device,
                    &self.queue,
                    &mut self.fonts,
                    &mut self.atlas,
                    &self.viewport,
                    areas,
                    &mut self.cache,
                )
                .expect("No se pudo preparar el texto");
        }
        if mixing {
            self.fade
                .arrive(&self.device, &self.queue, scene.fade, |pass| {
                    if has_text {
                        self.renderer
                            .render(&self.atlas, &self.viewport, pass)
                            .unwrap()
                    }
                });
        }
        let fading = self.fade.advance(&self.queue);
        let ready = self
            .player
            .as_ref()
            .is_none_or(|p| p.count > 0 || p.failed || p.ended);
        let dissolving = self.dissolve.advance(&self.queue, ready);
        let frame = self.surface.get_current_texture()?;
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let clear = match &self.base {
            _ if self.role == Role::Lower => wgpu::Color::TRANSPARENT,
            Some(base) => base.clear(),
            None => wgpu::Color::BLACK,
        };
        let count = self.player.as_ref().map_or(0, |p| p.count);
        // The return monitor shows a clock, so its preview follows every tick.
        let count = if stage {
            chrono::Local::now().timestamp() as u64
        } else if scene.photo.is_none() {
            // Every picture sent redraws the operator window. Half are enough for a background.
            count.div_ceil(2)
        } else {
            count
        };
        // The operator sees the change too, at about thirty pictures per second.
        let count = count * 1000
            + self
                .fade
                .elapsed()
                .filter(|_| fading)
                .max(self.dissolve.elapsed().filter(|_| dissolving))
                .map_or(0, |ms| 1 + ms / 33);
        let capture = preview
            && seq != 0
            && (self.player.is_none() || count > 0)
            && self.last_preview != Some((seq, count));
        if capture && self.mirror.is_none() {
            self.mirror =
                crate::monitor::Mirror::new(&self.device, self.config.format, width, height);
        }
        let mirror = self.mirror.as_ref().filter(|_| capture);
        for (target, tw, th) in std::iter::once((&view, width, height))
            .chain(mirror.map(|m| (&m.view, m.width, m.height)))
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if !scene.black {
                if matches!(self.base, Some(Base::Gradient | Base::Picture(_))) {
                    if let Some(p) = picture {
                        pass.set_pipeline(&self.photo_pipeline);
                        pass.set_bind_group(0, &p.group, &[]);
                    } else {
                        pass.set_pipeline(&self.pipeline);
                    }
                    pass.draw(0..3, 0..1);
                }
                if dissolving {
                    self.dissolve.draw(&mut pass)
                }
                if !self.graphics.is_empty() && !scene.no_media {
                    let (w, h) = (tw as f32, th as f32);
                    pass.set_pipeline(&self.overlay_pipeline);
                    for (layer, pic) in &self.graphics {
                        let [x, y, bw, bh] = layer.rect();
                        let (left, top) = ((x * w).floor(), (y * h).floor());
                        let (vw, vh) = ((bw * w).min(w - left), (bh * h).min(h - top));
                        pic.overlay_view(
                            &self.queue,
                            width as f32 * bw / (height as f32 * bh),
                            layer.opacity.min(100) as f32 / 100.,
                            matches!(layer.content, Content::Rectangle),
                        );
                        pass.set_viewport(left, top, vw, vh, 0., 1.);
                        pass.set_bind_group(0, &pic.group, &[]);
                        pass.draw(0..3, 0..1);
                    }
                    pass.set_viewport(0., 0., w, h, 0., 1.);
                }
                if fading {
                    self.fade.draw(&mut pass)
                } else if has_text {
                    self.renderer
                        .render(&self.atlas, &self.viewport, &mut pass)
                        .unwrap()
                }
            }
        }
        if let Some(m) = mirror {
            m.copy(&mut encoder);
        }
        let submission = self.queue.submit([encoder.finish()]);
        let read = mirror.map(|m| m.map());
        let submit_ms = start.elapsed().as_secs_f64() * 1000.;
        self.window.pre_present_notify();
        frame.present();
        let _ = self
            .device
            .poll(wgpu::Maintain::WaitForSubmissionIndex(submission));
        self.atlas.trim();
        let pixels = mirror.zip(read).and_then(|(m, read)| m.pixels(read));
        if pixels.is_some() {
            self.last_preview = Some((seq, count));
        }
        Ok(Frame {
            preview_height: pixels.as_ref().map_or(0, |p| p.height()),
            pixels,
            missing: failed || self.layer_failed,
            ended: self.player.as_ref().is_some_and(|p| p.ended),
            audio_error: self.player.as_ref().is_some_and(|p| p.audio_error),
            preloaded: self.player.as_ref().is_some_and(|p| p.preloaded),
            video_frames: self.player.as_ref().map_or(0, |p| p.count),
            seq,
            width,
            height,
            submit_ms,
            completed_ms: start.elapsed().as_secs_f64() * 1000.,
        })
    }
}
#[derive(Default)]
struct Output {
    preview_tx: Option<async_channel::Sender<Frame>>,
    route: Route,
    check: Option<Instant>,
    /// Fills a monitor without the full screen of the system.
    covered: bool,
    tick: Option<Instant>,
    renderer: Option<Renderer>,
    scene: Scene,
    pending: Option<u64>,
    seq: u64,
    reported: bool,
    /// Something was drawn at least once.
    drew: bool,
    /// Since when the first picture is failing.
    stuck: Option<Instant>,
}
/// The main process tries another engine, or tells the operator.
fn fail(reason: &str) -> ! {
    eprintln!("{reason}");
    std::process::exit(crate::engine::FAILED)
}
impl ApplicationHandler<Option<Request>> for Output {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.renderer.is_none() {
            let mut attrs = Window::default_attributes()
                .with_title(self.route.role.title())
                .with_active(false)
                .with_transparent(self.route.role == Role::Lower)
                .with_inner_size(if self.route.hd {
                    winit::dpi::PhysicalSize::new(1280, 720)
                } else {
                    winit::dpi::PhysicalSize::new(1920, 1080)
                });
            #[cfg(windows)]
            {
                use winit::platform::windows::IconExtWindows;
                // The one build.rs puts in the program.
                attrs = attrs.with_window_icon(winit::window::Icon::from_resource(1, None).ok());
            }
            let mut direct = None;
            if let Some(target) = &self.route.display {
                let Some(m) = target.monitor(event_loop) else {
                    event_loop.exit();
                    return;
                };
                if crate::cover::direct(event_loop, &m) {
                    // Hidden until it fills the monitor.
                    attrs = attrs.with_visible(false).with_decorations(false);
                    direct = Some(m);
                } else {
                    attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(Some(m))));
                }
                self.check = Some(Instant::now() + std::time::Duration::from_secs(2));
            }
            let window = event_loop.create_window(attrs).unwrap();
            if let Some(m) = direct {
                self.covered = crate::cover::on(&window, event_loop, m, false);
                if !self.covered {
                    window.set_visible(true);
                }
            }
            match pollster::block_on(Renderer::new(Arc::new(window), self.route.role)) {
                Ok(renderer) => self.renderer = Some(renderer),
                Err(e) => fail(&e),
            }
        }
    }
    fn user_event(&mut self, event_loop: &ActiveEventLoop, request: Option<Request>) {
        let Some(r) = request else {
            return event_loop.exit();
        };
        if let Some(route) = r.route
            && route.role == self.route.role
            && route != self.route
        {
            if let Some(renderer) = self.renderer.as_ref() {
                let window = &renderer.window;
                if let Some(display) = &route.display {
                    let Some(m) = display.monitor(event_loop) else {
                        event_loop.exit();
                        return;
                    };
                    self.covered = crate::cover::on(window, event_loop, m, self.covered);
                    self.check = Some(Instant::now() + std::time::Duration::from_secs(1));
                } else {
                    crate::cover::off(window, self.covered);
                    self.covered = false;
                    let (w, h) = if route.hd {
                        (1280u32, 720u32)
                    } else {
                        (1920, 1080)
                    };
                    let _ = window.request_inner_size(winit::dpi::PhysicalSize::new(w, h));
                    self.check = None;
                }
            }
            self.route = route;
        }
        self.pending = Some(r.seq);
        self.seq = r.seq;
        self.reported = false;
        self.scene = r.scene;
        if let Some(renderer) = &self.renderer {
            renderer.window.request_redraw()
        }
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.route.role == Role::Stage && self.tick.is_none_or(|t| t <= Instant::now()) {
            if let Some(r) = &self.renderer {
                r.window.request_redraw();
            }
            self.tick = Some(Instant::now() + std::time::Duration::from_secs(1));
        }
        if self.check.is_some_and(|t| t <= Instant::now()) {
            if self
                .route
                .display
                .as_ref()
                .is_some_and(|d| d.monitor(event_loop).is_none())
            {
                if let Some(r) = &self.renderer {
                    r.window.set_visible(false);
                }
                event_loop.exit();
                return;
            }
            self.check = Some(Instant::now() + std::time::Duration::from_secs(1));
        }
        if let Some(r) = &self.renderer
            && (r.fade.running() || r.dissolve.running())
        {
            // Each picture waits for the screen, so this never runs faster than it.
            r.window.request_redraw();
            event_loop.set_control_flow(winit::event_loop::ControlFlow::Wait);
        } else if let Some(r) = &self.renderer
            && let Some(p) = &r.player
            && !p.ended
            && (!p.paused || p.count == 0)
        {
            if Instant::now() >= p.next {
                r.window.request_redraw();
                event_loop.set_control_flow(winit::event_loop::ControlFlow::Wait);
            } else {
                event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(p.next));
            }
        } else if let Some(t) = self.check.into_iter().chain(self.tick).min() {
            event_loop.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(t));
        } else {
            event_loop.set_control_flow(winit::event_loop::ControlFlow::Wait);
        }
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(r) = &mut self.renderer else { return };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput { event, .. }
                if event.state.is_pressed() && !event.repeat =>
            {
                match event.logical_key {
                    Key::Named(NamedKey::F11)
                        if !self.covered && r.window.fullscreen().is_none() =>
                    {
                        if let Some(m) = r.window.current_monitor() {
                            self.covered = crate::cover::on(&r.window, event_loop, m, false);
                        }
                    }
                    Key::Named(NamedKey::F11 | NamedKey::Escape) => {
                        crate::cover::off(&r.window, self.covered);
                        self.covered = false;
                    }
                    _ => {}
                }
            }
            WindowEvent::Resized(_) => {
                r.resize();
                r.window.request_redraw()
            }
            WindowEvent::RedrawRequested => match r.draw(&self.scene, self.seq, self.route.preview)
            {
                Ok(frame) => {
                    self.drew = true;
                    let ready = frame.missing
                        || frame.video_frames > 0
                        || r.player.is_none()
                        || frame.ended;
                    if (ready && self.pending.take().is_some())
                        || frame.pixels.is_some()
                        || (frame.ended && !self.reported)
                        || (self.scene.photo.is_some()
                            && !frame.ended
                            && frame.video_frames > 0
                            && frame.video_frames % 15 == 0)
                    {
                        if frame.ended {
                            self.reported = true;
                        }
                        if let Some(tx) = &self.preview_tx {
                            // A slow operator display must never back up the live renderer.
                            if tx.force_send(frame).is_err() {
                                event_loop.exit();
                            }
                        } else {
                            println!("{}", serde_json::to_string(&frame).unwrap())
                        }
                    }
                }
                Err(e @ wgpu::SurfaceError::OutOfMemory) => fail(&e.to_string()),
                Err(e) => {
                    // macOS also ends here while the window is covered.
                    if cfg!(windows)
                        && !self.drew
                        && self
                            .stuck
                            .get_or_insert_with(Instant::now)
                            .elapsed()
                            .as_secs()
                            >= 3
                    {
                        fail(&e.to_string())
                    }
                    r.resize();
                    r.window.request_redraw()
                }
            },
            _ => {}
        }
    }
}
pub fn run() {
    let events = EventLoop::<Option<Request>>::with_user_event()
        .build()
        .unwrap();
    let proxy = events.create_proxy();
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            let Ok(request) = serde_json::from_str(&line) else {
                break;
            };
            if proxy.send_event(Some(request)).is_err() {
                break;
            }
        }
        let _ = proxy.send_event(None);
    });
    let route: Route = std::env::args()
        .nth(2)
        .map(|arg| serde_json::from_str(&arg).expect("Ruta inválida"))
        .unwrap_or_default();
    let preview_tx = route.preview.then(|| {
        let (tx, rx) = async_channel::bounded::<Frame>(1);
        std::thread::spawn(move || {
            let mut out = io::BufWriter::new(io::stdout().lock());
            while let Ok(frame) = rx.recv_blocking() {
                if frame.write_to(&mut out).is_err() {
                    break;
                }
            }
        });
        tx
    });
    events
        .run_app(&mut Output {
            preview_tx,
            route,
            ..Default::default()
        })
        .unwrap();
}
#[test]
fn chosen_family_is_really_used() {
    use lumina::songs::Typeface;
    let mut fonts = fonts();
    // Any family without a 600 weight used to be replaced in silence.
    for name in families().iter().take(60) {
        for (bold, italic) in [(true, false), (false, true)] {
            let style = Style {
                font: Typeface::new(name),
                bold,
                italic,
                ..Style::default()
            };
            let l = layout(&mut fonts, "Canción", 1920., 1080., style);
            for run in l.buffer.layout_runs() {
                for g in run.glyphs {
                    let face = fonts.db().face(g.font_id).unwrap();
                    assert!(face.families.iter().any(|(n, _)| n == name), "{name}");
                }
            }
        }
    }
}
#[test]
fn spacing_changes_the_height() {
    let mut fonts = fonts();
    let mut top = |spacing| {
        let style = Style {
            spacing,
            ..Style::default()
        };
        layout(&mut fonts, "Uno\nDos\nTres", 1920., 1080., style).top
    };
    assert!(top(100) > top(160));
}
#[test]
fn the_reference_has_its_own_design() {
    use lumina::songs::{Cite, JUSTIFIED};
    let mut fonts = fonts();
    let text = "Vino, pues, a una ciudad de Samaria llamada Sicar, junto a la heredad que Jacob dio a su hijo José.\n\nJuan 4:5";
    let mut lay = |cite: Cite| {
        let (verse, tag) = text.split_once("\n\n").unwrap();
        let text = if cite.above {
            format!("{tag}\n\n{verse}")
        } else {
            text.to_owned()
        };
        let style = Style {
            align: JUSTIFIED,
            cite: Some(cite),
            ..Style::default()
        };
        let l = layout(&mut fonts, &text, 1920., 1080., style);
        l.buffer
            .layout_runs()
            .map(|r| {
                let first = r.glyphs.first().unwrap();
                (
                    first.font_size,
                    first.x,
                    r.line_top,
                    r.line_w,
                    r.text.to_owned(),
                )
            })
            .collect::<Vec<_>>()
    };
    let cite = Cite {
        size: 50,
        gap: 100,
        align: 1,
        above: false,
    };
    let lines = lay(cite);
    let tag = lines.last().unwrap();
    assert!(tag.4 == "Juan 4:5" && (tag.0 - 42.).abs() < 0.1, "{tag:?}");
    // Right side for the reference, full width for the verse.
    assert!((tag.1 + tag.3 - 1920. * 0.88).abs() < 2., "{tag:?}");
    assert!(
        lines[0].1 < 1. && lines[0].3 > 1920. * 0.87,
        "{:?}",
        lines[0]
    );
    let near = lay(Cite { gap: 0, ..cite });
    let moved = tag.2 - near.last().unwrap().2;
    assert!((moved - 83.).abs() < 1.5, "{moved}");
    let above = lay(Cite {
        above: true,
        align: -1,
        ..cite
    });
    assert!(above[0].4 == "Juan 4:5" && above[0].1 < 1.);
}
#[test]
fn spanish_layout() {
    let mut fonts = FontSystem::new();
    let l = layout(
        &mut fonts,
        "Día de la madre\n¡Tú y yo!\nOración",
        1920.,
        1080.,
        Style::default(),
    );
    assert_eq!(l.buffer.layout_runs().count(), 3);
    assert!(l.top > 0.);
    assert!(
        l.buffer
            .layout_runs()
            .all(|run| run.glyphs.iter().all(|g| g.glyph_id != 0))
    );
}

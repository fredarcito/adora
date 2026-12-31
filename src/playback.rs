//! Fixed-rate video transport. The decoder is back-pressured by a two-frame queue.
use crate::projector::{Cut, Framing};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use lumina::clips::{ffmpeg, input};
use std::{
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Stdio},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc::{Receiver, TryRecvError, sync_channel},
    },
    time::{Duration, Instant},
};

/// What the projection receives. Larger videos keep more detail.
const SMALL: (u32, u32) = (1280, 720);
const LARGE: (u32, u32) = (1920, 1080);
/// Brightness of every pixel, then colour for each group of four.
const PLANES: &str = "nv12";
/// How to read the frames of a video.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Shape {
    pub size: (u32, u32),
    /// The colours follow the rule of high definition and not the older one.
    pub hd: bool,
}
/// Which rule the colours follow. Nothing means another one, to be converted.
fn high_definition(info: &str) -> Option<bool> {
    let line = info.lines().find(|l| l.contains("Video: "))?;
    // As in «yuv420p(tv, bt2020nc/bt2020/smpte2084, progressive)».
    let detail = line
        .find(" yuv")
        .and_then(|at| line[at..].split_once('('))
        .filter(|(name, _)| !name.contains(','))
        .and_then(|(_, rest)| rest.split_once(')'))
        .map_or("", |(detail, _)| detail);
    let space = |s: &str| detail.split(", ").any(|v| v.split('/').next() == Some(s));
    if space("bt709") {
        Some(true)
    } else if ["bt2020nc", "bt2020c", "smpte240m", "ycgco", "fcc"]
        .into_iter()
        .any(space)
    {
        None
    } else {
        Some(false)
    }
}
fn large(info: &str) -> bool {
    info.lines()
        .find(|l| l.contains("Video: "))
        .is_some_and(|video| {
            video
                .split(|c: char| !c.is_ascii_alphanumeric())
                .filter_map(|word| word.split_once('x'))
                .filter_map(|(w, h)| Some((w.parse::<u64>().ok()?, h.parse::<u64>().ok()?)))
                .any(|(w, h)| w * h > 1280 * 720)
        })
}
pub const INTERVAL: Duration = Duration::from_nanos(1_000_000_000 / 30);
struct Decoder(Child);
impl Drop for Decoder {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
/// Who decodes the video, from the lightest for the processor to the safest.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Engine {
    /// Decodes and scales on the graphics card. Only small frames come back.
    Graphics,
    /// The graphics card decodes if it can. FFmpeg falls back by itself.
    Assisted,
    Processor,
}
impl Engine {
    /// Decide from what FFmpeg says about the file. Trying and failing would delay
    /// the picture, and a rotated phone video would come out sideways.
    fn order(info: &str) -> &'static [Self] {
        let Some(video) = info.lines().find(|l| l.contains("Video: ")) else {
            return &[Self::Processor];
        };
        let plain = (video.contains("Video: h264") || video.contains("Video: hevc"))
            && (video.contains("yuv420p,")
                || video.contains("yuv420p(")
                || video.contains("yuvj420p"))
            && !info.contains("displaymatrix");
        if !large(info) {
            // Small videos cost little and start sooner on the processor.
            &[Self::Processor]
        } else if plain && cfg!(target_os = "macos") {
            &[Self::Graphics, Self::Assisted, Self::Processor]
        } else {
            &[Self::Assisted, Self::Processor]
        }
    }
    fn args(self) -> &'static [&'static str] {
        match self {
            Self::Graphics => &[
                "-hwaccel",
                "videotoolbox",
                "-hwaccel_output_format",
                "videotoolbox_vld",
            ],
            Self::Assisted => &["-hwaccel", "auto"],
            Self::Processor => &[],
        }
    }
}
/// What to decode and the exact picture that is expected back.
#[derive(Clone)]
struct Job {
    path: PathBuf,
    offset_ms: u64,
    /// Where to stop. Zero plays to the end of the file.
    to: u64,
    looped: bool,
    fps: u32,
    size: (u32, u32),
    frame: Framing,
    pixels: &'static str,
    /// Asks FFmpeg for the colours the renderer reads. Empty when they already are.
    colors: &'static str,
}
impl Job {
    /// FFmpeg filter that turns any video into one screen of the given size.
    fn filter(&self, engine: Engine) -> String {
        let (fps, (w, h)) = (self.fps, self.size);
        let colors = self.colors;
        if engine == Engine::Graphics {
            let after = if colors.is_empty() { "" } else { ",scale=" };
            let after = format!("{after}{}", colors.trim_start_matches(':'));
            let scale = |sw: String, sh: String| {
                format!("fps={fps},scale_vt=w='{sw}':h='{sh}',hwdownload,format=nv12|p010le{after}")
            };
            return match self.frame {
                Framing::Whole => format!(
                    "{},pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:black",
                    scale(
                        format!("trunc(min({w},iw*{h}/ih)/2)*2"),
                        format!("trunc(min({h},ih*{w}/iw)/2)*2")
                    )
                ),
                Framing::Fill => format!(
                    "{},crop={w}:{h}",
                    scale(
                        format!("ceil(max({w},iw*{h}/ih)/2)*2"),
                        format!("ceil(max({h},ih*{w}/iw)/2)*2")
                    )
                ),
                Framing::Stretch => scale(w.to_string(), h.to_string()),
            };
        }
        let scale = format!("fps={fps},scale={w}:{h}{colors}");
        match self.frame {
            Framing::Whole => format!(
                "{scale}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:black"
            ),
            Framing::Fill => format!("{scale}:force_original_aspect_ratio=increase,crop={w}:{h}"),
            Framing::Stretch => scale,
        }
    }
    /// FFmpeg repeats whole files. A part is repeated by opening it again.
    fn partial(&self) -> bool {
        self.offset_ms > 0 || self.to > 0
    }
    fn spawn(&self, engine: Engine, offset_ms: u64) -> std::io::Result<Child> {
        let mut cmd = decoder_command(offset_ms, self.to);
        cmd.args(engine.args());
        if self.looped && !self.partial() {
            cmd.args(["-stream_loop", "-1"]);
        }
        input(&mut cmd, &self.path)
            .args(["-map", "0:v:0", "-an", "-vf", &self.filter(engine)])
            .args(["-pix_fmt", self.pixels, "-f", "rawvideo", "pipe:1"])
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
    }
}
/// The decoder in use. Dropping it stops the process and any later attempt.
struct Picture {
    decoder: Arc<Mutex<Option<Decoder>>>,
    stop: Arc<AtomicBool>,
    /// Known before the first frame.
    shape: Arc<OnceLock<Shape>>,
}
impl Drop for Picture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.decoder.lock().unwrap().take();
    }
}
impl Picture {
    fn finished_well(&self) -> bool {
        self.decoder
            .lock()
            .unwrap()
            .as_mut()
            .is_some_and(|d| d.0.wait().is_ok_and(|s| s.success()))
    }
    /// Everything happens in another thread, so opening a video never holds the screen.
    fn open(job: Job, queue: usize) -> (Receiver<Vec<u8>>, Self) {
        let picture = Self {
            decoder: Default::default(),
            stop: Default::default(),
            shape: Default::default(),
        };
        let (decoder, stop) = (picture.decoder.clone(), picture.stop.clone());
        let shape = picture.shape.clone();
        let (tx, frames) = sync_channel(queue);
        std::thread::spawn(move || {
            let info = input(&mut ffmpeg(), &job.path)
                .stdout(Stdio::null())
                .output()
                .map(|out| String::from_utf8_lossy(&out.stderr).into_owned())
                .unwrap_or_default();
            let mut job = job;
            let mut bytes = job.size.0 as usize * job.size.1 as usize * 4;
            if job.pixels == PLANES {
                let hd = high_definition(&info);
                let full = info.contains("(pc") || info.contains("yuvj");
                job.colors = match (hd.is_none(), full) {
                    (true, _) => ":out_color_matrix=bt709:out_range=tv",
                    (_, true) => ":out_range=tv",
                    _ => "",
                };
                job.size = if large(&info) { LARGE } else { SMALL };
                bytes = job.size.0 as usize * job.size.1 as usize * 3 / 2;
                let _ = shape.set(Shape {
                    size: job.size,
                    hd: hd.unwrap_or(true),
                });
            }
            let mut sent = 0u64;
            let order = Engine::order(&info);
            let mut attempt = 0;
            while let Some(engine) = order.get(attempt) {
                // After a failure, go on from the same moment.
                let offset = if job.looped && !job.partial() {
                    0
                } else {
                    job.offset_ms + sent * 1000 / job.fps as u64
                };
                let mut pipe = {
                    let mut slot = decoder.lock().unwrap();
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    let Ok(mut child) = job.spawn(*engine, offset) else {
                        return;
                    };
                    let pipe = child.stdout.take().unwrap();
                    *slot = Some(Decoder(child));
                    pipe
                };
                loop {
                    let mut frame = vec![0; bytes];
                    if pipe.read_exact(&mut frame).is_err() {
                        break;
                    }
                    if tx.send(frame).is_err() {
                        return;
                    }
                    sent += 1;
                }
                let mut slot = decoder.lock().unwrap();
                let Some(d) = slot.as_mut() else { return };
                if sent > 0 && d.0.wait().is_ok_and(|s| s.success()) {
                    if job.looped && job.partial() {
                        sent = 0;
                        continue;
                    }
                    return;
                }
                attempt += 1;
            }
        });
        (frames, picture)
    }
}
fn decoder_command(offset_ms: u64, to: u64) -> std::process::Command {
    let mut cmd = ffmpeg();
    let seconds = |ms: u64| format!("{}.{:03}", ms / 1000, ms % 1000);
    if to > 0 {
        cmd.args(["-t", &seconds(to.saturating_sub(offset_ms).max(34))]);
    }
    if offset_ms > 0 {
        cmd.args(["-ss", &seconds(offset_ms)]);
    }
    cmd
}

/// One picture of a video, ready for the operator window.
pub fn still(path: &Path, at: u64, frame: Framing, size: (u32, u32)) -> Option<Vec<u8>> {
    let job = Job {
        path: path.to_owned(),
        offset_ms: at,
        to: 0,
        looped: false,
        fps: 30,
        size,
        frame,
        pixels: "bgra",
        colors: "",
    };
    let out = input(&mut decoder_command(at, 0), path)
        .args(["-map", "0:v:0", "-an", "-frames:v", "1"])
        .args(["-vf", &job.filter(Engine::Processor)])
        .args(["-pix_fmt", job.pixels, "-f", "rawvideo", "pipe:1"])
        .output()
        .ok()?;
    (out.stdout.len() == size.0 as usize * size.1 as usize * 4).then_some(out.stdout)
}

/// Small silent copy of a video for the operator panel, before projecting.
pub struct Loop {
    frames: Receiver<Vec<u8>>,
    _decoder: Picture,
}
impl Loop {
    pub const W: u32 = 512;
    pub const H: u32 = 288;
    pub const INTERVAL: Duration = Duration::from_millis(1000 / 24);
    pub const FPS: u64 = 24;
    pub fn new(path: &Path, frame: Framing, cut: Cut) -> Self {
        Self::open(path, frame, cut, true, (Self::W, Self::H))
    }
    /// A part of the video, a single time.
    pub fn once(path: &Path, frame: Framing, cut: Cut, size: (u32, u32)) -> Self {
        Self::open(path, frame, cut, false, size)
    }
    fn open(path: &Path, frame: Framing, cut: Cut, looped: bool, size: (u32, u32)) -> Self {
        let (frames, decoder) = Picture::open(
            Job {
                path: path.to_owned(),
                offset_ms: cut.from,
                to: cut.to,
                looped,
                fps: Self::FPS as u32,
                size,
                frame,
                pixels: "bgra",
                colors: "",
            },
            1,
        );
        Self {
            frames,
            _decoder: decoder,
        }
    }
    /// The next frame, nothing yet, or an error when the video cannot be read.
    pub fn poll(&self) -> Result<Option<Vec<u8>>, ()> {
        match self.frames.try_recv() {
            Ok(frame) => Ok(Some(frame)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(()),
        }
    }
}

struct Sound {
    _stream: cpal::Stream,
    _decoder: Decoder,
    gain: Arc<AtomicU32>,
    paused: Arc<AtomicBool>,
}
impl Sound {
    fn open(path: &Path, part: Cut) -> Option<Self> {
        let device = cpal::default_host().default_output_device()?;
        let config = device.default_output_config().ok()?;
        if config.sample_format() != cpal::SampleFormat::F32 {
            return None;
        }
        let channels = config.channels();
        let rate = config.sample_rate().0;
        let mut decoder = Decoder(
            input(&mut decoder_command(part.from, part.to), path)
                .args([
                    "-map",
                    "0:a:0",
                    "-vn",
                    "-ac",
                    &channels.to_string(),
                    "-ar",
                    &rate.to_string(),
                    "-f",
                    "f32le",
                    "pipe:1",
                ])
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .ok()?,
        );
        let mut pipe = decoder.0.stdout.take()?;
        let (tx, rx) = sync_channel(12);
        std::thread::spawn(move || {
            let mut buf = vec![0u8; channels as usize * 4 * 256];
            while pipe.read_exact(&mut buf).is_ok() {
                let samples = buf
                    .chunks_exact(4)
                    .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
                    .collect::<Vec<_>>();
                if tx.send(samples).is_err() {
                    break;
                }
            }
        });
        let gain = Arc::new(AtomicU32::new(0));
        let paused = Arc::new(AtomicBool::new(true));
        let volume = gain.clone();
        let hold = paused.clone();
        let mut pending = Vec::<f32>::new().into_iter();
        let stream = device
            .build_output_stream(
                &config.config(),
                move |out: &mut [f32], _| {
                    out.fill(0.);
                    if hold.load(Ordering::Relaxed) {
                        return;
                    }
                    let g = volume.load(Ordering::Relaxed) as f32 / 100.;
                    for sample in out {
                        if pending.len() == 0 {
                            let Ok(next) = rx.try_recv() else { break };
                            pending = next.into_iter();
                        }
                        *sample = pending.next().unwrap_or_default() * g;
                    }
                },
                |e| eprintln!("Audio: {e}"),
                None,
            )
            .ok()?;
        stream.play().ok()?;
        Some(Self {
            _stream: stream,
            _decoder: decoder,
            gain,
            paused,
        })
    }
}

pub struct Player {
    pub path: PathBuf,
    pub token: u64,
    pub frame: Framing,
    /// From where it was opened and where it stops.
    pub part: Cut,
    pub next: Instant,
    pub count: u64,
    pub ended: bool,
    pub failed: bool,
    pub paused: bool,
    pub preloaded: bool,
    pub audio_error: bool,
    frames: Receiver<Vec<u8>>,
    decoder: Picture,
    sound: Option<Sound>,
}
impl Player {
    pub fn new(
        path: &Path,
        token: u64,
        looped: bool,
        frame: Framing,
        audio: bool,
        part: Cut,
    ) -> Self {
        let (frames, decoder) = Picture::open(
            Job {
                path: path.to_owned(),
                offset_ms: part.from,
                to: part.to,
                looped,
                fps: 30,
                size: SMALL,
                frame,
                pixels: PLANES,
                colors: "",
            },
            2,
        );
        let sound = if !looped && audio {
            Sound::open(path, part)
        } else {
            None
        };
        Self {
            path: path.to_owned(),
            token,
            frame,
            part,
            next: Instant::now(),
            count: 0,
            ended: false,
            failed: false,
            paused: false,
            preloaded: false,
            frames,
            decoder,
            audio_error: audio && !looped && sound.is_none(),
            sound,
        }
    }
    /// Only meaningful once there is a frame.
    pub fn shape(&self) -> Shape {
        self.decoder.shape.get().copied().unwrap_or(Shape {
            size: SMALL,
            hd: false,
        })
    }
    pub fn activate(mut self, token: u64, audio: bool) -> Self {
        self.token = token;
        self.next = Instant::now();
        self.preloaded = true;
        if audio {
            self.sound = Sound::open(&self.path, self.part);
            self.audio_error = self.sound.is_none();
        }
        self
    }
    pub fn controls(&mut self, paused: bool, volume: u8) {
        if self.paused && !paused {
            self.next = Instant::now()
        }
        self.paused = paused;
        if let Some(s) = &self.sound {
            s.gain.store(volume.min(100) as u32, Ordering::Relaxed);
            s.paused
                .store(paused || self.count == 0 || self.ended, Ordering::Relaxed);
        }
    }
    pub fn poll(&mut self) -> Option<Vec<u8>> {
        if (self.paused && self.count > 0) || self.ended || Instant::now() < self.next {
            return None;
        }
        match self.frames.try_recv() {
            Ok(frame) => {
                if self.count == 0 || self.next.elapsed() > INTERVAL * 3 {
                    self.next = Instant::now();
                }
                self.count += 1;
                self.next += INTERVAL;
                if let Some(s) = &self.sound {
                    s.paused.store(self.paused, Ordering::Relaxed)
                }
                Some(frame)
            }
            Err(TryRecvError::Empty) => {
                self.next = Instant::now() + Duration::from_millis(4);
                None
            }
            Err(TryRecvError::Disconnected) => {
                self.ended = true;
                self.failed = self.count == 0 || !self.decoder.finished_well();
                self.sound = None;
                None
            }
        }
    }
}

#[test]
fn the_graphics_card_is_used_only_when_it_fits() {
    let info = |v: &str| format!("Input #0\n  Stream #0:0[0x1](und): Video: {v}, 30 fps\n");
    let first = |v: &str| Engine::order(&info(v))[0];
    let card = if cfg!(target_os = "macos") {
        Engine::Graphics
    } else {
        Engine::Assisted
    };
    let hd = "h264 (High) (avc1 / 0x31637661), yuv420p(tv, bt709), 1920x1080 [SAR 1:1]";
    assert_eq!(first(hd), card);
    assert_eq!(first("hevc (Main) (hvc1), yuv420p, 3840x2160"), card);
    // Ten bits and other formats still get help, with the usual filters.
    let ten = "hevc (Main 10) (hvc1), yuv420p10le(tv), 3840x2160";
    assert_eq!(first(ten), Engine::Assisted);
    assert_eq!(
        first("mpeg4 (mp4v / 0x7634706D), yuv420p, 640x480"),
        Engine::Processor
    );
    assert_eq!(Engine::order("")[0], Engine::Processor);
    // Phones record sideways and add a rotation.
    let phone = info(hd) + "      displaymatrix: rotation of -90.00 degrees\n";
    assert_eq!(Engine::order(&phone)[0], Engine::Assisted);
    // There is always a way that does not need the card.
    assert_eq!(Engine::order(&info(hd)).last(), Some(&Engine::Processor));
}

#[test]
fn colours_follow_the_rule_of_each_file() {
    let info = |v: &str| format!("  Stream #0:0: Video: h264 (High) (avc1 / 0x3163), {v}, 1x1\n");
    let rule = |v: &str| high_definition(&info(v));
    assert_eq!(rule("yuv420p(tv, bt709, progressive)"), Some(true));
    assert_eq!(rule("yuv420p(tv, unknown/bt709/bt709)"), Some(false));
    assert_eq!(rule("yuv420p(tv, smpte170m/bt709/bt709)"), Some(false));
    assert_eq!(rule("yuv420p(progressive)"), Some(false));
    assert_eq!(rule("yuv420p, 1280x720 (x"), Some(false));
    assert_eq!(rule("yuv420p10le(tv, bt2020nc/bt2020/arib-std-b67)"), None);
}

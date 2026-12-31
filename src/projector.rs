use async_channel::{Receiver, Sender};
use serde::{Deserialize, Serialize};
use std::{
    io::{BufRead, BufReader, Write},
    process::Stdio,
    time::{Duration, Instant},
};

/// Part of a video that is used, in milliseconds.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Cut {
    pub from: u64,
    /// Zero means the end of the file.
    pub to: u64,
}
impl Cut {
    pub fn end(self, total: u64) -> u64 {
        if self.to == 0 {
            total
        } else {
            self.to.min(total)
        }
    }
}
/// How a photo or a video uses the screen.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub enum Framing {
    /// The whole picture, with black bars if the proportions differ.
    #[default]
    Whole,
    /// No bars. The edges are cropped.
    Fill,
    /// No bars and no cropping. The picture is distorted.
    Stretch,
}
impl Framing {
    pub fn name(self) -> &'static str {
        match self {
            Self::Whole => "Original",
            Self::Fill => "Llenar",
            Self::Stretch => "Estirar",
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Scene {
    pub text: String,
    #[serde(default)]
    pub layers: Vec<lumina::songs::Layer>,
    #[serde(default)]
    pub media_root: Option<std::path::PathBuf>,
    #[serde(default)]
    pub style: lumina::songs::Style,
    #[serde(default)]
    pub next_text: String,
    #[serde(default)]
    pub section: String,
    #[serde(default)]
    pub countdown: Option<i64>,
    #[serde(default)]
    pub stopwatch: Option<i64>,
    pub black: bool,
    pub hidden: bool,
    /// Layer switches of the operator panel. Playback continues underneath.
    #[serde(default)]
    pub no_media: bool,
    #[serde(default)]
    pub no_background: bool,
    /// The congregation keeps this scene while the operator prepares another.
    #[serde(default)]
    pub frozen: bool,
    pub token: u64,
    #[serde(default)]
    pub offset_ms: u64,
    /// Part of the photo's video. It is fixed when the video starts.
    #[serde(default)]
    pub cut: Cut,
    /// The video starts again when it ends, as an animated logo does.
    #[serde(default)]
    pub repeat: bool,
    #[serde(default)]
    pub upcoming_cut: Cut,
    #[serde(default)]
    pub background_cut: Cut,
    #[serde(default)]
    pub upcoming: Option<std::path::PathBuf>,
    /// How the photo or video uses the screen.
    #[serde(default)]
    pub frame: Framing,
    #[serde(default)]
    pub upcoming_frame: Framing,
    /// Milliseconds of the soft change of text. Zero cuts.
    #[serde(default)]
    pub fade: u16,
    /// The same for the background, photos and videos.
    #[serde(default)]
    pub dissolve: u16,
    pub paused: bool,
    pub volume: u8,
    pub audio: bool,
    pub background: Option<std::path::PathBuf>,
    pub photo: Option<std::path::PathBuf>,
}
impl Scene {
    pub fn visible(&self) -> &str {
        if self.black || self.hidden || (self.photo.is_some() && !self.no_media) {
            ""
        } else {
            &self.text
        }
    }
}
#[derive(Serialize, Deserialize, Debug)]
pub struct Request {
    #[serde(default)]
    pub route: Option<crate::displays::Route>,
    pub seq: u64,
    pub scene: Scene,
}
#[derive(Serialize, Deserialize, Debug)]
pub struct Frame {
    #[serde(default)]
    pub preview_height: u32,
    #[serde(skip)]
    pub pixels: Option<image::RgbaImage>,
    pub seq: u64,
    pub width: u32,
    pub height: u32,
    pub submit_ms: f64,
    pub completed_ms: f64,
    pub missing: bool,
    pub ended: bool,
    pub audio_error: bool,
    pub video_frames: u64,
    pub preloaded: bool,
}
// One JSON header and an optional fixed-width BGRA payload. Raw bytes avoid
// JPEG compression, JSON arrays of integers and decoding on every video frame.
impl Frame {
    pub fn write_to(&self, w: &mut impl Write) -> std::io::Result<()> {
        serde_json::to_writer(&mut *w, self)?;
        w.write_all(b"\n")?;
        if let Some(pixels) = &self.pixels {
            w.write_all(pixels.as_raw())?;
        }
        w.flush()
    }
    fn read_from(r: &mut impl BufRead) -> std::io::Result<Option<Self>> {
        let mut line = String::new();
        if r.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let mut frame: Frame = serde_json::from_str(&line)?;
        if frame.preview_height > 640 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "Altura de vista previa inválida",
            ));
        }
        if frame.preview_height > 0 {
            let mut pixels = image::RgbaImage::new(320, frame.preview_height);
            r.read_exact(pixels.as_mut())?;
            frame.pixels = Some(pixels);
        }
        Ok(Some(frame))
    }
}
pub struct Projector {
    pub route: crate::displays::Route,
    tx: Sender<Request>,
    pending: Receiver<Request>,
    pub scene: Scene,
    pub seq: u64,
    pub presented: u64,
}

impl Projector {
    pub fn open() -> std::io::Result<(Self, Receiver<Frame>)> {
        Self::routed(&Default::default())
    }
    pub fn routed(route: &crate::displays::Route) -> std::io::Result<(Self, Receiver<Frame>)> {
        let mut child = lumina::clips::quiet(std::env::current_exe()?)
            .env_remove("LUMINA_CLOUD_KEY")
            .arg("--output")
            .arg(serde_json::to_string(route).unwrap())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut writer = child.stdin.take().unwrap();
        let mut reader = BufReader::new(child.stdout.take().unwrap());
        // Coalesce queued changes. Never block the GPUI event loop on the child.
        let (tx, pending) = async_channel::bounded::<Request>(1);
        let rx = pending.clone();
        let (ack, frames) = async_channel::bounded(1);
        std::thread::spawn(move || {
            while let Ok(req) = rx.recv_blocking() {
                if serde_json::to_writer(&mut writer, &req).is_err()
                    || writer.write_all(b"\n").is_err()
                    || writer.flush().is_err()
                {
                    break;
                }
            }
        });
        std::thread::spawn(move || {
            while let Ok(Some(frame)) = Frame::read_from(&mut reader) {
                if ack.force_send(frame).is_err() {
                    break;
                }
            }
            drop(reader);
            let _ = child.wait();
        });
        Ok((
            Self {
                route: route.clone(),
                tx,
                pending,
                scene: Scene::default(),
                seq: 0,
                presented: 0,
            },
            frames,
        ))
    }
    pub fn send(&mut self, scene: Scene) {
        self.seq += 1;
        self.scene = scene;
        let request = Request {
            route: Some(self.route.clone()),
            seq: self.seq,
            scene: Scene {
                fade: crate::fade::chosen(crate::fade::Kind::Text),
                dissolve: crate::fade::chosen(crate::fade::Kind::Media),
                ..self.scene.clone()
            },
        };
        if let Err(async_channel::TrySendError::Full(request)) = self.tx.try_send(request) {
            let _ = self.pending.try_recv();
            let _ = self.tx.try_send(request);
        }
    }
}
impl Drop for Projector {
    fn drop(&mut self) {
        self.tx.close();
    }
}

pub fn benchmark() -> Result<(), String> {
    let (mut p, rx) = Projector::open().map_err(|e| e.to_string())?;
    let mut submit = vec![];
    let mut gpu = vec![];
    let mut total = vec![];
    let mut size = (0, 0);
    for i in 0..130 {
        let start = Instant::now();
        let scene = Scene {
            text: [
                "Tú nos llamas a vivir",
                "La mañana vuelve a cantar\nEn tu luz encontramos paz",
                "¡Bienvenidos!",
                "En la calma de la noche\nse escuchó tu voz",
            ][i % 4]
                .into(),
            ..Default::default()
        };
        p.send(scene);
        let frame = loop {
            if let Ok(f) = rx.try_recv() {
                break f;
            }
            if rx.is_closed() || start.elapsed() > Duration::from_secs(15) {
                return Err("No se recibió el cuadro de la salida".into());
            }
            std::thread::sleep(Duration::from_micros(100));
        };
        if frame.seq != p.seq {
            return Err("Respuesta fuera de orden".into());
        }
        if i >= 10 {
            size = (frame.width, frame.height);
            total.push(start.elapsed().as_secs_f64() * 1000.);
            submit.push(frame.submit_ms);
            gpu.push(frame.completed_ms);
        }
    }
    println!(
        "120 cambios tras 10 de calentamiento · {}×{}",
        size.0, size.1
    );
    for (label, data) in [
        ("Render hasta submit", submit),
        ("Render hasta GPU", gpu),
        ("Ida y vuelta con IPC", total),
    ] {
        println!(
            "{label}: p50 {:.2} ms · p95 {:.2} ms",
            lumina::percentile(&data, 50).unwrap(),
            lumina::percentile(&data, 95).unwrap()
        );
    }
    Ok(())
}

#[test]
fn restore_text_after_black() {
    let mut scene = Scene {
        text: "Día".into(),
        hidden: true,
        black: true,
        ..Default::default()
    };
    assert_eq!(scene.visible(), "");
    scene.black = false;
    assert_eq!(scene.visible(), "");
    scene.hidden = false;
    assert_eq!(scene.visible(), "Día");
}

#[test]
fn hiding_media_reveals_the_text_underneath() {
    let mut scene = Scene {
        text: "Día".into(),
        photo: Some("clip.video".into()),
        ..Default::default()
    };
    assert_eq!(scene.visible(), "");
    scene.no_media = true;
    assert_eq!(scene.visible(), "Día");
    scene.black = true;
    assert_eq!(scene.visible(), "");
}

#[cfg(test)]
mod preview_tests {
    use super::Frame;
    use std::io::Cursor;

    #[test]
    fn binary_preview_keeps_frame_boundaries() {
        let mut frame:Frame=serde_json::from_str(r#"{"seq":1,"width":1920,"height":1080,"submit_ms":0,"completed_ms":0,"missing":false,"ended":false,"audio_error":false,"video_frames":1,"preloaded":false}"#).unwrap();
        let mut stream = Vec::new();
        frame.preview_height = 180;
        frame.pixels = Some(image::RgbaImage::from_pixel(
            320,
            180,
            image::Rgba([0, 10, 255, 255]),
        ));
        frame.write_to(&mut stream).unwrap();
        frame.seq = 2;
        frame.preview_height = 0;
        frame.pixels = None;
        frame.write_to(&mut stream).unwrap();
        let mut stream = Cursor::new(stream);
        let first = Frame::read_from(&mut stream).unwrap().unwrap();
        assert_eq!(
            first.pixels.unwrap().get_pixel(319, 179).0,
            [0, 10, 255, 255]
        );
        let second = Frame::read_from(&mut stream).unwrap().unwrap();
        assert_eq!(second.seq, 2);
        assert!(second.pixels.is_none());
        assert!(Frame::read_from(&mut stream).unwrap().is_none());
    }
}

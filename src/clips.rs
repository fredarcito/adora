//! FFmpeg is a local executable, never a network service.
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
/// A helper process that never opens a console window over the service on Windows.
pub fn quiet(exe: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}
pub fn ffmpeg() -> Command {
    let exe = std::env::var_os("LUMINA_FFMPEG")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::current_exe()
                .ok()?
                .parent()
                .map(|p| p.join(format!("ffmpeg{}", std::env::consts::EXE_SUFFIX)))
                .filter(|p| p.is_file())
        })
        .or_else(|| {
            let local = std::env::current_exe()
                .ok()?
                .parent()?
                .parent()?
                .join("lumina-tools/imageio_ffmpeg/binaries");
            // Several systems can share this folder. See scripts/ffmpeg.py.
            let start = if cfg!(windows) {
                "ffmpeg-win"
            } else {
                "ffmpeg-macos"
            };
            fs::read_dir(local)
                .ok()?
                .filter_map(|v| Some(v.ok()?.path()))
                .find(|p| {
                    p.file_name()
                        .is_some_and(|n| n.to_string_lossy().starts_with(start))
                })
        })
        .unwrap_or_else(|| PathBuf::from("ffmpeg"));
    let mut cmd = quiet(exe);
    cmd.env_remove("LUMINA_CLOUD_KEY")
        .stdin(Stdio::null())
        .args(["-nostdin", "-hide_banner"]);
    cmd
}

pub fn input<'a>(cmd: &'a mut Command, path: &Path) -> &'a mut Command {
    cmd.args([
        "-protocol_whitelist",
        "file,pipe",
        "-format_whitelist",
        "mov,matroska,webm,avi,mpeg,mpegts,mp3,wav,flac,aac,ogg",
        "-i",
    ])
    .arg(path)
}

pub fn preview(src: &Path, dest: &Path) -> Result<(u64, bool), String> {
    let out = input(&mut ffmpeg(), src)
        .args([
            "-map",
            "0:v:0",
            "-frames:v",
            "1",
            "-vf",
            "scale=320:180:force_original_aspect_ratio=decrease",
            "-f",
            "image2pipe",
            "-c:v",
            "png",
            "pipe:1",
        ])
        .output()
        .map_err(|e| format!("No se pudo abrir FFmpeg: {e}"))?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err("No se pudo leer el video".into());
    }
    let info = String::from_utf8_lossy(&out.stderr);
    let duration = info
        .split_once("Duration: ")
        .and_then(|(_, s)| s.split(',').next())
        .and_then(|time| {
            let mut v = time.split(':');
            Some(
                v.next()?.parse::<f64>().ok()? * 3600.
                    + v.next()?.parse::<f64>().ok()? * 60.
                    + v.next()?.parse::<f64>().ok()?,
            )
        })
        .unwrap_or(0.);
    fs::write(dest, out.stdout).map_err(|e| e.to_string())?;
    Ok(((duration * 1000.).round() as u64, info.contains("Audio:")))
}
/// Save one moment of a video as its cover.
pub fn cover(src: &Path, at: u64, dest: &Path) -> Result<(), String> {
    let mut cmd = ffmpeg();
    cmd.args(["-ss", &format!("{}.{:03}", at / 1000, at % 1000)]);
    let out = input(&mut cmd, src)
        .args(["-map", "0:v:0", "-frames:v", "1", "-vf"])
        .arg("scale=640:360:force_original_aspect_ratio=decrease")
        .args(["-f", "image2pipe", "-c:v", "png", "pipe:1"])
        .output()
        .map_err(|e| format!("No se pudo abrir FFmpeg: {e}"))?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err("No se pudo leer ese fotograma del video.".into());
    }
    fs::write(dest, out.stdout).map_err(|e| e.to_string())
}
pub fn clock(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}
pub fn video(path: &Path) -> bool {
    path.extension().is_some_and(|x| x == "video")
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Playlist {
    pub title: String,
    pub clips: Vec<String>,
    pub continuous: bool,
    pub repeat: bool,
    #[serde(default)]
    pub repeat_one: bool,
}
impl Playlist {
    pub fn new(title: String) -> Self {
        Self {
            title,
            clips: vec![],
            continuous: true,
            repeat: false,
            repeat_one: false,
        }
    }
    pub fn move_to(&mut self, from: usize, to: usize) -> bool {
        if from >= self.clips.len() || to > self.clips.len() {
            return false;
        }
        let item = self.clips.remove(from);
        self.clips.insert(to.min(self.clips.len()), item);
        true
    }
    pub fn after_end(&self, i: usize) -> Option<usize> {
        if i >= self.clips.len() {
            return None;
        }
        if self.repeat_one {
            return Some(i);
        }
        if self.continuous { self.next(i) } else { None }
    }
    pub fn next(&self, i: usize) -> Option<usize> {
        if self.clips.is_empty() {
            None
        } else if i + 1 < self.clips.len() {
            Some(i + 1)
        } else if self.repeat {
            Some(0)
        } else {
            None
        }
    }
}
#[test]
fn fifty() {
    let mut list = Playlist::new("Navidad".into());
    list.clips = (0..50).map(|i| i.to_string()).collect();
    assert!(list.move_to(0, 49));
    assert_eq!(list.clips[49], "0");
    assert_eq!(list.next(49), None);
    list.repeat = true;
    assert_eq!(list.next(49), Some(0));
    assert_eq!(clock(7355000), "2:02:35");
}

#[test]
fn playback_modes() {
    let mut list: Playlist = serde_json::from_str(
        r#"{"title":"Domingo","clips":["a","b"],"continuous":true,"repeat":false}"#,
    )
    .unwrap();
    assert_eq!(list.after_end(0), Some(1));
    assert_eq!(list.after_end(1), None);
    list.repeat = true;
    assert_eq!(list.after_end(1), Some(0));
    list.continuous = false;
    assert_eq!(list.after_end(0), None);
    list.repeat_one = true;
    assert_eq!(list.after_end(0), Some(0));
    assert_eq!(list.next(0), Some(1));
    list.clips.clear();
    assert_eq!(list.after_end(0), None);
}

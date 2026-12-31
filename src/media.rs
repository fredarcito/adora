use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Clone)]
pub struct Item {
    pub name: String,
    pub hash: String,
    pub duration: u64,
    pub audio: bool,
    pub folder: String,
    pub path: PathBuf,
    pub thumb: PathBuf,
}
pub struct Media {
    root: PathBuf,
    db: Connection,
}

impl Media {
    pub fn open(dir: &Path) -> Result<Self> {
        let root = dir.join("media");
        fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        let db = Connection::open(dir.join("lumina.sqlite3")).map_err(|e| e.to_string())?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS pictures(
            hash TEXT NOT NULL,folder TEXT NOT NULL, name TEXT NOT NULL,
            PRIMARY KEY(hash,folder));
            CREATE TABLE IF NOT EXISTS videos(hash TEXT PRIMARY KEY, duration INTEGER NOT NULL,audio INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS covers(hash TEXT PRIMARY KEY, moment INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS video_lists(id INTEGER PRIMARY KEY, data TEXT NOT NULL);",
        )
        .map_err(|e| e.to_string())?;
        Ok(Self { root, db })
    }
    pub fn all(&self) -> Result<Vec<Item>> {
        let mut stmt = self
            .db
            .prepare("SELECT hash,folder,name,duration,audio,moment FROM pictures LEFT JOIN videos USING(hash) LEFT JOIN covers USING(hash) ORDER BY folder,name COLLATE NOCASE")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                let hash: String = row.get(0)?;
                if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Err(rusqlite::Error::InvalidQuery);
                }
                let duration: Option<u64> = row.get(3)?;
                let cover = row
                    .get::<_, Option<u64>>(5)?
                    .map(|ms| self.cover_path(&hash, ms))
                    .filter(|p| p.is_file());
                let ext = if duration.is_some() { "video" } else { "image" };
                Ok(Item {
                    hash: hash.clone(),
                    duration: duration.unwrap_or_default(),
                    audio: row.get::<_, Option<bool>>(4)?.unwrap_or(false),
                    folder: row.get(1)?,
                    name: row.get(2)?,
                    path: self.root.join(format!("{hash}.{ext}")),
                    thumb: cover.unwrap_or_else(|| self.root.join(format!("{hash}.png"))),
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<rusqlite::Result<_>>()
            .map_err(|e| e.to_string())
    }
    /// Take a file out of a folder. Its copy on disk goes with `purge`.
    pub fn remove(&self, hash: &str, folder: &str) -> Result<()> {
        self.db
            .execute(
                "DELETE FROM pictures WHERE hash=? AND folder=?",
                params![hash, folder],
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    /// Delete the copy of a file that is no longer in any folder.
    pub fn purge(&self, hash: &str) -> Result<()> {
        let kept: bool = self
            .db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pictures WHERE hash=?)",
                [hash],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?;
        if kept || hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Ok(());
        }
        let cover: Option<u64> = self
            .db
            .query_row("SELECT moment FROM covers WHERE hash=?", [hash], |r| {
                r.get(0)
            })
            .optional()
            .map_err(|e| e.to_string())?;
        // Without its thumbnail, importing the file again rebuilds all of it.
        let mut files = vec![self.root.join(format!("{hash}.png"))];
        files.extend(cover.map(|ms| self.cover_path(hash, ms)));
        files.extend(["image", "video"].map(|ext| self.root.join(format!("{hash}.{ext}"))));
        for file in files {
            match fs::remove_file(&file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
                _ => {}
            }
        }
        for table in ["videos", "covers"] {
            self.db
                .execute(&format!("DELETE FROM {table} WHERE hash=?"), [hash])
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    /// The moment is part of the name, so a new cover never shows an old picture.
    pub fn cover_path(&self, hash: &str, ms: u64) -> PathBuf {
        self.root.join(format!("{hash}-{ms}.png"))
    }
    /// Remember a cover that is already on disk and forget the previous one.
    pub fn set_cover(&self, hash: &str, ms: u64) -> Result<PathBuf> {
        let old: Option<u64> = self
            .db
            .query_row("SELECT moment FROM covers WHERE hash=?", [hash], |r| {
                r.get(0)
            })
            .optional()
            .map_err(|e| e.to_string())?;
        self.db
            .execute(
                "INSERT OR REPLACE INTO covers(hash,moment) VALUES (?,?)",
                params![hash, ms],
            )
            .map_err(|e| e.to_string())?;
        if let Some(old) = old.filter(|v| *v != ms) {
            let _ = fs::remove_file(self.cover_path(hash, old));
        }
        Ok(self.cover_path(hash, ms))
    }
    pub fn lists(&self) -> Result<Vec<crate::clips::Playlist>> {
        // Queue indices are database IDs even if the operator never edits the first list.
        let default = crate::clips::Playlist::new("Domingo AM".into());
        self.db
            .execute(
                "INSERT OR IGNORE INTO video_lists(id,data) VALUES (0,?)",
                [serde_json::to_string(&default).map_err(|e| e.to_string())?],
            )
            .map_err(|e| e.to_string())?;
        let mut q = self
            .db
            .prepare("SELECT data FROM video_lists ORDER BY id")
            .map_err(|e| e.to_string())?;
        let rows = q
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        rows.map(|r| {
            serde_json::from_str(&r.map_err(|e| e.to_string())?).map_err(|e| e.to_string())
        })
        .collect()
    }
    pub fn save_list(&self, idx: usize, list: &crate::clips::Playlist) -> Result<()> {
        self.db
            .execute(
                "INSERT OR REPLACE INTO video_lists(id,data) VALUES (?,?)",
                params![idx, serde_json::to_string(list).map_err(|e| e.to_string())?],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    fn add_video(&self, path: &Path, folder: &str) -> Result<bool> {
        let mut src = fs::File::open(path).map_err(|e| e.to_string())?;
        let mut digest = Sha256::new();
        std::io::copy(&mut src, &mut digest).map_err(|e| e.to_string())?;
        let hash = format!("{:x}", digest.finalize());
        let dest = self.root.join(format!("{hash}.video"));
        let thumb = self.root.join(format!("{hash}.png"));
        if !dest.exists() || !thumb.exists() {
            let (duration, audio) = crate::clips::preview(path, &thumb)?;
            let tmp = dest.with_extension("pending");
            fs::copy(path, &tmp)
                .and_then(|_| fs::rename(&tmp, &dest))
                .map_err(|e| e.to_string())?;
            self.db
                .execute(
                    "INSERT OR REPLACE INTO videos VALUES(?,?,?)",
                    params![hash, duration, audio],
                )
                .map_err(|e| e.to_string())?;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        self.db
            .execute(
                "INSERT OR IGNORE INTO pictures(hash,folder,name) VALUES(?,?,?)",
                params![hash, folder, name],
            )
            .map(|n| n == 1)
            .map_err(|e| e.to_string())
    }
    fn import(&self, path: &Path, folder: &str) -> Result<bool> {
        if path.extension().is_some_and(|s| {
            matches!(
                s.to_string_lossy().to_lowercase().as_str(),
                "mp4" | "m4v" | "mov" | "webm" | "mkv" | "avi"
            )
        }) {
            return self.add_video(path, folder);
        }
        let meta = fs::metadata(path).map_err(|e| e.to_string())?;
        if meta.len() > 64 * 1024 * 1024 {
            return Err("La imagen supera 64 MiB".into());
        }
        let data = fs::read(path).map_err(|e| e.to_string())?;
        let hash = format!("{:x}", Sha256::digest(&data));
        let file = self.root.join(format!("{hash}.image"));
        let thumb = self.root.join(format!("{hash}.png"));
        if !file.exists() || !thumb.exists() {
            let reader = image::ImageReader::new(std::io::Cursor::new(&data))
                .with_guessed_format()
                .map_err(|e| e.to_string())?;
            let (w, h) = reader.into_dimensions().map_err(|e| e.to_string())?;
            if u64::from(w) * u64::from(h) > 36_000_000 {
                return Err("La imagen supera 36 megapíxeles".into());
            }
            let img = image::load_from_memory(&data).map_err(|e| e.to_string())?;
            img.thumbnail(384, 216)
                .save(&thumb)
                .map_err(|e| e.to_string())?;
            fs::write(&file, data).map_err(|e| e.to_string())?;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        self.db
            .execute(
                "INSERT OR IGNORE INTO pictures(hash,folder,name) VALUES(?,?,?)",
                params![hash, folder, name],
            )
            .map(|n| n == 1)
            .map_err(|e| e.to_string())
    }
    /// Import one picture or video and tell which one it is, even if it was here.
    pub fn add_logo(&self, path: &Path) -> Result<(Vec<Item>, String)> {
        // Checked first, so that a wrong file is not imported.
        let usable = path.extension().is_some_and(|x| {
            matches!(
                x.to_string_lossy().to_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "mp4" | "m4v" | "mov" | "webm" | "mkv" | "avi"
            )
        });
        if !usable {
            return Err("Elige una imagen (PNG, JPG, WebP) o un video para el logo.".into());
        }
        // In pieces: a video may not fit in memory.
        let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
        let mut digest = Sha256::new();
        std::io::copy(&mut file, &mut digest).map_err(|e| e.to_string())?;
        let hash = format!("{:x}", digest.finalize());
        let mut items = self.all()?;
        if !items.iter().any(|v| v.hash == hash) {
            self.add_paths(vec![path.to_owned()]);
            items = self.all()?;
        }
        if items.iter().any(|v| v.hash == hash) {
            Ok((items, hash))
        } else {
            Err("No se pudo abrir ese archivo.".into())
        }
    }
    pub fn add_paths(&self, paths: Vec<PathBuf>) -> (usize, usize) {
        let mut todo: Vec<_> = paths.into_iter().map(|p| (p, String::new())).collect();
        let mut seen = HashSet::new();
        let mut added = 0;
        let mut failed = 0;
        while let Some((path, folder)) = todo.pop() {
            if path.is_symlink() || !seen.insert(path.clone()) {
                continue;
            }
            if path.is_dir() {
                if path == self.root {
                    continue;
                }
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let category = if folder.is_empty() {
                    name.to_string()
                } else {
                    format!("{folder} / {name}")
                };
                if let Ok(items) = fs::read_dir(&path) {
                    todo.extend(items.flatten().map(|e| (e.path(), category.clone())))
                } else {
                    failed += 1
                }
            } else if path.extension().is_some_and(|s| {
                matches!(
                    s.to_string_lossy().to_lowercase().as_str(),
                    "png"
                        | "jpg"
                        | "jpeg"
                        | "webp"
                        | "mp4"
                        | "m4v"
                        | "mov"
                        | "webm"
                        | "mkv"
                        | "avi"
                )
            }) {
                match self.import(
                    &path,
                    if folder.is_empty() {
                        "Importadas"
                    } else {
                        &folder
                    },
                ) {
                    Ok(true) => added += 1,
                    Err(_) => failed += 1,
                    _ => {}
                }
            }
        }
        (added, failed)
    }
}

#[test]
fn managed_pictures() {
    let dir = std::env::temp_dir().join(format!(
        "lumina-pictures-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let media = Media::open(&dir).unwrap();
    let source = dir.join("Navidad");
    fs::create_dir(&source).unwrap();
    let photo = source.join("muestra.png");
    image::RgbImage::new(80, 45).save(&photo).unwrap();
    fs::copy(&photo, source.join("otra.png")).unwrap();
    assert_eq!(media.add_paths(vec![source.clone()]), (1, 0));
    assert_eq!(media.add_paths(vec![source]), (0, 0));
    // Already here, but it still says which one it is.
    let (items, hash) = media.add_logo(&photo).unwrap();
    assert_eq!((items.len(), &items[0].hash), (1, &hash));
    assert!(media.add_logo(&dir.join("letra.txt")).is_err());
    drop(media);
    let saved = Media::open(&dir).unwrap().all().unwrap();
    assert_eq!(saved[0].folder, "Navidad");
    assert_eq!(fs::read(&saved[0].path).unwrap(), fs::read(&photo).unwrap());
    assert!(saved[0].thumb.is_file());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn playlists_keep_positions_after_restart() {
    let dir = std::env::temp_dir().join(format!(
        "lumina-lists-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let media = Media::open(&dir).unwrap();
    assert_eq!(media.lists().unwrap().len(), 1);
    let mut list = crate::clips::Playlist::new("Navidad".into());
    list.clips = (0..50).map(|i| format!("clip-{i}")).collect();
    list.move_to(0, 49);
    list.repeat = true;
    media.save_list(1, &list).unwrap();
    drop(media);
    let saved = Media::open(&dir).unwrap().lists().unwrap();
    assert_eq!(saved.len(), 2);
    assert!(saved[0].clips.is_empty());
    assert_eq!(saved[1].title, "Navidad");
    assert_eq!(saved[1].clips, list.clips);
    assert!(saved[1].repeat);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_deleted_file_leaves_nothing_and_can_come_back() {
    let dir = std::env::temp_dir().join(format!("lumina-purge-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let source = dir.join("foto.png");
    image::RgbaImage::from_pixel(8, 8, image::Rgba([9, 9, 9, 255]))
        .save(&source)
        .unwrap();
    let media = Media::open(&dir).unwrap();
    assert!(media.import(&source, "Uno").unwrap());
    assert!(media.import(&source, "Dos").unwrap());
    let item = media.all().unwrap().remove(0);
    media.remove(&item.hash, "Uno").unwrap();
    media.purge(&item.hash).unwrap();
    // The other folder still has it.
    assert!(item.path.is_file() && item.thumb.is_file());
    media.remove(&item.hash, "Dos").unwrap();
    media.purge(&item.hash).unwrap();
    assert!(!item.path.exists() && !item.thumb.exists());
    assert!(source.is_file() && media.all().unwrap().is_empty());
    assert!(media.import(&source, "Uno").unwrap());
    assert!(item.path.is_file() && item.thumb.is_file());
    fs::remove_dir_all(&dir).unwrap();
}

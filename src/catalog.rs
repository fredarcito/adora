// Search only metadata. Text must come from the operator or their own offline catalog.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{path::Path, time::Duration};

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Hit {
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub lyrics: String,
    /// Why the AI proposed it.
    #[serde(default)]
    pub why: String,
}
pub fn catalog(root: &Path) -> Result<Vec<Hit>, String> {
    let path = root.join("catalogo.json");
    if !path.exists() {
        return Ok(Vec::new());
    }
    if path.metadata().map_err(|e| e.to_string())?.len() > 16 * 1024 * 1024 {
        return Err("El catálogo supera 16 MiB.".into());
    }
    let mut hits: Vec<Hit> =
        serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|_| "Revisa el formato de catalogo.json.")?;
    hits.retain(|h| !h.title.trim().is_empty() && h.lyrics.len() <= 65536);
    Ok(hits)
}
pub fn normalized(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            _ => c,
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
/// Words for searching. Accents, punctuation and case never matter.
pub fn searchable(s: &str) -> String {
    let plain: String = normalized(s)
        .chars()
        .map(|c| match c {
            'ñ' => 'n',
            'ç' => 'c',
            'à' | 'â' | 'ã' | 'ä' => 'a',
            'è' | 'ê' | 'ë' => 'e',
            'ì' | 'î' | 'ï' => 'i',
            'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'û' => 'u',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// Every word of the query has to appear, in any order and in any field.
pub fn contains_words(text: &str, query: &str) -> bool {
    let text = searchable(text);
    searchable(query).split(' ').all(|word| text.contains(word))
}
fn reference(q: &str) -> Option<(&'static str, String)> {
    let q = q.trim().strip_prefix("https://")?;
    let (host, path) = q.split_once('/')?;
    let id = match host {
        "youtube.com" | "www.youtube.com" | "music.youtube.com" | "m.youtube.com" => path
            .strip_prefix("watch?")?
            .split('&')
            .find_map(|s| s.strip_prefix("v="))?,
        "youtu.be" => path.split('?').next()?,
        "open.spotify.com" => path.strip_prefix("track/")?.split('?').next()?,
        _ => return None,
    };
    if id.is_empty()
        || id.len() > 64
        || !id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    {
        return None;
    }
    if host == "open.spotify.com" {
        Some((
            "https://open.spotify.com/oembed",
            format!("https://open.spotify.com/track/{id}"),
        ))
    } else {
        Some((
            "https://www.youtube.com/oembed",
            format!("https://www.youtube.com/watch?v={id}"),
        ))
    }
}
/// Several searches at the same time. The ones that fail are left out.
pub fn several(searches: &[String]) -> Vec<Hit> {
    let answers: Vec<Vec<Hit>> = std::thread::scope(|scope| {
        let tasks: Vec<_> = searches
            .iter()
            .map(|q| scope.spawn(move || metadata(q).unwrap_or_default()))
            .collect();
        let done = tasks.into_iter().map(|t| t.join().unwrap_or_default());
        done.collect()
    });
    let mut seen = std::collections::HashSet::new();
    answers
        .into_iter()
        .flat_map(|hits| hits.into_iter().take(12))
        .filter(|h| seen.insert(searchable(&format!("{} {}", h.title, h.artist))))
        .collect()
}
pub fn metadata(q: &str) -> Result<Vec<Hit>, String> {
    let q = q.trim();
    if q.chars().count() < 2 || q.len() > 512 {
        return Err("Escribe un título, artista o enlace.".into());
    }
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(12))
        .redirects(0)
        .build();
    let get = |req: ureq::Request| -> Result<Value, String> {
        use std::io::Read;
        let response = req.call().map_err(
            |_| "No se pudo consultar el catálogo. Puedes escribir el título manualmente.",
        )?;
        serde_json::from_reader(response.into_reader().take(1024 * 1024))
            .map_err(|_| "El catálogo devolvió una respuesta inválida.".into())
    };
    if let Some((endpoint, url)) = reference(q) {
        let data = get(agent
            .get(endpoint)
            .query("url", &url)
            .query("format", "json"))?;
        return Ok(vec![Hit {
            title: data["title"]
                .as_str()
                .ok_or("Sin título disponible.")?
                .into(),
            artist: data["author_name"].as_str().unwrap_or_default().into(),
            lyrics: String::new(),
            why: String::new(),
        }]);
    }
    if q.contains("://") {
        return Err("Usa un enlace HTTPS de YouTube o de una pista de Spotify.".into());
    }
    let data = get(agent
        .get("https://itunes.apple.com/search")
        .query("term", q)
        .query("media", "music")
        .query("entity", "song")
        .query("limit", "20")
        .query("country", "US"))?;
    let mut seen = std::collections::HashSet::new();
    Ok(data["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            Some(Hit {
                title: v["trackName"].as_str()?.into(),
                artist: v["artistName"].as_str()?.into(),
                lyrics: String::new(),
                why: String::new(),
            })
        })
        .filter(|h: &Hit| seen.insert(searchable(&format!("{} {}", h.title, h.artist))))
        .collect())
}
#[test]
fn finds_words_in_any_order() {
    let song = "Luz del alba Comunidad Norte En la calma, de la mañana";
    assert!(contains_words(song, "norte LUZ"));
    assert!(contains_words(song, "calma de la manana"));
    assert!(contains_words(song, "  "));
    assert!(!contains_words(song, "luz sur"));
}
#[test]
fn strips_tracking_and_rejects_foreign_hosts() {
    assert_eq!(
        reference("https://youtu.be/abc?si=private").unwrap().1,
        "https://www.youtube.com/watch?v=abc"
    );
    assert!(reference("https://open.spotify.com.example/track/123").is_none());
    assert!(reference("https://open.spotify.com/track/abc?si=1").is_some());
}

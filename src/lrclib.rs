//! Lyrics published by users of lrclib.net. Off until the operator turns it on.
//! The text always goes to the paste field, never straight to a slide.
use crate::catalog::{contains_words, searchable};
use serde_json::Value;
use std::{io::Read, time::Duration};

pub const SITE: &str = "https://lrclib.net";
/// LRCLIB asks every app for a name, a version and a contact.
const CLIENT: &str = concat!("Adora/", env!("CARGO_PKG_VERSION"), " (fredar21@gmail.com)");

#[derive(Clone, Debug, PartialEq)]
pub struct Version {
    pub title: String,
    pub artist: String,
    pub text: String,
}
/// Distinct lyrics for one song, the best first.
pub fn lyrics(title: &str, artist: &str) -> Result<Vec<Version>, String> {
    let (title, artist) = (title.trim(), artist.trim());
    if title.chars().count() < 2 || title.len() > 256 || artist.len() > 256 {
        return Err("Escribe el título del canto para traer su letra.".into());
    }
    let found = versions(&search(title, artist)?, title);
    // Stores add «(En Vivo)» or guests that other catalogs leave out.
    let (short, first) = (core(title), lead(artist));
    if found.is_empty() && (short != title || first != artist) {
        return Ok(versions(&search(short, first)?, short));
    }
    Ok(found)
}
fn search(title: &str, artist: &str) -> Result<Value, String> {
    let mut req = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .redirects(0)
        .build()
        .get(&format!("{SITE}/api/search"))
        .set("User-Agent", CLIENT)
        .query("track_name", title);
    if !artist.is_empty() {
        req = req.query("artist_name", artist);
    }
    let response = req.call().map_err(|e| match e {
        ureq::Error::Status(429, _) => "LRCLIB pide esperar un momento. Puedes pegar la letra.",
        _ => "No se pudo consultar LRCLIB. Puedes pegar la letra.",
    })?;
    serde_json::from_reader(response.into_reader().take(4 * 1024 * 1024))
        .map_err(|_| "LRCLIB devolvió una respuesta inválida.".into())
}
fn core(title: &str) -> &str {
    let cut = title.find(['(', '[']).filter(|i| *i > 0);
    title[..cut.unwrap_or(title.len())].trim()
}
fn lead(artist: &str) -> &str {
    let cut = [" & ", ", ", " feat", " ft"]
        .iter()
        .filter_map(|s| artist.find(s))
        .min();
    artist[..cut.unwrap_or(artist.len())].trim()
}
fn versions(data: &Value, title: &str) -> Vec<Version> {
    let mut found: Vec<(Version, usize)> = vec![];
    for v in data.as_array().into_iter().flatten() {
        let get = |k: &str| v[k].as_str().unwrap_or_default().trim().to_owned();
        let text: String = get("plainLyrics")
            .lines()
            .map(|l| l.trim().replace(|c: char| c.is_control(), ""))
            .collect::<Vec<_>>()
            .join("\n");
        let name = get("trackName");
        if text.is_empty() || text.len() > 65536 || !contains_words(&name, title) {
            continue;
        }
        // Copies often differ only in accents, commas or blank lines.
        match found
            .iter_mut()
            .find(|(f, _)| searchable(&f.text) == searchable(&text))
        {
            Some((f, copies)) => {
                *copies += 1;
                if parts(&text) > parts(&f.text) {
                    f.text = text;
                }
            }
            None => found.push((
                Version {
                    title: name,
                    artist: get("artistName"),
                    text,
                },
                1,
            )),
        }
    }
    found.sort_by_key(|(v, copies)| {
        let exact = searchable(&v.title) == searchable(title);
        std::cmp::Reverse((exact, parts(&v.text) > 1, *copies))
    });
    found.into_iter().map(|(v, _)| v).collect()
}
fn parts(text: &str) -> usize {
    text.split("\n\n").filter(|p| !p.trim().is_empty()).count()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn groups_copies_and_ranks() {
        let song = |t: &str, l: &str| serde_json::json!({"trackName":t,"artistName":"Ana","plainLyrics":l});
        let data = serde_json::json!([
            song("Gracias / Mi Canto", "Gracias\n\nUno"),
            song("Mi canto", "Uno\nDos\nTres"),
            song("Mi Canto", "uno,\nDós\n\nTres"),
            song("Mi Canto", "Otra letra"),
            song("Mi Canto", ""),
            song("Ajeno", "Nada\n\nQue ver"),
            {"trackName":"Mi Canto","artistName":"Ana","plainLyrics":null}
        ]);
        let v = versions(&data, "Mi canto");
        let texts: Vec<_> = v.iter().map(|v| v.text.as_str()).collect();
        assert_eq!(texts, ["uno,\nDós\n\nTres", "Otra letra", "Gracias\n\nUno"]);
        assert!(versions(&serde_json::json!({"error":1}), "x").is_empty());
    }
    #[test]
    fn shortens_store_names() {
        assert_eq!(core("Tu Fidelidad (En Vivo)"), "Tu Fidelidad");
        assert_eq!(core("(Intro)"), "(Intro)");
        assert_eq!(lead("Israel & New Breed & Marcos Witt"), "Israel");
        assert_eq!(lead("Marcos Witt"), "Marcos Witt");
    }
}

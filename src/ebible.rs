//! Free Bible versions from ebible.org, only when the operator asks for one.
//! Once saved they never need the network again.
use crate::{bible::Bible, versions::Free};
use std::{io::Read, time::Duration};

const SITE: &str = "https://ebible.org/Scriptures";
const CLIENT: &str = concat!("Adora/", env!("CARGO_PKG_VERSION"));

/// The text of a version, complete and checked.
pub fn download(version: &Free) -> Result<String, String> {
    let failed = || {
        format!(
            "No se pudo descargar {}. Revisa la conexión, o trae el archivo de otro equipo y usa «Añadir Biblia».",
            version.name
        )
    };
    let response = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout(Duration::from_secs(180))
        .redirects(0)
        .build()
        .get(&format!("{SITE}/{}_vpl.zip", version.id))
        .set("User-Agent", CLIENT)
        .call()
        .map_err(|_| failed())?;
    let mut zip = vec![];
    response
        .into_reader()
        .take(32 << 20)
        .read_to_end(&mut zip)
        .map_err(|_| failed())?;
    let text = text(&zip).ok_or_else(failed)?;
    let verses = Bible::with(&text, false).verses;
    if verses.iter().filter(|v| !v.text.is_empty()).count() < 28_000 {
        return Err(format!("{} llegó incompleta. No se guardó.", version.name));
    }
    Ok(text)
}
/// The verse list inside one of their ZIP files. None if it is damaged or something else.
pub fn text(zip: &[u8]) -> Option<String> {
    let short =
        |at: usize| Some(u16::from_le_bytes(zip.get(at..at + 2)?.try_into().ok()?) as usize);
    let long = |at: usize| Some(u32::from_le_bytes(zip.get(at..at + 4)?.try_into().ok()?) as usize);
    let end = zip.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let mut at = long(end + 16)?;
    for _ in 0..short(end + 10)? {
        if zip.get(at..at + 4)? != b"PK\x01\x02" {
            return None;
        }
        let name = at + 46..at + 46 + short(at + 28)?;
        if !zip.get(name.clone())?.ends_with(b"_vpl.txt") {
            at = name.end + short(at + 30)? + short(at + 32)?;
            continue;
        }
        let (method, sum, packed) = (short(at + 10)?, long(at + 16)?, long(at + 20)?);
        let local = long(at + 42)?;
        let start = local + 30 + short(local + 26)? + short(local + 28)?;
        let data = zip.get(start..start.checked_add(packed)?)?;
        let mut out = vec![];
        match method {
            0 => out.extend_from_slice(data),
            8 => {
                flate2::read::DeflateDecoder::new(data)
                    .take(32 << 20)
                    .read_to_end(&mut out)
                    .ok()?;
            }
            _ => return None,
        }
        let mut crc = flate2::Crc::new();
        crc.update(&out);
        return (crc.sum() as usize == sum)
            .then(|| String::from_utf8(out).ok())
            .flatten();
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    fn zip(name: &str, body: &str) -> Vec<u8> {
        let mut pack = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::fast());
        pack.write_all(body.as_bytes()).unwrap();
        let data = pack.finish().unwrap();
        let mut crc = flate2::Crc::new();
        crc.update(body.as_bytes());
        let mut head = vec![20, 0, 0, 0, 8, 0, 0, 0, 0, 0];
        head.extend(crc.sum().to_le_bytes());
        head.extend((data.len() as u32).to_le_bytes());
        head.extend((body.len() as u32).to_le_bytes());
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0, 0]);
        let mut out = [b"PK\x03\x04".as_slice(), &head, name.as_bytes(), &data].concat();
        let start = out.len() as u32;
        out.extend(
            [
                b"PK\x01\x02\x14\x00".as_slice(),
                &head,
                &[0; 14],
                name.as_bytes(),
            ]
            .concat(),
        );
        let size = out.len() as u32 - start;
        out.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0");
        out.extend(size.to_le_bytes());
        out.extend(start.to_le_bytes());
        out.extend([0, 0]);
        out
    }
    #[test]
    fn reads_only_a_complete_file() {
        let good = zip("abc_vpl.txt", "JOH 3:16 Porque de tal manera\n");
        assert_eq!(text(&good).unwrap(), "JOH 3:16 Porque de tal manera\n");
        assert_eq!(text(&zip("about.htm", "x")), None);
        // The last two bytes only say that there is no comment.
        for cut in 0..good.len() - 2 {
            assert_eq!(text(&good[..cut]), None);
        }
        let mut bad = good.clone();
        bad[14] ^= 1; // Local copy of the checksum. The central one decides.
        assert!(text(&bad).is_some());
        let central = good.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        bad[central + 16] ^= 1;
        assert_eq!(text(&bad), None);
    }
}

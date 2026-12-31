// Only the endpoint and model are serializable. Keys stay in the platform vault.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{io::Read, time::Duration};
use zeroize::Zeroizing;

pub const DEFAULT_BASE: &str = "https://api.openai.com/v1";
pub const CLAUDE_BASE: &str = "https://api.anthropic.com/v1";
pub const CLAUDE_VERSION: &str = "2026-10-21";
/// Offered before a key exists. The real list replaces them. Fast and cheap goes first.
pub const CLAUDE_MODELS: [&str; 3] = ["claude-haiku-5-5", "claude-sonnet-5-6", "claude-opus-5-6"];
/// The newest Haiku, Sonnet and Opus of a list, so that a new one needs no update of Adora.
pub fn newest(models: &[String]) -> [String; 3] {
    // «claude-opus-7» is above «claude-opus-5-6». Dates at the end are not versions.
    let version = |rest: &str| -> Option<Vec<u32>> {
        let parts: Vec<_> = rest.split('-').filter(|v| v.len() < 8).collect();
        let numbers: Option<Vec<u32>> = parts.iter().map(|v| v.parse().ok()).collect();
        numbers.filter(|v| !v.is_empty())
    };
    CLAUDE_MODELS.map(|usual| {
        let end = usual.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
        let family = &usual[..end];
        models
            .iter()
            .filter_map(|id| Some((version(id.strip_prefix(family)?)?, id)))
            .max_by_key(|(v, id)| (v.clone(), std::cmp::Reverse(id.len())))
            .map_or_else(|| usual.into(), |(_, id)| id.clone())
    })
}
/// Claude has its own API. Every other service speaks Chat Completions.
pub fn is_claude(base: &str) -> bool {
    base == CLAUDE_BASE
}
pub const OWNER: &str = "lumina-cloud";
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Profile {
    pub base: String,
    pub model: String,
}
pub struct Access {
    pub profile: Profile,
    pub key: Zeroizing<String>,
}
pub fn endpoint(raw: &str) -> Result<String, String> {
    let bad = "Escribe una URL base HTTPS sin credenciales, parámetros ni fragmentos.";
    let u = url::Url::parse(raw.trim()).map_err(|_| bad)?;
    if u.scheme() != "https"
        || !u.has_host()
        || !u.username().is_empty()
        || u.password().is_some()
        || u.query().is_some()
        || u.fragment().is_some()
    {
        return Err(bad.into());
    }
    let base = u.as_str().trim_end_matches('/');
    Ok(base
        .strip_suffix("/chat/completions")
        .or_else(|| base.strip_suffix("/messages"))
        .unwrap_or(base)
        .trim_end_matches('/')
        .to_string())
}
pub fn vault_id(base: &str) -> String {
    let id = format!("{:x}", Sha256::digest(base.as_bytes()));
    format!("https://lumina-{}.{}.invalid", &id[..32], &id[32..])
}
pub fn secret(raw: &str) -> Result<Zeroizing<String>, String> {
    let key = raw.trim();
    if key.is_empty() || key.len() > 2048 || !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("Introduce una API key válida, sin espacios ni saltos de línea.".into());
    }
    Ok(Zeroizing::new(key.into()))
}
pub fn model_id(raw: &str) -> Result<String, String> {
    let model = raw.trim();
    if model.is_empty()
        || model.len() > 200
        || model.chars().any(|c| c.is_control() || c.is_whitespace())
        || model.starts_with("sk-")
    {
        return Err("Selecciona un modelo o escribe su identificador.".into());
    }
    Ok(model.to_string())
}
impl Profile {
    pub fn new(base: &str, model: &str) -> Result<Self, String> {
        Ok(Self {
            base: endpoint(base)?,
            model: model_id(model)?,
        })
    }
    pub fn environment() -> Option<Self> {
        Self::new(
            &std::env::var("LUMINA_CLOUD_URL").ok()?,
            &std::env::var("LUMINA_CLOUD_MODEL").ok()?,
        )
        .ok()
    }
}
impl Access {
    pub fn environment() -> Result<Self, String> {
        let missing = "Abre IA y configura la API key y el modelo de nube.";
        let profile = Profile::environment().ok_or(missing)?;
        let raw = Zeroizing::new(std::env::var("LUMINA_CLOUD_KEY").map_err(|_| missing)?);
        Ok(Self {
            profile,
            key: secret(&raw)?,
        })
    }
}
fn parse_models(data: &serde_json::Value) -> Result<Vec<String>, String> {
    let mut models: Vec<_> = data["data"]
        .as_array()
        .ok_or("Formato de modelos incompatible. Introduce el modelo manualmente.")?
        .iter()
        .filter_map(|m| {
            // Seconds in most services, a date in Claude. Both compare well as they are.
            let born = m["created"].as_u64().unwrap_or_default();
            let date = m["created_at"].as_str().unwrap_or_default();
            Some(((born, date), model_id(m["id"].as_str()?).ok()?))
        })
        .filter(|(_, id)| {
            ![
                "embedding",
                "transcribe",
                "moderation",
                "whisper",
                "tts-",
                "dall-e",
                "image-",
                "realtime",
                "audio",
                "sora",
                "babbage",
                "davinci",
            ]
            .iter()
            .any(|token| id.contains(*token))
        })
        .collect();
    // The newest first.
    models.sort_unstable_by(|(a, x), (b, y)| b.cmp(a).then_with(|| x.cmp(y)));
    let mut models: Vec<_> = models.into_iter().map(|(_, id)| id).collect();
    let mut seen = std::collections::HashSet::new();
    models.retain(|id| seen.insert(id.clone()));
    if models.is_empty() {
        return Err("Sin modelos de texto detectados. Puedes escribir el identificador.".into());
    }
    Ok(models)
}
pub fn models(base: &str, key: &str) -> Result<Vec<String>, String> {
    let base = endpoint(base)?;
    let claude = is_claude(&base);
    let url = format!("{base}/models{}", if claude { "?limit=100" } else { "" });
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(Duration::from_secs(15))
        .build();
    let ask = |url: &str| {
        let req = agent.get(url);
        let req = if claude {
            req.set("x-api-key", key)
                .set("anthropic-version", CLAUDE_VERSION)
        } else {
            req.set("Authorization", &format!("Bearer {key}"))
        };
        req.call().map_err(|err| match err {
            // Grok answers 400 to a wrong key.
            ureq::Error::Status(400 | 401 | 403, _) => {
                "El servicio no aceptó la clave. Revisa que esté completa y activa."
            }
            ureq::Error::Status(429, _) => {
                "El proveedor alcanzó su límite temporal. Inténtalo más tarde."
            }
            ureq::Error::Status(_, _) => {
                "El proveedor no permite listar modelos. Puedes indicar uno manualmente."
            }
            _ => "No se pudo conectar al proveedor. Revisa la dirección y la conexión.",
        })
    };
    // OpenRouter gives its list to anybody, so the key is asked for on its own.
    if base == "https://openrouter.ai/api/v1" {
        ask(&format!("{base}/key"))?;
    }
    let resp = ask(&url)?;
    let data = serde_json::from_reader(resp.into_reader().take(4 * 1024 * 1024))
        .map_err(|_| "Respuesta de modelos inválida.")?;
    parse_models(&data)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_claude_models_take_their_place() {
        let list = |v: &[&str]| v.iter().map(|m| m.to_string()).collect::<Vec<_>>();
        assert_eq!(newest(&[]), CLAUDE_MODELS.map(String::from));
        let found = newest(&list(&[
            "claude-haiku-4-5-20251001",
            "claude-haiku-5-5",
            "claude-opus-5-6",
            "claude-opus-7",
            "claude-opus-7-20270301",
            "claude-opus-next",
            "claude-other-9",
            "claude-sonnet-5-10",
            "claude-sonnet-5-6",
        ]));
        assert_eq!(
            found,
            ["claude-haiku-5-5", "claude-sonnet-5-10", "claude-opus-7"]
        );
    }
    #[test]
    fn the_newest_models_come_first() {
        let parse = |v| parse_models(&v).unwrap();
        assert_eq!(
            parse(serde_json::json!({"data": [
                {"id": "a-old", "created": 10}, {"id": "b-new", "created": 30},
                {"id": "a-old", "created": 10}, {"id": "gpt-audio", "created": 40}
            ]})),
            ["b-new", "a-old"]
        );
        assert_eq!(
            parse(serde_json::json!({"data": [
                {"id": "claude-opus-5-6", "created_at": "2026-11-01T00:00:00Z"},
                {"id": "claude-opus-7", "created_at": "2027-02-01T00:00:00Z"}
            ]})),
            ["claude-opus-7", "claude-opus-5-6"]
        );
    }
    #[test]
    fn provider_boundaries() {
        assert_eq!(
            endpoint("https://EXAMPLE.org/v1/chat/completions/").unwrap(),
            "https://example.org/v1"
        );
        for raw in [
            "http://example.org",
            "https://user:key@example.org",
            "https://example.org/?key=private",
            "https://example.org/#123",
        ] {
            assert!(endpoint(raw).is_err());
        }
        assert!(is_claude(
            &endpoint("https://api.anthropic.com/v1/messages").unwrap()
        ));
        assert!(!is_claude(DEFAULT_BASE));
        assert_ne!(vault_id("https://a.example"), vault_id("https://b.example"));
        assert!(secret("abc\r\nToken").is_err());
        assert!(model_id("sk-example").is_err());
        let parsed = parse_models(
            &serde_json::json!({"data":[{"id":"z"},{"id":"a"},{"id":"z"},{"id":"embedding-1"}]}),
        )
        .unwrap();
        assert_eq!(parsed, vec!["a", "z"]);
    }
}

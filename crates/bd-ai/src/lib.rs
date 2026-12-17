//! # bd-ai
//!
//! Dessin des cases par une IA d'image, via OpenRouter (modèle Recraft par défaut).
//!
//! - [`panel_prompt`] compose la demande à partir du style de l'album, de la description
//!   de la case et des personnages présents ;
//! - [`nearest_aspect`] choisit le format d'image le plus proche de la case ;
//! - [`generate_image`] appelle OpenRouter et renvoie l'image (WebP, PNG ou JPEG) ;
//! - [`ApiKey`] range la clé de l'utilisateur dans son dossier de configuration.

use base64::Engine;
use bd_core::{Document, Panel};
use std::path::PathBuf;
use std::time::Duration;

/// Modèle d'image utilisé par défaut.
pub const DEFAULT_MODEL: &str = "recraft/recraft-v4.1-flash-v2:free";
const ENDPOINT: &str = "https://openrouter.ai/api/v1/chat/completions";

#[derive(Debug, thiserror::Error)]
/// Erreurs de génération d'image. Les messages s'affichent tels quels dans l'inspecteur.
pub enum AiError {
    #[error("aucune clé OpenRouter : saisissez-la dans l'inspecteur de la case")]
    /// Aucune clé OpenRouter configurée.
    NoKey,
    #[error("OpenRouter a refusé la demande ({status}) : {message}")]
    /// OpenRouter a répondu par un statut d'erreur HTTP.
    Http {
        /// Statut HTTP.
        status: u16,
        /// Message d'erreur renvoyé par OpenRouter.
        message: String,
    },
    #[error("connexion à OpenRouter impossible : {0}")]
    /// Échec réseau (DNS, TLS, délai dépassé…).
    Network(String),
    #[error("réponse inattendue d'OpenRouter : {0}")]
    /// Réponse reçue mais sans image exploitable.
    Response(String),
}

/// Formats proposés par les générateurs d'images (Recraft refuse le 21:9).
const RATIOS: [(&str, f32); 8] = [
    ("16:9", 16.0 / 9.0),
    ("3:2", 1.5),
    ("4:3", 4.0 / 3.0),
    ("1:1", 1.0),
    ("4:5", 0.8),
    ("3:4", 0.75),
    ("2:3", 2.0 / 3.0),
    ("9:16", 9.0 / 16.0),
];

/// Le format d'image le plus proche des proportions `w` × `h`.
pub fn nearest_aspect(w: f32, h: f32) -> &'static str {
    let r = (w / h.max(0.01)).ln();
    RATIOS
        .iter()
        .min_by(|a, b| (a.1.ln() - r).abs().total_cmp(&(b.1.ln() - r).abs()))
        .map_or("1:1", |(n, _)| *n)
}

/// Compose la demande d'image d'une case.
pub fn panel_prompt(doc: &Document, panel: &Panel) -> String {
    let mut out = String::new();
    out.push_str(panel.script.trim());
    let cast: Vec<String> = panel
        .characters
        .iter()
        .filter_map(|id| doc.character(*id))
        .map(|c| {
            if c.description.trim().is_empty() {
                c.name.clone()
            } else {
                format!("{} : {}", c.name, c.description.trim())
            }
        })
        .collect();
    if !cast.is_empty() {
        out.push_str("\nPersonnages : ");
        out.push_str(&cast.join(" ; "));
    }
    let style = if doc.meta.style.trim().is_empty() {
        "Illustration de bande dessinée franco-belge, ligne claire, encrage net, couleurs vives"
    } else {
        doc.meta.style.trim()
    };
    out.push_str("\nStyle : ");
    out.push_str(style);
    out.push_str(". Laisser un espace calme en haut de l'image pour les bulles. Aucun texte, aucune lettre, aucune bulle, aucun cadre.");
    out
}

/// Corps de la requête OpenRouter.
pub fn request_body(model: &str, prompt: &str, aspect: &str) -> serde_json::Value {
    serde_json::json!({
        "model": model,
        "messages": [{"role": "user", "content": prompt}],
        "modalities": ["image"],
        "image_config": {"aspect_ratio": aspect},
    })
}

/// Extrait l'image d'une réponse OpenRouter (`choices[0].message.images[].image_url.url`,
/// en `data:` base64).
///
/// # Errors
///
/// [`AiError::Response`] si la réponse ne contient aucune image décodable.
pub fn parse_response(body: &serde_json::Value) -> Result<Vec<u8>, AiError> {
    let images = body
        .pointer("/choices/0/message/images")
        .and_then(|v| v.as_array())
        .ok_or_else(|| AiError::Response(truncate(&body.to_string())))?;
    for img in images {
        let url = img
            .pointer("/image_url/url")
            .or_else(|| img.get("url"))
            .and_then(|v| v.as_str());
        if let Some(data) = url.and_then(|u| u.strip_prefix("data:")) {
            let b64 = data.split_once(',').map_or(data, |(_, b)| b);
            return base64::engine::general_purpose::STANDARD
                .decode(b64.trim())
                .map_err(|e| AiError::Response(e.to_string()));
        }
        if let Some(url) = url {
            return download(url);
        }
    }
    Err(AiError::Response("aucune image dans la réponse".into()))
}

fn truncate(s: &str) -> String {
    s.chars().take(300).collect()
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(240)))
        .http_status_as_error(false)
        .build()
        .into()
}

fn download(url: &str) -> Result<Vec<u8>, AiError> {
    let mut resp = agent()
        .get(url)
        .call()
        .map_err(|e| AiError::Network(e.to_string()))?;
    resp.body_mut()
        .with_config()
        .limit(64 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| AiError::Network(e.to_string()))
}

/// Dessine une image (appel bloquant : à lancer hors du fil de l'interface).
///
/// # Errors
///
/// [`AiError::NoKey`] sans clé, [`AiError::Network`] si l'appel échoue,
/// [`AiError::Http`] si OpenRouter refuse la demande, [`AiError::Response`] si la
/// réponse ne contient pas d'image.
pub fn generate_image(
    key: &str,
    model: &str,
    prompt: &str,
    aspect: &str,
) -> Result<Vec<u8>, AiError> {
    if key.trim().is_empty() {
        return Err(AiError::NoKey);
    }
    let body = request_body(model, prompt, aspect);
    let mut resp = agent()
        .post(ENDPOINT)
        .header("Authorization", &format!("Bearer {}", key.trim()))
        .header("X-Title", "BD Maker")
        .header("Content-Type", "application/json")
        .send(body.to_string())
        .map_err(|e| AiError::Network(e.to_string()))?;
    let status = resp.status().as_u16();
    let text = resp
        .body_mut()
        .with_config()
        .limit(64 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| AiError::Network(e.to_string()))?;
    if status >= 400 {
        let message = serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .and_then(|v| {
                v.pointer("/error/message")
                    .and_then(|m| m.as_str())
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| truncate(&text));
        return Err(AiError::Http { status, message });
    }
    let json: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| AiError::Response(e.to_string()))?;
    parse_response(&json)
}

/// Clé OpenRouter de l'utilisateur : variable `OPENROUTER_API_KEY`, sinon fichier
/// `openrouter.key` dans le dossier de configuration de BD Maker (lisible par lui seul).
pub struct ApiKey;

impl ApiKey {
    fn path() -> Option<PathBuf> {
        directories::ProjectDirs::from("", "", "BD Maker")
            .map(|d| d.config_dir().join("openrouter.key"))
    }

    /// Lit la clé : variable d'environnement d'abord, fichier ensuite. `None` si absente ou vide.
    pub fn load() -> Option<String> {
        if let Ok(k) = std::env::var("OPENROUTER_API_KEY")
            && !k.trim().is_empty()
        {
            return Some(k.trim().to_owned());
        }
        let k = std::fs::read_to_string(Self::path()?).ok()?;
        let k = k.trim();
        (!k.is_empty()).then(|| k.to_owned())
    }

    /// Enregistre la clé dans le fichier de configuration, en mode `0600` sous Unix.
    ///
    /// # Errors
    ///
    /// Erreur d'entrée/sortie si le dossier de configuration est introuvable ou non inscriptible.
    pub fn save(key: &str) -> std::io::Result<()> {
        let path = Self::path()
            .ok_or_else(|| std::io::Error::other("dossier de configuration introuvable"))?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, key.trim())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bd_core::{Character, ProjectKind};

    #[test]
    fn aspect_follows_panel_shape() {
        assert_eq!(nearest_aspect(190.0, 103.0), "16:9");
        assert_eq!(nearest_aspect(61.0, 83.0), "3:4");
        assert_eq!(nearest_aspect(80.0, 80.0), "1:1");
        assert_eq!(nearest_aspect(300.0, 80.0), "16:9");
    }

    #[test]
    fn prompt_has_scene_cast_and_style() {
        let mut doc = Document::new("Essai", ProjectKind::ShortStory);
        let mut lou = Character::new("Lou");
        lou.description = "neuf ans, ciré jaune".into();
        let id = lou.id;
        doc.characters.push(lou);
        doc.meta.style = "ligne claire".into();
        let mut panel = doc.chapters[0].pages[0].panels[0].clone();
        panel.script = "Lou court sous la pluie.".into();
        panel.characters = vec![id];
        let p = panel_prompt(&doc, &panel);
        assert!(p.starts_with("Lou court sous la pluie."));
        assert!(p.contains("Lou : neuf ans, ciré jaune"));
        assert!(p.contains("Style : ligne claire"));
    }

    #[test]
    fn parses_data_url_response() {
        let png = [0x89u8, b'P', b'N', b'G', 1, 2, 3];
        let b64 = base64::engine::general_purpose::STANDARD.encode(png);
        let body = serde_json::json!({
            "choices": [{"message": {"images": [{"type": "image_url", "image_url": {"url": format!("data:image/png;base64,{b64}")}}]}}]
        });
        assert_eq!(parse_response(&body).unwrap(), png);
        let empty = serde_json::json!({"choices": [{"message": {"content": "non"}}]});
        assert!(parse_response(&empty).is_err());
    }

    #[test]
    fn request_asks_for_an_image_in_the_panel_format() {
        let b = request_body(DEFAULT_MODEL, "un phare", "3:4");
        assert_eq!(b["modalities"][0], "image");
        assert_eq!(b["image_config"]["aspect_ratio"], "3:4");
    }
}

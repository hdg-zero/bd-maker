use bd_core::ImageHash;

/// Description d'une image stockée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageInfo {
    /// Empreinte BLAKE3 du contenu.
    pub hash: ImageHash,
    /// Type MIME (`image/png`, `image/jpeg` ou `image/webp`).
    pub media_type: String,
    /// Taille, en octets.
    pub size: u64,
}

/// Reconnaît le format d'une image à ses premiers octets.
pub fn sniff_media_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

pub(crate) fn extension(media_type: &str) -> &'static str {
    match media_type {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        _ => "bin",
    }
}

pub(crate) fn hash(bytes: &[u8]) -> ImageHash {
    ImageHash(blake3::hash(bytes).to_hex().to_string())
}

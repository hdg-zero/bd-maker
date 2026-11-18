//! Illustrations des cases : décodées depuis le fichier projet et recadrées à la taille
//! de chaque case (remplissage « cover », centré), une seule fois par case.

use bd_core::{ImageHash, Rect};
use bd_store::ProjectFile;
use iced::widget::image::Handle;
use std::cell::RefCell;
use std::collections::HashMap;

/// Cache des images décodées et des vignettes recadrées.
#[derive(Default)]
pub struct ImageCache {
    decoded: RefCell<HashMap<ImageHash, Option<image::RgbaImage>>>,
    cropped: RefCell<HashMap<(ImageHash, u32, u32), Handle>>,
}

impl ImageCache {
    /// Charge les images du projet (appelé à l'ouverture et quand une image est ajoutée).
    pub fn load(&self, file: &ProjectFile) {
        let Ok(infos) = file.images() else { return };
        let mut decoded = self.decoded.borrow_mut();
        for info in infos {
            if decoded.contains_key(&info.hash) {
                continue;
            }
            let img = file
                .image(&info.hash)
                .ok()
                .flatten()
                .and_then(|bytes| image::load_from_memory(&bytes).ok())
                .map(|i| i.to_rgba8());
            if img.is_none() {
                tracing::warn!("image illisible : {:?}", info.hash);
            }
            decoded.insert(info.hash, img);
        }
    }

    /// L'image recadrée aux proportions de `frame`, ou `None` si elle est absente.
    pub fn handle(&self, hash: &ImageHash, frame: &Rect) -> Option<Handle> {
        // Clé : proportions de la case au millième près.
        let ratio = ((frame.width / frame.height) * 1000.0).round() as u32;
        let key = (hash.clone(), ratio, 0);
        if let Some(h) = self.cropped.borrow().get(&key) {
            return Some(h.clone());
        }
        let decoded = self.decoded.borrow();
        let img = decoded.get(hash)?.as_ref()?;
        let (w, h) = img.dimensions();
        let target = frame.width / frame.height;
        let (cw, ch) = if w as f32 / h as f32 > target {
            (((h as f32) * target).round() as u32, h)
        } else {
            (w, ((w as f32) / target).round() as u32)
        };
        let (cw, ch) = (cw.clamp(1, w), ch.clamp(1, h));
        let sub = image::imageops::crop_imm(img, (w - cw) / 2, (h - ch) / 2, cw, ch).to_image();
        let handle = Handle::from_rgba(cw, ch, sub.into_raw());
        self.cropped.borrow_mut().insert(key, handle.clone());
        Some(handle)
    }
}

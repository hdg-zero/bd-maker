//! Illustrations et rendu des planches pour l'aperçu.
//!
//! Les images du projet sont décodées une fois. Les planches sont dessinées par
//! `bd-render`, le même moteur que l'export PDF : l'aperçu montre exactement la page
//! imprimée. Chaque rendu est mis en cache tant que la planche ne change pas.

use bd_core::{Document, ImageHash, Page};
use bd_render::{Lettering, RenderOptions, render_page};
use bd_store::ProjectFile;
use iced::widget::image::Handle;
use image::RgbaImage;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

/// Clé d'un rendu : planche, empreinte de son contenu, largeur en pixels.
type RenderKey = (bd_core::PageId, u64, u32, bool);

pub struct ImageCache {
    decoded: RefCell<HashMap<ImageHash, Arc<RgbaImage>>>,
    renders: RefCell<HashMap<RenderKey, Handle>>,
    lettering: Lettering,
}

impl Default for ImageCache {
    fn default() -> Self {
        Self {
            decoded: RefCell::default(),
            renders: RefCell::default(),
            lettering: Lettering::new(),
        }
    }
}

impl ImageCache {
    /// Charge les images du projet (à l'ouverture et quand une image est ajoutée).
    pub fn load(&self, file: &ProjectFile) {
        let Ok(infos) = file.images() else { return };
        let mut decoded = self.decoded.borrow_mut();
        for info in infos {
            if decoded.contains_key(&info.hash) {
                continue;
            }
            match file
                .image(&info.hash)
                .ok()
                .flatten()
                .and_then(|bytes| image::load_from_memory(&bytes).ok())
            {
                Some(img) => {
                    decoded.insert(info.hash, Arc::new(img.to_rgba8()));
                }
                None => tracing::warn!("image illisible : {:?}", info.hash),
            }
        }
    }

    /// Les polices du lettrage.
    pub fn lettering(&self) -> &Lettering {
        &self.lettering
    }

    /// Les images décodées, pour l'export.
    pub fn source(&self) -> impl Fn(&ImageHash) -> Option<Arc<RgbaImage>> + '_ {
        |h| self.decoded.borrow().get(h).cloned()
    }

    /// Rendu de la planche à `px_per_mm`, mis en cache.
    pub fn page(&self, doc: &Document, page: &Page, px_per_mm: f32, lettering: bool) -> Handle {
        let mut hasher = DefaultHasher::new();
        serde_json::to_vec(page)
            .unwrap_or_default()
            .hash(&mut hasher);
        doc.page_number(page.id).hash(&mut hasher);
        let width = (doc.meta.format.width_mm * px_per_mm).round() as u32;
        let key = (page.id, hasher.finish(), width, lettering);
        if let Some(h) = self.renders.borrow().get(&key) {
            return h.clone();
        }
        let source = self.source();
        let pixmap = render_page(
            doc,
            page,
            &source,
            &self.lettering,
            RenderOptions {
                px_per_mm,
                page_number: doc.page_number(page.id),
                lettering,
            },
        );
        let handle = Handle::from_rgba(pixmap.width(), pixmap.height(), pixmap.take());
        let mut renders = self.renders.borrow_mut();
        // Les anciens rendus d'une planche modifiée ne resservent plus.
        renders.retain(|k, _| k.0 != page.id || k.2 != width || k.3 != lettering);
        if renders.len() > 64 {
            renders.clear();
        }
        renders.insert(key, handle.clone());
        handle
    }
}

//! Exporte un projet `.bdm` en PDF (couverture + planches) et en PNG, une image par page.
//!
//! ```sh
//! cargo run --release -p bd-render --example exporter_album -- album.bdm sortie/album
//! ```
//! Produit `sortie/album.pdf`, `sortie/album-couverture.png`, `sortie/album-planche-1.png`…

use bd_core::ImageHash;
use bd_render::{Lettering, PRINT_PX_PER_MM, RenderOptions, export_pdf, render_cover, render_page};
use bd_store::ProjectFile;
use std::collections::HashMap;
use std::sync::Arc;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, out] = args.as_slice() else {
        eprintln!("usage : exporter_album <album.bdm> <préfixe de sortie>");
        std::process::exit(2);
    };
    let (file, opened) = ProjectFile::open(input)?;
    let doc = opened.document;
    let mut decoded: HashMap<ImageHash, Arc<image::RgbaImage>> = HashMap::new();
    for info in file.images()? {
        if let Some(bytes) = file.image(&info.hash)? {
            decoded.insert(
                info.hash.clone(),
                Arc::new(image::load_from_memory(&bytes)?.to_rgba8()),
            );
        }
    }
    let images = |h: &ImageHash| decoded.get(h).cloned();
    let lettering = Lettering::new();
    if let Some(dir) = std::path::Path::new(out).parent() {
        std::fs::create_dir_all(dir)?;
    }
    render_cover(&doc, &images, &lettering, PRINT_PX_PER_MM)
        .save_png(format!("{out}-couverture.png"))?;
    for (i, page) in doc.pages().enumerate() {
        let opts = RenderOptions {
            px_per_mm: PRINT_PX_PER_MM,
            page_number: Some(i + 1),
            lettering: true,
        };
        render_page(&doc, page, &images, &lettering, opts)
            .save_png(format!("{out}-planche-{}.png", i + 1))?;
    }
    std::fs::write(format!("{out}.pdf"), export_pdf(&doc, &images, true))?;
    file.close(&doc)?;
    println!("{out}.pdf : {} planches + couverture", doc.page_count());
    Ok(())
}

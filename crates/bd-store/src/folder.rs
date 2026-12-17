use crate::error::StoreError;
use crate::images::extension;
use crate::project::ProjectFile;
use bd_core::Document;
use std::path::Path;

/// Exporte le projet en « dossier ouvert » : `projet.json` (document lisible, adapté à
/// Git) et `images/<empreinte>.<ext>`. Sert à l'archivage et au contrôle de version.
///
/// # Errors
///
/// Erreur d'entrée/sortie à l'écriture, ou erreur de lecture d'une image du projet.
pub fn export_folder(file: &ProjectFile, doc: &Document, dir: &Path) -> Result<(), StoreError> {
    std::fs::create_dir_all(dir.join("images"))?;
    std::fs::write(dir.join("projet.json"), serde_json::to_vec_pretty(doc)?)?;
    for info in file.images()? {
        if let Some(bytes) = file.image(&info.hash)? {
            let name = format!("{}.{}", info.hash.0, extension(&info.media_type));
            std::fs::write(dir.join("images").join(name), bytes)?;
        }
    }
    Ok(())
}

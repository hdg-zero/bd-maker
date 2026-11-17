//! Liste des projets récents et dossiers par défaut.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const MAX_RECENT: usize = 12;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecentProject {
    pub path: PathBuf,
    pub title: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct RecentProjects {
    pub items: Vec<RecentProject>,
}

/// Dossier de configuration (surchargeable par `BD_MAKER_CONFIG_DIR`, utile aux tests).
pub fn config_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("BD_MAKER_CONFIG_DIR") {
        return Some(PathBuf::from(dir));
    }
    directories::ProjectDirs::from("fr", "BD Maker", "bd-maker")
        .map(|d| d.config_dir().to_path_buf())
}

/// Dossier où sont créés les nouveaux projets : `~/Documents/BD Maker`
/// (surchargeable par `BD_MAKER_PROJECTS_DIR`).
pub fn projects_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("BD_MAKER_PROJECTS_DIR") {
        return PathBuf::from(dir);
    }
    let base = directories::UserDirs::new()
        .and_then(|u| u.document_dir().map(Path::to_path_buf))
        .or_else(|| directories::BaseDirs::new().map(|b| b.home_dir().to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("BD Maker")
}

/// Chemin libre pour un nouveau projet nommé d'après son titre.
pub fn new_project_path(dir: &Path, title: &str) -> PathBuf {
    let stem: String = title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_'".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim()
        .chars()
        .take(80)
        .collect();
    let stem = if stem.is_empty() {
        "Sans titre".to_owned()
    } else {
        stem
    };
    let ext = bd_store::FILE_EXTENSION;
    let mut path = dir.join(format!("{stem}.{ext}"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{stem} ({n}).{ext}"));
        n += 1;
    }
    path
}

impl RecentProjects {
    fn file() -> Option<PathBuf> {
        config_dir().map(|d| d.join("recent.json"))
    }

    pub fn load() -> Self {
        let mut list: Self = Self::file()
            .and_then(|f| std::fs::read(f).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        list.items.retain(|p| p.path.is_file());
        list
    }

    pub fn save(&self) {
        let Some(file) = Self::file() else { return };
        if let Some(parent) = file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match serde_json::to_vec_pretty(self) {
            Ok(bytes) => {
                if let Err(err) = std::fs::write(&file, bytes) {
                    tracing::warn!("projets récents non enregistrés : {err}");
                }
            }
            Err(err) => tracing::warn!("projets récents non sérialisés : {err}"),
        }
    }

    /// Place le projet en tête de liste.
    pub fn touch(&mut self, path: &Path, title: &str) {
        self.items.retain(|p| p.path != path);
        self.items.insert(
            0,
            RecentProject {
                path: path.to_path_buf(),
                title: title.to_owned(),
            },
        );
        self.items.truncate(MAX_RECENT);
    }

    pub fn forget(&mut self, path: &Path) {
        self.items.retain(|p| p.path != path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_project_path_is_unique_and_safe() {
        let dir = tempfile::tempdir().unwrap();
        let a = new_project_path(dir.path(), "L'été / à la plage");
        assert_eq!(a.file_name().unwrap(), "L'été _ à la plage.bdm");
        std::fs::write(&a, b"x").unwrap();
        let b = new_project_path(dir.path(), "L'été / à la plage");
        assert_eq!(b.file_name().unwrap(), "L'été _ à la plage (2).bdm");
        assert_eq!(
            new_project_path(dir.path(), "  ").file_name().unwrap(),
            "Sans titre.bdm"
        );
    }

    #[test]
    fn touch_moves_to_front_and_caps() {
        let mut r = RecentProjects::default();
        for i in 0..20 {
            r.touch(Path::new(&format!("/p/{i}.bdm")), "t");
        }
        r.touch(Path::new("/p/5.bdm"), "cinq");
        assert_eq!(r.items.len(), MAX_RECENT);
        assert_eq!(r.items[0].title, "cinq");
        assert_eq!(
            r.items
                .iter()
                .filter(|p| p.path == Path::new("/p/5.bdm"))
                .count(),
            1
        );
    }
}

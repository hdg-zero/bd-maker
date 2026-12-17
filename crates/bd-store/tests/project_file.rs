//! Tests d'intégration du fichier projet `.bdm` : création, réouverture, récupération, verrou.

use bd_core::*;
use bd_store::*;
use std::path::Path;

/// Une image PNG 1×1 valide.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0,
    0x1F, 0x00, 0x05, 0x00, 0x01, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

fn edit_a_bit(ed: &mut Editor, file: &mut ProjectFile, n: usize) {
    let page = ed.document().chapters[0].pages[0].id;
    for i in 0..n {
        let cmd = ed
            .execute(Command::SetPageScript {
                id: page,
                script: format!("version {i}"),
            })
            .unwrap();
        file.record(&cmd).unwrap();
        ed.seal();
    }
}

fn new_project(dir: &Path) -> (std::path::PathBuf, Editor, ProjectFile) {
    let path = dir.join("Mon album.bdm");
    let doc = Document::new("Mon album", ProjectKind::Album);
    let file = ProjectFile::create(&path, &doc).unwrap();
    (path, Editor::new(doc), file)
}

#[test]
fn create_close_open_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut ed, mut file) = new_project(dir.path());
    edit_a_bit(&mut ed, &mut file, 3);
    file.close(ed.document()).unwrap();

    // Un seul fichier sur le disque après une fermeture propre.
    let names: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, vec!["Mon album.bdm".to_string()]);
    assert_eq!(ProjectFile::peek_title(&path).as_deref(), Some("Mon album"));

    let (_file, opened) = ProjectFile::open(&path).unwrap();
    assert!(!opened.recovered);
    assert_eq!(opened.replayed, 0);
    assert_eq!(&opened.document, ed.document());
}

#[test]
fn refuses_to_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    let (path, ed, file) = new_project(dir.path());
    file.close(ed.document()).unwrap();
    let err = ProjectFile::create(&path, ed.document()).unwrap_err();
    assert!(matches!(err, StoreError::AlreadyExists));
}

#[test]
fn second_open_is_refused_while_project_is_open() {
    let dir = tempfile::tempdir().unwrap();
    let (path, _ed, _file) = new_project(dir.path());
    let err = ProjectFile::open(&path).unwrap_err();
    assert!(matches!(err, StoreError::AlreadyOpen), "{err:?}");
}

#[test]
fn rejects_files_that_are_not_projects() {
    let dir = tempfile::tempdir().unwrap();
    let text = dir.path().join("notes.bdm");
    std::fs::write(
        &text,
        "pas une base SQLite, juste du texte un peu long pour l'en-tête…",
    )
    .unwrap();
    assert!(matches!(
        ProjectFile::open(&text).unwrap_err(),
        StoreError::NotAProject
    ));

    let other_db = dir.path().join("autre.bdm");
    rusqlite::Connection::open(&other_db)
        .unwrap()
        .execute_batch("CREATE TABLE t (x INTEGER);")
        .unwrap();
    assert!(matches!(
        ProjectFile::open(&other_db).unwrap_err(),
        StoreError::NotAProject
    ));
}

#[test]
fn unclean_shutdown_is_recovered_from_the_journal() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut ed, mut file) = new_project(dir.path());
    edit_a_bit(&mut ed, &mut file, 5);
    drop(file); // pas de close() : comme si l'application s'arrêtait net

    let (_file, opened) = ProjectFile::open(&path).unwrap();
    assert!(opened.recovered);
    assert_eq!(opened.replayed, 5);
    assert_eq!(&opened.document, ed.document());
}

/// Processus enfant lancé par le test suivant : écrit puis s'interrompt brutalement.
#[test]
#[ignore = "lancé comme processus enfant par process_abort_loses_nothing"]
fn crash_child_writer() {
    let Ok(path) = std::env::var("BDM_CRASH_PATH") else {
        return;
    };
    let (mut file, opened) = ProjectFile::open(&path).unwrap();
    let mut ed = Editor::new(opened.document);
    edit_a_bit(&mut ed, &mut file, 7);
    std::process::abort();
}

#[test]
fn process_abort_loses_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (path, ed, file) = new_project(dir.path());
    file.close(ed.document()).unwrap();

    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "crash_child_writer", "--nocapture"])
        .env("BDM_CRASH_PATH", &path)
        .status()
        .unwrap();
    assert!(!status.success(), "l'enfant devait s'interrompre");

    let (_file, opened) = ProjectFile::open(&path).unwrap();
    assert!(opened.recovered);
    assert_eq!(opened.replayed, 7);
    assert_eq!(opened.document.chapters[0].pages[0].script, "version 6");
}

#[test]
fn autosave_snapshots_and_prunes_without_losing_work() {
    let dir = tempfile::tempdir().unwrap();
    let (path, mut ed, mut file) = new_project(dir.path());
    file.set_policy(AutosavePolicy {
        interval: std::time::Duration::from_secs(3600),
        max_journal: 4,
    });
    for _ in 0..30 {
        edit_a_bit(&mut ed, &mut file, 1);
        file.autosave(ed.document()).unwrap();
    }
    let autos = file
        .versions()
        .unwrap()
        .iter()
        .filter(|v| v.kind == VersionKind::Auto)
        .count();
    assert!(autos <= 10, "{autos} instantanés auto conservés");
    drop(file);
    let (_file, opened) = ProjectFile::open(&path).unwrap();
    assert!(opened.replayed < 4);
    assert_eq!(&opened.document, ed.document());
}

#[test]
fn named_versions_can_be_listed_and_loaded() {
    let dir = tempfile::tempdir().unwrap();
    let (_path, mut ed, mut file) = new_project(dir.path());
    edit_a_bit(&mut ed, &mut file, 2);
    let before = ed.document().clone();
    let id = file
        .save_version(ed.document(), "  Avant la fin  ")
        .unwrap();
    edit_a_bit(&mut ed, &mut file, 4);

    let versions = file.versions().unwrap();
    let named: Vec<_> = versions
        .iter()
        .filter(|v| v.kind == VersionKind::Named)
        .collect();
    assert_eq!(named.len(), 1);
    assert_eq!(named[0].label, "Avant la fin");
    assert_eq!(file.load_version(id).unwrap(), before);
    assert!(matches!(
        file.load_version(9999).unwrap_err(),
        StoreError::VersionNotFound
    ));
}

#[test]
fn images_are_deduplicated_and_garbage_collected() {
    let dir = tempfile::tempdir().unwrap();
    let (_path, mut ed, mut file) = new_project(dir.path());
    let a = file.put_image(PNG).unwrap();
    let b = file.put_image(PNG).unwrap();
    assert_eq!(a, b);
    assert_eq!(file.images().unwrap().len(), 1);
    assert_eq!(file.image(&a).unwrap().as_deref(), Some(PNG));
    assert!(matches!(
        file.put_image(b"GIF89a...").unwrap_err(),
        StoreError::UnsupportedImage
    ));

    let panel = ed.document().chapters[0].pages[0].panels[0].id;
    let layer = ImageLayer {
        image: a.clone(),
        offset: Point::default(),
        scale: 1.0,
    };
    let cmd = ed
        .execute(Command::SetPanelImage {
            id: panel,
            image: Some(layer),
        })
        .unwrap();
    file.record(&cmd).unwrap();
    assert_eq!(file.collect_garbage(ed.document()).unwrap(), 0);

    // Retirée du document, mais encore utilisée par une version : on la garde.
    file.save_version(ed.document(), "avec image").unwrap();
    let cmd = ed
        .execute(Command::SetPanelImage {
            id: panel,
            image: None,
        })
        .unwrap();
    file.record(&cmd).unwrap();
    assert_eq!(file.collect_garbage(ed.document()).unwrap(), 0);
    assert_eq!(file.images().unwrap().len(), 1);
}

#[test]
fn folder_export_writes_json_and_images() {
    let dir = tempfile::tempdir().unwrap();
    let (_path, ed, mut file) = new_project(dir.path());
    let hash = file.put_image(PNG).unwrap();
    let out = dir.path().join("export");
    export_folder(&file, ed.document(), &out).unwrap();
    let json = std::fs::read_to_string(out.join("projet.json")).unwrap();
    let back: Document = serde_json::from_str(&json).unwrap();
    assert_eq!(&back, ed.document());
    assert!(out.join("images").join(format!("{}.png", hash.0)).is_file());
}

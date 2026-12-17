//! Tests d'intégration de l'édition : commandes, annuler/rétablir, relecture du journal.

use bd_core::*;
use proptest::prelude::*;

fn sample() -> Document {
    Document::new("Les vacances de Mamie", ProjectKind::Album)
}

fn first_page(doc: &Document) -> PageId {
    doc.chapters[0].pages[0].id
}

#[test]
fn new_project_has_one_page_with_default_layout() {
    let doc = sample();
    assert_eq!(doc.page_count(), 1);
    assert_eq!(doc.chapters[0].pages[0].panels.len(), 9);
    validate_document(&doc).unwrap();
}

#[test]
fn undo_redo_roundtrip() {
    let mut ed = Editor::new(sample());
    let original = ed.document().clone();
    let chapter = ed.document().chapters[0].id;
    ed.execute(Command::AddPage {
        chapter,
        index: 1,
        page: Page::with_layout(&PageFormat::ALBUM, LayoutTemplate::Grid6),
    })
    .unwrap();
    ed.execute(Command::SetTitle {
        title: "Nouveau titre".into(),
    })
    .unwrap();
    let edited = ed.document().clone();
    assert_eq!(ed.undo_label(), Some("renommer le projet"));
    ed.undo();
    ed.undo();
    assert_eq!(ed.document(), &original);
    assert!(!ed.can_undo());
    ed.redo();
    ed.redo();
    assert_eq!(ed.document(), &edited);
}

#[test]
fn typing_is_coalesced_until_sealed() {
    let mut ed = Editor::new(sample());
    let page = first_page(ed.document());
    for text in ["I", "Il", "Il é", "Il était"] {
        ed.execute(Command::SetPageScript {
            id: page,
            script: text.into(),
        })
        .unwrap();
    }
    ed.seal();
    ed.execute(Command::SetPageScript {
        id: page,
        script: "Il était une fois".into(),
    })
    .unwrap();
    ed.undo();
    assert_eq!(ed.document().page(page).unwrap().script, "Il était");
    ed.undo();
    assert_eq!(ed.document().page(page).unwrap().script, "");
    assert!(!ed.can_undo());
}

#[test]
fn failed_batch_leaves_document_untouched() {
    let mut ed = Editor::new(sample());
    let before = ed.document().clone();
    let page = first_page(&before);
    let err = ed
        .execute(Command::Batch {
            label: "test".into(),
            commands: vec![
                Command::SetPageScript {
                    id: page,
                    script: "ok".into(),
                },
                Command::RemovePage { id: PageId::new() },
            ],
        })
        .unwrap_err();
    assert_eq!(err, CoreError::NotFound("planche"));
    assert_eq!(ed.document(), &before);
    assert!(!ed.can_undo());
}

#[test]
fn panels_must_stay_on_the_page() {
    let mut ed = Editor::new(sample());
    let panel = ed.document().chapters[0].pages[0].panels[0].id;
    let err = ed
        .execute(Command::SetPanelFrame {
            id: panel,
            frame: Rect::new(200.0, 10.0, 100.0, 50.0),
        })
        .unwrap_err();
    assert_eq!(err, CoreError::InvalidGeometry);
}

#[test]
fn character_removal_cascades_and_undoes() {
    let mut ed = Editor::new(sample());
    let mamie = Character::new("Mamie");
    let mamie_id = mamie.id;
    ed.execute(Command::AddCharacter {
        index: 0,
        character: mamie,
    })
    .unwrap();
    let panel = ed.document().chapters[0].pages[0].panels[0].clone();
    ed.execute(Command::SetPanelCharacters {
        id: panel.id,
        characters: vec![mamie_id],
    })
    .unwrap();
    ed.execute(Command::AddBalloon {
        panel: panel.id,
        index: 0,
        balloon: Balloon {
            id: BalloonId::new(),
            kind: BalloonKind::Speech,
            frame: Rect::new(panel.frame.x + 2.0, panel.frame.y + 2.0, 30.0, 15.0),
            tail: Some(panel.frame.center()),
            text: "Bonjour !".into(),
            speaker: Some(mamie_id),
            angle: 0.0,
            color: None,
        },
    })
    .unwrap();
    let before = ed.document().clone();

    assert_eq!(
        ed.execute(Command::RemoveCharacter { id: mamie_id })
            .unwrap_err(),
        CoreError::CharacterInUse
    );
    ed.execute(Command::remove_character(ed.document(), mamie_id))
        .unwrap();
    assert!(ed.document().characters.is_empty());
    validate_document(ed.document()).unwrap();
    ed.undo();
    assert_eq!(ed.document(), &before);
}

#[test]
fn layout_change_keeps_content_in_reading_order() {
    let mut ed = Editor::new(sample());
    let page = first_page(ed.document());
    let first = ed.document().page(page).unwrap().panels[0].id;
    ed.execute(Command::SetPanelScript {
        id: first,
        script: "Plan large sur la plage".into(),
    })
    .unwrap();
    let cmd = Command::apply_layout(ed.document(), page, LayoutTemplate::Grid4).unwrap();
    ed.execute(cmd).unwrap();
    let panels = &ed.document().page(page).unwrap().panels;
    assert_eq!(panels.len(), 4);
    assert_eq!(panels[0].script, "Plan large sur la plage");
    let cmd = Command::apply_layout(ed.document(), page, LayoutTemplate::Waffle12).unwrap();
    ed.execute(cmd).unwrap();
    assert_eq!(ed.document().page(page).unwrap().panels.len(), 12);
    validate_document(ed.document()).unwrap();
}

#[test]
fn split_panel_creates_two_panels_inside_the_original() {
    let mut ed = Editor::new(sample());
    let page = first_page(ed.document());
    let original = ed.document().page(page).unwrap().panels[4].clone();
    ed.execute(Command::split_panel(ed.document(), original.id, true).unwrap())
        .unwrap();
    let panels = &ed.document().page(page).unwrap().panels;
    assert_eq!(panels.len(), 10);
    assert!(original.frame.contains_rect(&panels[4].frame));
    assert!(original.frame.contains_rect(&panels[5].frame));
}

#[test]
fn commands_serialize_to_json_and_back() {
    let doc = sample();
    let cmd = Command::apply_layout(&doc, first_page(&doc), LayoutTemplate::Grid6).unwrap();
    let json = serde_json::to_string(&cmd).unwrap();
    assert!(json.contains("\"op\":\"batch\""));
    let back: Command = serde_json::from_str(&json).unwrap();
    assert_eq!(back, cmd);
}

/// Construit une commande plausible à partir de nombres aléatoires et de l'état courant.
fn arbitrary_command(doc: &Document, kind: u8, a: usize, b: usize) -> Option<Command> {
    let pages: Vec<&Page> = doc.pages().collect();
    let page = pages.get(a % pages.len().max(1)).copied();
    let panel = page.and_then(|p| p.panels.get(b % p.panels.len().max(1)));
    let chapter = &doc.chapters[a % doc.chapters.len()];
    Some(match kind % 12 {
        0 => Command::AddPage {
            chapter: chapter.id,
            index: b % (chapter.pages.len() + 1),
            page: Page::with_layout(
                &doc.meta.format,
                LayoutTemplate::ALL[b % LayoutTemplate::ALL.len()],
            ),
        },
        1 => Command::RemovePage { id: page?.id },
        2 => Command::SetPageScript {
            id: page?.id,
            script: format!("script {a} {b}"),
        },
        3 => Command::split_panel(doc, panel?.id, b.is_multiple_of(2))?,
        4 => Command::RemovePanel { id: panel?.id },
        5 => Command::apply_layout(
            doc,
            page?.id,
            LayoutTemplate::ALL[b % LayoutTemplate::ALL.len()],
        )?,
        6 => Command::AddCharacter {
            index: 0,
            character: Character::new(format!("Perso {a}")),
        },
        7 => {
            let c = doc.characters.get(b % doc.characters.len().max(1))?;
            Command::SetPanelCharacters {
                id: panel?.id,
                characters: vec![c.id],
            }
        }
        8 => {
            let c = doc.characters.get(a % doc.characters.len().max(1))?;
            Command::remove_character(doc, c.id)
        }
        9 => Command::AddChapter {
            index: doc.chapters.len(),
            chapter: Chapter {
                id: ChapterId::new(),
                title: format!("Chapitre {a}"),
                pages: vec![],
            },
        },
        10 => {
            let target = &doc.chapters[b % doc.chapters.len()];
            let same = doc.locate_page(page?.id)?.chapter == b % doc.chapters.len();
            let max = target.pages.len() - usize::from(same);
            Command::MovePage {
                id: page?.id,
                chapter: target.id,
                index: a % (max + 1),
            }
        }
        _ => Command::SetTitle {
            title: format!("Titre {a}"),
        },
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(200))]

    /// Toute suite de commandes valides s'annule entièrement, se rétablit à l'identique,
    /// et le journal rejoué reconstruit exactement le document.
    #[test]
    fn any_sequence_undoes_redoes_and_replays(ops in prop::collection::vec((any::<u8>(), any::<usize>(), any::<usize>()), 1..40)) {
        let start = sample();
        let mut ed = Editor::new(start.clone());
        let mut journal = Vec::new();
        for (kind, a, b) in ops {
            if let Some(cmd) = arbitrary_command(ed.document(), kind, a, b)
                && let Ok(applied) = ed.execute(cmd)
            {
                journal.push(applied);
                ed.seal();
            }
            validate_document(ed.document()).unwrap();
        }
        let end = ed.document().clone();

        let mut replayed = start.clone();
        for cmd in journal {
            cmd.apply(&mut replayed).unwrap();
        }
        prop_assert_eq!(&replayed, &end);

        while ed.undo().is_some() {}
        prop_assert_eq!(ed.document(), &start);
        while ed.redo().is_some() {}
        prop_assert_eq!(ed.document(), &end);
    }
}

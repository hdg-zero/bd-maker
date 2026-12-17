//! Annuler/rétablir illimité.

use crate::command::{CoalesceKey, Command};
use crate::error::CoreError;
use crate::model::Document;

#[derive(Debug, Clone)]
struct Entry {
    label: String,
    /// Ce qu'il faut appliquer pour rétablir.
    redo: Command,
    /// Ce qu'il faut appliquer pour annuler.
    undo: Command,
    coalesce: Option<CoalesceKey>,
}

/// Le document en cours d'édition et son historique.
///
/// Toute modification passe par [`Editor::execute`], [`Editor::undo`] ou [`Editor::redo`],
/// qui renvoient la commande effectivement appliquée : c'est elle que le stockage
/// ajoute au journal du fichier projet.
#[derive(Debug, Clone)]
pub struct Editor {
    doc: Document,
    undo: Vec<Entry>,
    redo: Vec<Entry>,
    /// Interdit la fusion avec l'entrée précédente (fin d'une saisie, changement de champ…).
    sealed: bool,
    revision: u64,
}

impl Editor {
    /// Ouvre un éditeur sur un document, historique vide.
    pub fn new(doc: Document) -> Self {
        Self {
            doc,
            undo: Vec::new(),
            redo: Vec::new(),
            sealed: true,
            revision: 0,
        }
    }

    /// Le document courant.
    pub fn document(&self) -> &Document {
        &self.doc
    }

    /// Rend le document et abandonne l'historique.
    pub fn into_document(self) -> Document {
        self.doc
    }

    /// Compteur incrémenté à chaque modification (utile pour invalider des caches).
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Applique une commande. Les modifications successives d'un même champ sont
    /// fusionnées en une seule étape d'annulation tant que [`Editor::seal`] n'a pas été appelé.
    ///
    /// # Errors
    ///
    /// Celles de [`Command::apply`] ; l'historique et le document restent alors inchangés.
    pub fn execute(&mut self, command: Command) -> Result<Command, CoreError> {
        let journal = command.clone();
        let label = command.label();
        let key = command.coalesce_key();
        let inverse = command.apply(&mut self.doc)?;
        self.revision += 1;
        self.redo.clear();
        match self.undo.last_mut() {
            Some(last) if !self.sealed && key.is_some() && last.coalesce == key => {
                // On garde l'inverse d'origine : annuler revient à l'état d'avant la saisie.
                last.redo = journal.clone();
            }
            _ => self.undo.push(Entry {
                label,
                redo: journal.clone(),
                undo: inverse,
                coalesce: key,
            }),
        }
        self.sealed = key.is_none();
        Ok(journal)
    }

    /// Termine la saisie en cours : la prochaine commande ouvrira une nouvelle étape.
    pub fn seal(&mut self) {
        self.sealed = true;
    }

    /// Vrai s'il reste une étape à annuler.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Vrai s'il reste une étape à rétablir.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Libellé de la prochaine étape annulée (« Annuler … »).
    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|e| e.label.as_str())
    }

    /// Libellé de la prochaine étape rétablie (« Rétablir … »).
    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|e| e.label.as_str())
    }

    /// Annule la dernière étape ; renvoie la commande appliquée (à journaliser).
    ///
    /// # Panics
    ///
    /// Si l'inverse enregistré ne s'applique plus, ce qui trahirait un bogue du cœur
    /// (le document n'est modifié que par cet éditeur).
    pub fn undo(&mut self) -> Option<Command> {
        let entry = self.undo.pop()?;
        let applied = entry.undo.clone();
        let redo = applied
            .clone()
            .apply(&mut self.doc)
            .expect("une commande d'annulation s'applique toujours");
        self.revision += 1;
        self.sealed = true;
        self.redo.push(Entry { redo, ..entry });
        Some(applied)
    }

    /// Rétablit la dernière étape annulée ; renvoie la commande appliquée (à journaliser).
    ///
    /// # Panics
    ///
    /// Si la commande enregistrée ne s'applique plus, ce qui trahirait un bogue du cœur.
    pub fn redo(&mut self) -> Option<Command> {
        let entry = self.redo.pop()?;
        let applied = entry.redo.clone();
        let undo = applied
            .clone()
            .apply(&mut self.doc)
            .expect("une commande rétablie s'applique toujours");
        self.revision += 1;
        self.sealed = true;
        self.undo.push(Entry { undo, ..entry });
        Some(applied)
    }
}

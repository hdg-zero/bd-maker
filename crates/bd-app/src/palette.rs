//! Palette de commandes (Ctrl+K) : trouver une action, une planche ou un personnage
//! en tapant quelques lettres.

/// Normalise pour la recherche : minuscules, sans accents.
pub fn normalize(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'œ' => 'o',
            other => other,
        })
        .collect()
}

/// Score de correspondance de `query` dans `label` (plus haut = meilleur), ou `None`.
///
/// Tous les mots de la requête doivent apparaître ; un mot en début de mot du libellé
/// compte plus, et une correspondance plus tôt dans le libellé aussi.
pub fn score(query: &str, label: &str) -> Option<u32> {
    let label = normalize(label);
    let mut total = 0u32;
    for word in normalize(query).split_whitespace() {
        let pos = label.find(word)?;
        let at_word_start = pos == 0 || !label[..pos].ends_with(char::is_alphanumeric);
        total += 100 + if at_word_start { 50 } else { 0 } - (pos.min(50) as u32);
    }
    Some(total)
}

/// Filtre et trie des libellés ; renvoie leurs index d'origine.
pub fn filter<'a>(query: &str, labels: impl IntoIterator<Item = &'a str>) -> Vec<usize> {
    let mut scored: Vec<(usize, u32)> = labels
        .into_iter()
        .enumerate()
        .filter_map(|(i, l)| score(query, l).map(|s| (i, s)))
        .collect();
    // Tri stable : à score égal, l'ordre d'origine est conservé.
    scored.sort_by_key(|s| std::cmp::Reverse(s.1));
    scored.into_iter().map(|(i, _)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_case_and_accents() {
        assert!(score("ecrire", "Aller à l'espace Écrire").is_some());
        assert!(score("PLANCHE 3", "Aller à la planche 3").is_some());
        assert!(score("zzz", "Annuler").is_none());
    }

    #[test]
    fn empty_query_keeps_everything_in_order() {
        assert_eq!(filter("", ["b", "a", "c"]), vec![0, 1, 2]);
    }

    #[test]
    fn word_starts_rank_first() {
        let labels = [
            "Supprimer la planche",
            "Nouvelle planche",
            "Exporter en dossier",
        ];
        assert_eq!(filter("nouv", labels), vec![1]);
        let ranked = filter("pl", labels);
        assert_eq!(ranked.len(), 2);
        assert_eq!(
            ranked[0], 1,
            "« planche » en début de mot, plus tôt dans le libellé"
        );
    }
}

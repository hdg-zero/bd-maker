# Sécurité

## Signaler une vulnérabilité

Ne pas ouvrir de ticket public. Utiliser l'onglet **Security → Report a vulnerability**
du dépôt GitHub (signalement privé). Une réponse est donnée sous sept jours.

## Secrets

- La clé OpenRouter de l'utilisateur est lue dans `OPENROUTER_API_KEY` ou dans
  `~/.config/bdmaker/openrouter.key`, écrit en mode `0600`. Elle n'est jamais enregistrée
  dans un fichier projet `.bdm`, ni journalisée.
- Aucune clé ne doit être commitée : `.gitignore` exclut `*.key` et `.env*`. En cas de
  fuite, révoquer la clé sur <https://openrouter.ai/keys> avant toute autre action.

## Fichiers projet

Un `.bdm` reçu d'un tiers est une base SQLite : son contenu est validé à l'ouverture
(`validate_document`) et les commandes invalides du journal sont ignorées. Les images sont
décodées par la crate `image` avec les seuls formats PNG, JPEG et WebP activés.

# Fabriquer un album en ligne de commande

En attendant l'assistant intégré à l'application, un album complet se fabrique en quatre
commandes à partir d'un scénario JSON. Exemple prêt à l'emploi :
[`exemples/scenario-minimal.json`](../exemples/scenario-minimal.json).

```sh
# 1. Plan : taille et rapport d'aspect de chaque case, pour générer les images au bon format
cargo run --release -p bd-render --example assembler_album -- \
    plan exemples/scenario-minimal.json sortie/plan.json

# 2. Images : une illustration par case (p<planche>c<case>.png|jpg|webp), via OpenRouter
OPENROUTER_API_KEY=... python3 outils/generer_images.py \
    exemples/scenario-minimal.json sortie/images --plan sortie/plan.json

# 3. Projet : scénario + images -> .bdm (bulles dimensionnées et placées automatiquement)
cargo run --release -p bd-render --example assembler_album -- \
    album exemples/scenario-minimal.json sortie/images sortie/album.bdm

# 4. Export : PDF (couverture + planches) et PNG à 300 dpi
cargo run --release -p bd-render --example exporter_album -- sortie/album.bdm sortie/album
```

Le `.bdm` obtenu s'ouvre dans l'application pour retoucher le texte, déplacer les bulles ou
redessiner une case. `cargo run --release -p bd-render --example nuancier_bulles` produit
une planche de démonstration des onze types de bulles.

## Format du scénario

```jsonc
{
  "title": "…", "synopsis": "…",
  "style": "consigne de style envoyée à l'IA pour chaque case (en anglais de préférence)",
  "characters": [
    { "key": "lou", "name": "Lou", "description": "description physique (prompt)", "fiche": "notes libres" }
  ],
  "pages": [
    {
      "layout": "Opening",          // facultatif ; sinon choisi d'après le nombre de cases
      "script": "résumé de la planche",
      "panels": [
        {
          "script": "description de la case (en français, gardée dans le projet)",
          "prompt": "demande à l'IA ; {lou} est remplacé par la description du personnage",
          "characters": ["lou"],
          "frame": [0, 0, 1, 0.3],  // facultatif : [x, y, l, h] en fractions de la zone utile
          "focus": [0.5, 0.4],      // facultatif : point de l'image gardé visible au recadrage
          "balloons": [ … ]
        }
      ]
    }
  ]
}
```

Gabarits (`layout`) : `Splash`, `Grid4`, `Grid6`, `Grid9`, `Waffle12`, `Bands3`, `Strip3`,
`Strip4`, `Opening`, `Zigzag`, `TallLeft`, `Finale`, `Rhythm`, `Spotlight`.

### Bulles

| Champ | Rôle |
|---|---|
| `kind` | `Speech`, `Shout`, `Thought`, `Whisper`, `Boxed`, `Radio`, `Shaky`, `Icy`, `Monster`, `Caption`, `Sfx` |
| `text` | Texte lettré (la taille de la bulle en découle) |
| `at` | Centre de la bulle, en fractions de la case (`[0.5, 0.15]` par défaut) |
| `corner` | Récitatif : coin de la case, `tl`, `tr`, `bl`, `br` |
| `pos` | Raccourci pour `at` (`[x, y]`) ou `corner` (`hg`, `hd`, `bg`, `bd`) |
| `tail` | Bouche du personnage, en fractions de la case |
| `speaker` | Clé du personnage qui parle |
| `max_width` | Largeur maximale d'une ligne, en mm |
| `size`, `angle`, `color` | Onomatopée : corps (mm), inclinaison (degrés), couleur `[r, g, b]` |

Placer les bulles selon les [règles de lettrage](lettrage.md) : une bulle ne cache jamais un
visage, la queue vise la bouche, la première réplique est la plus haute ou la plus à gauche.

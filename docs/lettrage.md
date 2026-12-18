# Règles de lettrage et de découpage

Ces règles guident le moteur de rendu (`bd-render`, `bd_core::shape`) et le placement des
bulles par `assembler_album`. Toute évolution du lettrage doit les respecter.

## Polices

| Usage | Police | Traitement |
|---|---|---|
| Dialogues, pensées, récitatifs | Patrick Hand (OFL) | Majuscules, graisse simulée |
| Cris, onomatopées, voix de monstre | Bangers (OFL) | Couleur, contour noir épais, légère rotation pour les onomatopées |

Les polices sont embarquées (`assets/fonts`) : le rendu ne dépend pas du système.

## Bulles

- **Le corps du texte est constant ; la bulle s'adapte au texte**, jamais l'inverse.
- Coupure : bloc d'environ 2:1 (largeur sur hauteur), lignes équilibrées, pas de dernière
  ligne trop courte ; bloc plus allongé (≈ 2,6:1) pour un cri.
- La bulle et sa queue forment **une seule forme** (contour continu). La queue est effilée,
  légèrement courbe, part du cœur de la bulle et s'arrête avant la bouche du personnage.
- Cri : éclat irrégulier mais calme (pointes à ≈ 1,17 × le rayon).
- Récitatif : cartouche rectangulaire calé dans un coin de la case, fond jaune pâle.
- Typographie française : espace insécable avant `! ? : ;` et à l'intérieur des guillemets ;
  jamais de retour à la ligne juste avant un `!`.
- Ordre de lecture : la réplique prononcée en premier est la plus haute ou la plus à gauche.
- Placement : la bulle reste dans sa case et **ne cache jamais un visage** ; vérifier
  visuellement, l'interface permet de déplacer bulle et queue à la souris.

## Découpage

- Chaque planche a sa propre grille (bandeau panoramique pour planter le décor, case haute
  pour une action verticale, grande case pour le moment fort) : voir les 14 gabarits de
  `bd_core::LayoutTemplate`, ou des cadres libres dans le scénario.
- L'image est générée **au format de sa case**, puis recadrée pour la remplir autour d'un
  point d'intérêt (`focus`). Formats acceptés par Recraft : 1:1, 4:3, 3:2, 16:9, 3:4, 2:3,
  9:16, 4:5 (pas de 21:9).
- Case plus large que 2,4:1 : préciser dans le prompt que tout l'important tient dans la
  bande horizontale centrale, sinon les têtes sont coupées au recadrage.
- Ajouter au style « laisser un espace calme en haut de l'image » pour accueillir les bulles.
- Une case haute qui couvre plusieurs rangées se place à gauche, pour une lecture en Z sans
  ambiguïté.

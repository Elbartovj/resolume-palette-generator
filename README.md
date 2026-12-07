# Resolume Palette Generator

Créateur de palettes de couleurs pour Resolume Arena / Avenue (Rust + egui).

Les palettes sont enregistrées dans `Documents\Resolume Arena\Presets\Color Palettes`
(ou un autre dossier, via Fichier → Changer de dossier…). Elles servent ensuite partout
où Resolume propose une palette de couleurs.

> **Resolume déjà ouvert ?** Resolume lit les palettes au démarrage : une palette
> enregistrée ou modifiée pendant qu'il tourne n'apparaît qu'après l'avoir **redémarré**.

## Fonctions

- **Interface en français, anglais ou portugais** (menu Langue). Au premier lancement,
  c'est la langue de Windows qui est utilisée (anglais par défaut), puis le choix est
  mémorisé. Les noms automatiques de palette restent en français, en anglais ou mélangés.

- **Roue chromatique**, façon Adobe Color : roue RYB, 10 harmonies (analogue,
  monochrome, triade, complémentaire, complémentaire divisée, double complémentaire divisée,
  carré, composée, nuances, personnalisé), de 2 à 12 couleurs sur la roue, réglages
  teinte / saturation / luminosité.
- **Image** : extraction automatique dès qu'une image est ouverte ou déposée.
  - « Dominantes » : k-means en OKLab, les couleurs les plus présentes.
  - « Variées » : couleurs les plus éloignées les unes des autres, accents compris.
  - Tri par luminosité, teinte ou fréquence, et repères sur l'image.
  - Glisser sur l'image prend un dégradé (ligne droite ou lasso) ; un clic ajoute une couleur.
- **Pipette écran** (Ctrl+E), comme le dégradé d'EmberGen : l'écran est figé (tous les
  moniteurs), on appuie au début et on relâche à la fin. Deux modes, choisis en haut à droite
  ou avec la touche L pendant la pipette : **ligne droite**, ou **lasso** qui suit exactement
  la souris. Un trait montre le tracé, avec une loupe et l'aperçu du dégradé. Un simple clic prend une seule couleur, et Échap ou le clic
  droit annulent. La capture reste dans l'onglet Image pour refaire la ligne.
- **Capture d'écran** (onglet Image) : au choix tous les écrans, un seul écran, ou une
  fenêtre d'application précise, capturée même si elle est cachée derrière d'autres ou réduite.
- **Zoom** dans l'image ou la capture : molette (autour du curseur), clic droit ou du milieu
  glissé pour se déplacer, « Ajuster » ou touche 0 pour revoir l'image entière.
- **Palette** : de 1 à 256 couleurs. Interpolation OKLab / RVB / TSV, en dégradé ou par
  paliers. On peut modifier, déplacer, dupliquer ou supprimer chaque couleur, et trier.
  Copier et coller des codes hex fonctionne aussi : Ctrl+V colle une liste de #RRGGBB.
- **Bibliothèque** : les palettes Resolume existantes, à recharger et modifier.
- **Nom automatique** inspiré des couleurs (teintes dominantes et humeur), en français,
  en anglais ou mélangé : « Lagon électrique », « Les Nuits de Cobalt », « Acid Confetti »,
  « Braise 808 »… Bouton « Autre nom » pour en tirer un autre.

## Format Resolume

Chaque couleur est un `<Choice name="0xRRGGBBAA 2" value="N"/>`, où `N` est le même entier lu
à l'envers : `0xAABBGGRR` en décimal. Voir `src/resolume.rs`.

## Télécharger

L'exe Windows est dans les [Releases](https://github.com/Elbartovj/resolume-palette-generator/releases).
Tant qu'il n'est pas signé, Windows peut afficher « Windows a protégé votre ordinateur » :
cliquez sur « Informations complémentaires » puis « Exécuter quand même ».

## Compiler

    cargo build --release
    target\release\resolume-palettes.exe [image ou palette.xml]

## Licence

MIT, voir [LICENSE](LICENSE).

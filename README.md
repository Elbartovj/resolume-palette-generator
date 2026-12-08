# Resolume Palette Generator

Color palette creator for Resolume Arena / Avenue (Rust + egui).

Palettes are saved to `Documents\Resolume Arena\Presets\Color Palettes`
(or another folder, via File → Change folder…). You can then use them anywhere
Resolume offers a color palette.

> **Resolume already open?** Resolume reads palettes at startup: a palette saved or
> edited while it is running only shows up after you **restart** it.

## Features

- **Interface in English, French or Portuguese** (Language menu). On first launch, the
  Windows language is used (English by default), then your choice is remembered.
  Automatic palette names are still in French, English or a mix of both.
- **Color wheel**, Adobe Color style: RYB wheel, 10 harmonies (analogous, monochromatic,
  triad, complementary, split complementary, double split complementary, square, compound,
  shades, custom), 2 to 12 colors on the wheel, hue / saturation / brightness controls.
- **Image**: colors are extracted as soon as an image is opened or dropped.
  - “Dominant”: k-means in OKLab, the most present colors.
  - “Varied”: the colors furthest apart from each other, accents included.
  - Sort by brightness, hue or frequency, with markers on the image.
  - Drag across the image to pick a gradient (straight line or lasso); click to add one color.
- **Screen eyedropper** (Ctrl+E), like the EmberGen gradient picker: the screen is frozen
  (all monitors), press at the start and release at the end. Two modes, chosen at the top
  right or with the L key while picking: **straight line**, or **lasso**, which follows the
  mouse exactly. A line shows the path, with a magnifier and a gradient preview. A single
  click picks one color; Esc or right-click cancels. The capture stays in the Image tab so
  you can redraw the line.
- **Screenshot** (Image tab): all screens, a single screen, or a specific application
  window, captured even if it is hidden behind others or minimized.
- **Zoom** in the image or capture: mouse wheel (around the cursor), right or middle drag
  to pan, “Fit” or the 0 key to see the whole image again.
- **Palette**: 1 to 256 colors. OKLab / RGB / HSV interpolation, as a gradient or in steps.
  Edit, move, duplicate, delete and sort colors. Copy and paste hex codes too: Ctrl+V
  pastes a list of #RRGGBB.
- **Library**: your existing Resolume palettes, ready to reload and edit.
- **Automatic name** inspired by the colors (dominant hues and mood), in French, English or
  mixed: “Lagon électrique”, “Les Nuits de Cobalt”, “Acid Confetti”, “Braise 808”…
  The “Another name” button draws a new one.

## Resolume format

Each color is a `<Choice name="0xRRGGBBAA 2" value="N"/>`, where `N` is the same integer read
backwards: `0xAABBGGRR` in decimal. See `src/resolume.rs`.

## Download

The Windows exe is in [Releases](https://github.com/Elbartovj/resolume-palette-generator/releases).
Until it is signed, Windows may show “Windows protected your PC”:
click “More info”, then “Run anyway”.

## Build

    cargo build --release
    target\release\resolume-palettes.exe [image or palette.xml]

## License

MIT, see [LICENSE](LICENSE).

---

<details>
<summary><b>🇫🇷 Version française</b> (cliquer pour ouvrir)</summary>

Créateur de palettes de couleurs pour Resolume Arena / Avenue (Rust + egui).

Les palettes sont enregistrées dans `Documents\Resolume Arena\Presets\Color Palettes`
(ou un autre dossier, via Fichier → Changer de dossier…). Elles servent ensuite partout
où Resolume propose une palette de couleurs.

> **Resolume déjà ouvert ?** Resolume lit les palettes au démarrage : une palette
> enregistrée ou modifiée pendant qu'il tourne n'apparaît qu'après l'avoir **redémarré**.

### Fonctions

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

### Format Resolume

Chaque couleur est un `<Choice name="0xRRGGBBAA 2" value="N"/>`, où `N` est le même entier lu
à l'envers : `0xAABBGGRR` en décimal. Voir `src/resolume.rs`.

### Télécharger

L'exe Windows est dans les [Releases](https://github.com/Elbartovj/resolume-palette-generator/releases).
Tant qu'il n'est pas signé, Windows peut afficher « Windows a protégé votre ordinateur » :
cliquez sur « Informations complémentaires » puis « Exécuter quand même ».

### Compiler

    cargo build --release
    target\release\resolume-palettes.exe [image ou palette.xml]

### Licence

MIT, voir [LICENSE](LICENSE).

</details>

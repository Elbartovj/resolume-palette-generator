# Resolume Palette Generator

**English** · [Français](#français)

Color palette maker for Resolume Arena / Avenue (Rust + egui). Free, for Windows.

Palettes are saved to `Documents\Resolume Arena\Presets\Color Palettes`
(or another folder, via File → Change folder…). You can then use them anywhere
Resolume offers a color palette.

> **Resolume already open?** Resolume reads palettes at startup: a palette saved
> or changed while it is running only shows up after you **restart** it.

## Download

Get the Windows exe from the [Releases](https://github.com/Elbartovj/resolume-palette-generator/releases).
Since it is not signed yet, Windows may show “Windows protected your PC”:
click “More info”, then “Run anyway”.

## Features

- **Interface in English, French or Portuguese** (Language menu). On first launch it
  follows the Windows language (English by default), then your choice is remembered.
  Automatic palette names are in English, French or a mix of both.
- **Color wheel**, Adobe Color style: RYB wheel, 10 harmonies (analogous,
  monochromatic, triad, complementary, split complementary, double split complementary,
  square, compound, shades, custom), 2 to 12 colors on the wheel, hue / saturation /
  brightness controls.
- **Image**: colors are extracted as soon as an image is opened or dropped.
  - “Dominant”: k-means in OKLab, the most common colors.
  - “Varied”: the colors furthest apart from each other, accents included.
  - Sort by brightness, hue or frequency, with markers on the image.
  - Drag on the image to take a gradient (straight line or lasso); a click adds one color.
- **Screen eyedropper** (Ctrl+E), like EmberGen's gradient picker: the screen freezes (all
  monitors), press at the start and release at the end. Two modes, picked at the top right
  or with the L key while picking: **straight line**, or **lasso** that follows the mouse
  exactly. A stroke shows the path, with a magnifier and a preview of the gradient. A single
  click takes one color; Esc or right click cancels. The capture stays in the Image tab so
  you can redo the line.
- **Screenshot** (Image tab): all screens, one screen, or a specific application window,
  captured even when it is hidden behind others or minimized.
- **Zoom** in the image or capture: mouse wheel (around the cursor), right or middle drag
  to pan, “Fit” or the 0 key to see the whole image again.
- **Palette**: 1 to 256 colors. OKLab / RGB / HSV interpolation, as a gradient or in steps.
  Each color can be edited, moved (drag and drop), duplicated or deleted, and the palette
  sorted. Copy and paste hex codes too: Ctrl+V pastes a list of #RRGGBB.
- **Alpha per color**: each color has its own opacity (slider 0–255, quick 0/25/50/75/100 %
  buttons, “Apply this alpha to all”). It is saved in the Resolume palette, interpolated
  like the colors, shown over a checkerboard, and kept in PNG exports. Hex codes accept
  #RRGGBBAA.
- **Transparent cells and alpha gradients**: drag the “+ Alpha” button into the palette to
  insert a 100 % transparent cell. In “Alpha click” mode, a click makes a color transparent;
  click and drag over several colors to draw an alpha gradient along your trace (shown on the
  palette). Four directions (transparent → opaque, opaque → transparent, from both ends, from
  the center), plus strength, length and curve, all adjustable after the trace.
- **Update check**: at startup the app asks GitHub for the latest release and shows a banner
  when a newer version exists (Download, What's new, Skip this version). Help menu: check
  now, turn the startup check off. Only a request to the GitHub API, nothing else is sent.
- **Library**: your existing Resolume palettes, to reload and edit.
- **Automatic name** inspired by the colors (dominant hues and mood), in English, French
  or mixed: “Acid Confetti”, “Lagon électrique”, “Les Nuits de Cobalt”, “Braise 808”…
  The “Another name” button draws a new one.

## Resolume format

Each color is a `<Choice name="0xRRGGBBAA 2" value="N"/>`, where `N` is the same integer read
backwards: `0xAABBGGRR` in decimal. `AA` is the color's alpha. See `src/resolume.rs`.

## Build

    cargo build --release
    target\release\resolume-palettes.exe [image or palette.xml]

## License

MIT, see [LICENSE](LICENSE).

---

## Français

[English](#resolume-palette-generator) · **Français**

Créateur de palettes de couleurs pour Resolume Arena / Avenue (Rust + egui). Gratuit, pour Windows.

Les palettes sont enregistrées dans `Documents\Resolume Arena\Presets\Color Palettes`
(ou un autre dossier, via Fichier → Changer de dossier…). Elles servent ensuite partout
où Resolume propose une palette de couleurs.

> **Resolume déjà ouvert ?** Resolume lit les palettes au démarrage : une palette
> enregistrée ou modifiée pendant qu'il tourne n'apparaît qu'après l'avoir **redémarré**.

### Télécharger

L'exe Windows est dans les [Releases](https://github.com/Elbartovj/resolume-palette-generator/releases).
Tant qu'il n'est pas signé, Windows peut afficher « Windows a protégé votre ordinateur » :
cliquez sur « Informations complémentaires » puis « Exécuter quand même ».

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
  la souris. Un trait montre le tracé, avec une loupe et l'aperçu du dégradé. Un simple clic
  prend une seule couleur, et Échap ou le clic droit annulent. La capture reste dans l'onglet
  Image pour refaire la ligne.
- **Capture d'écran** (onglet Image) : au choix tous les écrans, un seul écran, ou une
  fenêtre d'application précise, capturée même si elle est cachée derrière d'autres ou réduite.
- **Zoom** dans l'image ou la capture : molette (autour du curseur), clic droit ou du milieu
  glissé pour se déplacer, « Ajuster » ou touche 0 pour revoir l'image entière.
- **Palette** : de 1 à 256 couleurs. Interpolation OKLab / RVB / TSV, en dégradé ou par
  paliers. On peut modifier, déplacer (glisser-déposer), dupliquer ou supprimer chaque
  couleur, et trier. Copier et coller des codes hex fonctionne aussi : Ctrl+V colle une
  liste de #RRGGBB.
- **Alpha par couleur** : chaque couleur a sa propre opacité (curseur 0–255, boutons rapides
  0/25/50/75/100 %, « Appliquer cet alpha à toutes »). Elle est enregistrée dans la palette
  Resolume, interpolée comme les couleurs, affichée sur un damier et conservée dans les
  exports PNG. Les codes hex acceptent #RRGGBBAA.
- **Cases transparentes et dégradés d'alpha** : glissez le bouton « + Alpha » dans la palette
  pour insérer une case 100 % transparente. En mode « Alpha click », un clic rend une couleur
  transparente ; un clic maintenu sur plusieurs couleurs trace un dégradé d'alpha le long du
  passage (tracé affiché sur la palette). Quatre sens (transparent → opaque, opaque →
  transparent, depuis les bords, depuis le centre), plus intensité, longueur et courbe,
  réglables après le tracé.
- **Mises à jour** : au démarrage, l'appli demande à GitHub la dernière release et affiche un
  bandeau si une version plus récente existe (Télécharger, Nouveautés, Ignorer cette version).
  Menu Aide : vérifier maintenant, désactiver la vérification au démarrage. Seule une requête
  à l'API GitHub est faite, rien d'autre n'est envoyé.
- **Bibliothèque** : les palettes Resolume existantes, à recharger et modifier.
- **Nom automatique** inspiré des couleurs (teintes dominantes et humeur), en français,
  en anglais ou mélangé : « Lagon électrique », « Les Nuits de Cobalt », « Acid Confetti »,
  « Braise 808 »… Bouton « Autre nom » pour en tirer un autre.

### Format Resolume

Chaque couleur est un `<Choice name="0xRRGGBBAA 2" value="N"/>`, où `N` est le même entier lu
à l'envers : `0xAABBGGRR` en décimal. `AA` est l'alpha de la couleur. Voir `src/resolume.rs`.

### Compiler

    cargo build --release
    target\release\resolume-palettes.exe [image ou palette.xml]

### Licence

MIT, voir [LICENSE](LICENSE).

# Utiliser Silmaril

[English](usage.md)

## Commandes

| Commande | Ce qu'elle fait |
| --- | --- |
| `silmaril` | ouvre le panneau de contrôle |
| `silmaril start [--window <texte>]` | améliore une fenêtre, jusqu'à `stop` ou jusqu'à sa fermeture |
| `silmaril stop` | arrête la surcouche |
| `silmaril toggle [--window <texte>]` | arrête la surcouche, ou la démarre si aucune ne tourne |
| `silmaril compare` | montre l'original à côté du résultat, ou cesse de le montrer |
| `silmaril set <réglage> <valeur>` | change un réglage, maintenant et pour la prochaine fois. `toggle` inverse celui qui vaut `on` ou `off` |
| `silmaril preset <nom>`, `next`, `previous` | applique un préréglage, ou passe au suivant ou au précédent |
| `silmaril screenshot [<fichier>]` | enregistre ce que montre la surcouche dans un nouveau fichier PNG, dans `Silmaril` de votre dossier Images si vous n'en nommez pas un, et écrit où |
| `silmaril windows` | liste les fenêtres possibles, `*` marque celle qui a le focus |
| `silmaril model import <dll>`, `silmaril model status` | importe [le modèle DLSS 5](model.fr.md), ou dit ce qui est importé et si ses fichiers sont abîmés |
| `silmaril rtx-video install`, `remove`, `status` | télécharge [RTX Video](rtx-video.fr.md) chez NVIDIA une fois sa licence acceptée, le supprime, ou dit s'il est là et entier |
| `silmaril doctor` | dit ce qui marche sur cette machine et ce qui manque |

`<texte>` est une partie du titre ou du nom de l'application, `<nom>` un préréglage (`silmaril preset "old cgi"`). Sans `<texte>`, la fenêtre qui a le focus est prise : depuis un terminal, c'est le terminal. Nommez donc la fenêtre dans ce cas, et gardez la forme courte pour les raccourcis.

Il n'y a qu'une surcouche à la fois : démarrer à nouveau la remplace. L'effet reste actif pendant que vous travaillez dans une autre fenêtre. La surcouche ne devient transparente que si sa fenêtre est couverte, même en partie, ou n'est pas à l'écran. Ailleurs que sur Hyprland, il faut parfois une fenêtre en plein écran, ou le résultat s'affiche dans une fenêtre à part : voir [Bureaux Linux](desktops.fr.md).

### Raccourcis

Dans `hyprland.lua` :

```lua
hl.bind("SUPER + F9", hl.dsp.exec_cmd("silmaril toggle"))
hl.bind("SUPER + F10", hl.dsp.exec_cmd("silmaril compare"))
hl.bind("SUPER + F11", hl.dsp.exec_cmd("silmaril preset next"))
hl.bind("SUPER + F12", hl.dsp.exec_cmd("silmaril set neural.enabled toggle"))
hl.bind("SUPER + F8", hl.dsp.exec_cmd("silmaril screenshot"))
```

Avec l'ancien `hyprland.conf` :

```ini
bind = SUPER, F9, exec, silmaril toggle
bind = SUPER, F10, exec, silmaril compare
```

Sur un autre compositeur ou sous macOS, liez ces commandes dans les réglages du système. **Keyboard shortcuts**, en bas du panneau, écrit les 5 lignes avec les touches que vous tapez, et les copie. Silmaril n'écoute aucune touche et ne modifie jamais les réglages de votre bureau : une ligne marche une fois que vous l'y avez mise.

## Panneau de contrôle

Une fenêtre d'au moins 860 px de large montre 2 colonnes, les étapes à droite. Plus étroite, tout s'empile.

1. Lancez une vidéo dans une fenêtre, puis ouvrez Silmaril. Il choisit une fenêtre ; prenez-en une autre dans la liste du haut, ou cliquez sur **Look again** s'il n'en trouve aucune. **A better picture in 3 steps** vous guide, jusqu'à ce que vous le fermiez ou jusqu'à la première vidéo améliorée.
2. Cliquez sur **Start**. C'est le seul marche et arrêt : **Stop** rend l'original.
3. Sous **Presets**, prenez celui qui correspond à la vidéo. Chacun dit à quoi il sert et ce qu'il coûte.

La carte d'état dit ce qui se passe : **Off** (arrêté), **Starting** (démarrage), **On** (actif) ou **Waiting** (la vidéo est couverte ou hors de l'écran). Sa ligne **DLSS 5** dit pourquoi le réseau ne tourne pas et propose le remède : **Import**, **Turn on** ou **Try again**. Sa ligne **RTX Video** dit si le paquet de NVIDIA est installé, l'installe une fois la licence acceptée, et donne la raison quand FSR 1 prend sa place. Pendant que l'effet tourne, la carte montre le temps d'une image face au temps permis, à votre limite d'images, ou sinon à 60 images par seconde. Au-delà, des images sont sautées. **Result**, **Before and after** et **Original** choisissent ce que vous regardez ; **Before and after** ajoute **Split position**. **Save a picture** garde ce que vous voyez, comparaison et chiffres compris.

**Fine tuning** est facultatif. Ses 9 étapes suivent l'image, de haut en bas : source, bords, traits, DLSS 5, bandes, agrandissement, netteté, couleur, sortie. Un numéro plein veut dire que l'étape est active. Chacune dit ce qu'elle coûte et combien de réglages vous avez changés ; **Open all** et **Close all** les déplient. Pendant que l'effet tourne, chaque étape affiche son propre temps ; `in Output` veut dire que la dernière passe s'en charge au passage. La recherche trouve aussi un réglage par ce que vous voyez, en anglais, comme `stripes` (bandes) ou `skin` (peau).

- Glissez une étape par sa poignée pour changer le moment où elle passe. Les flèches haut et bas font de même quand la poignée a le focus, tout comme les 2 boutons fléchés d'une étape ouverte. La source reste première et la sortie dernière. Une ligne sous une étape prévient d'un ordre moins beau ou plus coûteux ; **Reset order** revient à l'ordre par défaut.
- Survolez un élément, ou atteignez-le avec Tab, pour lire ce qu'il fait, ce que donnent plus et moins, son coût, sa valeur par défaut et celle conseillée. Un contrôle désactivé dit pourquoi. Un réglage qui ne changerait rien maintenant, parce qu'un autre est à 0 ou à cause de la taille de la vidéo, le dit sous sa ligne.
- Une barre à gauche marque un réglage qui n'est pas à sa valeur par défaut. La flèche à côté le remet, et chaque étape a sa propre remise à zéro.
- `Ctrl Z` ou la flèche du haut annule le dernier changement. `Ctrl F` va à la recherche. Sous macOS, c'est `Cmd`.
- Quand vous modifiez un préréglage, le panneau nomme ce qui a changé. **Go back** abandonne les changements. **Update** les enregistre dans un préréglage à vous.
- **Save preset** garde les réglages actuels sous un nom. Vos préréglages se renomment et se suppriment.

### Nouvelles versions

Quand une version plus récente est sortie, une ligne en haut du panneau la nomme. **Release page** l'ouvre dans votre navigateur, et la croix cache la ligne jusqu'à une version suivante. Rien n'est téléchargé ni installé.

Pour le savoir, le panneau envoie une requête à `api.github.com` quand il s'ouvre, une fois par 24 heures au plus, même quand la requête échoue. Elle porte la version que vous utilisez, sous la forme `silmaril/<version>`, et rien d'autre : aucun identifiant, aucun réglage, rien sur votre ordinateur ni sur vos vidéos. Comme tout site, GitHub voit votre adresse IP. La ligne de commande et la surcouche ne l'envoient jamais.

Pour la couper, utilisez **Check for new versions**, dans l'étape **Source** sous **This computer**, ou `silmaril set check-updates off`, qui marche aussi avant la première ouverture du panneau.

## Réglages

Changez-les dans le panneau de contrôle, en ligne de commande ou dans le fichier de réglages. La ligne de commande et le fichier utilisent les noms ci-dessous. Un nombre hors bornes est ramené à la valeur acceptée la plus proche. Dans le fichier, les mots sont entre guillemets, `source-height = "none"`, et `on` et `off` s'écrivent `true` et `false`. Un nom qui n'est pas un réglage est laissé de côté, avec un avertissement qui le nomme.

Le fichier contient `format = 2`, comme les réglages de chaque préréglage. Gardez cette ligne, et écrivez-la dans un fichier fait à la main : sans elle, `detail.sharpness` est lu sur son ancienne échelle, où 0.6 est le 0.35 d'aujourd'hui, et converti.

### Vidéo

| Réglage | Valeurs | Défaut | Ce qu'il fait |
| --- | --- | --- | --- |
| `enabled` | `on`, `off` | `on` | `off` montre la capture telle quelle |
| `source-height` | `auto`, `auto-1080`, `none`, 144 à 4320 | `auto` | Hauteur à laquelle l'image est d'abord ramenée, la vraie hauteur de la vidéo. `auto` [la trouve](#la-hauteur-de-la-vidéo) ; `auto-1080` aussi, sans jamais descendre sous 1080. `none` garde la capture telle quelle |
| `source-range` | `full`, `limited` | `full` | `limited` étire une vidéo dont le noir est à 16 et le blanc à 235, que certains lecteurs montrent grise et pâle |
| `upscaler` | `fsr`, `anime4k`, `bilinear`, `rtx-video` | `rtx-video` | [`rtx-video`](rtx-video.fr.md) demande le paquet de NVIDIA : sans lui, `fsr` le remplace. `anime4k` est fait pour l'animation et le texte, sur toute carte graphique ; `fsr` le remplace quand la vidéo grandit de 1,2 fois ou moins. `bilinear` sert à comparer |
| `rtx-video-quality` | `auto`, `low`, `medium`, `high`, `ultra` | `auto` | Réseau de RTX Video. `auto` prend [`high`, ou `medium` pour nettoyer une vidéo 4K sur un écran 4K](rtx-video.fr.md#qualité) |
| `output-size` | `screen`, `2160`, `1440`, `1080` | `screen` | Lignes de l'image une fois agrandie, sur son petit côté, jamais au-delà de l'écran. Les étapes après l'agrandissement travaillent à cette taille, et la dernière passe l'étire à la fenêtre |
| `order` | `edges`, `restore`, `neural`, `deband`, `upscale`, `sharpness`, `color` | dans cet ordre | Ordre des étapes. `silmaril set order edges,deband,upscale,neural` lance DLSS 5 après l'agrandissement. Un nom oublié revient après tous ceux qu'il suit par défaut. Dans le fichier, c'est une liste : `order = ["upscale", "neural"]` |
| `frame-limit` | `none`, 10 à 480 | `none` | Nombre maximal d'images traitées par seconde. Sous la cadence de la vidéo, sa moitié ou son tiers donne le mouvement le plus régulier |
| `graphics-card` | `none`, un nom | `none` | Carte graphique qui travaille, par son nom ou une partie. `none` prend la plus rapide. Elle est lue au démarrage de la surcouche ; le panneau la relance pour vous. Essayé seulement sur un ordinateur à une carte |
| `check-updates` | `on`, `off` | `on` | Le panneau [demande à GitHub la dernière version](#nouvelles-versions), une fois par jour au plus. `off` ne demande rien |

#### La hauteur de la vidéo

Avec `auto`, Silmaril suit la qualité du lecteur, dans les 2 secondes environ après un changement, et le panneau affiche la hauteur trouvée. La vidéo doit remplir la fenêtre. Tant qu'il n'est pas sûr, il garde la dernière hauteur trouvée, ou 1080.

Il ne devine jamais une hauteur que l'image contredit. Il n'en trouve aucune, et travaille en 1080, pour une vidéo plus petite que la fenêtre, et souvent pour une vidéo molle ou sombre que la carte graphique décode, ou pendant qu'un autre onglet lit une vidéo. Dans une fenêtre pas plus haute que la vidéo, il n'en trouve souvent aucune plutôt que de prendre une vidéo molle pour une plus petite. Avec une vidéo molle ou un autre onglet, il ne reconnaît pas non plus une vidéo 4K sur un écran 4K. Mettez alors le nombre vous-même.

Pour la trouver, Silmaril regarde quelques lignes de l'image capturée, environ une fois par seconde, et plus souvent le temps de confirmer un changement. Sous Linux avec Hyprland, pour un navigateur basé sur Chromium, il lit aussi la **taille** des blocs de mémoire que le navigateur partage pour afficher les vidéos, au plus une fois par seconde. Pour savoir où regarder, il parcourt la liste des processus pour voir lequel a lancé lequel. Il cherche ensuite, dans la ligne de commande de ceux qu'a lancés le programme de la fenêtre, le seul mot qui marque celui qui affiche. Il ne lit jamais le contenu des blocs ni la page ouverte. Il n'en garde aucune trace et n'envoie rien. Un nombre ou `none` coupe tout cela.

### Neuronal

Ils demandent [le modèle](model.fr.md).

| Réglage | Valeurs | Défaut | Ce qu'il fait |
| --- | --- | --- | --- |
| `neural.enabled` | `on`, `off` | `on` | Lance le réseau |
| `neural.network` | `small`, `full` | `small` | `full` a un effet plus marqué et prend environ 1,7 fois plus de temps |
| `neural.style` | `standard`, `bold`, `cool` | `standard` | Lequel des 3 rendus appris par le réseau. `bold` a plus de contraste et des visages plus chauds, `cool` a des ombres plus profondes. Les deux s'éloignent beaucoup de l'original |
| `neural.intensity` | 0 à 5 | 0.85 | Mélange vers l'image du réseau. Au-dessus de 1, ce que le réseau a changé est multiplié ; au-dessus de 2, les visages durcissent |
| `neural.keep-colors` | 0 à 1 | 1 | Part de la teinte et de la saturation de la source à garder |
| `neural.stability-method` | `nvidia`, `taa`, `off` | `taa` | Comment le détail du réseau reste le même d'une image à l'autre. `nvidia` donne au réseau sa propre image précédente, comme dans les jeux, avec 1 seule passe. `taa` applique un antialiasing temporel à ce que le réseau a changé, le long du mouvement de la vidéo : plus calme sur les films, et les visages changent moins. Les deux utilisent le flux optique matériel de la carte |
| `neural.stability` | 0 à 1 | 0.9 | Pour `taa`, part du passé qui est gardée, pour que le détail ne scintille plus. 0 désactive |
| `neural.stability-tolerance` | 0 à 1 | 0.5 | Pour `taa`, écart permis entre le passé et le présent avant que le passé soit abandonné. Plus haut est plus stable, plus bas suit plus vite les changements |
| `neural.motion` | `off`, `fast`, `balanced`, `precise` | `balanced` | Le soin avec lequel `neural.stability` cherche où les choses sont allées. `off` ne calme que ce qui ne bouge pas |
| `neural.passes` | 1 à 6 | 1 | Relance le réseau sur son propre résultat ; chaque passe coûte autant que la première |
| `neural.size-limit` | `auto`, `source` | `auto` | Taille à laquelle le réseau travaille. `auto` suit la source jusqu'à 1080 lignes, et reste à 1080 lignes au-delà. `source` n'a pas de limite : presque 4 fois plus lent sur une vidéo 4K, ou après un agrandissement en 4K. L'image elle-même n'est jamais réduite |
| `neural.work-scale` | 0.1 à 1 | 1 | Part de cette taille. Plus bas, plus rapide. NVIDIA reste entre 0,5 et 1 |
| `neural.light` | -1 à 2 | 1 | Conditionnement du réseau : lumière |
| `neural.texture` | 0 à 2 | 1 | Conditionnement du réseau : détail. Au-dessus de 1, il redevient souvent plus doux |
| `neural.skin-texture` | -1 à 2.5 | -1 | Conditionnement du réseau : détail de la peau. 0 donne des visages plus lisses, en dessous de 0 la peau suit `neural.texture` |

### Le changement de DLSS 5

Ce que le réseau a changé, son image moins la source, peut être façonné avant d'être remis. Par défaut, rien ne l'est. Ce sont des facteurs : à 0 la source garde cette part, à 1 le réseau l'a, au-dessus de 1 elle est amplifiée. `change.chroma` ne se voit que si `neural.keep-colors` est sous 1, qui sinon remet les couleurs de la source.

| Réglage | Valeurs | Défaut | Ce qu'il fait |
| --- | --- | --- | --- |
| `change.lighten` | 0 à 3.5 | 1 | Ce qui s'éclaircit |
| `change.darken` | 0 à 3.5 | 1 | Ce qui s'assombrit |
| `change.chroma` | 0 à 3.5 | 1 | Le changement de saturation |

`repeat.custom on` donne aux passes qui suivent la première des réglages à elles, avec les mêmes valeurs possibles : `repeat.pass-style`, `repeat.pass-light`, `repeat.pass-texture` et `repeat.pass-skin-texture`.

### Détail

À 0 ou `off`, une passe ne tourne pas.

| Réglage | Valeurs | Défaut | Ce qu'il fait |
| --- | --- | --- | --- |
| `detail.sharpness` | 0 à 2 | 0.35 | Accentue la netteté de l'image (RCAS), autant sur chaque partie de l'échelle |
| `detail.edge-smoothing` | 0 à 1 | 0 | Lisse les marches d'escalier des lignes penchées, comme dans les jeux (FXAA) |
| `detail.edge-threshold` | 0.02 à 0.3 | 0.12 | Contraste à partir duquel une ligne est lissée |
| `detail.restore` | `on`, `off` | `on` | Raffermit les traits flous. À couper si une vidéo très nette paraît redessinée, car il s'éloigne un peu de la source, et avec `anime4k`, qui perd du détail après lui |
| `detail.deband` | 0 à 2 | 0 | Cache les bandes des dégradés |
| `detail.deband-range` | 0.25 à 4 | 1 | Distance à laquelle les bandes sont cherchées |
| `detail.grain` | 0 à 2 | 0 | Ajoute du grain de film |
| `detail.grain-size` | 0.5 à 4 | 1 | Taille du grain |
| `detail.grain-color` | 0 à 1 | 0 | 0 : un grain de lumière seule, 1 : un grain de couleur |
| `detail.vignette` | -1 à 1 | 0 | Assombrit les coins, ou les éclaircit en dessous de 0 |

### Couleur

Neutres à 0. `color.brightness` (luminosité) et `color.warmth` (chaleur) vont de -2 à 2, `color.contrast` (contraste) et `color.shadows` (éclaircit les ombres ou les bouche) de -1 à 1, `color.saturation` (saturation) et `color.vibrance` (vibrance, couleurs ternes seulement) de -1 à 2. `color.brightness` est un gamma : le noir et le blanc restent à leur place.

Les réglages ci-dessous sont plus fins, et tous neutres par défaut. Ils agissent après les précédents, dans cet ordre : lumière, couleurs, rendu.

| Réglage | Valeurs | Défaut | Ce qu'il fait |
| --- | --- | --- | --- |
| `tone.exposure` | -5 à 5 | 0 | En stops |
| `tone.highlights`, `tone.whites`, `tone.blacks` | -1 à 1 | 0 | Les zones claires, les plus claires, les plus sombres |
| `tone.black-point`, `tone.white-point` | 0 à 0.45 | 0 | Ce qui est à cette distance du noir, ou du blanc, devient noir, ou blanc |
| `tone.tint` | -2 à 2 | 0 | Vers le vert, ou le magenta |
| `tone.hue` | -180 à 180 | 0 | Tourne toutes les teintes, en degrés |
| `curves.luma`, `.all`, `.red`, `.green`, `.blue` | 2 à 16 points | `0 0, 1 1` | Ce qui sort pour ce qui entre. `luma` déplace la lumière et garde la saturation, `all` déplace les 3 couleurs ensemble |
| `mixer.<couleur>-hue`, `-saturation`, `-light` | -1 à 1 | 0 | Une seule couleur : `red`, `orange`, `yellow`, `green`, `aqua`, `blue`, `purple`, `magenta` |
| `wheels.<partie>-hue`, `-saturation`, `-light` | 0 à 360, 0 à 1, -1 à 1 | 0 | Une couleur et une lumière pour les ombres (`shadows`), les tons moyens (`midtones`), les hautes lumières (`highlights`) ou toute l'image (`global`) |
| `primaries.<primaire>-hue`, `-saturation` | -1 à 1 | 0 | Ce que sont le rouge, le vert et le bleu (`red`, `green`, `blue`) dans toute l'image. |
| `lut.file` | `none`, un chemin complet | `none` | Rendu d'un fichier `.cube`, en 3D, jusqu'à 129 pas par côté. Un fichier qui n'en est pas un est ignoré, et le panneau dit pourquoi |
| `lut.strength` | 0 à 1 | 1 | Part du rendu mélangée à l'image |
| `lut.input` | `srgb`, `cineon`, `pq` | `srgb` | Ce que le fichier attend : une image d'écran, de film numérisé ou HDR |

Une courbe s'écrit `silmaril set curves.luma "0 0, 0.25 0.18, 0.75 0.84, 1 1"`.

### Vue

| Réglage | Valeurs | Défaut | Ce qu'il fait |
| --- | --- | --- | --- |
| `compare.enabled` | `on`, `off` | `off` | L'original à gauche, le résultat à droite |
| `compare.position` | 0 à 1 | 0.5 | Position de la séparation |
| `show-stats` | `on`, `off` | `off` | Images par seconde et temps GPU dans un coin |

### Touches

`shortcuts.start`, `shortcuts.compare`, `shortcuts.next-preset`, `shortcuts.neural` et `shortcuts.screenshot` contiennent les touches que le panneau écrit dans [les lignes à copier](#raccourcis), comme `SUPER + F9`, ou `none`. Elles ne lient rien d'elles-mêmes.

## Préréglages

| Préréglage | Pour |
| --- | --- |
| **Everyday** (tous les jours) | |
| Natural | la plupart des vidéos, et les réglages par défaut |
| **Where you watch** (où vous regardez) | |
| YouTube | du 1080p compressé, souvent avec un visage : plus de détail, une peau naturelle, moins de bandes |
| Twitch | les jeux en direct : le détail le plus stable, des bords lisses, blocs et bandes retenus |
| Netflix | les films propres : le réseau complet, les zones claires gardées, des ombres ouvertes, pas de bandes dans le noir |
| Prime Video | la petite image que les navigateurs reçoivent sur Linux : refaite en douceur, pour garder les visages justes |
| Disney+ | les films lumineux et l'animation : peau et aplats lisses, traits fermes, couleurs plus vives |
| **What you watch** (ce que vous regardez) | |
| Cinema | l'ambiance d'un film : le réseau complet qui travaille la lumière, des tons chauds, les zones claires gardées, un peu de grain |
| Sharp | le sport et le jeu : un effet marqué, des bords très nets, des couleurs plus vives |
| Animation | les dessins animés : des traits fermes, des aplats lisses, la lumière du dessin |
| Old CGI | les effets numériques du début des années 2000 : le réseau complet au-delà de sa pleine force et la netteté à fond, le plus proche des [images avant et après](../README.fr.md#avant-et-après) |
| Old video | les vidéos de faible qualité : détail refait, bandes cachées, couleurs ravivées |
| **What your graphics card can hold** (ce que votre carte peut tenir) | |
| Maximum | le plus fort : 2 fois le réseau complet, pour des films à 24 images par seconde sur une carte rapide |
| Performance | une carte modeste : le réseau à la moitié de sa taille habituelle, 540 lignes, sur une vidéo 4K aussi |

Les préréglages de services sont des réglages choisis pour le genre d'image que chacun envoie. Silmaril n'est affilié à aucun de ces services. Une vidéo protégée est capturée en noir sur macOS ; sur Linux, aucun abonnement n'a servi à le vérifier.

Ces 13 agrandissent tous avec `rtx-video`, ou FSR 1 à sa place, et remettent les étapes dans l'ordre par défaut. Ils gardent votre limite d'images, votre taille de sortie, votre qualité RTX Video et la hauteur de votre vidéo, sauf Old CGI, qui remonte à 1080 une hauteur plus basse, même trouvée par `auto`. Vos préréglages remettent tout ce qu'ils contiennent, sauf `enabled`, `compare`, `show-stats`, `graphics-card`, `check-updates` et les touches. Leur nom fait au plus 40 caractères, casse ignorée ; `next` et `previous` sont pris par la commande.

## Fichiers

| | Linux | macOS |
| --- | --- | --- |
| Réglages et préréglages | `~/.config/silmaril/settings.toml`, `presets.toml` | `~/Library/Application Support/silmaril/` |
| Réseaux importés | `~/.local/share/silmaril/models/` | même dossier, `models/` |
| Premiers pas déjà vus | `~/.local/state/silmaril/guide-done` | même dossier, `guide-done` |
| Dernière recherche de version, version écartée | `~/.local/state/silmaril/update.toml` | même dossier, `update.toml` |
| RTX Video | `~/.local/share/silmaril/rtx-video/` | non disponible |
| Journal de la surcouche | `~/.local/state/silmaril/overlay.log` | même dossier, `overlay.log` |

Sous Linux, `XDG_CONFIG_HOME`, `XDG_DATA_HOME` et `XDG_STATE_HOME` sont respectés quand ils donnent un chemin absolu. `overlay.log` est écrit quand le panneau lance la surcouche, et remplacé à chaque fois ; `silmaril start` dans un terminal écrit dans le terminal.

Un réglage absent du fichier prend sa valeur par défaut. Si `settings.toml` n'est pas valide, `silmaril doctor` dit où, et `set` et `start` s'arrêtent sur cette erreur. Le panneau part des valeurs par défaut, et son premier changement garde votre fichier sous `settings.toml.invalid` (puis `.invalid-2`, etc.) avant d'en écrire un nouveau. Si `presets.toml` n'est pas valide, les préréglages intégrés marchent toujours, et un avertissement dit ce qui ne va pas dans le fichier.

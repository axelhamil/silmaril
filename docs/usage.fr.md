# Utiliser Silmaril

[English](usage.md)

## Commandes

<!-- pending: read from the source of crates/silmaril, to be run once the merge is done -->

| Commande | Ce qu'elle fait |
| --- | --- |
| `silmaril` | ouvre le panneau de contrôle |
| `silmaril start [--window <texte>]` | améliore une fenêtre, jusqu'à `stop` ou jusqu'à sa fermeture |
| `silmaril stop` | arrête la surcouche |
| `silmaril toggle [--window <texte>]` | arrête la surcouche, ou la démarre si aucune ne tourne |
| `silmaril compare` | montre l'original à côté du résultat, ou cesse de le montrer |
| `silmaril set <réglage> <valeur>` | change un réglage, maintenant et pour la prochaine fois |
| `silmaril preset <nom>` | applique un préréglage |
| `silmaril windows` | liste les fenêtres possibles, `*` marque celle qui a le focus |
| `silmaril model import <dll>`, `silmaril model status` | importe [le modèle DLSS 5](model.fr.md), ou dit ce qui est importé |
| `silmaril rtx-video install`, `remove`, `status` | télécharge [RTX Video](rtx-video.fr.md) chez NVIDIA une fois sa licence acceptée, le supprime, ou dit s'il est là |
| `silmaril doctor` | dit ce qui marche sur cette machine et ce qui manque |

`<texte>` est une partie du titre ou du nom de l'application. Sans lui, la fenêtre qui a le focus est prise : depuis un terminal, c'est le terminal. Nommez donc la fenêtre dans ce cas, et gardez la forme courte pour les raccourcis.

Il n'y a qu'une surcouche à la fois : démarrer à nouveau la remplace. L'effet reste actif pendant que vous travaillez dans une autre fenêtre. La surcouche ne devient transparente que si sa fenêtre est couverte, même en partie, ou n'est pas à l'écran. Sur un autre compositeur Wayland que Hyprland, la surcouche demande une fenêtre en plein écran, et devient transparente quand une autre fenêtre de cet écran prend le focus.

### Raccourcis sous Hyprland

Dans `hyprland.lua` :

```lua
hl.bind("SUPER + F10", hl.dsp.exec_cmd("silmaril toggle"))
hl.bind("SUPER + F11", hl.dsp.exec_cmd("silmaril compare"))
```

Avec l'ancien `hyprland.conf` :

```ini
bind = SUPER, F10, exec, silmaril toggle
bind = SUPER, F11, exec, silmaril compare
```

## Panneau de contrôle

1. Lancez une vidéo dans une fenêtre, puis ouvrez Silmaril. Les premiers pas restent affichés jusqu'à la première vidéo améliorée.
2. Cliquez sur **Start**. C'est le seul marche et arrêt : **Stop** rend l'original.
3. Prenez le préréglage qui correspond à la vidéo. Chacun dit à quoi il sert et ce qu'il coûte.

La carte du haut dit ce qui se passe : l'effet, DLSS 5, et le temps d'une image face au temps permis. Au-delà, des images sont sautées. Pendant que l'effet tourne, **Result**, **Before and after** et **Original** choisissent ce que vous regardez.

**Fine tuning** est facultatif. Ses étapes suivent l'image, de haut en bas : source, bruit, traits, DLSS 5, bandes, agrandissement, netteté, couleur, sortie. Un numéro plein veut dire que l'étape est active. Pendant que l'effet tourne, chaque étape affiche son propre temps ; `in Output` veut dire que la dernière passe s'en charge au passage. La recherche trouve aussi un réglage par ce que vous voyez, en anglais, comme `stripes` (bandes) ou `skin` (peau).

- Glissez une étape par sa poignée pour changer le moment où elle passe. Les flèches haut et bas font de même quand la poignée a le focus, tout comme les 2 boutons fléchés d'une étape ouverte. La source reste première et la sortie dernière. Une ligne sous une étape prévient d'un ordre moins beau ou plus coûteux ; **Reset order** revient à l'ordre par défaut.
- Survolez un élément, ou atteignez-le avec Tab, pour lire ce qu'il fait, ce que donnent plus et moins, son coût, sa valeur par défaut et celle conseillée. Un contrôle désactivé dit pourquoi.
- Une barre à gauche marque un réglage qui n'est pas à sa valeur par défaut. La flèche à côté le remet, et chaque étape a sa propre remise à zéro.
- `Ctrl Z` ou la flèche du haut annule le dernier changement. `Ctrl F` va à la recherche. Sous macOS, c'est `Cmd`.
- Quand vous modifiez un préréglage, le panneau nomme ce qui a changé. **Go back** abandonne les changements. **Update** les enregistre dans un préréglage à vous.

## Réglages

Changez-les dans le panneau de contrôle, en ligne de commande ou dans le fichier de réglages. La ligne de commande et le fichier utilisent les noms ci-dessous. Un nombre hors bornes est ramené à la valeur acceptée la plus proche. Dans le fichier, les mots sont entre guillemets, `source-height = "none"`, et `on` et `off` s'écrivent `true` et `false`.

### Vidéo

| Réglage | Valeurs | Défaut | Ce qu'il fait |
| --- | --- | --- | --- |
| `enabled` | `on`, `off` | `on` | `off` montre la capture telle quelle |
| `source-height` | `auto`, `none`, 144 à 4320 | `auto` | Hauteur à laquelle l'image est d'abord ramenée, la vraie hauteur de la vidéo. `auto` [la trouve](#la-hauteur-de-la-vidéo). `none` garde la capture telle quelle |
| `upscaler` | `fsr`, `anime4k`, `bilinear`, `rtx-video` | `rtx-video` | [`rtx-video`](rtx-video.fr.md) demande le paquet de NVIDIA : sans lui, `fsr` le remplace. `anime4k` est fait pour l'animation et le texte, sur toute carte graphique ; `fsr` le remplace quand la vidéo grandit de 1,2 fois ou moins. `bilinear` sert à comparer |
| `rtx-video-quality` | `auto`, `low`, `medium`, `high`, `ultra` | `auto` | Réseau de RTX Video. `auto` prend [`high`, ou `medium` pour nettoyer une vidéo 4K sur un écran 4K](rtx-video.fr.md#qualité) |
| `output-size` | `screen`, `2160`, `1440`, `1080` | `screen` | Lignes de l'image une fois agrandie, sur son petit côté, jamais au-delà de l'écran. Les étapes après l'agrandissement travaillent à cette taille, et la dernière passe l'étire à la fenêtre |
| `order` | `denoise`, `restore`, `neural`, `deband`, `upscale`, `sharpness`, `color` | dans cet ordre | Ordre des étapes. `silmaril set order denoise,deband,upscale,neural` lance DLSS 5 après l'agrandissement. Un nom oublié revient après celui qu'il suit par défaut. Dans le fichier, c'est une liste : `order = ["upscale", "neural"]` |
| `frame-limit` | `none`, 10 à 480 | `none` | Nombre maximal d'images traitées par seconde |

#### La hauteur de la vidéo

Avec `auto`, Silmaril suit la qualité du lecteur, environ une seconde après un changement, et le panneau affiche la hauteur trouvée. La vidéo doit remplir la fenêtre. Tant qu'il n'est pas sûr, il garde la dernière hauteur trouvée, ou 1080.

Il ne devine jamais une hauteur que l'image contredit. Il n'en trouve aucune, et travaille en 1080, pour une vidéo plus petite que la fenêtre, et souvent pour une vidéo molle ou sombre que la carte graphique décode, ou pendant qu'un autre onglet lit une vidéo. Dans ces deux derniers cas, il ne reconnaît pas non plus une vidéo 4K sur un écran 4K. Mettez alors le nombre vous-même.

Pour la trouver, Silmaril regarde quelques lignes de l'image capturée. Sous Linux avec Hyprland, pour un navigateur basé sur Chromium, il lit aussi la **taille** des blocs de mémoire que le navigateur partage pour afficher les vidéos, une fois par seconde. Pour savoir où regarder, il cherche dans la liste des processus celui qui affiche pour le navigateur. Il ne lit jamais le contenu de ces blocs ni la page ouverte, et ne garde ni n'envoie rien. Un nombre ou `none` coupe tout cela.

### Neuronal

Ils demandent [le modèle](model.fr.md).

| Réglage | Valeurs | Défaut | Ce qu'il fait |
| --- | --- | --- | --- |
| `neural.enabled` | `on`, `off` | `on` | Lance le réseau |
| `neural.network` | `small`, `full` | `small` | `full` a un effet plus marqué et prend environ 1,7 fois plus de temps |
| `neural.style` | `standard`, `bold`, `cool` | `standard` | Lequel des 3 rendus appris par le réseau. `bold` a plus de contraste et des visages plus chauds, `cool` a des ombres plus profondes. Les deux s'éloignent beaucoup de l'original |
| `neural.intensity` | 0 à 1 | 0.7 | Mélange vers l'image du réseau |
| `neural.keep-colors` | 0 à 1 | 1 | Part de la teinte et de la saturation de la source à garder |
| `neural.stability` | 0 à 1 | 0.8 | Moyenne dans le temps ce que le réseau change, pour que le détail ne scintille plus. 0 désactive. Utilise le flux optique matériel de la carte |
| `neural.passes` | 1 à 4 | 1 | Relance le réseau sur son propre résultat ; chaque passe coûte autant que la première |
| `neural.size-limit` | `auto`, `source` | `auto` | Taille à laquelle le réseau travaille. `auto` suit la source jusqu'à 1080 lignes, et reste à 1080 lignes au-delà. `source` n'a pas de limite : presque 4 fois plus lent sur une vidéo 4K, ou après un agrandissement en 4K. L'image elle-même n'est jamais réduite |
| `neural.work-scale` | 0.25 à 1 | 1 | Part de cette taille. Plus bas, plus rapide. NVIDIA reste entre 0,5 et 1 |
| `neural.light` | -1 à 1 | 1 | Conditionnement du réseau : lumière |
| `neural.texture` | 0 à 1 | 1 | Conditionnement du réseau : détail |
| `neural.skin-texture` | -1 à 1 | -1 | Conditionnement du réseau : détail de la peau. 0 donne des visages plus lisses, en dessous de 0 la peau suit `neural.texture` |

### Détail

De 0 à 1. À 0, la passe ne tourne pas.

| Réglage | Défaut | Ce qu'il fait |
| --- | --- | --- |
| `detail.sharpness` | 0.6 | Accentue la netteté de l'image (RCAS) |
| `detail.denoise` | 0 | Retire le bruit de compression |
| `detail.restore` | `false` | Raffermit les traits flous des dessins animés, comme du 720p affiché en plus grand. Abîme une vidéo déjà nette, et perd du détail avant `anime4k` |
| `detail.deband` | 0 | Cache les bandes des dégradés |
| `detail.grain` | 0 | Ajoute du grain de film |

### Couleur

De -1 à 1, neutres à 0 : `color.brightness` (luminosité), `color.contrast` (contraste), `color.saturation` (saturation), `color.vibrance` (vibrance, couleurs ternes seulement), `color.warmth` (chaleur) et `color.shadows` (éclaircit les ombres ou les bouche).

### Vue

| Réglage | Valeurs | Défaut | Ce qu'il fait |
| --- | --- | --- | --- |
| `compare.enabled` | `on`, `off` | `off` | L'original à gauche, le résultat à droite |
| `compare.position` | 0 à 1 | 0.5 | Position de la séparation |
| `show-stats` | `on`, `off` | `off` | Images par seconde et temps GPU dans un coin |

## Préréglages

| Préréglage | Pour |
| --- | --- |
| Natural | les valeurs par défaut |
| Sharp | plus de détail et un peu plus de contraste |
| Cinema | le réseau complet, retenu, avec du grain, moins de bandes et une image plus chaude |
| Animation | les dessins animés : peu de réseau, des traits nets, des aplats lisses |
| Old CGI | les effets numériques du début des années 2000 : le réseau complet, intensité et netteté au maximum, comme sur les [images avant et après](../README.fr.md#avant-et-après) |
| Old video | les sources de faible qualité : bruit et bandes retirés |
| Performance | le réseau à la moitié de sa taille habituelle : 540 lignes, sur une vidéo 4K aussi |

Ils remettent les étapes dans l'ordre par défaut. Ils gardent votre limite d'images, votre taille de sortie et la hauteur de votre vidéo, sauf Old CGI, qui remonte à 1080 une hauteur plus basse, même trouvée par `auto`. Enregistrez les vôtres sous n'importe quel autre nom.

## Fichiers

| | Linux | macOS |
| --- | --- | --- |
| Réglages et préréglages | `~/.config/silmaril/settings.toml`, `presets.toml` | `~/Library/Application Support/silmaril/` |
| Réseaux importés | `~/.local/share/silmaril/models/` | même dossier, `models/` |
| Premiers pas déjà vus | `~/.local/state/silmaril/guide-done` | même dossier, `guide-done` |
| RTX Video | `~/.local/share/silmaril/rtx-video/` | non disponible |
| Journal de la surcouche | `~/.local/state/silmaril/overlay.log` | même dossier, `overlay.log` |

Sous Linux, `XDG_CONFIG_HOME`, `XDG_DATA_HOME` et `XDG_STATE_HOME` sont respectés. Un réglage absent du fichier prend sa valeur par défaut. Si `settings.toml` n'est pas valide, le panneau part des valeurs par défaut, et son premier changement garde votre fichier sous `settings.toml.invalid` (puis `.invalid-2`, etc.) avant d'en écrire un nouveau.

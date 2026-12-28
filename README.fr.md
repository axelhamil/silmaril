<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/hero-dark.svg">
    <img src="assets/hero-light.svg" alt="Silmaril : un joyau d'or rayonnant, dessiné en traits fins, entre les Deux Arbres, l'un en fleurs, l'autre chargé de flammes" width="100%">
  </picture>
</p>

<h3 align="center">Une vidéo plus nette dans n'importe quelle fenêtre, en direct.</h3>

<p align="center">Une application libre et gratuite pour Linux et macOS qui affine et agrandit la vidéo en cours de lecture, avec FSR 1 et, si vous avez le modèle, DLSS 5.</p>

<p align="center"><a href="README.md">English</a></p>

<p align="center">
  <a href="https://github.com/axelhamil/silmaril/actions/workflows/ci.yml"><img alt="ci" src="https://img.shields.io/github/actions/workflow/status/axelhamil/silmaril/ci.yml?branch=develop&style=flat-square&label=ci"></a>
  <img alt="Linux et macOS" src="https://img.shields.io/badge/Linux%20%7C%20macOS-1D2740?style=flat-square">
  <img alt="Vulkan et Metal" src="https://img.shields.io/badge/Vulkan%20%7C%20Metal-1D2740?style=flat-square">
  <a href="LICENSE"><img alt="licence MIT" src="https://img.shields.io/badge/licence-MIT-4A6FC4?style=flat-square"></a>
</p>

<p align="center">
  <img src="assets/bar-gollum-night.webp" alt="Gollum de nuit, une barre balaie l'image : l'original à sa gauche, Silmaril à sa droite ; ombres creusées autour des yeux, peau tachetée et ridée" width="100%">
</p>

> Sous les yeux, les ombres se creusent, et de petites taches apparaissent sur les joues.

> [!WARNING]
> **Travail en cours.** Il n'y a pas encore de release : pour l'instant, Silmaril se compile depuis les sources. Les options et les commandes peuvent encore changer.

## Avant et après

> [!IMPORTANT]
> **C'est de l'IA.** DLSS 5 est un réseau de neurones qui redessine la lumière, la peau et les textures. Une partie du détail est inventée, elle ne vient pas du film : ce n'est pas une restauration, et cela peut changer un visage ou l'intention du réalisateur. Pour ces images, l'effet est volontairement poussé à fond (préréglage **Old CGI**), pour bien montrer ce qu'il change : certaines perdent de la lumière. Tout se règle dans l'appli, et le préréglage par défaut, **Natural**, est plus léger. Tout se passe en direct sur votre machine, et la vidéo d'origine n'est jamais modifiée.

Ce qui nous a frappés sur *Le Seigneur des anneaux* : DLSS 5 semble gommer l'âge des effets numériques du début des années 2000. L'aspect pâte à modeler disparaît, tout comme cette espèce de calque brillant et baveux, façon VHS, posé sur l'image. Gollum gagne une vraie peau, des rides et des ombres, presque comme un acteur maquillé, et de nuit il devient bien plus effrayant. À nos yeux, le film y gagne en intensité dramatique.

À mon goût, DLSS 5 apporte bien plus qu'il n'enlève. La direction artistique est respectée la plupart du temps, et sur les vieux films on dirait presque le rendu natif. Les puristes ne seront peut-être pas d'accord, et c'est normal : tout se règle, et l'effet se coupe en un clic.

<p align="center">
  <img src="assets/bar-gollum.webp" alt="Gollum de jour, une barre balaie l'image : l'original à sa gauche, Silmaril à sa droite ; rides plus creusées, peau texturée, ombres plus fortes sous les yeux" width="100%">
</p>

> Les plis du front et les poches sous les yeux ressortent, sur un visage nettement plus sombre.

<p align="center">
  <img src="assets/bar-gandalf-bridge.webp" alt="Gandalf face au Balrog, une barre balaie l'image : l'original à sa gauche, Silmaril à sa droite ; cheveux et barbe plus fins, peau moins brillante" width="100%">
</p>

> La lueur orange quitte la peau, les sourcils se détaillent, mais tout le plan perd en lumière.

<p align="center">
  <img src="assets/bar-balrog.webp" alt="Le Balrog face à Gandalf, une barre balaie l'image : l'original à sa gauche, Silmaril à sa droite ; moins de voile et des noirs plus profonds autour des flammes" width="100%">
</p>

> Suivez la corne : ses stries sont plus nettes, alors que la roche à droite plonge dans le noir.

<p align="center">
  <img src="assets/bar-blade-runner-deckard.webp" alt="Deckard sous la neige, une barre balaie l'image : l'original à sa gauche, Silmaril à sa droite" width="100%">
</p>

> Les joues et le nez prennent des pores et des ridules, mais le rose de la peau vire au gris.

<p align="center">
  <img src="assets/bar-star-wars-qui-gon.webp" alt="Qui-Gon en plein soleil, une barre balaie l'image : l'original à sa gauche, Silmaril à sa droite" width="100%">
</p>

> La peau lisse et rosée devient une peau burinée, des pattes d'oie jusqu'aux pores du front.

<p align="center">
  <img src="assets/bar-rocky-mickey.webp" alt="Mickey, une barre balaie l'image : l'original à sa gauche, Silmaril à sa droite" width="100%">
</p>

> On dirait qu'on passe d'un film des années 70 à un 70 mm d'aujourd'hui.

<p align="center">
  <img src="assets/bar-2001-bowman.webp" alt="Bowman derrière sa visière, une barre balaie l'image : l'original à sa gauche, Silmaril à sa droite" width="100%">
</p>

> Pores, ridules et sourcils gagnent en relief sous les reflets. La peau devient plus dure et plus grise.

**[Voir bien d'autres comparaisons dans la galerie](https://github.com/axelhamil/silmaril-gallery/blob/main/README.fr.md)**, film par film.

C'est une affaire de goût, et tout se règle dans l'appli. DLSS 5 retravaille aussi la lumière : baissez **Light** pour rester proche de l'étalonnage d'origine, ou **Intensity** pour un effet plus léger. Le gain est plus faible sur les plans sombres ou flous.

<sub>Du 1080p de YouTube vers la 4K, avec des réglages poussés et non ceux par défaut : réseau **Full**, Intensity 100 %, Work scale 67 %, Sharpness 100 %, agrandi par FSR 1. Le préréglage **Old CGI** s'en approche le plus : il utilise RTX Video une fois installé, et stabilise le détail. La barre balaie une seule image fixe : l'original est à sa gauche, Silmaril à sa droite. Images recadrées, titres et ayants droit dans les [crédits](#crédits).</sub>

## Ce qu'il fait

- **N'importe quelle fenêtre.** YouTube ou Twitch dans votre navigateur, un lecteur vidéo : Silmaril capture la fenêtre et montre le résultat juste au-dessus.
- **Sans gêner.** La surcouche laisse passer les clics et les touches : vous continuez à utiliser la fenêtre du dessous.
- **FSR 1 et netteté**, sur toute carte graphique Vulkan et sous macOS. Aucun modèle requis.
- **DLSS 5**, facultatif, sur une NVIDIA RTX 40 ou plus récente sous Linux, avec [un modèle que vous fournissez](#le-modèle-dlss-5).
- **RTX Video**, facultatif, l'agrandisseur de NVIDIA pour la vidéo compressée, sur une carte RTX sous Linux. Tous les préréglages s'en servent une fois installé. [Une commande](docs/rtx-video.fr.md) l'installe depuis NVIDIA.
- **Anime4K**, facultatif, un agrandisseur pour les dessins animés, sur toute carte graphique. Il sait aussi raffermir les traits flous.
- **Votre ordre.** Glissez les étapes pour lancer DLSS 5 avant ou après l'agrandissement, et choisissez la taille du résultat.
- **Nettoyage et couleurs.** Bruit de compression, dégradés en bandes, grain, contraste, chaleur, et une vue partagée pour comparer avec l'original.

Il est fait pour la vidéo, pas pour les jeux.

## Installer

Aucune release n'existe encore. Avec Rust 1.95 ou plus récent, un compilateur C++ et les [paquets système](docs/development.md#build), une commande le compile et l'installe sous Linux et macOS :

```sh
cargo install --locked --git https://github.com/axelhamil/silmaril --branch develop silmaril
```

Avec Nix, depuis les mêmes sources :

```sh
nix profile install github:axelhamil/silmaril/develop
```

<details>
<summary>Ce que la première release ajoutera (ne marche pas encore)</summary>

| Système | Commande |
| --- | --- |
| Linux x86_64 et macOS | `curl -fsSL https://raw.githubusercontent.com/axelhamil/silmaril/main/install.sh \| sh` |
| Arch Linux | `silmaril-bin` sur l'AUR |
| Homebrew | une formule, dans `Formula/` |

</details>

## Démarrage rapide

<!-- pending: read from the source of crates/silmaril, to be run once the merge is done -->

Lancez une vidéo, puis nommez sa fenêtre : une partie de son titre ou du nom de l'application suffit.

```sh
silmaril doctor                    # ce qui marche sur cette machine
silmaril start --window youtube    # tourne jusqu'à stop, ou jusqu'à la fermeture de la fenêtre
silmaril set source-height auto    # ou la qualité choisie dans le lecteur, comme 1080
silmaril compare                   # l'original à gauche, le résultat à droite
silmaril stop
```

`silmaril` seul ouvre le panneau de contrôle, qui fait la même chose avec des curseurs.

Sous Hyprland, les raccourcis agissent sur la fenêtre qui a le focus. Dans `hyprland.lua` :

```lua
hl.bind("SUPER + F10", hl.dsp.exec_cmd("silmaril toggle"))
hl.bind("SUPER + F11", hl.dsp.exec_cmd("silmaril compare"))
```

Avec l'ancien `hyprland.conf` : `bind = SUPER, F10, exec, silmaril toggle`.

## Réglages

| Groupe | Ce que vous réglez |
| --- | --- |
| **Vidéo** | la vraie hauteur de la vidéo (trouvée toute seule par défaut), FSR, RTX Video, Anime4K ou bilinéaire, la taille du résultat, l'ordre des étapes, une limite d'images par seconde |
| **Neuronal** | activé ou non, réseau petit ou complet, intensité, passes, taille de travail, tons, structure, peau, part des couleurs à garder |
| **Détail** | netteté, bruit, dégradés en bandes, grain |
| **Couleur** | luminosité, contraste, saturation, vibrance, chaleur, ombres |
| **Vue** | comparer avec l'original, afficher les images par seconde et le temps GPU |

7 préréglages sont prêts : Natural, Sharp, Cinema, Animation, Old CGI, Old video et Performance. Enregistrez les vôtres à côté. Le [guide d'utilisation](docs/usage.fr.md#réglages) liste chaque réglage avec ses bornes.

> [!TIP]
> Silmaril cherche tout seul la qualité choisie dans le lecteur et l'affiche dans le panneau. S'il se trompe, réglez la hauteur vous-même. Une vidéo 1080p affichée en plein écran 4K a déjà été agrandie par le navigateur : Silmaril la ramène d'abord en 1080p, puis fait lui-même l'agrandissement.

## Le modèle DLSS 5

Le réseau garde la taille de l'image : il retravaille la lumière et le détail, et FSR agrandit. Il a été entraîné pour les jeux, donc sur une vidéo il peut modifier les visages et les couleurs ; l'intensité et la conservation des couleurs servent à le retenir.

Il vous faut `nvngx_dlssnr.dll`, version 310.9.16. NVIDIA la publie dans [RTX Remix 1.6.1](https://github.com/NVIDIAGameWorks/rtx-remix/releases/tag/remix-1.6.1) : téléchargez `rtx-remix-for-x64-games-release-remix-1.6.1.zip` (531 Mo) et sortez-en la DLL. Son utilisation dépend des conditions de NVIDIA.

```sh
silmaril model import chemin/vers/nvngx_dlssnr.dll
```

Le fichier est seulement lu, jamais exécuté. **Silmaril ne fournit aucun fichier NVIDIA.** C'est un projet non officiel, ni affilié à NVIDIA ni approuvé par NVIDIA. La suite est dans [le guide du modèle](docs/model.fr.md).

## Performances

Temps GPU du réseau seul, 1 passe, médiane, sur une RTX 5070 Ti :

| Réseau | 1280x720 | 1920x1080 | 2560x1440 | 3840x2160 |
| --- | --- | --- | --- | --- |
| Petit (par défaut) | 2,5 ms | 4,5 ms | 6,9 ms | 16,8 ms |
| Complet | 4,1 ms | 7,7 ms | 11,8 ms | 27,9 ms |

Une image dure 16,7 ms à 60 images par seconde. La taille qui compte est celle de la vidéo, pas celle de l'écran, et au-delà de 1080 lignes le réseau travaille à 1080, sauf si vous demandez autre chose avec `neural.size-limit`.

De l'image capturée à celle remise à l'écran, avec les réglages par défaut mais FSR 1, sur un écran 4K à 60 images par seconde :

| Réseau | Vidéo 720p | Vidéo 1080p | Vidéo 1440p | Vidéo 4K |
| --- | --- | --- | --- | --- |
| Petit (par défaut) | 4,3 ms | 6,8 ms | 6,9 ms | 6,8 ms |
| Complet | 6,0 ms | 10,1 ms | 10,1 ms | 10,1 ms |

Toutes tiennent 60 images par seconde. Mesuré dans un Hyprland imbriqué, avec un écran 4K virtuel.

## Compatibilité

| | FSR 1, netteté, couleurs | DLSS 5 |
| --- | --- | --- |
| Linux, Hyprland | oui, développé sur la 0.57.2 | NVIDIA RTX 40 ou plus récente ; essayé sur une RTX 5070 Ti seulement |
| Linux, autres compositeurs Wayland | non testé | non testé |
| macOS | compile en CI, pas encore essayé sur un vrai Mac | non |
| Windows | non | non |

## Comment ça marche

```mermaid
flowchart LR
  window["Fenêtre vidéo"] -->|capture| source["Retour à la vraie<br>taille de la vidéo"]
  source --> neural["DLSS 5<br>(facultatif)"]
  neural --> fsr["Agrandissement<br>FSR 1 ou RTX Video"]
  fsr --> finish["Netteté<br>et couleurs"]
  finish --> overlay["Surcouche au-dessus<br>de la fenêtre"]
```

Rien ne quitte votre ordinateur. La page d'[architecture](docs/architecture.md) (en anglais) donne les détails.

## Limites

- Une vidéo protégée par DRM (Netflix et autres) peut être capturée en noir : Silmaril ne contourne pas cette protection.
- Il ne rend pas ce que la compression a supprimé. Le réseau invente un détail plausible, ce qui n'est pas la même chose.
- Toute la fenêtre est traitée, textes et boutons compris : le plein écran donne le meilleur résultat.

Quelque chose ne marche pas ? Voyez le [dépannage](docs/troubleshooting.fr.md), ou [ouvrez une issue](https://github.com/axelhamil/silmaril/issues).

## Développement

```sh
cargo build
cargo test --workspace
cargo clippy --workspace --all-targets
```

Commencez par le [guide de développement](docs/development.md) (en anglais) ; [docs/README.md](docs/README.md) liste toutes les pages. Issues et pull requests sont les bienvenues en français ou en anglais : lisez d'abord [CONTRIBUTING.md](CONTRIBUTING.md), et signalez une faille selon [SECURITY.md](SECURITY.md).

## Crédits

- [OpenDLSS-NR](https://github.com/maanHimself/OpenDLSS-NR) de maan, l'implémentation ouverte du réseau, sous licence MIT.
- [FidelityFX Super Resolution 1](https://github.com/GPUOpen-Effects/FidelityFX-FSR) d'AMD, sous licence MIT.
- *Le Seigneur des anneaux : La Communauté de l'anneau* et *Les Deux Tours*, © New Line Productions.
- *Blade Runner 2049*, © 2017 Alcon Entertainment, LLC.
- *Star Wars : La Menace fantôme*, © Lucasfilm Ltd.
- *Rocky*, © 1976 Metro-Goldwyn-Mayer Studios Inc.
- *2001 : L'Odyssée de l'espace*, © 1968 Turner Entertainment Co.

Les images avant et après sont des plans recadrés de ces films. Elles ne sont pas couvertes par la licence MIT, les films ne sont pas affiliés à ce projet, et une image est retirée à la demande de son ayant droit.

La liste complète est dans [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Licence

[MIT](LICENSE). DLSS est une marque de NVIDIA Corporation.

<sub>Pourquoi ce nom : les Silmarils sont les 3 joyaux où Fëanor enferma la lumière des Deux Arbres. Celui-ci essaie de rendre un peu de lumière à vos vidéos. Ses frères sont [Fëanor](https://github.com/axelhamil/feanor) et [Lambë](https://github.com/axelhamil/lambe).</sub>

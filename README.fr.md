<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/hero-dark.svg">
    <img src="assets/hero-light.svg" alt="Silmaril : un joyau d'or rayonnant, dessiné en traits fins, entre les Deux Arbres, l'un en fleurs, l'autre chargé de flammes" width="100%">
  </picture>
</p>

<h3 align="center">Une vidéo plus nette dans n'importe quelle fenêtre, en direct.</h3>

<p align="center">Une application libre et gratuite qui affine et agrandit la vidéo en cours de lecture sur votre écran.</p>

<p align="center">
  <b>Linux</b> : DLSS 5 et RTX Video sur une NVIDIA RTX, FSR 1 et Anime4K sur toute carte graphique.<br>
  <b>macOS</b> : FSR 1 et Anime4K seulement. Ni DLSS 5, ni RTX Video.
</p>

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

> [!IMPORTANT]
> **C'est de l'IA.** DLSS 5 est un réseau de neurones qui redessine la lumière, la peau et les textures. Une partie du détail est inventée, elle ne vient pas du film : ce n'est pas une restauration, et cela peut changer un visage ou l'intention du réalisateur. Pour ces images, l'effet est volontairement poussé à fond (proche du préréglage **Old CGI**), pour bien montrer ce qu'il change : certaines perdent de la lumière. Tout se règle dans l'appli, et le préréglage par défaut, **Natural**, est plus léger. Tout se passe en direct sur votre machine, et la vidéo d'origine n'est jamais modifiée.

## Ce qu'il fait

- **N'importe quelle fenêtre.** YouTube ou Twitch dans votre navigateur, un lecteur vidéo : le résultat s'affiche juste au-dessus, et les clics et les touches passent au travers.
- **FSR 1 et netteté**, sur toute carte graphique Vulkan et sous macOS. Rien d'autre à installer.
- **RTX Video** (Linux seulement), l'agrandisseur de NVIDIA pour la vidéo compressée, sur une carte RTX. C'est le choix par défaut une fois installé par [une commande](docs/rtx-video.fr.md) ; sans lui, FSR 1 le remplace.
- **DLSS 5** (Linux seulement), facultatif, sur une NVIDIA RTX 40 ou plus récente, avec [un fichier que vous fournissez](#le-modèle-dlss-5).
- **Anime4K**, facultatif, un agrandisseur pour les dessins animés qui sait aussi raffermir les traits flous, sur toute carte graphique.
- **La vraie hauteur de la vidéo**, trouvée toute seule : elle suit la qualité choisie dans le lecteur.
- **Votre ordre.** Glissez les étapes pour lancer DLSS 5 avant ou après l'agrandissement, et choisissez la taille du résultat.
- **Dégradés en bandes, grain et couleurs**, jusqu'aux courbes, au mélangeur de couleurs, aux roues chromatiques et aux rendus `.cube`, et une vue partagée pour comparer avec l'original.

Il est fait pour la vidéo, pas pour les jeux. Pour les jeux sous Windows, voyez [DLSS 5 Manager](https://github.com/NODIX-TECH/DLSS-5-MANAGER), un projet distinct : les deux se complètent.

## Installer

Sous Linux x86_64 (glibc 2.35 ou plus récente) et macOS 14 ou plus récent :

```sh
curl -fsSL https://raw.githubusercontent.com/axelhamil/silmaril/main/install.sh | sh
```

Le script installe la dernière release pour l'utilisateur courant, sans sudo, et vérifie son SHA-256. La même ligne terminée par `| sh -s -- --uninstall` la retire et garde vos réglages et vos modèles.

| Autre moyen | Commande |
| --- | --- |
| Arch Linux | `git clone https://github.com/axelhamil/silmaril && cd silmaril/packaging/aur/silmaril-bin && makepkg -si` |
| Homebrew | `brew tap axelhamil/silmaril https://github.com/axelhamil/silmaril && brew install axelhamil/silmaril/silmaril` |
| Nix (Linux x86_64, Apple silicon) | `nix profile install github:axelhamil/silmaril` |

La [dernière release](https://github.com/axelhamil/silmaril/releases/latest) propose aussi les archives, `silmaril-linux-x86_64.tar.gz` et `silmaril-macos-universal.tar.gz`, avec leurs `SHA256SUMS`. L'application macOS n'est pas notarisée.

Depuis les sources, avec Rust 1.95 ou plus récent, un compilateur C++ et les [paquets système](docs/development.md#build) :

```sh
cargo install --locked --git https://github.com/axelhamil/silmaril silmaril
```

Silmaril est encore en 0.x : les options et les commandes peuvent changer d'une release à l'autre. Les versions macOS n'ont pas encore été essayées sur un vrai Mac.

## Démarrage rapide

Lancez une vidéo, puis `silmaril`, choisissez un préréglage et cliquez sur **Start**.

<p align="center">
  <img src="assets/panel.webp" alt="Le panneau de contrôle, en anglais : à gauche, la fenêtre, l'état et les préréglages ; à droite, les 9 étapes de l'image, dont 7 avec une poignée pour les déplacer" width="100%">
</p>

Ou depuis un terminal, avec une partie du titre de la fenêtre ou du nom de l'application :

```sh
silmaril doctor                    # ce qui marche sur cette machine
silmaril start --window youtube    # tourne jusqu'à stop, ou jusqu'à la fermeture de la fenêtre
silmaril compare                   # l'original à gauche, le résultat à droite
silmaril stop
```

Le [guide d'utilisation](docs/usage.fr.md) donne toutes les commandes, les [raccourcis](docs/usage.fr.md#raccourcis) et chaque [réglage](docs/usage.fr.md#réglages) avec ses bornes.

## Avant et après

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

C'est une affaire de goût, et tout se règle dans l'appli. DLSS 5 retravaille aussi la lumière : baissez **Relighting** pour rester proche de l'étalonnage d'origine, ou **Intensity** pour un effet plus léger. Le gain est plus faible sur les plans sombres ou flous.

<sub>Du 1080p de YouTube vers la 4K, avec des réglages poussés et non ceux par défaut : réseau **Full**, Intensity 100 %, Work scale 67 %, Sharpness 100 %, agrandi par FSR 1. Le préréglage **Old CGI** s'en approche le plus : il utilise RTX Video une fois installé, et stabilise le détail. La barre balaie une seule image fixe : l'original est à sa gauche, Silmaril à sa droite. Images recadrées, titres et ayants droit dans les [crédits](#crédits).</sub>

## Le modèle DLSS 5

Sous Linux seulement, sur une NVIDIA RTX 40 ou plus récente. Il n'y a pas de DLSS 5 sous macOS.

Le réseau garde la taille de l'image : il retravaille la lumière et le détail, et la méthode choisie l'agrandit. Il a été entraîné pour les jeux, donc sur une vidéo il peut modifier les visages et les couleurs ; l'intensité et la conservation des couleurs servent à le retenir.

Silmaril fait tourner le réseau avec un moteur Vulkan open source, [OpenDLSS-NR](https://github.com/maanHimself/OpenDLSS-NR), sans Wine ni Proton. Ce que le réseau a appris, ses poids, appartient à NVIDIA et n'existe que dans un fichier Windows : vous fournissez ce fichier une fois, et Silmaril en extrait les poids.

Ce fichier est `nvngx_dlssnr.dll`, version 310.9.16. NVIDIA le publie dans [RTX Remix 1.6.1](https://github.com/NVIDIAGameWorks/rtx-remix/releases/tag/remix-1.6.1) : téléchargez `rtx-remix-for-x64-games-release-remix-1.6.1.zip` (531 Mo) et sortez-en la DLL. Son utilisation dépend des conditions de NVIDIA.

```sh
silmaril model import chemin/vers/nvngx_dlssnr.dll
```

La DLL n'est jamais exécutée. **Silmaril ne fournit aucun fichier NVIDIA.** C'est un projet non officiel, ni affilié à NVIDIA ni approuvé par NVIDIA. La suite est dans [le guide du modèle](docs/model.fr.md).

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

Toutes tiennent 60 images par seconde, sur la même carte. Mesuré dans un Hyprland imbriqué, avec un écran 4K virtuel.

## Compatibilité

| | FSR 1, Anime4K, netteté, couleurs | RTX Video | DLSS 5 |
| --- | --- | --- | --- |
| Linux x86_64, Hyprland | oui, développé sur la 0.57.2 | NVIDIA RTX | NVIDIA RTX 40 ou plus récente |
| Linux x86_64, [autres bureaux](docs/desktops.fr.md) | surcouche sur KDE, Sway, COSMIC et X11, en plein écran ou dans une fenêtre à part ailleurs. Essayé en session de test seulement | NVIDIA RTX | NVIDIA RTX 40 ou plus récente |
| macOS 14 ou plus récent | compile en CI, jamais essayé sur un vrai Mac | non | non |
| Windows | [prévu](#la-suite) | prévu | prévu |

La seule carte NVIDIA essayée est une RTX 5070 Ti. Firefox n'a pas été testé.

## La suite

- **0.1.0**
  - Plus de réglages, avec des bornes plus larges, et des préréglages par usage : YouTube, Twitch, films, sport, animation.
- **0.2**
  - La génération d'images, pour un mouvement plus fluide.
  - Des paquets prêts à l'emploi dans chaque release, à installer en les ouvrant, avec un guide pas à pas pour chaque système.
  - Les mises à jour depuis l'appli, sans terminal.
- **0.2 ou 0.3**
  - Windows.
- **À l'étude**
  - Les fichiers : améliorer une vidéo ou une image et enregistrer le résultat.
  - Des plugins : OBS pour les streams et les webcams, OpenFX pour les logiciels de montage comme DaVinci Resolve.
  - Le cloud gaming et le jeu à distance, qui arrivent sous forme de vidéo compressée : il faut d'abord mesurer le délai.

## Comment ça marche

```mermaid
flowchart LR
  window["Fenêtre vidéo"] -->|capture| source["Retour à la vraie<br>taille de la vidéo"]
  source --> neural["DLSS 5<br>(facultatif)"]
  neural --> upscale["Agrandissement : RTX Video,<br>FSR 1 ou Anime4K"]
  upscale --> finish["Netteté<br>et couleurs"]
  finish --> overlay["Surcouche au-dessus<br>de la fenêtre"]
```

C'est l'ordre par défaut, et vous pouvez le changer. Votre vidéo ne quitte jamais votre ordinateur. De lui-même, le panneau demande seulement à GitHub le numéro de la dernière version, une fois par jour au plus, et `silmaril set check-updates off` [le coupe](docs/usage.fr.md#nouvelles-versions). La page d'[architecture](docs/architecture.md) (en anglais) donne les détails.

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
- [Anime4K](https://github.com/bloc97/Anime4K) de bloc97, sous licence MIT.
- Le FXAA de [three.js](https://github.com/mrdoob/three.js), par Jasper Flick et Dave Hoskins, sous licence MIT.
- Couleurs d'après [OpenColorIO](https://github.com/AcademySoftwareFoundation/OpenColorIO), sous BSD-3-Clause, et [SweetFX](https://github.com/CeeJayDK/SweetFX) de CeeJay.dk, sous MIT.
- L'anti-bandes de [ReShade](https://github.com/crosire/reshade-shaders), de Niklas Haas et JPulowski, et le bruit de [webgl-noise](https://github.com/stegu/webgl-noise), sous MIT.
- *Le Seigneur des anneaux : La Communauté de l'anneau* et *Les Deux Tours*, © New Line Productions.
- *Blade Runner 2049*, © 2017 Alcon Entertainment, LLC.
- *Star Wars : La Menace fantôme*, © Lucasfilm Ltd.
- *Rocky*, © 1976 Metro-Goldwyn-Mayer Studios Inc.
- *2001 : L'Odyssée de l'espace*, © 1968 Turner Entertainment Co.

Les images avant et après sont des plans recadrés de ces films. Elles ne sont pas couvertes par la licence MIT, les films ne sont pas affiliés à ce projet, et une image est retirée à la demande de son ayant droit.

La liste complète est dans [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Licence

[MIT](LICENSE). DLSS et RTX sont des marques de NVIDIA Corporation.

<sub>Pourquoi ce nom : les Silmarils sont les 3 joyaux où Fëanor enferma la lumière des Deux Arbres. Celui-ci essaie de rendre un peu de lumière à vos vidéos. Ses frères sont [Fëanor](https://github.com/axelhamil/feanor) et [Lambë](https://github.com/axelhamil/lambe).</sub>

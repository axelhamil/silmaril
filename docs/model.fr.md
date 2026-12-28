# Le modèle DLSS 5

[English](model.md)

La passe neuronale est facultative. Sans modèle, toutes les autres étapes marchent.

## Ce qu'il fait, et ne fait pas

Le réseau garde la taille de l'image. Il retravaille la lumière et le détail, puis la méthode choisie l'agrandit.

Il a été entraîné pour les jeux, pas pour la vidéo. Sur un film, il peut ajouter une texture qui n'a jamais été filmée, et modifier les visages et les couleurs. Deux réglages servent à cela :

- **Intensité** (`neural.intensity`, 0,7 par défaut) dose le mélange entre l'original et l'image du réseau.
- **Conservation des couleurs** (`neural.keep-colors`, 1 par défaut) garde la teinte et la saturation de la source : seuls la lumière et le détail changent.

![Gandalf, l'original à gauche, après Silmaril à droite : cheveux et barbe plus fins, ombres du visage plus profondes](../assets/before-after-gandalf.webp)

<sub>À gauche : du 1080p de YouTube, agrandi. À droite : Silmaril vers la 4K, agrandi par FSR 1, avec DLSS 5 à son intensité par défaut. *Le Seigneur des anneaux : La Communauté de l'anneau*, © New Line Productions, recadré.</sub>

## Ce qu'il vous faut

- Linux. Le moteur n'est pas compilé sous macOS.
- Une carte NVIDIA RTX 40 ou plus récente, avec un pilote qui propose Vulkan 1.3 et `VK_KHR_cooperative_matrix`, `VK_NV_cooperative_matrix2`, `VK_EXT_shader_float8`, `VK_NV_cuda_kernel_launch` et `VK_NV_shader_sm_builtins`, plus la capacité de calcul CUDA 8.9. Seule une RTX 5070 Ti avec le pilote 620.85.02 a été essayée.
- `nvngx_dlssnr.dll`, version 310.9.16, de NVIDIA : voir plus bas.

`VK_NV_optical_flow` sert aussi quand le pilote le propose : sans lui, le réseau tourne mais son détail peut scintiller. S'il manque autre chose, `silmaril doctor` et le panneau disent quoi, et les autres étapes tournent sans le réseau.

## La récupérer et l'importer

NVIDIA publie le fichier dans [RTX Remix 1.6.1](https://github.com/NVIDIAGameWorks/rtx-remix/releases/tag/remix-1.6.1). Téléchargez `rtx-remix-for-x64-games-release-remix-1.6.1.zip` (531 Mo), puis :

```sh
unzip rtx-remix-for-x64-games-release-remix-1.6.1.zip nvngx_dlssnr.dll
sha256sum nvngx_dlssnr.dll
silmaril model import nvngx_dlssnr.dll
```

L'empreinte doit être `2bc19bc09a7b89dd44f73e2ac0108fcc586e2154bdd0830f242f4f040e28789f`.

Le bouton **Import** du panneau fait la même chose que la dernière commande. Le fichier est lu comme une donnée, pour en extraire les poids. Il n'est jamais exécuté, et rien n'est téléchargé ni envoyé.

> [!IMPORTANT]
> Silmaril ne fournit aucun fichier NVIDIA, et ce lien mène à la publication de NVIDIA. Vous devez avoir le droit d'utiliser le fichier que vous importez. Merci de ne publier ni la DLL, ni ses poids, ni des liens vers des copies dans les issues ou les pull requests.

Silmaril est un projet non officiel, ni affilié à NVIDIA ni approuvé par NVIDIA. Le réseau tourne sur [OpenDLSS-NR](https://github.com/maanHimself/OpenDLSS-NR), une implémentation indépendante sous licence MIT.

## Petit ou complet

Le fichier contient deux réseaux. `neural.network` choisit :

| Réseau | Blocs | 1280x720 | 1920x1080 | 2560x1440 | 3840x2160 |
| --- | --- | --- | --- | --- | --- |
| `small`, le petit (par défaut) | 31 | 2,5 ms | 4,5 ms | 6,9 ms | 16,8 ms |
| `full`, le complet, à l'effet plus marqué | 71 | 4,1 ms | 7,7 ms | 11,8 ms | 27,9 ms |

<sub>Temps GPU du réseau seul, 1 passe, médiane, RTX 5070 Ti, avec `neural.size-limit` sur `source`. La capture, l'agrandissement et l'affichage s'y ajoutent.</sub>

Une image dure 16,7 ms à 60 images par seconde et 41,7 ms à 24. Le réseau travaille à la taille de la vidéo, pas de l'écran : une vidéo 1080p sur un écran 4K coûte le prix du 1080p. Au-delà de 1080 lignes, il travaille à 1080 et sa correction s'applique à l'image entière : une vidéo 4K coûte à peu près autant. Pour aller plus vite, baissez `neural.work-scale` ; chaque passe de plus (`neural.passes`) coûte autant que la première.

# Le modèle DLSS 5

[English](model.md)

La passe neuronale est facultative. Sans modèle, Silmaril agrandit avec FSR 1, accentue la netteté et règle les couleurs ; rien d'autre ne change.

## Ce qu'il fait, et ne fait pas

Le réseau garde la taille de l'image. Il retravaille la lumière et le détail, puis FSR 1 agrandit.

Il a été entraîné pour les jeux, pas pour la vidéo. Sur un film, il peut ajouter une texture qui n'a jamais été filmée, et modifier les visages et les couleurs. Deux réglages servent à cela :

- **Intensité** (`neural.intensity`, 0,7 par défaut) dose le mélange entre l'original et l'image du réseau.
- **Conservation des couleurs** (`neural.keep-colors`, 1 par défaut) garde la teinte et la saturation de la source : seuls la lumière et le détail changent.

![Une scène de rue, l'original à gauche, après le réseau à droite : la pierre, la veste et la rambarde ont plus de contraste et de texture](../assets/before-after-street.webp)

<sub>À gauche : l'original. À droite : le réseau seul, petit, à pleine intensité, avec ses propres couleurs ; ni agrandissement ni accentuation. *Tears of Steel*, (CC) Blender Foundation, [mango.blender.org](https://mango.blender.org), [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/), recadré.</sub>

## Ce qu'il vous faut

- Linux. Le moteur n'est pas compilé sous macOS.
- Une carte NVIDIA RTX 40 ou plus récente, avec un pilote qui propose Vulkan 1.3 et `VK_KHR_cooperative_matrix`, `VK_NV_cooperative_matrix2`, `VK_EXT_shader_float8`, `VK_NV_cuda_kernel_launch` et `VK_NV_shader_sm_builtins`. Seule une RTX 5070 Ti avec le pilote 620.85.02 a été essayée.
- Votre propre exemplaire de `nvngx_dlssnr.dll`, version 310.9.16.

S'il manque quelque chose, Silmaril dit quoi et continue avec FSR 1.

## L'importer

```sh
silmaril model import chemin/vers/nvngx_dlssnr.dll
```

Le fichier est lu comme une donnée, pour en extraire les poids. Il n'est jamais exécuté, et rien n'est téléchargé ni envoyé.

> [!IMPORTANT]
> Silmaril ne fournit aucun fichier NVIDIA et ne dit pas où en trouver. Vous devez avoir le droit d'utiliser le fichier que vous importez. Merci de ne publier ni la DLL, ni ses poids, ni des liens vers eux dans les issues ou les pull requests.

Silmaril est un projet non officiel, ni affilié à NVIDIA ni approuvé par NVIDIA. Le réseau tourne sur [OpenDLSS-NR](https://github.com/maanHimself/OpenDLSS-NR), une implémentation indépendante sous licence MIT.

## Petit ou complet

Le fichier contient deux réseaux. `neural.network` choisit :

| Réseau | Blocs | 1280x720 | 1920x800 | 2560x1440 | 3840x2160 |
| --- | --- | --- | --- | --- | --- |
| `small`, le petit (par défaut) | 31 | 2,2 ms | 3,6 ms | 6,9 ms | 15,8 ms |
| `full`, le complet, à l'effet plus marqué | 71 | 3,9 ms | 6,0 ms | 12,0 ms | 26,7 ms |

<sub>Temps GPU du réseau seul, 1 passe, médiane, RTX 5070 Ti. La capture, l'agrandissement et l'affichage s'y ajoutent.</sub>

Une image dure 16,7 ms à 60 images par seconde et 41,7 ms à 24. Le réseau travaille à la taille de la vidéo, pas de l'écran : une vidéo 1080p sur un écran 4K coûte le prix du 1080p. Pour aller plus vite, baissez `neural.work-scale` ; chaque passe de plus (`neural.passes`) coûte autant que la première.

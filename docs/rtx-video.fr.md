# RTX Video

[English](rtx-video.md)

RTX Video Super Resolution est l'agrandisseur de NVIDIA pour la vidéo. Il agrandit l'image avec un réseau de neurones entraîné sur de la vidéo compressée, et retire en même temps les défauts de compression. C'est l'agrandisseur par défaut, et celui de tous les préréglages, une fois son paquet installé. Sans lui, FSR 1 le remplace.

## Ce qu'il vous faut

- Linux sur un PC 64 bits. Le paquet de NVIDIA ne sert pas sous macOS.
- Une carte NVIDIA RTX et un pilote récent. Seule une RTX 5070 Ti avec le pilote 620.85.02 a été essayée.
- Le paquet `nvidia-vfx` de NVIDIA, version 0.2.0.0 : 443 Mo à télécharger, 608 Mo sur le disque.

## L'installer

```sh
silmaril rtx-video install
```

La commande montre d'où vient le paquet et les liens vers la licence de NVIDIA, puis attend que vous tapiez `yes`. Alors seulement, elle télécharge le paquet depuis `pypi.nvidia.com`, le compare à une somme de contrôle écrite dans Silmaril et le déballe dans `~/.local/share/silmaril/rtx-video/`. Un téléchargement coupé ou modifié ne laisse rien derrière lui. Dans un script, `--accept-license` répond à votre place : lisez d'abord la licence.

`silmaril rtx-video status` dit s'il est installé, `silmaril rtx-video remove` le supprime. Une surcouche en marche suit les deux. Il n'y a rien à activer : `upscaler` vaut `rtx-video` par défaut.

Le panneau fait la même chose : ouvrez **Upscale** dans les réglages fins, cliquez sur **Install RTX Video**, ouvrez **Read the licence** et **Read its product terms**, puis **I agree, download** ou **Do not install**.

> [!IMPORTANT]
> Le paquet est un logiciel de NVIDIA, sous [la licence de NVIDIA](https://www.nvidia.com/en-us/agreements/enterprise-software/nvidia-software-license-agreement/) et [ses conditions pour les produits d'IA](https://www.nvidia.com/en-us/agreements/enterprise-software/product-specific-terms-for-ai-products/), pas sous la licence MIT. Vous le téléchargez vous-même, chez NVIDIA. Silmaril n'en fournit aucun fichier, et n'est ni affilié à NVIDIA ni approuvé par NVIDIA. Cette licence interdit de transmettre le paquet et d'en publier des mesures sans l'accord de NVIDIA : merci de ne mettre ni l'un ni l'autre dans une issue ou une pull request. C'est pourquoi aucun chiffre n'est donné ici.

## Qualité

`rtx-video-quality` choisit le réseau :

| Valeur | Pour |
| --- | --- |
| `auto` (par défaut) | `high`, ou `medium` quand une vidéo de plus de 1440 lignes a déjà la taille de la sortie |
| `low` | le plus léger, pour beaucoup d'images par seconde ou à côté de DLSS 5 sur une carte plus lente |
| `medium` | un peu plus propre que `low` |
| `high` | le meilleur équilibre sur une vidéo compressée |
| `ultra` | le plus grand réseau : un peu plus de détail fin, pour beaucoup plus de travail |

Activez `show-stats` pour voir ce qu'il coûte sur votre carte.

- Quand la vidéo a déjà la taille de la sortie, RTX Video tourne quand même, pour retirer les défauts. En 4K, c'est là que `auto` prend `medium`, plus léger. Un niveau que vous choisissez est toujours gardé. FSR 1 n'a rien à y faire.
- `detail.denoise` fait un travail proche avant l'agrandissement. Laissez-le à 0 avec RTX Video, sauf pour une source très bruitée.
- Avec DLSS 5, le réseau travaille d'abord, sur la vidéo, et RTX Video agrandit son résultat, sauf si vous [changez l'ordre des étapes](usage.fr.md#panneau-de-contrôle).

## Quand il ne peut pas tourner

FSR 1 le remplace, et le panneau dit pourquoi, dans la carte d'état et dans l'étape **Upscale** : `FSR 1 stands in for RTX Video: ...`. C'est le cas sans le paquet, avec un paquet abîmé, sur une carte ou un pilote qui ne le prend pas en charge, et pendant le court moment où il se charge.

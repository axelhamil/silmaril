# Dépannage

[English](troubleshooting.md)

Lancez d'abord `silmaril doctor` : il dit ce qui marche sur cette machine et ce qui manque. Quand la surcouche lancée depuis le panneau échoue, son journal dit pourquoi : `~/.local/state/silmaril/overlay.log` sous Linux, `~/Library/Application Support/silmaril/overlay.log` sous macOS.

| Ce que vous voyez | Pourquoi, et que faire |
| --- | --- |
| La fenêtre est capturée en noir | La vidéo est protégée par DRM (Netflix et autres). Silmaril ne contourne pas cette protection. |
| L'image est molle | `source-height` n'est pas la hauteur de la vidéo. Le panneau affiche celle que `auto` a trouvée. Si le lecteur indique une autre qualité, ou si rien n'est trouvé (une vidéo 4K décodée par la carte graphique, par exemple), mettez ce nombre : 2160 pour une vidéo 4K, sinon elle est ramenée à 1080. |
| Des halos autour des bords | Trop de netteté : baissez `detail.sharpness`. Les halos déjà présents dans la vidéo ressortent aussi davantage. |
| Les visages ou les couleurs sont faux | Baissez `neural.intensity`, et gardez `neural.keep-colors` à 1. Le réseau a été entraîné pour les jeux. |
| Le détail scintille | Montez `neural.stability`, ou baissez `neural.intensity`. |
| L'image saccade | Activez `show-stats`. Si le temps GPU dépasse la durée d'une image (16,7 ms à 60 images par seconde), prenez le petit réseau, 1 passe, un `neural.work-scale` plus bas, ou le préréglage Performance. |
| Les boutons et le texte sont étranges | Toute la fenêtre est traitée. Mettez la vidéo en plein écran. |

## La passe DLSS 5 ne tourne pas

FSR 1 continue sans elle. La raison est l'une de celles-ci :

- **Pas de modèle.** Importez le vôtre : `silmaril model import chemin/vers/nvngx_dlssnr.dll`.
- **L'import échoue.** Seule la version 310.9.16 de `nvngx_dlssnr.dll` est prise en charge. Les autres fichiers `nvngx_*.dll` contiennent d'autres réseaux.
- **Il manque une extension ou une fonction au pilote.** Il faut une NVIDIA RTX 40 ou plus récente et un pilote récent. La [liste est dans le guide du modèle](model.fr.md#ce-quil-vous-faut).
- **macOS.** Le moteur n'existe que sous Linux.

## RTX Video ne tourne pas

FSR 1 le remplace, et le panneau donne la raison. `silmaril rtx-video status` dit si le paquet est là : sinon, lancez `silmaril rtx-video install`. Il faut ensuite une carte NVIDIA RTX, sa bibliothèque CUDA (`libcuda.so.1`, fournie avec le pilote) et un pilote récent. La suite est dans [le guide RTX Video](rtx-video.fr.md).

## macOS

Capturer une fenêtre demande l'autorisation **Enregistrement de l'écran**. Activez-la dans les réglages du système, puis relancez Silmaril. Lancé depuis un terminal, c'est le terminal qui porte l'autorisation.

## Toujours bloqué

[Ouvrez une issue](https://github.com/axelhamil/silmaril/issues) avec votre système, votre compositeur, la version du pilote, la sortie de `silmaril doctor` et le journal. Ne joignez jamais la DLL ni ce qui en est extrait.

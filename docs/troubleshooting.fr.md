# Dépannage

[English](troubleshooting.md)

Lancez d'abord `silmaril doctor` : il dit ce qui marche sur cette machine et ce qui manque. Quand la surcouche lancée depuis le panneau échoue, son journal dit pourquoi : `~/.local/state/silmaril/overlay.log` sous Linux, `~/Library/Application Support/silmaril/overlay.log` sous macOS.

| Ce que vous voyez | Pourquoi, et que faire |
| --- | --- |
| La fenêtre est capturée en noir | La vidéo est peut-être protégée par DRM (Netflix et autres). Silmaril ne contourne pas cette protection. |
| L'image est molle | `source-height` n'est pas la hauteur de la vidéo. Le panneau affiche celle que `auto` a trouvée. Si le lecteur indique une autre qualité, ou si rien n'est trouvé (une vidéo 4K décodée par la carte graphique, par exemple), mettez ce nombre : 2160 pour une vidéo 4K, sinon elle est ramenée à 1080. |
| Des halos autour des bords | Trop de netteté : baissez `detail.sharpness`. Les halos déjà présents dans la vidéo ressortent aussi davantage. |
| Les visages ou les couleurs sont faux | Baissez `neural.intensity`, et gardez `neural.keep-colors` à 1. Le réseau a été entraîné pour les jeux. |
| Le détail scintille | Mettez `neural.stability-method` sur `average` et montez `neural.stability`, ou baissez `neural.intensity`. |
| L'image saccade, ou `Too slow for 60 fps. Try the Performance preset.` | Le temps GPU dépasse la durée d'une image (16,7 ms à 60 images par seconde). Activez `show-stats` pour le lire. Prenez le préréglage Performance, le petit réseau, 1 passe, un `neural.work-scale` plus bas, `fsr` comme `upscaler`, un `output-size` plus petit ou un `frame-limit`. |
| Les boutons et le texte sont étranges | Toute la fenêtre est traitée. Mettez la vidéo en plein écran. |
| `no window has an application or a title that contains "..."` | `silmaril windows` liste ce qui peut être amélioré ; donnez à `--window` une partie de l'un d'eux. |
| `no window has the focus` | Nommez la fenêtre : `silmaril start --window <texte>`. |
| `settings.toml is not valid, it is kept as ...` | La fin du message dit ce qui ne va pas : corrigez-le dans le fichier. Ou changez un réglage dans le panneau : il écrit un nouveau fichier et [garde le vôtre à côté](usage.fr.md#fichiers). |

## La passe DLSS 5 ne tourne pas

Les autres étapes continuent sans elle. `silmaril doctor` et le panneau donnent la raison :

- **Pas de modèle.** `Needs a file from NVIDIA. Optional.` Importez le vôtre : `silmaril model import chemin/vers/nvngx_dlssnr.dll`.
- **L'import échoue.** `it holds no DLSS 5 network, so it is not nvngx_dlssnr.dll` : vous avez pris un autre fichier, les autres `nvngx_*.dll` contiennent d'autres réseaux. Seule la version 310.9.16 a été essayée.
- **`the GPU driver lacks ...`** ou **`the GPU lacks the Vulkan feature ...`** : il faut une NVIDIA RTX 40 ou plus récente et un pilote récent. La [liste est dans le guide du modèle](model.fr.md#ce-quil-vous-faut).
- **`Stopped: ...`** Le panneau propose **Try again**. S'il s'arrête encore, baissez `neural.work-scale`.
- **`the neural engine only runs on Linux`** : il n'y a pas de moteur sous macOS.

## RTX Video ne tourne pas

FSR 1 le remplace, et le panneau donne la raison. `silmaril rtx-video status` dit si le paquet est là : sinon, lancez `silmaril rtx-video install`. Si la raison dit `the package is damaged`, lancez `silmaril rtx-video remove`, puis `install`. Sinon, il faut une carte NVIDIA RTX, sa bibliothèque CUDA (`libcuda.so.1`, fournie avec le pilote) et un pilote récent. La suite est dans [le guide RTX Video](rtx-video.fr.md).

## macOS

`macOS does not let Silmaril see the screen` : ouvrez **Réglages Système > Confidentialité et sécurité > Enregistrement de l'écran** (le message anglais dit **Screen & System Audio Recording**), activez Silmaril, ou le terminal qui l'a lancé, puis relancez-le. Rien de cela n'a encore été essayé sur un vrai Mac.

## Toujours bloqué

[Ouvrez une issue](https://github.com/axelhamil/silmaril/issues) avec votre système, votre compositeur, la version du pilote, la sortie de `silmaril doctor` et le journal. Ne joignez jamais la DLL ni ce qui en est extrait.

# Bureaux Linux

[English](desktops.md)

Ce que Silmaril peut faire dépend de ce que le bureau permet à une application. Il regarde ce qui est offert, pas le nom du bureau, et prend la meilleure voie. `silmaril doctor` dit laquelle, à la ligne `Desktop`.

| Bureau | Voie | Essayé sur |
| --- | --- | --- |
| Hyprland | surcouche qui suit la fenêtre | 0.57.2, utilisé tous les jours |
| Sway | surcouche qui suit la fenêtre | 1.12, sans écran |
| COSMIC | surcouche qui suit la fenêtre | cosmic-comp 1.12, imbriqué |
| GNOME | fenêtre à part | 51.2, sans écran |
| Autres, avec un portail ScreenCast qui enregistre les fenêtres | fenêtre à part | non testé |

## Surcouche

L'effet se pose sur la vidéo. Les clics et les touches la traversent jusqu'à la fenêtre : le lecteur s'utilise comme d'habitude. Elle se cache tant qu'une autre fenêtre couvre la vidéo.

Sway et COSMIC donnent les images à l'échelle 1 : sur un écran réglé à 150 %, elles sont moins nettes que la fenêtre elle-même. COSMIC ne dit pas quelle fenêtre est devant : c'est la dernière à avoir pris le focus qui est supposée l'être.

## Fenêtre à part

Certains bureaux ne laissent aucune application dessiner sur la fenêtre d'une autre, ou ne disent pas où elle est. Dans ce cas :

1. À chaque démarrage, le bureau demande quelle fenêtre partager. Choisissez celle de la vidéo. Sous GNOME, la question peut s'ouvrir derrière les autres fenêtres.
2. Le résultat s'affiche dans une fenêtre à lui. Elle se déplace en la tirant de n'importe où, se redimensionne par ses bords, et la fermer arrête tout. `F`, `F11` ou un double clic la met en plein écran, `Échap` en sort.
3. L'original continue dessous. C'est là qu'on met en pause ou qu'on avance : les clics ne traversent pas la fenêtre du résultat.

Ne réduisez pas l'original : la plupart des bureaux cessent de dessiner une fenêtre réduite.

Il faut PipeWire avec un gestionnaire de session (WirePlumber), `xdg-desktop-portal` et son module pour le bureau (`xdg-desktop-portal-gnome`, `-kde`...). Les couleurs sont en 8 bits, et le curseur n'est pas dans l'image. `SILMARIL_FORCE_PORTAL=1 silmaril start` prend cette voie sur n'importe quel bureau, si la surcouche pose problème.

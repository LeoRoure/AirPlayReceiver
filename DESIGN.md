---
name: AirPlay Receiver
description: Un instrument de studio, une scène sur un plan mat et un seul interrupteur mécanique
colors:
  bg-dark: "#111214"
  bg-light: "#d9dbde"
  line-dark: "#23252a"
  line-light: "#bfc2c7"
  edge-dark: "#666a72"
  edge-light: "#75797f"
  ink-dark: "#eceae6"
  ink-light: "#111214"
  ink-2-dark: "#a3a29e"
  ink-2-light: "#43464b"
  ink-3-dark: "#85868a"
  ink-3-light: "#565a60"
  wait-dark: "#e0a24a"
  wait-light: "#7a4a00"
  fault-dark: "#f08a7e"
  fault-light: "#a3231b"
typography:
  title: { fontFamily: Inter, fontSize: 38px, fontWeight: 560, letterSpacing: -0.04em }
  view: { fontFamily: Inter, fontSize: 28px, fontWeight: 560, letterSpacing: -0.035em }
  body: { fontFamily: Inter, fontSize: 14px, fontWeight: 400 }
  code: { fontFamily: Geist Mono, fontSize: 52px, fontWeight: 400 }
  data: { fontFamily: Geist Mono, fontSize: 12px, fontWeight: 400 }
rounded: { s: 2px, m: 3px, l: 4px }
---

# Design System: AirPlay Receiver

## Overview
**Creative North Star : « l'instrument de studio »**

Console audio, écran OLED de synthétiseur : fond anthracite mat, données brutes, un geste mécanique. Brief de l'utilisateur. **Refusés par l'utilisateur** : mise en page centrée générique, gros bouton pleine largeur, badge d'état, cartes arrondies à bordure grise, icônes flottantes, engrenage, menu burger, sous-titre « Prenez votre iPhone », néon, verre flou, dégradé, 3D lisse ou plastique.

Référence visuelle : `ui/`, captures `design/apercus/application-*.png`. `design/kit.html` et les autres captures montrent une version ancienne.

## Colors
Un fond, un filet, trois encres. La couleur n'existe que dans la LED (ambre, vert doux) et dans un avertissement ou une erreur. Deux finitions : anthracite (par défaut) et aluminium clair.

## Typography
Inter serrée pour les titres, Geist Mono pour tout ce qui est donnée, commande ou consigne. Livrées dans `ui/fonts` avec leurs licences OFL.

## Layout
Fenêtre de 960 × 660, minimum 720 × 520. Télémétrie en haut sous un filet de 1 px, scène sur 70 % de la hauteur, puis l'état à gauche et l'interrupteur à droite. Coins du bas : `PARAMÈTRES` et la version. Le vide à gauche de la scène est voulu.

## Shapes
2 à 4 px, jamais plus. Pas de carte : des lignes séparées par un filet.

## Scène et interrupteur
Tout vient de `design/blender` : `scene.py`, `interrupteur.py`, et leurs outils communs `studio.py`. Les `.blend`, créés à côté et non versionnés, sont les mêmes studios à ouvrir dans Blender ; relancer un script les écrase.

```powershell
& "C:\Program Files\Blender Foundation\Blender 5.2\blender.exe" -b --factory-startup --python design\blender\scene.py
```

- **Scène** : sombre en veille (studio à 68 %), écrans allumés et studio remonté quand la recopie est en cours. Fondu de 0,9 s.
- **Envol** : à la connexion, l'iPhone quitte sa cale, se tourne face à nous et grandit jusqu'à devenir la fenêtre vidéo ; à la fin il revient. 28 poses rendues par `scene.py -- envol`, jouées par `ui/envol.js` dans un calque transparent (1,05 s à l'aller, 0,62 s au retour). `envol.rs` garde la fenêtre d'UxPlay hors de l'écran jusqu'à l'atterrissage, puis la place sous l'iPhone. Si les appareils bougent dans Blender, reporter les trois repères « depart » dans `phoneRect()`.
- **Interrupteur** : 16 images d'une vraie course, ombres comprises. Le CSS anime un cran entier (`--cran`), donc le geste s'interrompt et repart d'où il est.
- **LED** : éteinte à l'arrêt et en erreur, ambre fixe en attente, vert doux connecté.

## Components
- **Télémétrie** : `1440P · 60 FPS · LATENCE -- MS · HÔTE: MON PC`, rien d'autre. La latence reste à `--` tant qu'aucune mesure n'existe.
- **Mot** (`.word`) : seule forme d'action secondaire, en capitales mono, souligné au survol.
- **Version** : le vrai numéro ; il propose la mise à jour quand il y en a une.
- **Code** : quatre chiffres mono à la place du titre.
- **Mouvement** : l'interrupteur, la LED, la scène, l'envol. Rien ne boucle. Tout est coupé avec `prefers-reduced-motion`.

## Do's and Don'ts
- **Do** garder une seule commande physique à l'écran.
- **Do** donner la consigne en une ligne mono, seulement quand elle sert (attente, code, erreur).
- **Don't** ajouter d'icône, de carte, de badge ou d'ombre portée en CSS.
- **Don't** afficher une valeur que l'app ne connaît pas.

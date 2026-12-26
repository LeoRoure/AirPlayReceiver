---
name: AirPlay Receiver
description: Calme et précis, un dessin qui dit où en est la liaison entre l’iPhone et le PC
colors:
  bg-dark: "#0b0c0e"
  bg-light: "#e9eaec"
  window-dark: "#141518"
  window-light: "#f7f7f8"
  panel-dark: "#1c1e22"
  panel-light: "#ffffff"
  hair-dark: "#2b2e34"
  hair-light: "#dcdee2"
  edge-dark: "#6a707b"
  edge-light: "#868c96"
  ink-dark: "#f2f2f3"
  ink-light: "#111215"
  ink-2-dark: "#b4b7be"
  ink-2-light: "#4c5058"
  ink-3-dark: "#92969f"
  ink-3-light: "#62666f"
  wait-dark: "#e8b15a"
  wait-light: "#8a5300"
  live-dark: "#5ecf9d"
  live-light: "#0b6b47"
  fault-dark: "#ff8a80"
  fault-light: "#b3261e"
typography:
  headline:
    fontFamily: "Segoe UI Variable Display, Segoe UI, sans-serif"
    fontSize: "30px"
    fontWeight: 600
    lineHeight: 1.15
    letterSpacing: "-0.015em"
  digits:
    fontFamily: "Segoe UI Variable Display, Segoe UI, sans-serif"
    fontSize: "56px"
    fontWeight: 300
  body:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.5
  small:
    fontFamily: "Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 400
  mono:
    fontFamily: "Cascadia Mono, Consolas, monospace"
    fontSize: "12px"
    fontWeight: 400
    lineHeight: 1.7
rounded:
  s: "8px"
  m: "14px"
  l: "20px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "24px"
  xxl: "32px"
components:
  button-primary:
    backgroundColor: "{colors.ink-dark}"
    textColor: "{colors.window-dark}"
    rounded: "{rounded.m}"
    height: "52px"
  field:
    backgroundColor: "{colors.window-dark}"
    textColor: "{colors.ink-dark}"
    rounded: "{rounded.s}"
    height: "40px"
  panel:
    backgroundColor: "{colors.panel-dark}"
    rounded: "{rounded.l}"
---

# Design System: AirPlay Receiver

## Overview
**Creative North Star : « la liaison »**

L’écran d’accueil montre un iPhone, un PC et le lien entre les deux. Ce dessin, un mot d’état, un titre qui dit quoi faire et un seul bouton. Qualité demandée par l’utilisateur : premium. Rejetés : « gamer » et « généré par IA ».

Validé par l’utilisateur et appliqué dans `ui/`. Référence visuelle : `design/kit.html`, qui a ses propres styles : reporter tout changement des deux côtés.

## Colors
Neutres froids. L’action principale est en encre (noir en clair, blanc en sombre).

**La règle de l’état.** Ambre = on attend, vert = connecté, rouge = erreur. La couleur ne décore rien et n’est jamais seule : un mot l’accompagne.

## Typography
Polices de Windows uniquement, rien à télécharger. Titres à 30, texte à 14, précisions à 13 et 12, code à 4 chiffres en 56 maigre et chiffres tabulaires.

## Layout
Colonne centrée, fenêtre de 420 px au minimum, marges de 24 px. Le bouton et la qualité restent en bas. Réglages en lignes de 56 px dans un bloc.

## Elevation & Depth
Aucune ombre, sauf sous le choix actif d’un contrôle segmenté. Le volume est réservé au dessin des deux appareils.

## Shapes
8 px pour les champs, 14 px pour les boutons, 20 px pour les blocs et la fenêtre.

## Components
- **Liaison** : arrêté, fil pointillé gris ; démarrage et attente, pointillé ambre qui avance ; attente, halo autour de l’iPhone ; connecté, fil vert continu et écrans éclairés ; erreur, fil rouge coupé.
- **Boutons** : `primary` (encre), `secondary` (contour), `ghost`, `icon` 40 px.
- **Code** : quatre chiffres séparés par des filets.
- **Champs, switch, choix segmenté, messages, journal, palette** : voir la planche.
- **Mouvement** : 120 à 500 ms, `cubic-bezier(.22,1,.36,1)`, coupé avec `prefers-reduced-motion`.

## Do's and Don'ts

### Do:
- **Do** dire quoi faire dans le titre, et sur quel appareil.
- **Do** garder une seule action principale.
- **Do** vérifier les deux thèmes ; texte à 4,5 : 1, bords de champs à 3 : 1.

### Don't:
- **Don't** ajouter de dégradé décoratif, de lueur, d’emoji ou de capitales espacées.
- **Don't** utiliser ambre, vert ou rouge pour autre chose qu’un état.
- **Don't** ajouter de dépendance ni de police à télécharger.

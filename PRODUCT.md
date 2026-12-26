# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users
N’importe qui : des personnes qui trouvent le logiciel sur GitHub et ne connaissent rien à AirPlay. Elles sont devant un PC Windows, un iPhone à la main, et veulent voir son écran sur le PC.

## Product Purpose
Recevoir sur un PC Windows la recopie de l’écran d’un iPhone par AirPlay. Réussite : l’image de l’iPhone s’affiche sans que la personne ait eu à chercher quoi faire.

## Positioning
Tout est dans l’installeur (UxPlay et GStreamer compris). La vidéo s’affiche dans une fenêtre séparée ; l’application pilote le récepteur.

## Operating Context
Fenêtre de 960 × 660, minimum 720 × 520, et icône de notification. Le geste se fait en partie sur l’iPhone : Centre de contrôle, Recopie de l’écran, puis le nom du PC, et la première fois un code à 4 chiffres affiché sur le PC. Le PC et l’iPhone sont sur la même box.

## Capabilities and Constraints
- États : arrêté, démarrage, en attente, connecté, erreur.
- Démarrer et arrêter, résolution, images par seconde, nom visible, code, son, plein écran, latence, démarrage automatique, réglages avancés, journal, mise à jour, palette Ctrl+K, avertissements (pare-feu, réseau public sans code).
- Recopie seule : le PC ne contrôle pas l’iPhone.
- Interface en français, HTML, CSS et JavaScript sans dépendance ni étape de build, CSP `default-src 'self'`.

## Brand Commitments
Nom : AirPlay Receiver. Seules les fonctions sont à conserver : couleurs, composants et images actuels ne sont pas imposés.

## Product Principles
- La personne sait toujours quoi faire ensuite, et sur quel appareil.
- Une seule action principale.
- Pas de jargon sans nécessité.

## Accessibility & Inclusion
Contrastes AA, navigation au clavier, mouvement réduit respecté. (Choix de travail, non confirmé par une demande.)

## Rejets confirmés
Un rendu « gamer » (néons, lueurs, angles agressifs) ou « généré par IA » (dégradés, cartes arrondies partout, look générique).

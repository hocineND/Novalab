# Novalab 1.2.0 — Espace numérique

## Nouveautés
- Boîte de réception numérique : glisser-déposer plusieurs fichiers ou dossiers, vérifier leur classement, puis les associer à une commande ou à une prothèse.
- Registre central des fichiers : conservation des noms d'origine, de la structure des dossiers CAO et des dépendances, sans modifier les sources.
- Consultation et export des fichiers associés aux commandes.
- Détection des doublons dans le périmètre autorisé, avec confirmation explicite si une nouvelle copie est nécessaire.
- Contrôles d'accès, traçabilité et vérification de l'intégrité des fichiers.
- Reprise des importations interrompues et vérification des sauvegardes complètes, avec migration des anciennes bases compatibles.
- Interface : icônes adaptées au thème, choix visuel de la couleur d'accentuation et paramètres organisés en cartes.

## Avant la mise à jour
Effectuer une sauvegarde complète de la base et des fichiers. La version introduit le schéma 52. Ne pas restaurer uniquement la base lorsque des fichiers numériques y sont associés. Conserver une copie indépendante avant tout retour à une version antérieure.

## Périmètre
Les connecteurs exocad, smart optics et Blender, la synchronisation bilatérale et la visionneuse 3D native sont prévus dans les versions suivantes ; ils ne sont pas inclus dans cette version.

## État
Compilation et tests automatisés réussis sur la branche 1.2 (workflow Windows #150, commit 73ae73d). Le paquet Windows et les tests du commit de publication restent à vérifier. Version pilote : acceptation métier et essai d’installation en environnement isolé encore nécessaires.

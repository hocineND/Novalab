<p align="center"><img src="docs/brand/novalab.svg" width="100" alt="Novalab Workflow Matrix"></p>

<h1 align="center">Novalab</h1>
<p align="center"><strong>Le logiciel s’adapte à votre métier. Pas l’inverse.</strong></p>
<p align="center">Conçu autour de votre travail, pensé pour simplifier votre quotidien.</p>
<p align="center">Windows 10/11 x64 · Rust · Iced · SQLite · Développement 1.4</p>

> La branche `main` conserve la version stable. La branche `dev` réunit le travail 1.4 en développement. NovaLab n'est pas encore utilisé en production dans le laboratoire ; utiliser des données fictives jusqu'à validation et acceptation.

## Présentation

Novalab est une application native de gestion de laboratoire de prothèses dentaires. Elle centralise les commandes, les prescriptions, les étapes de fabrication, les matériaux et la gestion financière dans un environnement local, sans serveur web ni dépendance à WampServer.

[Notre philosophie produit](docs/product-philosophy.md)

## Organisation de l'application

Navigation hybride : Accueil, Dossiers, Atelier (Commandes, Production, À livrer, Historique) en haut ; Gestion, NovaStock, NovaDoro, Paramètres, Notifications et Mon compte en bas. À classer apparaît sous Dossiers lorsqu'il reste des fichiers à associer.

La cible 1.4 est un dossier de travail unique, accessible depuis l'arborescence dentiste/patient ou les files opérationnelles de l'Atelier. Cette consolidation reste à implémenter. NovaStock et NovaDoro sont des espaces de NovaLab, pas des exécutables supplémentaires. NovaViewer conserve son lancement autonome avec le même installateur.

## Fonctionnalités

| Domaine | Fonctionnalités |
| --- | --- |
| Réception | Dentistes, commandes, échéances, prescriptions structurées, odontogramme FDI, détails par dent |
| Production | Circuits configurables, suivi des étapes, affectations, contrôle qualité, retouches et historique |
| Livraisons | Suivi des prothèses prêtes, livraison et historique |
| Stock | Articles, lots, dates de péremption, alertes, réception par code-barres et GS1, fournisseurs, achats et consommation liée aux prothèses |
| Traçabilité | Historique des mouvements et recherche des prothèses associées à un lot |
| Gestion financière | Tarifs, prix convenus, factures, règlements, dépenses, coûts enregistrés et références historiques indicatives |
| Dossiers numériques | Gestion locale des documents, scans et fichiers CAD/STL ; bons de travail, étiquettes et PDF |
| Équipe | Comptes administrateur, secrétaire et technicien, profils professionnels, demandes de modification et notifications |
| Interface | Thèmes clair/sombre, navigation compacte, illustrations SVG et sélection des comptes mémorisés |
| Données | Base SQLite locale, sauvegardes, restauration et journal des opérations |

Les références historiques de coût ne constituent pas une tarification automatique ni une comptabilité certifiée.

## Installation

Les paquets Windows publiés sont disponibles dans les [publications GitHub](https://github.com/hocineND/Novalab/releases). La cible de distribution est un installateur Windows x64 ; aucun paquet portable supplémentaire n'est requis. Une compilation ou un commit ne signifie pas qu'une mise à jour est publiée.

1. Télécharger l'installateur Windows x64 de la version souhaitée.
2. Vérifier sa somme SHA-256 à l'aide du fichier SHA256SUMS.txt associé.
3. Sauvegarder les données existantes avant une mise à niveau.
4. Installer, puis créer le premier compte administrateur au démarrage.

L'installation par utilisateur utilise normalement `%LOCALAPPDATA%/Programs/Novalab`. Les données sont stockées séparément.

## Architecture

- **Rust et Iced** : interface native, sans WebView2.
- **SQLite et rusqlite** : persistance locale ; migrations jusqu'au schéma 58 sur `dev`.
- **wgpu et tiny-skia** : rendu graphique.
- **SVG et resvg** : illustrations et identité visuelle Workflow Matrix.
- **Argon2id** : hachage des mots de passe locaux.
- **Inno Setup** : installateur Windows.

## Données et sécurité

La base se trouve dans `%LOCALAPPDATA%/Novalab/data/novalab.db`. Les dossiers numériques sont dans `%LOCALAPPDATA%/Novalab/cases`.

Utiliser la sauvegarde complète pour conserver la base et les fichiers numériques gérés. Les PDF exportés et fichiers externes non gérés doivent être sauvegardés séparément. La base et les fichiers ne sont pas chiffrés par l'application ; protéger le compte Windows, le stockage et les sauvegardes.

Ne pas publier de données de patients, de clients ou de sauvegardes dans le dépôt. La conformité clinique, fiscale et réglementaire n'est pas certifiée. Les installateurs ne sont pas signés Authenticode.

## Développement

Prérequis : Windows x64, Rust stable et outils de compilation Windows. Inno Setup 6 est requis pour créer l'installateur.

```powershell
cargo run
cargo test
cargo build --release
```

Le [workflow Windows](https://github.com/hocineND/Novalab/actions/workflows/windows.yml) est déclenché manuellement. Choisir `dev` pour une publication de développement, `main` pour une publication stable, ou « Validation only » pour vérifier sans créer d'installateur. GitHub Cloud est le choix par défaut ; le PC local reste facultatif. Les numéros de paquet utilisent la version source majeure/mineure et le numéro du run.

## Documentation

**Instructions de développement actives :** [ROADMAP.md](ROADMAP.md), [ARCHITECTURE.md](ARCHITECTURE.md) et [PROGRESS.md](PROGRESS.md). Les documents de `docs/` complètent les exigences techniques et conservent les jalons historiques ; ils ne constituent pas une seconde feuille de route. Les anciens noms de branches et ordres de travail sont inactifs.

Le développement assisté est réalisé par lots de modifications source sur `dev`, sans compilation ni exécution de tests par l'agent sauf demande explicite. Les commandes ci-dessus restent disponibles pour une validation manuelle.

- [Notes de version 1.2.0](docs/release-1.2.0.md)
- [Guide de travail 1.4](docs/operator-guide-1.4.md)
- [État de la réconciliation 1.4](docs/reconciliation-1.4.md)
- [Historique des jalons](docs/version-roadmap.md)
- [Notes de version 1.0.0](docs/release-1.0.0.md)
- [Plan de stabilisation](docs/stabilization-v0.11.0.md)
- [Historique du développement](docs/development-history.md)

## Perspectives

Approfondissement de l'estimation des coûts, intégration des flux CAD/CAM et consultation légère sur navigateur mobile en réseau local. Ces perspectives ne sont pas des fonctionnalités promises pour la version 1.2.

La fiche navette compacte (PDF A4, jusqu’à six par page) reprend les dates de réception et de livraison prévue, la référence, l’identifiant prothétique, le dentiste, le code patient et les données techniques. Le code-barres ouvre la commande ; les textes longs sont signalés par « voir bon ». Les étiquettes Code 128 restent disponibles.

**Atelier thermique :** tickets monochromes 58/80 mm, longueur PDF variable, référence complète et deux dates, un ticket par prothèse. Paramètres → Général et données → Impression thermique : nom exact de la file Windows et largeur. Le pilote doit être configuré pour un rouleau compatible et une longueur suffisante ; coupe et avance dépendent du pilote. Impression directe dans un processus isolé, aperçu thermique et A4 disponibles. Tester avec une imprimante réelle avant utilisation. Pas de protocole ESC/POS imposé.

Catalogue : grilles tarifaires par plages FDI, côtés et groupes contigus/séparés (introduites au schéma 39). Aucun tarif 2020 préchargé. Prix total par restauration, règles non chevauchantes, prix convenu prioritaire. Hors grille ou deux arcades : prix manuel. Tarifs clients forfaitaires incompatibles avec une grille ; historique des changements conservé. Validation Windows requise.


Inventaire structuré : migration 45 additive et profils de familles en préparation ; aucune classification automatique des articles existants. Interface guidée et recherche externe à venir.

### External device identification
This product uses publicly available data from the National Library of Medicine (NLM), National Institutes of Health, Department of Health and Human Services; NLM is not responsible for the product and does not endorse or recommend this or any other product.
AccessGUDID terms: https://accessgudid.nlm.nih.gov/terms. No DUNS or GMDN ingestion; no bulk extraction. AccessGUDID candidates are session-only. Only operator-confirmed identity and provenance enter stock records.

Les nouvelles révisions numériques conservent une relation immuable avec leur association parente (schéma 55). Les fichiers antérieurs sont conservés ; aucune filiation historique n’est déduite automatiquement des journaux.

Le schéma 56 ajoute les correspondances CAO/stock revues par un administrateur, liées au SHA-256 exact du catalogue XML. Elles n'entraînent ni mouvement de stock ni modification tarifaire.

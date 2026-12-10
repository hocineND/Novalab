# Novalab 1.0.0

Première version majeure de l'application native Windows x64 de gestion d'un laboratoire de prothèses dentaires.

## Fonctionnalités
- Dentistes, commandes, prescriptions avec odontogramme FDI, circuits de fabrication configurables, contrôle qualité et livraisons.
- Illustrations SVG de prothèses, professions, matériaux et étapes de production.
- Comptes locaux, permissions, identité professionnelle, notifications et sélection des comptes mémorisés.
- Facturation, règlements, documents PDF, dossiers numériques, sauvegardes et suivi des coûts.
- Stock : réception par code-barres et GS1, lots, fournisseurs, conditionnements, achats, alertes, consommation en atelier et traçabilité inverse.
- Estimations historiques des coûts à partir de cas comparables vérifiés, sans changement automatique du prix convenu.

## Validation avant publication
Le code source est consolidé ; cette version ne doit pas être publiée comme validée avant réussite de la compilation Windows, des tests de régression et d'un essai manuel de l'installateur, de la migration SQLite (schéma 51), des sauvegardes et de la récupération complète, de la production, de la facturation et des interactions tactiles. Tester uniquement avec des données fictives. Conformité clinique, fiscale et protection des données non certifiées ; pas de signature Authenticode. Les estimations de coûts sont indicatives.

## Installation et mise à jour
Sauvegarder la base existante avant tout essai. L'installateur Windows x64 et SHA256SUMS.txt sont produits par le workflow. La publication stable utilise un tag v1.0.0-build-N afin de conserver la compatibilité avec le canal stable du programme de mise à jour. Le workflow prépare un brouillon ; l'administrateur du dépôt le publie après validation.

## Identité visuelle
Workflow Matrix : quatre modules interconnectés, couronne prothétique et validation qualité. SVG adaptatif clair/sombre dans la connexion, la navigation et À propos ; icône Windows universelle ardoise/mint, générée depuis la même géométrie en 16, 24, 32, 48, 64, 128 et 256 px. Aucun changement de données ou de dépendances. Les PDF fiscaux restent inchangés.

## Canaux de mise à jour (correction post-build 126)
Le canal développement accepte aussi les publications stables plus récentes ; le canal stable exclut les préversions. Les brouillons et les numéros de build non supérieurs restent exclus. Ce changement source nécessite une nouvelle compilation ; le build 126 conserve l'ancien comportement.

## Périmètre du pilote S8
Sauvegarde complète manuelle : SQLite, dossiers cases et exports, manifeste SHA-256. Sauvegarde quotidienne SQLite uniquement. Récupération complète dans un dossier distinct ; activation manuelle, sans écrasement automatique. Cloud et synchronisation expérimentaux, indisponibles. Installateur non signé ; aucune certification de conformité. Voir [le protocole de recette](pilot-s8.md). Publication stable bloquée jusqu'à validation S7, compilation du paquet et recette manuelle.

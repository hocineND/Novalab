# Historique du développement (archive)

Ce document conserve le README historique avant la consolidation 1.0. Les descriptions, limitations, commandes et anciennes branches ne sont pas la documentation actuelle. Voir [ROADMAP.md](../ROADMAP.md), [ARCHITECTURE.md](../ARCHITECTURE.md) et [PROGRESS.md](../PROGRESS.md) pour les instructions actives. L'ancien plan de refactorisation v0.10.0 reste disponible dans l'historique Git, mais n'est plus un fichier actif.

# Novalab

Application native Windows pour la gestion d'un laboratoire de prothèses dentaires.

**Version source : 1.0.0 — publication en préparation, validation Windows requise. Non validée pour un usage professionnel ou des données réelles.**

La version 1.0 rassemble les commandes, prescriptions FDI, production configurable, traçabilité, livraisons, comptes, notifications, documents, stock avec réception GS1, achats et suivi des coûts. Voir les [notes de version](docs/release-1.0.0.md). Les sections historiques ci-dessous décrivent les étapes de développement et ne constituent pas la spécification actuelle.

- Rust + Iced (interface native, sans WebView2)
- SQLite intégrée via rusqlite
- Données locales dans `%LOCALAPPDATA%\Novalab\data\novalab.db`
- Aucune dépendance à WampServer, MySQL ou un service cloud

## Développement

```powershell
cargo run
cargo test
cargo build --release
```

Le premier lancement crée automatiquement la base de données. Le prototype comprend les dentistes, commandes, prothèses, étapes de fabrication, un catalogue de prestations et un sélecteur FDI permanent. Facturation et sauvegardes sont implémentées, avec limites documentées. Les prix du catalogue sont enregistrés en centimes de DZD, sans calcul flottant.

**Sécurité :** ne pas importer de données réelles de patients ou de clients dans ce prototype. Les comptes, autorisations, sauvegardes et un audit partiel sont implémentés ; la sécurité et la conformité restent à valider. Ne jamais committer de base SQLite, de fichiers médicaux ou de sauvegardes.

## Architecture / priorité

Windows 10/11 x64 d'abord ; application Iced entièrement native et stockage SQLite. Le tableau de bord Safari en Wi-Fi local est une fonction optionnelle future, non requise pour le fonctionnement Windows.

## Origine des données

ProLab V2.20 utilise PHP et MySQL. Un export ancien contenant **21 tables** a été identifié dans l'archive `dentalspace(1).zip`, qui n'est pas ajouté au dépôt. ProLab est uniquement une référence fonctionnelle : Novalab démarre avec une base neuve.

### Production
Historique horodaté par prothèse, échéances modifiables, tableau de bord et filtres de livraison. Les étapes restent fixes à ce stade.

Contrôle qualité explicite avant passage à Prête à livrer, retouches motivées et traçabilité du lot matière. Les anciens statuts sont conservés sans validation rétroactive. Les étapes restent fixes et le contrôle ne constitue pas une certification réglementaire.

### Finance (prototype)
Facturation des commandes entièrement livrées avec tarifs catalogue figés dans les lignes, règlements partiels et complets, blocage des trop-perçus et préférences monétaires DA/centimes. Une prothèse = une ligne au prix catalogue courant lors de la facturation. Pas encore de TVA, avoirs, PDF, numérotation automatique ni validation de conformité fiscale. Données fictives uniquement.

Tarifs spécifiques par dentiste et prestation, dépenses et statistiques mensuelles ou globales (facturé, encaissé, reste dû actuel, dépenses, flux net). Les tarifs appliqués sont figés à la facturation. Le flux net n'est pas un bénéfice comptable. PDF et conformité fiscale restent à réaliser.

### Export PDF (prototype)
Export natif Rust A4 des factures, avec pagination, numéro, date, client, commande, désignations et total en DA. Les fichiers sont enregistrés dans `%LOCALAPPDATA%\\Novalab\\exports` sans écraser les copies précédentes. Police PDF standard WinAnsi (français pris en charge ; arabe et autres caractères non représentables refusés explicitement). Le document est marqué non validé fiscalement. Impression via un lecteur PDF Windows, pas d'impression directe intégrée. Pas encore d'identité légale complète, TVA, avoirs ni conformité fiscale validée.

### Stock
Articles et unités, seuils d’alerte, lots avec expiration, mouvements motivés et liaison optionnelle à une prothèse en production. Quantités stockées en millièmes d’unité, sans flottants. Les sorties liées à une prothèse sont bloquées pour les lots expirés et les prothèses prêtes/livrées. Les sorties sans liaison restent possibles pour élimination ou inventaire. Pas de valorisation comptable ni consommation automatique.

### Personnel
Annuaire des collaborateurs, spécialités, activation/désactivation et affectation relationnelle aux prothèses en production avec historique. Les anciens noms libres sont conservés sans association automatique. Un collaborateur n’est pas encore un compte utilisateur ; authentification et permissions restent à développer.

### Authentification locale
Premier compte administrateur obligatoire, Argon2id avec sel aléatoire, comptes administrateur/secrétaire/technicien, activation et déconnexion. Contrôle des messages et navigation par rôle dans l’application. Les techniciens peuvent enregistrer des sorties de stock mais pas créer des articles ni des entrées. Le fichier SQLite et les PDF ne sont pas chiffrés : les permissions Windows restent indispensables. Pas encore d’audit des opérations par compte, de réinitialisation de mot de passe ni de verrouillage persistant. Données fictives uniquement.

### Sauvegardes
Sauvegarde SQLite cohérente via Online Backup API dans `%LOCALAPPDATA%/Novalab/backups`, contrôle d'intégrité et de version (8), restauration administrateur avec confirmation et mot de passe, copie de sécurité préalable, déconnexion après restauration. Fermer les autres instances avant restauration. Les fichiers ne sont pas chiffrés et les PDF exportés ne sont pas inclus. Copier les sauvegardes vers un support externe protégé. Pas encore de planification automatique ni journal d'audit.

Journal des opérations métier réussies (écriture séparée, non inviolable), changement du mot de passe personnel et invalidation des sessions au prochain événement, sauvegarde quotidienne au premier login de la journée si activée. Pas de service Windows en arrière-plan. Restauration limitée au schéma 9. L'audit ne couvre pas encore toutes les opérations administratives et ne constitue pas un journal réglementaire.

### Historique du développement — ancien import ProLab (retiré en v0.11.0)
Import administrateur de clients depuis CSV normalisé UTF-8 `legacy_id;name`, simulation transactionnelle sans modification, correspondance des IDs par source, détection de conflits et sauvegarde préalable. Aucun SQL historique exécuté. Les autres tables ne sont pas encore importées. Schéma 10 requis pour restauration.

Phase 2 de migration : catalogue et commandes normalisés, IDs historiques, quantités entières, états explicitement mappés, facturation historique bloquée jusqu’au rapprochement. Schéma 11. Les détails de prothèses et finances historiques restent à importer.

Phase 3 : factures historiques et règlements normalisés, rapprochement des soldes d'origine, blocage des nouveaux règlements avant rapprochement. Import limité à une facture par commande, sans détails originaux ni avoirs. Schéma 12.

Navigation clavier : Tab et Maj+Tab entre les champs dans toute l’application ; Entrée avance dans les formulaires de connexion et de changement de mot de passe, puis valide le dernier champ. La création de comptes secondaires conserve la validation explicite du rôle et du bouton.

Phase 4 : dépenses et soldes initiaux de stock via CSV normalisés, lots vérifiés, dates et quantités conservées, simulation et sauvegarde. Schéma 13. Les stocks sans lot réel, détails de prothèses et agenda restent à traiter.

Phase 5 : détails de prothèses par correspondance explicite d’unité, agenda natif et import d’événements. Schéma 14. Migration CSV normalisée, non validée sur une base réelle. Factures groupées et détails financiers originaux restent hors périmètre actuel.

## Installation Windows
Le workflow Windows compile un EXE portable et un installateur Inno Setup x64, avec test d’installation/réinstallation/désinstallation et sommes SHA-256. Installation par utilisateur dans `%LOCALAPPDATA%/Programs/Novalab`, sans modification du dossier de données `%LOCALAPPDATA%/Novalab/data`. Les tags `v<version Cargo>` produisent une publication privée en brouillon prérelease, à vérifier avant publication. Aucune mise à jour automatique ni signature Authenticode pour le moment. Les utilisateurs doivent avoir accès à la publication privée ou recevoir l’installateur par un canal fiable. Vérifier la licence Inno Setup applicable avant distribution professionnelle.

### Identité et mises à jour assistées
Icône originale générée par Rust, ressources Windows intégrées via winresource, page À propos et lien vers les publications privées. Vérification SHA-256 locale par l’administrateur avec somme obtenue depuis une source authentifiée. Aucun téléchargement ni exécution automatique, aucun jeton GitHub embarqué. Signature Authenticode et distribution publique éventuelle restent à décider.

### Interface v0.9
Navigation groupée par fonction, sélection active, pied de barre latérale fixe, tableau de bord en cartes, formulaire de connexion en panneau, thème clair/sombre mémorisé localement (préférence Windows par utilisateur, sans donnée médicale). Interface native Iced ; validation visuelle Windows encore nécessaire.

Interface v0.9 phase 2 : tableaux compacts commandes/factures, recherche factures/règlements/production et odontogramme SVG natif avec silhouettes simplifiées par catégorie de dent, sélection multiple et orientation FDI. Aucune valeur diagnostique ; dentition permanente uniquement. Validation visuelle Windows nécessaire.

Interface v0.9 phase 3 : icônes SVG originales, barre latérale compacte manuelle, sélecteurs recherchables et à hauteur limitée (dentistes/prestations), chargement SQLite par page et rôle plutôt que global. Les opérations lourdes restent synchrones et aucun benchmark ni test visuel Windows n'a encore été réalisé.

### Refactorisation v0.9.1
Séparation du point d’entrée, de l’état, des messages, du chargement, des permissions, de la logique événementielle, de la vue et des composants. Aucun changement de schéma ni de comportement prévu. Branche de refactorisation isolée ; validation CI avant intégration.

Refactorisation phase 2 : pages séparées par domaine et dépôts SQLite spécialisés derrière la même API ; palette Novalab claire/sombre, fond neutre, panneaux et navigation cohérents, en-tête latéral fixe. Aucun changement de schéma. Validation visuelle nécessaire.

Refactorisation phase 3 : moteur d’import transactionnel séparé des modules clients, production, finances, stock, agenda et validation. Les tests de migration existants sont conservés. Nettoyage des avertissements d’import et diagnostic Clippy en CI (non bloquant à ce stade). Aucun changement de schéma ni de format CSV.

## Orientation produit — nouveau laboratoire
ProLab sert de référence fonctionnelle et de vocabulaire, pas de modèle de données obligatoire. L’import historique ProLab a été retiré en v0.11.0. Novalab accompagne le flux de numérisation, DentalCAD et Blender sans remplacer les logiciels de conception. Les nouvelles commandes créent sept sous-dossiers de travail dans `%LOCALAPPDATA%/Novalab/cases` ; les commandes existantes peuvent les créer à l'ouverture. Chemins techniques fondés sur l'ID et le SHA-256 de la référence, sans nom patient. Aucun fichier existant écrasé. Les sauvegardes SQLite ne couvrent PAS ces dossiers : sauvegarder séparément le dossier cases, avec protection adaptée. Pas d'intégration API CAD, aperçu 3D ni import de fichiers automatisé à ce stade. Une erreur de création de dossier ne supprime pas la commande enregistrée.

Dossiers numériques phase 2 : navigateur intégré par catégorie, nom/taille, actualisation manuelle, affichage dans l’Explorateur et import par chemin de fichier avec copie sans écrasement. Les liens symboliques/points de réanalyse sont refusés ; aucun lancement automatique de fichier. Import synchrone d’un fichier ordinaire à la fois, sans sélecteur natif ni glisser-déposer. Les dossiers de projets CAD complets restent gérés dans l’Explorateur. Sauvegarder cases séparément.

Dossiers numériques phase 3 : sélecteur natif Windows multisélection (rfd), dépôt d’un fichier dans la fenêtre avec catégorie active, copies sur un thread de travail, résultat associé à la commande et à la catégorie d’origine. Un import à la fois ; déconnexion/restauration volontaire bloquée pendant la copie. Pas de barre de progression ni d’annulation en cours de copie ; les sauvegardes SQLite ne couvrent toujours pas les fichiers. Tester la boîte de dialogue et le dépôt sur Windows.

Ergonomie laboratoire : paramètres regroupés dans un panneau secondaire, choix clair/sombre/automatique (au démarrage ou à la sélection), cinq accents, fiche dentiste modifiable avec coordonnées, migration SQLite v15, référence suggérée et date de livraison française préremplie, odontogramme avec sélection graphique et numérique synchronisée. Les sauvegardes v14 ne sont pas directement restaurables par la version v15. Calendrier contextuel, codes-barres et rendu GPU restent à implémenter.

Prescription structurée : catalogue de suggestions intégré (non normatif), types et matériaux personnalisables via saisie, FDI, codes VITA Classical et 3D-Master, teinte personnalisée, marque, fabricant, translucidité, méthode et instructions. Les suggestions ne constituent pas une validation clinique. Les couleurs RGB sont approximatives. Schéma SQLite v16 ; historique et tarifs existants conservés, aucun tarif inventé. Pas d’export DentalCAD ni d’import d’ontologie tierce. Les sauvegardes antérieures nécessitent une procédure de migration.

Calendrier français natif : saisie JJ/MM/AAAA et panneau contextuel avec mois en français, lundi en première colonne, navigation mensuelle, aujourd’hui et sélection directe ; commandes, échéances administrateur et agenda. Stockage ISO inchangé. Pas de dépendance supplémentaire. Le panneau se déploie sous le champ, sans fenêtre modale.

Suivi physique : étiquette Code 128-B vectorielle 80 × 35 mm sur page A4, référence commande uniquement, export PDF sans écrasement. Lecteur USB en mode clavier avec suffixe Entrée : sélectionner le champ Scanner puis scanner. Impression à taille réelle (100 %), test de lecture sur imprimante/lecteur requis. Pas de pilotage imprimante direct ni identifiant distinct par prothèse. Les références longues ou non ASCII peuvent ne pas être imprimables dans ce format.
Intégration CAO prévue : cible confirmée par l'utilisateur, exocad DentalCAD 3.2 Elefsina ; aucun export compatible affirmé avant validation de la documentation et de projets fictifs.

Référentiel dentaire personnalisable (schéma SQLite v17) : valeurs initiales intégrées, types, matériaux, marques, fabricants, translucidité et méthodes administrables depuis Catalogue, ajout/modification/archivage/réactivation. Les prescriptions historiques conservent leurs textes et les prestations tarifées restent indépendantes. Les suggestions de matériaux sont indicatives ; les associations par type restent prédéfinies. Les sauvegardes antérieures nécessitent une migration.

Prescription dédiée : écran indépendant, création de commande et première prescription dans une transaction, ajout ultérieur, confirmation récapitulative, détails facultatifs repliables, saisie personnalisée à la demande. Modification limitée à la réception avant lot/consommation/facturation, avec audit transactionnel. Les ponts restent des groupes de dents FDI partageant les mêmes caractéristiques ; les rôles par dent et l’anatomie détaillée restent à réaliser.

Prescription v18 : détails FDI par dent (rôle, teinte individuelle dans le système commun, observation), persistés dans prescription_units et sauvegardés dans la même transaction que la prothèse. Les anciens dossiers ne reçoivent aucun rôle inventé. Un bridge reste une prothèse groupée ; pas de validation clinique de la géométrie, des piliers ou de la compatibilité des matériaux. Odontogramme stylisé rapproché de la référence utilisateur, non diagnostique. Pas de changement de tarification par unité.

Circuits de production (schema v19) : modèles administrables par type de restauration, étapes intermédiaires ajoutables, retirables et réordonnables. Réception, préparation, finition/contrôle, prêt et livraison obligatoires ; au moins une étape intermédiaire. Les nouvelles prothèses conservent une copie du circuit ; les anciennes et les imports sans copie utilisent le circuit standard. Changer une prescription existante ne modifie pas son circuit. Tableau Kanban et modèles par matériau restent à réaliser.

Ergonomie prescription : espace commande/prescription côte à côte, défilements indépendants, sauvegarde directe, détail par dent et détails techniques repliés, nuances compactes, tarif catalogue indicatif. Date de réception locale automatique ; facturation après livraison inchangée. Les événements de brouillon utilisent le compte déjà authentifié, sans réouverture SQLite à chaque clic/frappe ; les opérations persistantes revérifient la session. Cache fixe des illustrations dentaires. Performances à mesurer sur Windows.

### Diagnostic de fluidité Windows
Le défilement de la prescription a été signalé comme très lent (~3 s). Iced 0.13 est désormais compilé avec wgpu et tiny-skia : le compositeur essaie le GPU en premier, puis le rendu logiciel si son initialisation échoue. Il s’agit du rendu de toute l’interface, pas encore du futur moteur STL hybride. Pour comparer à l’identique, quitter Novalab et lancer depuis PowerShell :

```powershell
$env:ICED_BACKEND = 'tiny-skia'
& "$env:LOCALAPPDATA\Programs\Novalab\novalab.exe"
Remove-Item Env:ICED_BACKEND
& "$env:LOCALAPPDATA\Programs\Novalab\novalab.exe"
```

Aucune mesure de fluidité sur le poste utilisateur n’a encore été réalisée. Le rendu GPU peut augmenter la taille du binaire et les ressources au démarrage. Aucun changement de schéma ni de prescription.

Gestion manuelle des suppressions (schéma 20) : administrateur uniquement, confirmation explicite, journal transactionnel. Dentistes archivables/réactivables, exclus des nouvelles commandes par déclencheur SQLite ; suppression uniquement sans commande, tarif ni lien historique. Événements non importés et prescriptions à la réception sans activité, lot, affectation, facture ou lien historique supprimables. Aucun effacement de fichiers, aucune suppression automatique. Annulation de commande et corbeille restent à réaliser.

Odontogramme compact : deux rangées graphiques FDI uniquement, sélection au clic ou glissement bouton gauche maintenu (ajout ou retrait selon la première dent), interpolation des dents traversées sur une même arcade, sélection complète par arcade. Relâchement/sortie de fenêtre/perte de focus terminent le geste. Barres de défilement intégrées avec espace réservé, sans recouvrement des champs. Tester le geste sous Windows.

Ergonomie : création de commande et édition de prescription intégrées aux pages Commandes / Suivi des prothèses ; navigation permanente, liste des commandes sous le formulaire, défilement principal commun sans panneaux techniques imbriqués. Brouillon technique de nouvelle commande conservé en mémoire lors de la navigation, restauré au retour ; non persistant après fermeture ou déconnexion. Les modifications d’une prescription existante non enregistrées ne sont pas conservées au changement de dossier.

Calendrier : centrage des jours et du titre, semaines réellement nécessaires, largeur adaptable. Le brouillon de nouvelle commande conserve aussi référence, dentiste, échéance et notes en mémoire. Les notes et la date de réception sont affichées dans la prescription existante. Tarification prévisionnelle par prothèse : tarif personnalisé prioritaire, sinon catalogue, visible par administrateur/secrétaire, données chargées lors de l’actualisation (pas de requête à chaque clic). Aucun prix figé ni document fiscal créé. Les dentistes archivés sont exclus du sélecteur de tarifs. Bon de travail et impression directe restent à réaliser.

### Mises à jour privées
À propos → Mises à jour (administrateur). Créer un jeton GitHub fine-grained limité à Novalab, Contents read-only ; il est conservé dans le Gestionnaire d’identifiants Windows, jamais dans SQLite. Choisir Développement, rechercher, télécharger, puis confirmer l’installation. Chaque push réussi sur refactor/v0.9.1 publie un prerelease privé dev-build-N ; numéro intégré à l’exécutable. Vérification SHA-256 et taille, HTTPS sans transfert du jeton au serveur de fichiers, sauvegarde SQLite avant lancement de l’installateur interactif. Installation standard uniquement, pas de mise à jour silencieuse. Canal stable réservé aux publications non-prerelease portant un suffixe -build-N (aucune encore publiée). Pas de contrôle automatique au démarrage ni de signature Authenticode ; tests réels avec jeton requis.

Correction du programme de mise à jour : suppression du contrôle de chemin fixe. Inno Setup réutilise son dossier d’installation enregistré, même personnalisé. Depuis une copie portable, le bouton lance l’installation standard (ne remplace pas le fichier portable). Sauvegarde SQLite et vérification SHA-256 conservées. Jeton et vérification manuelle regroupés dans Paramètres avancés, téléchargement masqué après vérification réussie. Test manuel de mise à niveau requis.

### Réception — évolution vers 0.10.0
Nouvelle référence patient (code fourni par le cabinet, facultatif), réception modifiable, prix convenu par prothèse en centimes et bon de travail PDF interne non fiscal. Le tarif client/catalogue est enregistré au moment de la réception lorsqu'aucun prix explicite n'est saisi. Le projet historique ProLab reste une référence fonctionnelle uniquement : aucun import de ses données n'est requis. Migration SQLite 21 préserve les données Novalab ; restauration des sauvegardes limitée à la version 21. PDF WinAnsi uniquement à ce stade.

Réception : modification des dates, code patient et observations avant livraison/facturation, avec journalisation ; duplication technique dans un nouveau brouillon sans code patient, notes libres, prix, affectation, fichiers ou historique repris. Total prévisionnel calculé en centimes. L'annulation/réactivation et la persistance des brouillons restent à faire.

Schéma 22 : annulation/réactivation manuelle par administrateur, confirmation et audit, historique conservé. Commandes annulées exclues de la production et des livraisons ; déclencheurs SQLite bloquent les modifications de prothèses, la facturation et les nouveaux mouvements liés. Aucune suppression automatique. Annulation interdite après livraison partielle ou facturation. Les dossiers numériques restent consultables ; aucune restauration physique du stock automatique.

## Current development milestone: v0.10.0
The tested v0.9.1 native baseline (Windows build 93, SQLite schema 22) is consolidated into main. All active UI/UX refactoring is on `refactor/v0.10.0`. Feature expansion is frozen until the refactor is validated. See the historical refactoring plan (retained in Git history, no longer an active document). Old ProLab data is reference only; importing it is not required.

## Stabilisation v0.11.0

Le moteur d’import CSV ProLab a été supprimé : Novalab est destiné à un nouveau laboratoire, sans import de données historiques. Les notes anciennes ci-dessus documentent le développement passé, pas les fonctionnalités actuelles. Les fichiers numériques des commandes (PDF, scans, STL/CAD) restent importables. Le schéma SQLite 29 et les garde-fous concernant d’éventuelles données historiques sont conservés. Voir [le plan de stabilisation](docs/stabilization-v0.11.0.md).

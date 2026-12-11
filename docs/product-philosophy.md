# Novalab — Philosophie produit

**Le logiciel s’adapte à votre métier. Pas l’inverse.**

Conçu autour de votre travail, pensé pour simplifier votre quotidien.

## Principes

- Partir du flux réel du laboratoire, de la prescription à la livraison, sans imposer un parcours artificiel.
- Saisir une information une seule fois ; réutiliser les données vérifiées et leur provenance.
- Intégrer les outils professionnels existants par des interfaces documentées, sans les remplacer inutilement.
- Proposer des actions contextuelles, avec contrôle explicite du professionnel et possibilité de corriger les suggestions.
- Réduire la charge cognitive par une présentation progressive, cohérente et accessible.
- Rester léger : traitements locaux, bornés et à la demande ; pas de service de fond obligatoire.
- Préserver les contrôles de qualité, la confidentialité, les autorisations et la traçabilité ; ne jamais déduire une décision clinique, une consommation réelle ou un prix définitif à partir d'un simple indice.

## Organisation de l'interface (cible 1.4)

- Un travail, un dossier de référence, plusieurs points d'accès : Dossiers recherche par cabinet/patient, Atelier par étape du travail. Pas de second éditeur ou gestionnaire de fichiers pour la même commande.
- Les tâches quotidiennes sont immédiatement accessibles dans Atelier, ouvert par défaut. Gestion, NovaStock, NovaDoro et Paramètres utilisent des catégories secondaires. À classer apparaît uniquement lorsqu'il y a des fichiers à associer.
- Une arborescence compacte, des détails à la demande et des actions contextuelles remplacent les longues cartes imbriquées. Les avertissements utiles restent visibles au moment de la décision.
- Une application de gestion, une base, un installateur, avec NovaViewer accessible séparément. Préférer des modules Rust existants et réutilisables à de nouveaux produits à maintenir.

Ces principes guident l'implémentation progressive ; voir [architecture](../ARCHITECTURE.md) et [feuille de route](../ROADMAP.md). Ils ne signifient pas que la nouvelle interface est déjà validée.

## Critères d'acceptation

Pour chaque évolution, documenter le scénario métier réel, les saisies évitées, les actions nécessaires, les erreurs récupérables, les limites de l'automatisation et le coût technique. Vérifier les scénarios avec des utilisateurs représentatifs, y compris les exceptions et retours en arrière. Mesurer les gains plutôt que supposer une supériorité concurrentielle. Les fonctionnalités non validées restent des propositions, non des promesses de compatibilité.

## Identité et intégration à l'interface (approuvées)

- Connexion : slogan principal sous le logo existant, texte secondaire discret, sans gêner le choix du compte ni la saisie du mot de passe.
- À propos : les deux phrases, version réelle de l'application, description du produit et accès aux fonctions existantes de mise à jour, notes de version, dépôt et licences lorsque disponibles.
- README : les deux phrases.
- Installateur : slogan principal si le modèle existant le permet sans gêner les informations utiles.
- Tableau de bord : pas de slogan répétitif. Aucun écran de démarrage supplémentaire.

Centraliser les chaînes de marque, réutiliser le logo SVG et les jetons du thème. Vérifier contraste, mise à l'échelle Windows, retour à la ligne et navigation clavier. Ne pas ajouter de dépendance ni de temps de démarrage perceptible. La séquence de travail actuelle est définie par ROADMAP.md ; les maquettes ne sont pas des écrans livrés.

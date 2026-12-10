# S8 — Recette utilisateur du laboratoire
## Objectif
Vérifier que le prothésiste peut effectuer son travail quotidien sans assistance du développeur. Utiliser uniquement des patients, commandes et documents fictifs durant la recette initiale. Ne pas importer de données patient réelles dans les rapports GitHub. Ne pas remplacer le logiciel ou les archives actuels avant décision de mise en service.

## Préparation
- [ ] Validation hébergée S7 réussie (compilation + tests).
- [ ] Construire un paquet Windows depuis le commit validé, via windows.yml, runner github-hosted, validation_only=false, release_draft=false.
- [ ] Télécharger le programme et SHA256SUMS.txt depuis la publication de développement correspondante ; vérifier le hash et l'origine. Installateur non signé, ne pas contourner les politiques de sécurité de l'ordinateur.
- [ ] Installer sur un profil Windows de test, conserver les données existantes séparément.
- [ ] Créer un administrateur, un technicien et un secrétaire fictifs ; configurer laboratoire, tarifs, quelques matériaux, lots et ressources.
- [ ] Noter le build, Windows, résolution, mise à l'échelle, souris et écran tactile.

## Parcours de recette (à réaliser par le prothésiste)
| ID | Action | Résultat attendu | Résultat |
|---|---|---|---|
| P01 | Créer un dentiste et une commande avec patient fictif et échéance | Retrouver la commande, sans doublon | À tester |
| P02 | Ajouter couronne 11 puis bridge 16, 15, 14 ; vérifier et enregistrer | Sélection FDI claire, détails et prix corrects | À tester |
| P03 | Ajouter scan STL fictif et PDF au dossier | Fichiers accessibles ; pas d'écrasement silencieux | À tester |
| P04 | Recevoir un lot, enregistrer consommation, temps et charges | Traçabilité, quantité et coûts cohérents | À tester |
| P05 | Avancer fabrication, retouche et contrôle qualité | Étapes et actions compréhensibles, historique conservé | À tester |
| P06 | Livrer puis facturer, ajouter remise et règlement partiel/final | Totaux, solde, reçu et facture cohérents | À tester |
| P07 | Vérifier statistiques et rentabilité | Coûts manquants distingués des coûts vérifiés | À tester |
| P08 | Tester rôles, connexion/déconnexion et droits | Accès appropriés, aucune écriture non autorisée | À tester |
| P09 | Défiler au doigt depuis champs et boutons dans Commandes, Facturation, Paramètres, Comptes | Glissement sans activation ; tap fonctionne | À tester |
| P10 | Odontogramme, listes, formulaires, fenêtres réduites ; clair/sombre et Tab | Pas de contrôle essentiel inaccessible | À tester |
| P11 | Générer et imprimer PDF, navette, ticket 58/80 mm si matériel disponible | Lisibilité, références, FDI et code-barres | À tester |
| P12 | Sauvegarde complète locale et externe ; vérifier et récupérer vers dossier séparé | Base, scans et exports récupérés ; données actives inchangées | À tester |
| P13 | Essai de récupération sur profil Windows de test, puis login | Données et dossiers correspondent au point de sauvegarde | À tester |
| P14 | Installer une mise à jour sur environnement de test | Sauvegarde complète préalable ; données conservées | À tester |

## Critères de décision
Bloquant : perte/corruption de données, droits incorrects, facturation ou quantités fausses, impossibilité de terminer un parcours essentiel, échec de récupération, crash reproductible. Corriger avant mise en service. Majeur : confusion ou manipulation répétée empêchant le travail normal. Mineur : présentation sans impact métier. Documenter les anomalies avec build, étapes, résultat attendu/observé, captures anonymisées. Ne pas transformer les demandes de nouvelles fonctions en exigences immédiates : conserver les pistes D1–D9 et cloud expérimental pour après le pilote.

## Déploiement
Après recette fictive réussie, décider avec le laboratoire de la mise en service et de la confidentialité, des règles fiscales applicables, des sauvegardes externes protégées et des procédures de retour arrière. Conserver l'ancien système et vérifier la reprise des données séparément. Pas de publication stable sans décision explicite et preuve de recette. Les résultats restent à compléter par le laboratoire.

# Analyse technique du système historique ProLab V2.20

Analyse statique de l'archive fournie `dentalspace(1).zip`. **Aucune donnée patient ni mot de passe n'est publié.**

## Inventaire vérifié

- 8 248 entrées ZIP ; environ 58 Mo compressés.
- 503 fichiers PHP.
- Deux exports `labof (3).sql` identiques (SHA-256 commence par `653a36af5e258236`).
- **21 tables** SQL dans chaque export, et non 20 :
  - Gestion laboratoire : `client`, `commande`, `produit`, `prothese`, `facture`, `facturec`, `detailsf`, `detailsfc`, `payment`, `stock`, `spends`, `users`, `agenda`.
  - Gestion cabinet/clinique : `patient`, `soin`, `soin_pt`, `rdv`, `medicament`, `ordonance`, `ordonanced`, `radio`.
- 20 tables MyISAM, table `users` InnoDB. Les relations héritées ne disposent pas de garanties de transactions et de clés étrangères adéquates.
- `commande` contient notamment `id_c` (client), `id_p` (produit), `date_c`, `date_l`, `qtt` et des champs d'état ; modèle mono-produit à transformer en *commande 1:N prothèses*.
- Le code PHP fait référence à `commandel` alors que cette table n'est pas présente dans l'export.
- Copie du projet sous `labf/` ; vérifier les différences réelles avant de migrer des comportements.

## Défauts de sécurité concrets observés

- `admin/ajouter_c.php` concatène des valeurs POST à une requête SQL `INSERT` : risque d'injection SQL.
- La condition `if(!$_SESSION['rol']=='admin')` dans le même fichier n'est pas un contrôle d'autorisation fiable.
- `admin/ajouter_emp.php` construit une insertion contenant directement `$_POST['password']` dans le champ `pass`, sans dérivation de clé visible à cet endroit. Vérifier tout le flux de connexion avant de conclure à l'intégralité du stockage des mots de passe.
- Les modules doivent être réimplémentés en Rust avec requêtes paramétrées, RBAC, Argon2id, contraintes FK et transactions, et **non traduits littéralement**.

## Stratégie de migration

1. Obtenir une copie de la base MySQL réellement utilisée, sans jamais l'ajouter à GitHub.
2. Cartographier toutes les clés implicites et les sens des champs ; distinguer `client` (dentiste/cabinet) de `patient`.
3. Préserver les IDs d'origine dans des colonnes de correspondance et dater les imports.
4. Transformer `commande.id_p` en association explicite à une ligne de prothèse ; ne pas inventer d'historique de production pour les commandes anciennes.
5. Conserver les données cliniques historiques dans un export sécurisé ou archive de migration distincte, sans les afficher dans les écrans métier non cliniques.
6. Reconstituer les factures, règlements et soldes au centime ; signaler tout écart.
7. Produire un rapport d'import (importés, ignorés, incohérences, conflits, rapprochements).
8. Importer à l'aide d'une transaction SQLite, sur une base cible de test, avec sauvegarde préalable.

## Réserves

Cet audit est une revue statique ciblée, pas un audit complet d'exécution ou de licences. Le dump semble être une capture historique ; la base opérationnelle de l'utilisateur peut différer. Ne pas utiliser de données réelles tant que l'authentification, les sauvegardes testées et les contrôles d'accès ne sont pas en place.

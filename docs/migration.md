# Migration ProLab — phase 1

Exporter localement la table `client` depuis phpMyAdmin. Identifier et vérifier les colonnes d'identifiant et de nom dans la base réelle avant de créer un CSV UTF-8 à deux colonnes `legacy_id;name` (séparateur point-virgule). Ne pas inclure les données de patient, mots de passe ou autres colonnes. Exemple fictif :

```csv
legacy_id;name
1;Dr Exemple
2;Cabinet Exemple
```

Dans Novalab, administrateur → Paramètres → Migration ProLab. Choisir le chemin et un identifiant stable de source, simuler, résoudre les conflits avant de confirmer IMPORTER. Un nom identique sans correspondance d'ID est traité comme conflit, jamais fusionné automatiquement. Toute erreur annule la transaction. L'import réel crée une sauvegarde au préalable. Tester sur une copie avec données fictives. Les autres tables, quantités, états et montants doivent être cartographiés à partir du schéma réel avant import. Aucun dump ni CSV réel dans GitHub.

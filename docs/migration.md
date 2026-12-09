> **Document historique — fonctionnalité retirée en v0.11.0.** L’import CSV ProLab décrit ci-dessous n’est plus disponible. Conservé uniquement pour référence technique.

# Migration ProLab — phase 1

Exporter localement la table `client` depuis phpMyAdmin. Identifier et vérifier les colonnes d'identifiant et de nom dans la base réelle avant de créer un CSV UTF-8 à deux colonnes `legacy_id;name` (séparateur point-virgule). Ne pas inclure les données de patient, mots de passe ou autres colonnes. Exemple fictif :

```csv
legacy_id;name
1;Dr Exemple
2;Cabinet Exemple
```

Dans Novalab, administrateur → Paramètres → Migration ProLab. Choisir le chemin et un identifiant stable de source, simuler, résoudre les conflits avant de confirmer IMPORTER. Un nom identique sans correspondance d'ID est traité comme conflit, jamais fusionné automatiquement. Toute erreur annule la transaction. L'import réel crée une sauvegarde au préalable. Tester sur une copie avec données fictives. Les autres tables, quantités, états et montants doivent être cartographiés à partir du schéma réel avant import. Aucun dump ni CSV réel dans GitHub.

## Phase 2
Importer dans l’ordre clients, produits, commandes, avec le même identifiant de source. En-têtes normalisés (pas les noms de colonnes MySQL supposés) :

- `legacy_id;kind;material;price_dzd`
- `legacy_id;client_id;product_id;received_on;due_on;quantity;stage`

Dates ISO, quantité entière 1 à 1000, état explicitement vérifié parmi reception/preparation/fabrication/essayage/finition/prete/livree. Une unité devient une prothèse ; ne pas appliquer à des quantités représentant des unités de bridge sans validation métier. Aucune transition historique inventée. Les commandes historiques ne peuvent pas être facturées par le flux normal avant rapprochement financier. Les lignes importées identiques sont ignorées ; modifications de source ou références manquantes bloquent l’import. Ne pas utiliser un état arbitraire pour les valeurs inconnues.

## Phase 3 — finances
Factures : `legacy_id;order_id;number;issued_on;total_dzd;balance_dzd`. Règlements : `legacy_id;invoice_id;paid_on;amount_dzd;method;reference`. Même source stable. Une facture par commande historique uniquement ; factures groupées, avoirs, avances et trop-perçus non pris en charge. Montant total original conservé, ligne synthétique explicitement identifiée ; conserver les documents originaux. Les règlements historiques doivent reconstituer le solde de référence avant d’accepter de nouveaux règlements. Ne pas considérer les statistiques globales comme définitives tant que le rapprochement n'est pas terminé. Dates ISO, modes Espèces/Virement/Chèque/Autre. Aucun détail fiscal inventé. Schéma 12.

## Phase 4 — dépenses et stock
Dépenses : `legacy_id;category;description;spent_on;amount_dzd`. Stock : `legacy_id;name;unit;threshold;batch;expiry;quantity`. Quantités et seuils décimaux à trois chiffres maximum, lot réel obligatoire, expiration facultative si inconnue. Les soldes sont enregistrés comme mouvements d’ouverture à la date d’import, pas comme achats historiques. Vérifier les unités et les lots physiquement. Les stocks sans numéro de lot vérifiable doivent être traités séparément ; aucune traçabilité fictive. Les doublons potentiels de dépenses bloquent l’import. Schéma 13.

## Phase 5 — détails et agenda
Détails : `legacy_id;order_id;unit_index;teeth;shade;technician;batch`. L'indice 1-based doit être établi par vérification manuelle de la correspondance avec les unités créées lors de l'import de commande. Importer avant toute modification en production ; aucun écrasement de détails existants. Dents FDI permanentes séparées par espaces. Agenda : `legacy_id;title;date;time;done`, date ISO, heure HH:MM facultative, 0/1 pour l'état. Exclure les données cliniques et les identifiants patients des intitulés. Schéma 14. Les correspondances réelles ProLab restent à valider.

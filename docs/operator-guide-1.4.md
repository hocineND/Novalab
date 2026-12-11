# Novalab 1.4 — guide de travail (version de développement)

## Une commande, un dossier

Dans **Commandes**, choisissez **Nouvelle commande**. Renseignez le cabinet, la référence patient et les dates dans la colonne administrative. La prescription technique regroupe restauration, dents FDI, matériau, teinte et produit commercial. La troisième colonne résume la prothèse et les estimations disponibles. Sur un écran étroit, les mêmes sections passent sur deux colonnes puis l'une sous l'autre. **Créer la commande** enregistre explicitement les données ; **Annuler** demande confirmation. Vous pouvez ajouter une autre prothèse à une commande non livrée et non facturée.

Le catalogue propose des fabricants, gammes et séries. Les suggestions portant une mention de vérification sont des pistes à confirmer sur l'étiquette ou la fiche fabricant ; elles ne représentent ni un article en stock ni un prix. Dans **Stock**, recherchez une gamme, vérifiez la source, complétez le produit réellement acheté, puis confirmez ses unités, lots et quantités. Le code-barres peut aider à retrouver un article ; une donnée externe doit être vérifiée avant d'être enregistrée. Les coûts affichés sont des estimations lorsque les recettes et prix locaux sont renseignés. La consommation réelle se confirme séparément.

## Fichiers et aperçu 3D

Ouvrez une commande puis **Dossier numérique**. Tous les scans, photos, documents et projets liés à cette commande se retrouvent ici. **Ajouter des fichiers** ouvre le classement et l'association à la commande ou à une prothèse. Les anciens dossiers de travail sont consultables dans le même panneau ; **Enregistrer une copie** les inscrit dans le dossier vérifié sans supprimer l'original. Les révisions sont conservées et les variantes concurrentes nécessitent un choix explicite.

Pour un fichier STL, PLY ou OBJ pris en charge, sélectionnez **Voir en 3D**. Les commandes communes au dossier et à la boîte numérique permettent de tourner, déplacer, zoomer, ajuster la vue et choisir face, côté ou dessus selon les axes du fichier. L'aperçu est indicatif : ces axes ne sont pas des orientations cliniques, et les unités et l'alignement ne sont pas établis. Un fichier invalide ou trop volumineux affiche la raison de l'échec et reste intact. BLEND s'ouvre dans Blender externe, pas dans cet aperçu.

## exocad / DentalCAD

Depuis le dossier numérique, un administrateur ou technicien peut choisir **Préparer la référence technique (JSON)** pour créer une copie lisible des données de la prescription. Ce JSON Novalab n'est **pas** un fichier importable dans DentalCAD. Vérifiez le cas dans Novalab, préparez manuellement le projet dans l'installation DentalDB/DentalCAD du laboratoire, puis associez ses fichiers exportés à la commande avec **Ajouter des fichiers** ou **Comparer un fichier** pour une nouvelle révision. La lecture DentalDB et la copie sélective de champs sont accessibles depuis les paramètres et la réception, avec contrôle humain. Ne modifiez pas directement la base DentalDB en dehors du logiciel du fabricant.

Une transmission directe vers DentalCAD reste en attente d'une interface documentée et d'un essai sur la version réellement installée (Elefsina 3.2 ou Galway 3.0). La détection d'un exécutable seule ne valide pas cette capacité.
Un administrateur peut ouvrir **Vérifier les logiciels CAO installés** depuis le dossier de commande pour examiner la détection et la configuration locale. Cette vérification se fait normalement une fois, avant le travail quotidien.

## Blender

Dans le dossier numérique, choisissez un fichier compatible puis **Ouvrir une copie dans Blender**. Indiquez une installation de confiance. Novalab crée un dossier de travail distinct ; le fichier source reste inchangé. Dans Blender, utilisez le panneau **Novalab → Envoyer à Novalab**. Revenez dans Novalab, choisissez le format envoyé, examinez le retour et confirmez son enregistrement comme révision. Un changement de format ne prouve ni l'équivalence géométrique ni les unités. Les dépendances externes des projets BLEND ne sont pas transférées automatiquement.

## Mise à jour

Dans les paramètres, choisissez le canal stable ou développement puis **Vérifier les mises à jour**. Une mise à jour normale utilise une publication GitHub avec installateur et SHA-256 ; une simple compilation réussie ne crée pas de mise à jour disponible. Sauvegardez vos données avant d'installer un nouveau jalon.

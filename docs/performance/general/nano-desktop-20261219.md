# Nano en fenêtre et en chat direct — 19 décembre 2026

## Ce que mesure le compteur

Le débit de décodage décrit la production des tokens après le premier. Un tour Agent comprend aussi le chargement du modèle, la lecture du contexte, les appels d’outils et les phases de lecture qui les suivent. Dans les huit tours Nano du Lab examinés, le compteur vient du moteur. Le dernier tour comportait 13 appels d’outils, 2 822 tokens produits, 19,65 s jusqu’au premier token moteur et 16,59 tok/s en décodage.

Les huit tours utilisaient **Henk0o 2,045 bpw**. Le [résultat CLI à 20,55 tok/s](../../modeles/nemochonk.md) concerne **turboderp SC 2,12 bpw**, 26 tokens d’entrée, 64 sorties et un décodage glouton. Les deux moteurs portent le numéro 3.0.1, mais seul le binaire de développement de cette comparaison contient les changements SC de l’essai 58. L’application 3.0.4 installée contient le moteur 3.0.0 et son pointeur de mise à jour désigne le 3.0.1 publié. Aucune installation n’a été remplacée.

## Sauvegarde et affichage

L’envoi enregistre toujours le message utilisateur et le marqueur d’interruption avant de démarrer la réponse. Quand seuls des fragments ont suivi, [`autosave`](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/apps/MLXL3Rune/src/main.rs) écrit un [fichier temporaire de reprise](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/apps/MLXL3Rune/src/store/stream.rs) à côté de l’historique. Il contient le message en cours, ses étapes, le contexte et l’empreinte SHA-256 de la sauvegarde complète. Au démarrage, la reprise vérifie cette empreinte, les identifiants, le rôle et les préfixes des textes. Elle conserve le statut interrompu sans renvoyer de requête.

Une édition de brouillon, une autre modification de l’espace de travail, la fin de la réponse, la mise en veille et la fermeture suivent le chemin complet. Le même chemin prend le relais en cas de doute sur le fichier de départ, d’échec de la sauvegarde partielle ou de dépassement de 8 Mio. Un ancien Desktop ne lit pas le fichier de reprise. Après un incident, rouvrir d’abord la version qui l’a créé.

Les fragments s’ajoutent aux chaînes existantes. L’effet de fondu se limite aux 128 premiers octets de chaque partie en cours. Les fonds animés par le compositeur Rune restent fixes pendant la génération. Le rythme de publication du texte reste à 33 ms au plus par lot, avec publication immédiate après un silence. Une interface occupée peut retarder l’affichage effectif.

## Comparaison Agent

Apple M5, 24 Gio, batterie, MLX 0.32.2, pi 1.8.0, moteur publié 3.0.1, checkpoint Henk0o `9ae5d759dc913e1477eb2f6b006c8bad473cc962`. Le banc privé utilise la boucle de la fenêtre Rune, sans mises à jour ni découverte de modèles. Il fournit un historique synthétique de 232 conversations (19,58 Mo), le préréglage Nano, une graine de 37 et un contexte maximal de 131 072. La consigne demande de lire une fois un fichier local, de recopier son code puis d’expliquer en deux phrases la formation d’un arc-en-ciel. Seul l’outil de lecture est disponible.

Le contrôle sans fenêtre H traite les événements et les échéances de pi sans la boucle `poll` de Desktop. A lance la fenêtre avant correctif, B après correctif. La mesure « prêt » va de l’envoi à l’événement `Ready`. Le premier token est chronométré à partir du démarrage de la requête ; les compteurs moteur et client ont des origines distinctes. Les durées de sauvegarde mesurent le blocage sur le fil de la fenêtre, hors envoi et sauvegarde finale. Les intervalles `frames` du banc décrivent les appels à `poll`, sans mesure de présentation des pixels à l’écran.

La qualification H0/A0/B0 a donné le même texte et la même réflexion (empreintes SHA-256), 4 096 tokens initiaux, 4 389 évalués sur les deux appels, 3 968 réutilisés et 384 générés. Les trois passages de qualification sont exclus des répétitions. Sur B0, les 21 sauvegardes pendant le flux étaient partielles. Les traces locales, empreintes et limites sont répertoriées dans [le journal, essai 59](../../research/2026-12-19/rune-mesures-nano-sur-macos.md#rune-20261219-59--écart-fenêtremesure-nano).

| Qualification | Prêt (s) | Premier token moteur / client (s) | Décodage (tok/s) | Sauvegarde médiane (ms) | Temps cumulé en sauvegarde (ms) |
|---|---:|---:|---:|---:|---:|
| H0 sans fenêtre | 1,17 | 20,90 / 21,20 | 20,57 | — | — |
| A0 avant | 1,17 | 24,23 / 24,51 | 16,58 | 32,88 | 709 |
| B0 après | 1,20 | 24,57 / 24,88 | 16,69 | 5,06 | 130 |

**Contrôle après chauffe, ordre B1 puis A1.** Les 21 sauvegardes ont bloqué la fenêtre pendant 109 ms au total après correction contre 697 ms avant. La médiane par écriture est passée de 32,01 à 5,13 ms. Sur les dernières tranches de cinq secondes, le 99ᵉ percentile des intervalles de la boucle est descendu d’environ 58 à 34 ms.

Le débit moteur de cette paire (16,71 après, 16,87 avant) ne confirme aucun gain de décodage. Le premier token moteur est arrivé après 24,30 s contre 24,70 s et le tour a duré 51,31 s contre 51,50 s. Les contrôles séparés avec curseur fixe et avec animation limitée à 10 Hz ont tous deux donné 17,1 tok/s. À 10 Hz, le texte risque d’attendre 100 ms entre deux mises à jour. La limite reste donc à 30 Hz. L’essai a été arrêté à 20 % de batterie après une paire mesurée. La cause de l’écart résiduel avec la boucle sans fenêtre reste à isoler.

## Diagnostic de l’écart de décodage (essai 60)

Le banc lance la même commande `nemo` que l’essai 58a avec le moteur du bundle Chat. Le texte de la sonde va dans un fichier. La fenêtre attend le chargement du modèle ; elle ne reçoit ni les tokens de la sonde ni de demande de sauvegarde. Chaque résultat retenu correspond aux 64 identifiants de tokens et aux octets de la référence. Ensuite le processus lance le bridge et vérifie la réponse à la question sur Paris dans la fenêtre. Les durées de chargement de ce montage incluent la sonde et ne représentent donc pas un démarrage utilisateur.

| État pendant la sonde | Décodage SC 2,12 (tok/s) |
|---|---:|
| Sans fenêtre | 20,61 |
| Fenêtre active | 16,63 |
| Même fenêtre, moteur lancé séparément | 16,73 |
| Affichage limité à 1 Hz | 16,78 |
| Rendu logiciel | 16,81 |
| Sans fenêtre, horloge CoreVideo active | 20,75 |
| Fenêtre suspendue dès le lancement, avant vérification du premier plan | 20,90 |
| Fenêtre suspendue **après** passage au premier plan | 16,67 |

Ce dernier contrôle change l’interprétation du premier : le processus de la fenêtre a beau être arrêté, macOS continue à composer l’écran. La charge CPU de WindowServer observée pendant le décodage passe de 32 à 46 % et l’utilisation du tiler GPU de 2 à 16 %. Ces deux compteurs concernent la machine entière. Ils ne permettent pas d’attribuer cette activité à une application en particulier.

### Pourquoi la transparence intervient

L’accueil Graphite pouvait afficher son fond animé sur une couche Metal indépendante, placée derrière le texte et les commandes. Pour la laisser voir, Desktop demandait une surface transparente à Rune à la création de la fenêtre. Cette option restait active pour les autres thèmes et pendant la conversation, même lorsque le fond était entièrement rempli.

Sur l’écran Retina du M5, le coût observé augmente avec la surface transparente. Les trois tailles testées ont donné 18,83 tok/s à 1 640 × 1 200 pixels, 16,80 à 2 360 × 1 560 et 15,34 à 3 024 × 1 726. **À 2 360 × 1 560**, le même exécutable avec la seule option de transparence désactivée donne 20,00 puis 20,22 tok/s. Cette exploration sur batterie a servi à choisir le correctif. Le dernier témoin transparent (16,62) a été lancé après branchement sur secteur.

La [fenêtre principale](https://github.com/0xZKnw/trellis/blob/bc0dff5bab2745eb86b1b15cdc264600f15041ba/apps/MLXL3Rune/src/home_layer.rs) est désormais opaque par défaut. Graphite utilise le compositeur Rune déjà disponible pour dessiner sa texture. Le thème, la taille et la cadence de publication du texte sont conservés. Pour reproduire le fonctionnement précédent, lancer le processus avec `MLXL3_RUNE_NATIVE_HOME=1`. Cette option de diagnostic s’applique à toute la durée de vie de la fenêtre. L’effet sur la consommation de l’accueil Graphite seul reste à mesurer.

### Contrôles sur secteur

Les variantes T (transparente) et O (opaque) passent par le même binaire instrumenté et les mêmes appels de production à `window_options`, `view`, `poll` et `send`. Le banc utilise une seule fenêtre et ne démarre pas le raccourci global, la découverte de modèles ou les mises à jour. En lancement normal, le panneau de recherche rapide garde ses propres options. Rune copie celles de la fenêtre principale dans `WindowSpec::from_app`.

Les contrôles H sans fenêtre servent à vérifier la sortie et à situer le débit. Ils appliquent les événements sans construire l’interface. Les mesures de premier token sont celles du moteur ; la colonne « prêt » est mesurée séparément. Chaque passage démarre un nouveau processus avec une conversation neuve dans un historique synthétique. Le cache de fichiers macOS peut rester chaud.

**Agent Henk0o 2,045 bpw, moteur publié 3.0.1.** Même tour que l’essai 59b, avec une lecture de fichier et 384 sorties. Toutes les empreintes des réponses et des réflexions correspondent à H0. Les nombres de tokens évalués et réutilisés sont identiques. La qualification a donné 19,71 tok/s sans fenêtre, 15,85 avec transparence et 19,88 en opaque. Voici les trois passages suivants, dans l’ordre :

| Fenêtre | Prêt (s) | Premier token (s) | Entrée (tok/s) | Décodage (tok/s) | Tour (s) |
|---|---:|---:|---:|---:|---:|
| Transparente T1 | 1,16 | 24,44 | 155,07 | 16,21 | 52,37 |
| Opaque O1 | 1,23 | 21,47 | 175,41 | 19,87 | 44,66 |
| Transparente T2 | 1,22 | 24,80 | 153,38 | 16,47 | 52,25 |

Le tour opaque gagne environ 7,6 secondes face aux deux témoins. Le nombre de reconstructions de la vue reste comparable (426, 427, 427), tout comme la sauvegarde médiane (5,15 à 5,45 ms). Le gain observé concerne le traitement du contexte et le décodage. La latence de chargement reste voisine de 1,2 seconde. Ce pilote comporte un seul passage opaque après qualification.

**Chat turboderp SC 2,12 bpw, moteur de développement 3.0.1.** La question de l’essai 58a sur la formation d’un arc-en-ciel passe ici par le bridge : 38 tokens avec le gabarit de conversation, 64 sorties, température zéro, réflexion désactivée. Les 18 réponses, qualification comprise, ont exactement le même texte. Le chronométrage du décodage couvre les 63 intervalles après le premier token.

| Variante après qualification | Passages | Prêt (s) | Premier token (s) | Décodage (tok/s) | Durée moteur (s) |
|---|---:|---:|---:|---:|---:|
| Transparente | 7 | 2,89 | 2,68 | 16,22 | 6,59 |
| Opaque | 6 | 2,88 | 2,30 | 20,00 | 5,47 |
| Sans fenêtre | 2 | 2,93 | 2,45 | 19,26 | 5,74 |

Médianes sur secteur, dans l’ordre H, T, O, T, O, T, O, T, O, T, O, T, O, T, H. Les six passages opaques (19,42 à 20,18 tok/s) sont chacun plus rapides que leurs deux témoins transparents voisins (15,88 à 16,40 tok/s). Le débit médian gagne 23,3 %. Les deux contrôles sans fenêtre situent l’ordre de grandeur. La comparaison ne permet pas de conclure que la fenêtre accélère le moteur. Ces résultats portent sur le M5 24 Gio, macOS 27.2 et l’écran Retina intégré. Les conversations longues avec plusieurs outils demandent des mesures distinctes.

Le [journal de l’essai 60](../../research/2026-12-19/rune-mesures-nano-sur-macos.md#rune-20261219-60--isoler-le-ralentissement-du-moteur-lancé-sous-macos) indique les commandes, les contrôles d’identité, les essais interrompus et les chemins des traces locales.

## Utiliser le chat direct

Pour une question qui ne demande aucun outil, la variante locale **Trellis Chat Nano** charge le moteur SC avec le modèle 2,12 bpw par le bridge de Desktop. Elle utilise le chemin de conversation existant de Rune sans le programme pi. Les outils de l’Agent restent dans **Trellis Local**. Fermer une fenêtre et quitter l’application qui détient le modèle avant de passer à l’autre variante.

Les copies corrigées sont dans `build/nano60/`. Ouvrir la variante Chat depuis le Finder à son emplacement de construction. **Conserver `build/nano59/Chat`** : son registre local contient une copie APFS du snapshot SC `df4cf9ec9e3922fc3b4ec87c92054971679649f3`. Les fichiers ordinaires évitent que l’import du cache Hugging Face ne compte que les octets des liens symboliques. Le profil de lancement macOS du Chat pointe vers ce chemin absolu et un historique distinct dans `~/Library/Application Support/local.trellis.nano59.chat/`. Lancer le binaire interne directement depuis un shell ne charge pas ce profil.

Pour reproduire un test court, partir d’une nouvelle discussion, sélectionner l’effort de réflexion **Aucun** et mettre la température à zéro. L’effort automatique de Nano est élevé. Une conversation plus longue conserve ses messages, ses instructions et ses documents ; SC réévalue le contexte séquentiellement. Le chat direct réduit le contexte initial lié aux outils, sans accélérer le traitement de chaque token d’entrée.

Le contrôle fonctionnel de la fenêtre instrumentée avec le moteur du bundle Chat a retrouvé la réponse exacte du bridge à « Quelle est la capitale de la France ? ». Sur ce passage unique, le modèle était prêt en 3,37 s et le premier token est arrivé 3,18 s après la demande. Les 25 tokens d’entrée et 9 de sortie, l’historique relu et l’arrêt du moteur ont été vérifiés. Huit intervalles de décodage ne permettent pas d’estimer un débit soutenu. Le lancement par le Finder reste à vérifier.

# Trellis sur Apple M5, bilan de la migration Blood

## Build 8 du 26 décembre 2026

**L’agent continue après une erreur de lecture.** Sur le build 7, ouvrir un exécutable avec l’outil texte mettait fin au tour et faisait perdre au modèle les résultats du lot. Le pilote conserve maintenant un résultat par appel, dans l’ordre. Le [détail de l’erreur](../../../desktop/workbench/agent-recovery.png) reste sur la ligne de l’outil. L’image illustre une scène synthétique.

- **Avec LFM3 v2 5 bpw** sur `f5b94a4`, le modèle a lu un texte, rencontré un fichier binaire, puis lu le second texte. Il a retrouvé les deux références et le jour demandés en signalant le binaire. C’est un essai réel du correctif avec le moteur du build 7. Les derniers changements du pilote ont été vérifiés sur CPU.
- **À la limite par défaut**, sept lectures réussissent et la huitième porte sur un fichier binaire. Le [pont de test](../../../../desktop/app/engine/agent_recovery_tests.blood) vérifie que la neuvième requête contient les sept résultats et le diagnostic, sans déclaration d’outil. Il renvoie une réponse de test. L’enregistrement et la réouverture préservent les huit lignes et la réponse.
- Si le moteur signale un lot tronqué, **aucun appel de ce lot ne part**. Une réponse vide après un outil ou un appel coupé peut entraîner une nouvelle demande par étape. Un mauvais nom ou des paramètres de commande mal formés peuvent être corrigés une fois par tour. L’arrêt manuel, les autorisations, la garde des répétitions et le nombre maximal de tours restent prioritaires.
- Le **flou de la barre latérale** suit le trait pendant l’animation. Sur le processus de test qui écrit encore 2 120 000 octets après fermeture de son entrée, les huit sorties aboutissent dans le délai de deux secondes, contre zéro sur huit auparavant. [Mesures individuelles](data/transport/graceful-eof.jsonl).
- Les [19 contrôles CBMC](../../../../tools/proofs/README.md) totalisent 4 904 propriétés et 413 objectifs de couverture atteints. Le nouveau contrôle vérifie l’ordre des appels et la position de reprise après une commande asynchrone, pour des lots d’un à huit appels et un déroulage de neuf. Il suppose des permissions stables et la fin des commandes. Il ne garantit pas les effets externes d’une commande ni l’absence d’une nouvelle demande du modèle dans un autre message.

Le candidat `f0a44b82` de Blood est intégré à Trellis `fdce143f`. Le clone isolé a compilé le bureau, le serveur et le moteur avec Blood 0.0.23 et les dépendances épinglées. Validation locale sur CPU en priorité basse, sans lancement de l’application.

- 589/589 tests du bureau sous garde, 101/101 du serveur, 11/11 de la mise à jour sous ASan, 11 tests du paquet et 4 tests couvrant les 91 fichiers de référence. Les tests optatifs avec matériel et poids réels restent désactivés dans ces suites. Les 12 scénarios de reprise, dont la réouverture, passent sous garde, ASan et UBSan.
- Les trois exécutables de l’application signée localement ne lient que des bibliothèques système, 30 dépendances au total. Comparaison exacte des exécutables après montage en lecture seule et après installation à 20 h 14 UTC. Le code du moteur et du serveur est identique au build 7, les différences de fichiers se limitent à l’identifiant Mach-O et à la signature. L’icône du build 7 est réutilisée. Les cinq polices générées diffèrent uniquement par l’horodatage et la somme de contrôle.
- Image disque locale `Trellis-Blood-v0.1.0-b8-Apple-Silicon.dmg`, 11 969 656 octets, SHA-256 `d7bd9c1c3813e2fe874b801736b4a712e7179f6efdadfbf12f6588d477ce7ee5`. Exécutable `trellis`, 6 395 440 octets, SHA-256 `2d3b2455b380dc5aa17c866d0f43ea9f053854438dfbd937ebdb31d04019cd72`. L’image est destinée aux essais locaux. Aucune version n’a été publiée.

Les [essais N117 à N119](EXPERIMENTS.md#n117--synchronisation-de-la-largeur-envoyée-à-appkit) donnent les régressions reproduites et les bornes. Le bilan qui suit conserve les mesures du build 7 et de ses prédécesseurs.

## Bilan du build 7 en 30 secondes

- **Application** — le build local 7 réunit le bureau, le serveur, la conversion native et le moteur Metal sous Blood 0.0.23. Les deux historiques sont réunis dans [la PR Trellis #331](https://github.com/0xZKnw/trellis/pull/331). L’import d’un ancien profil est facultatif. Les deux applications ont des identifiants distincts. Aucune release n’a été publiée.
- **Muse Glimmer** — avec le même prompt de 642 jetons, TensorOps ramène le premier jeton de **14,50 à 4,72 s** et le tour de **32,13 à 22,57 s**. Sur un autre test de 508 jetons, le travail précédent sur Mul1 porte le décodage ordinaire de **3,86 à 6,93 jetons/s**. Ces deux changements ont été testés séparément. DFlash2 est disponible avec le brouillon compatible.
- **Qwen4 et Cyber-Frost** — cinq paires par modèle, texte de 523 jetons et 128 sorties. Le vérificateur accéléré passe de **28,02 à 37,21 jetons/s** sur Qwen4 MTP1 et de **26,42 à 32,75** sur Cyber-Frost MTP3. Les médianes des gains appariés sont de **32,13 % et 27,44 %**. Qwen-Image Turbo passe de **42,07 à 27,72 s** sur 512 × 512 et huit étapes, avec des PNG identiques.
- **Fiabilité** — des divergences de jetons, une lecture d’état futur dans Muse, la perte de pièces jointes à l’import et un échec d’envoi de photos ont été reproduits puis corrigés. Le serveur a tenu 30 minutes, 5 604 requêtes et 2 802 paires concordantes sans échec.
- **Limites** — les poids absents restent hors périmètre. Un contexte déclaré de 1 048 576 positions ne garantit pas qu’un million de jetons tiennent dans 24 Gio. La qualité des réponses et la vitesse ne sont pas garanties identiques à Rust sur toutes les entrées.

La campagne part de `41377d7f` (Blood 0.0.22). Le build 7 correspond à `acc44107` dans le dépôt de transition et à `9b6afcc0` sur la branche de migration (Blood 0.0.23). Les [tableaux par modèle](RESULTS.md) donnent les révisions binaires, les mesures à froid et à chaud, les p95, l’acceptation, les durées de cycle et les ressources. Le [journal détaillé](EXPERIMENTS.md) inclut les régressions, les échecs et les témoins. Chaque essai précise les deux révisions comparées. Les gains mesurés séparément ne s’additionnent pas.

## Utilisation

Le [guide de compilation](../../../BUILD_AND_LICENSES.md) documente le compilateur et les dépendances épinglées. L’application s’appelle `Trellis Blood.app` et garde son propre profil. Les anciennes installations et les poids en place restent utilisables. Un profil existant peut passer à **Atelier** dans les réglages d’apparence. Utiliser **Ouvrir un dossier** pour donner un projet à l’agent. Les outils autorisés y sont exécutés automatiquement. La commande shell s’exécute avec les droits du compte si elle est activée. La [bulle de réflexion](../../../desktop/workbench/thinking.png) affiche les trois dernières lignes et se [déplie au clic](../../../desktop/workbench/thinking-open.png). [Aperçu de l’accueil](../../../desktop/workbench/home.png).

L’import facultatif se fait au premier démarrage avec `TRELLIS_IMPORT_RUST_HISTORY=1`. À la moindre pièce jointe non représentable, il s’arrête sans publier une copie incomplète. Les originaux ne sont ni déplacés ni modifiés. Un historique Blood existant ou ses fichiers de récupération empêchent l’import. Les profils de qualification sont jetables. Le paquet est signé ad hoc pour les contrôles locaux. Il n’a pas été notarié.

## Corrections et contrôles

| Reproduction | Cause et correction | Vérification |
| --- | --- | --- |
| LFM3 v2 5 bpw, code de 516 jetons, divergence au 123ᵉ jeton | Ordre de réduction différent entre vérification en lot et AR. `66f2f5d` aligne les calculs concernés. | N02, logits Metal, signatures de texte et de code sur les deux quantifications et contrôle des accès. |
| Qwen4, ajout en milieu de bloc et reprise MTP après rejet | État QSA partiel et arithmétique différente de la cible. `53115cd` et `a788215` corrigent les deux causes. | N05, N06 et N78, comparaison des scores et des octets de cache sur les deux modèles. |
| Échec de liaison Metal ou chargement MTP interrompu | Encodeur encore actif et pipelines non libérés. `7c5db44` et `6a7086d` ferment les ressources sur erreur. | N04 sur M5, N61 avec échecs d’allocation injectés. |
| Muse, fenêtre glissante et fin de bloc de vérification | `bab47d3` exclut les lignes à venir. `c12a15a` supprime le bonus impossible à émettre quand le budget est épuisé. | N80 et N94, tests du cache et budgets exacts de 1 à 15. |
| Muse DFlash2, document de 127 fiches | Débordement du demi-flottant de la projection descendante de l’assistant. `3126ddb` étend l’exposant sur les valeurs concernées. | N88, le document qui échouait retourne la signature de la cible AR. |
| Nano, tirage avec pénalités et spéculation | Historique et filtres de la loi cible désalignés. `ba87a90` et `96398d5` corrigent les filtres et valident le tirage par la cible. | N25 et N30 avec les deux variantes. Le MTP reste facultatif. |
| Téléchargement partiellement repris ou réparation interrompue | `5f8e2e5` valide la réponse HTTP complète. `1a606c8` restaure la version antérieure en cas d’échec. | N11 et essais de téléchargement local sur profils jetables. |
| MCP, rejeu d’un outil ou annulation entre deux appels | `9e32111` évite le double appel et `194d210` vérifie l’annulation avant le suivant. | N95 et N96. Un appel synchrone déjà engagé peut encore aller à son terme. |
| Import du bureau Rust avec texte de 256 Kio ou image de 8 Mio | Le champ de composition imposait des limites différentes du format enregistré. `cfb90b8` valide la copie entière avant publication. | N103, import et réouverture sur données synthétiques, dépassement d’un octet, ASan et UBSan. |
| Photo restaurée dans un chat ou transmise avec `run --image` | `963790c` adapte la limite du transport et `d644172` place les marqueurs et ordonne les images des tours précédents. | N104 et N106, cas de taille limite, historique et reprise du processus. |
| Clone isolé sans ancien dépôt Rust | `abe7c17` prépare la base Blood avant contrôle figé. `ffb4545` et `5ea576b` partagent le verrou GPU à la demande. | N101 et N108, processus concurrents, import sans écriture et CI sur des clones neufs. |
| LFM3 duplique le début d’un message autour de `</think>` | `57de96f` corrige la séparation au niveau des jetons. `eca2cf0` reconnaît les doublons historiques exacts et sans ambiguïté. | N110, même salutation avec et sans brouillon, interruption suivie d’une nouvelle requête. |
| Balises non filtrées sur Nano et Qwen4 | `a8c0db0` rétablit les canaux par ID de jeton. `db7951d` applique le réglage de raisonnement aux familles compatibles. | N111, coupures de flux et calcul réel sur Nano, Qwen4 et Cyber-Frost. |
| Appels d’outils et réponse visible confondus | `153e0fa` enregistre les événements sans les rejouer. `be804e4` affiche le texte et les appels dans l’ordre. | Rendu Metal hors écran, clics simulés à 820, 980 et 1 440 points, variantes claires et sombres, lots et annulation. |
| Muse ne lit pas le fichier demandé en mode projet | `685f545` aligne le gabarit et le rejeu ATEM sur le moteur. `ebd85bc` distingue le destinataire d’un exemple de celui d’un appel. | N111, refus des exemples sans destinataire confirmé. Lecture réelle en AR et avec assistant. |
| Nouveau profil Muse à 8 192 sans accélération effective | `d2b9fdb` demande la limite du modèle et les réglages gloutons pour une première sélection. Les réglages personnalisés sont conservés. | 1 048 576 positions négociées avec le brouillon. 184 entrées et 547 sorties pour le calcul, puis 1 313 entrées et 79 sorties pour le dernier tour de projet. |
| XML affiché à la place de la réponse en fin d’appel | `87cc826` demande une reformulation unique pour l’appel vide dont le nom contient une commande. Aucun nom mal formé n’est envoyé au shell. | N114, erreur reproduite sur flux déterministe. Dans le projet jetable, LFM3 a listé puis lu trois fichiers et répondu avec la référence attendue. |
| Ouverture saccadée des panneaux et découpe sous le bouton vert | `2a18951`, `d761a83` et `297ebc7` animent les panneaux et les contrôles. `acc44107` prolonge le rail derrière les trois boutons et maintient son fond pendant la transition. | N113, N115 et N116, rendu hors écran avec données synthétiques, horloge simulée, clics et accessibilité. Le nombre d’images par seconde sur écran physique n’est pas mesuré. |

## Serveur et modèles réels

Le [test d’endurance](data/api/http-soak-30min-summary.jsonl) concerne le paquet signé de migration `12d65353`. Deux clients interrogeaient le même serveur local avec LFM3 v2, 5 bpw, moteur Metal sans assistant, contexte 2 048 et 32 jetons maximum. Les trois routes ont chacune répondu à 934 requêtes complètes et 934 en flux. Sur 1 802,071 s, la médiane observée est de 372 ms et le p95 de 848 ms. Pas de redémarrage, d’écart entre les deux modes, d’augmentation du nombre de descripteurs ou de processus restant après l’arrêt. L’empreinte en fin d’essai a augmenté de 32 Kio côté serveur et de 48 Kio côté moteur. Ce résultat porte sur cette durée et cette charge.

Le [test de projet](../../../../desktop/app/engine/agent_live_tests.blood) utilise un dossier jetable. Le modèle doit d’abord répondre à un calcul en français, puis retrouver une référence uniquement présente dans un fichier, avec lecture enregistrée par le bureau. LFM3 5 bpw, Nano turboderp, Qwen4, Cyber-Frost et Muse ont réussi les deux étapes. La réflexion peut être vide pour un appel direct. Les essais Qwen utilisent un budget explicite de 10 240 Mio pour la résidence des experts, après arrêt du premier essai sous pression mémoire. Les modèles et dimensions sont donnés en N111. Ces essais de correction ne sont pas des comparaisons de débit.

## Comparaison de Muse Glimmer avec Rust

Modèle cible EXL3 Mul1 à 3,0 bpw, assistant EXL3 à 3,0 bpw, DFlash2 de largeur 15, TensorOps, température 0, pénalité de répétition 1 et contexte déclaré de 1 048 576 positions. Référence Rust [PR 329](https://github.com/0xZKnw/trellis/pull/329) avec le [correctif 330](https://github.com/0xZKnw/trellis/pull/330) à `ed21c13e`. Les valeurs ci-dessous viennent du [passage Rust](data/muse/mbspec1-live2.jsonl) et du [passage Blood](data/muse/mbspec3-bd.jsonl). Chaque cellule double est dans l’ordre Rust puis Blood. Chaque ligne est une observation par moteur, dans des passages distincts. L’essai initial comprend le démarrage des chemins de calcul. Il n’y a ni médiane de paires ni classement de vitesse à déduire de ces lignes.

| Charge | Entrée / sortie | Préremplissage en jetons/s | Décodage en jetons/s | Premier fragment en s | Premier texte visible en s | Total en s | Acceptés / proposés |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Budget 64, effort maximal | 153 / 64 | 79,56 / 76,59 | 11,04 / 28,31 | 5,95 / 2,25 | aucun / aucun | 8,31 / 4,23 | 53 / 141 |
| Budget 64, effort faible | 153 / 28 | 143,49 / 126,87 | 32,97 / 33,48 | 1,28 / 1,42 | 1,68 / 1,82 | 1,89 / 2,01 | 25 / 60 |
| Code | 184 / 85 | 145,58 / 145,24 | 51,43 / 52,45 | 1,48 / 1,47 | 2,69 / 2,67 | 2,90 / 2,87 | 78 / 120 |
| Français, premier tour | 181 / 83 | 143,06 / 142,95 | 26,71 / 26,99 | 1,49 / 1,48 | 4,13 / 4,10 | 4,34 / 4,30 | 69 / 225 |
| Français, deuxième tour | 211 / 140 | 131,73 / 126,92 | 20,37 / 19,95 | 1,83 / 1,88 | 8,43 / 8,63 | 8,43 / 8,63 | 107 / 495 |
| Appel météo simulé | 670 / 73 | 151,70 / 132,72 | 44,40 / 53,02 | 5,02 / 5,29 | 5,43 / 5,73 | 6,04 / 6,41 | 68 / 90 |
| Reprise après annulation | 163 / 64 | 135,17 / 122,34 | 30,93 / 29,01 | 1,42 / 1,56 | 3,04 / 3,29 | 3,24 / 3,50 | 58 / 150 |

Ces sept séquences ont les mêmes empreintes de jetons et de texte final. L’appel météo a les mêmes arguments utiles mais des enveloppes différentes. Les cinq dernières lignes utilisent un plafond de 256 jetons et l’effort faible. La réflexion peut occuper tout le budget, comme à la première ligne. Le premier fragment est mesuré depuis le client et peut contenir de la réflexion. Le chronométrage interne du premier jeton est conservé séparément dans `ttft_ms`. Les budgets, le nombre de blocs et les relevés de mémoire de chaque passage figurent dans les traces.

**Document long.** Les deux premiers essais avec brouillon ont échoué sur 4 569 jetons. Après correction du dépassement de capacité dans la dernière projection de l’assistant, [Blood](data/muse/mpbdoc4.txt) produit les 72 jetons de la référence Rust sans brouillon, empreinte `653de05c4769d017`, avec 65 propositions acceptées sur 120. Le préremplissage prend 41,28 s à 110,69 jetons/s et le décodage atteint 32,03 jetons/s. Le premier texte visible arrive à 41,62 s et le tour finit à 43,50 s. Rust sans brouillon termine en 37,57 s à 159,64 jetons/s en préremplissage et 7,94 en décodage. Le préremplissage reste un point faible sur cette charge.

**Application.** La sélection neuve de Muse règle le contexte au maximum et active le chemin glouton compatible avec l’assistant quand il est installé. Un profil personnalisé reste prioritaire. Le contrôle N111 a négocié 1 048 576 positions puis vérifié un calcul et la lecture réelle d’un fichier avec 128 puis 10 blocs de brouillon. Le plus long prompt documenté ci-dessus contient 4 569 jetons. La capacité complète en mémoire sur cette machine de 24 Go reste à mesurer. Les essais N112 interrompus en présence d’activité concurrente restent exclus de toute comparaison de vitesse.

## Ce qui reste lent ou incomplet

- **LFM3** — les variantes de lecture du brouillon et les accumulations du vérificateur de N39 donnent de petits écarts de signes différents selon l’entrée. Les quatre variantes de N77 ont aussi été écartées. Dans N105, reprendre au dernier multiple de 128 réutilise 3 712 jetons sur 3 852 pour une graine, sans progrès sur l’autre. Le rappel strict des trois codes ensemble reste à 0/2. Le prototype demanderait 5 988 352 octets supplémentaires en permanence. Il reste hors du produit.
- **Nano** — le MTP1 initial sur le texte de 514 jetons passe de 23,84 jetons/s en AR à 13,64 en MTP1 sur turboderp. La projection K2 modifiée dans N49 n’apporte pas un gain reproductible. Voir les [contrôles du tirage](data/nano/nano-sampler-acceleration.txt). La bonne prochaine mesure consiste à séparer les lectures d’experts des temps de calcul sur un même lot de requêtes.
- **Qwen4** — l’accélération de N60 améliore le décodage. Le premier jeton sur le texte de 523 jetons varie de +1,11 % pour Qwen4 et +0,08 % pour Cyber-Frost. Aucun gain de préremplissage n’est revendiqué pour ce changement. Le MTP reste un choix par modèle et par tâche.
- **Qwen-Image** — le prototype N102 à huit groupes SIMD allonge la médiane de 27,017 à 27,821 s, malgré l’identité des six PNG. Le GPU était occupé avant chaque mesure. L’expérience ne permet pas de quantifier une régression intrinsèque et le code n’a pas été retenu.
- **LFM2.5** — les [mesures par taille de lot](RESULTS.md) montrent une latence nettement inférieure à Rust sur huit textes courts et supérieure sur huit textes longs. La qualité du classement mesurée est conservée. Le profil de l’attention longue reste prioritaire.
- **Muse** — le premier jeton d’un long document reste un poste de coût majeur. Un test à 64 jetons avec effort maximal peut utiliser tout son budget en raisonnement. Un débit élevé dans ce cas ne mesure pas la vitesse d’une réponse visible. Les résultats publiés distinguent les deux.

Les vérifications du bureau comprennent des captures hors écran, des tests d’interactions AppKit, un profil local synthétique, les limites des pièces jointes et les tests de relance. Les gestes physiques dans Finder, l’accès réel au microphone et tous les dialogues système ne sont pas couverts. La conversion native 5 bpw et son oracle Rust font l’objet d’un [rapport séparé](../../../PARITY_STATUS.md).

## Taille et reproductibilité des sources

L’[inventaire](../../../../tools/metrics/count_sources.py) lit les instantanés Git sans changement de branche. Il compte les lignes physiques, commentaires et lignes vides compris, et classe le Metal intégré à part. Les tests sont donnés séparément. Le périmètre « maintenu » exclut les dépendances, surcharges de dépendances, données externes, code généré, sources auxiliaires, ancien port Blood annexe et variantes Windows. Documentation, modèles et produits de compilation sont hors inventaire. Les périmètres fonctionnels des deux langages diffèrent.

| Révision | Fichiers inventoriés | Lignes maintenues | Dont Blood | Dont Rust | Dont Swift | Dont Metal¹ | Tests |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Trellis Rust `bc0dff5b` | 1 022 | 264 358 | 0 | 209 516 | 40 472 | 11 846 | 233 786 |
| Blood initial `41377d7f` | 338 | 109 553 | 92 605 | 0 | 0 | 15 178 | 33 898 |
| Blood build 7 `acc44107` | 414 | 115 622 | 97 809 | 0 | 0 | 15 973 | 43 770 |
| Migration Trellis `9b6afcc0` | 414 | 115 623 | 97 810 | 0 | 0 | 15 973 | 43 803 |

¹ Fichiers, en-têtes et lignes de chaînes intégrées. Les 1 840 lignes Objective-C maintenues du paquet de migration couvrent les intégrations système. Les résultats représentent une mesure lexicale, sans estimation du coût de maintenance. Pour la variante de migration, les autres catégories comptent 10 337 lignes de surcharges de dépendances, 1 513 de code tiers, 1 064 auxiliaires, 378 générées et 287 de données externes.

| Artefact | Base, octets | Build 7, octets | SHA-256 du build 7 |
| --- | ---: | ---: | --- |
| Moteur | 5 684 352 | 5 408 592 | `696fbf96f036055280f07320c09cd0d5cc97bbf0d1c6f6f688a9a59af1f93303` |
| Bureau | 6 374 864 | 6 378 848 | `c9073b9483ebf139af984a6796a347147d55a11b938eb52f9ef07d6d490f8c82` |
| Serveur | 1 321 984 | 1 439 312 | `0e175dc84ea689ed7dbf0bbd5beb9a0901bb1d2a056c6e2a7328af24473a2fd1` |
| Application complète² | 26 011 368 | 25 983 743 | Signature ad hoc vérifiée |
| DMG local | — | 11 961 563 | `9f0db89dd814d3991075dc143e3d8c9b69c11ee21bafe71883ac19c1e3b49852` |

² Somme des tailles logiques des fichiers ordinaires, hors liens symboliques. Le DMG est une image locale de test, montée en lecture seule et éjectée après contrôle. Les horodatages et signatures peuvent varier lors d’une reconstruction.

## Vérification du paquet

- Le clone isolé de `9b6afcc0` contient les ressources, les licences et les oracles numériques. Les bibliothèques Blood ont été récupérées aux révisions épinglées. Ni le projet Rust ni le dépôt de transition ne sont présents à côté de ce clone. Les 30 dépendances dynamiques des trois exécutables proviennent du système.
- **Sans modèle** — 551 tests du bureau sous garde mémoire, 101 du serveur, 11 de la mise à jour sous ASan, 11 du paquet et 4 de la migration des fixtures. Les 33 tests ciblés sur le rail, les panneaux, les onglets et le serveur ont aussi été exécutés sous ASan et UBSan dans le dépôt de transition. Les vérifications précédentes ont exercé la réflexion et les outils, dont les cas de flux XML erroné. Ils recouvrent des cas de la suite globale. Une entrée de test qui exige un checkpoint et quitte en l’absence de poids ne valide pas ce modèle.
- **Preuves bornées** — [18 harnais CBMC](../../../../tools/proofs/README.md), 4 879 propriétés et 381 objectifs de couverture atteints. Le contrôle N109 porte sur le préfixe accepté par Muse, 1 à 15 propositions plus l’ancre, déroulage 17, positions jusqu’à 1 048 576. La mutation de la comparaison stricte du budget échoue comme attendu. Le contrôle symbolique couvre 27 contrats CrossHair et 136 cas Z3. Ces résultats portent sur des propriétés précises des sources ou de leurs expressions extraites. Ils n’établissent pas la correction d’un générateur complet, du matériel, de la concurrence ou du rendu des fenêtres.
- **Interactivité et installation** — les essais automatisés du build 7 ont testé les deux registres CLI, la conversion native, la navigation dans les outils, le cache et le flux HTTP. Le test de panne sur processus simulé a donné 36 requêtes, 18 paires appariées, un redémarrage prévu et aucune erreur inattendue. LaunchServices a installé l’application de test, installé le moteur, puis restauré la version antérieure après un échec provoqué, dans trois dossiers jetables.
- **Sources et historique** — 145 commits sur le dépôt de transition entre `41377d7f` et le build `acc44107`. À `9b6afcc0`, la branche de [migration](https://github.com/0xZKnw/trellis/pull/331) contient les 1 958 commits de Trellis et les 261 commits Blood de cet instantané, plus 13 commits d’intégration. Les ajouts documentaires ultérieurs sont hors de ce décompte. Le test d’ascendance et la comparaison de l’arbre ont été effectués localement sur la branche.
- **Temps** — début le 26 décembre à 01 h 17 UTC. Installation locale du build 7 à 19 h 04 UTC, soit 17 h 47 écoulées. L’interruption d’environ huit heures entre 02 h 18 et 10 h 20 UTC laisse environ 9 h 45 de fenêtres de travail et d’attente avant installation. Aucun compteur fiable ne sépare le calcul, la présence active et les autres pauses. La consommation de jetons de la session n’est pas disponible.

## Intégration continue

La [CI de la PR sur le build 6](https://github.com/0xZKnw/trellis/actions/runs/51992176150) à `bb68dea2` a validé ses six tâches et le contrôle de synthèse, dont 346 tests moteur sans poids, les vérifications bornées et les contrats symboliques. Le [contrôle d’attribution](https://github.com/0xZKnw/trellis/actions/runs/51992176167) a également réussi. Ce résultat GitHub précède le changement de rail du build 7. Les résultats pour la tête effective et pour la branche principale sont consultables dans [les exécutions de Trellis](https://github.com/0xZKnw/trellis/actions/workflows/ci.yml).

Les essais ont notamment fait apparaître un accès au répertoire temporaire pendant l’import des contrats et une bibliothèque système manquante dans le test audio du Mac. Les corrections `5ea576b` et `92b0e6c` sont incluses. Hors CI, `blood lint` du bureau renvoie encore un code non nul avec 1 629 avertissements et 1 963 conseils, sans différence de diagnostics entre les builds 6 et 7 une fois les numéros de ligne écartés. Le code Blood de l’interface est couvert par des tests de rendu et de comportement, sans preuve formelle du moteur graphique.

## Reproduire et interpréter les résultats

1. Vérifier les révisions dans le [journal](EXPERIMENTS.md) et les poids dans le [plan](PLAN.md) et la [fiche Muse](../muse-blood.md). La référence initiale Blood est `41377d7f3ff416d80a9a3a7a5ac5255a00acba98`. Le moteur signé initial a pour SHA-256 `293e851443c5b83d0a29a3b5726ea26b39d75274dfe59d7991e71ecb4a95973c`. La comparaison Rust générale part de `bc0dff5b`. Pour Muse, la référence est le binaire release de la PR 330, `ed21c13e`.
2. Rejouer les [commandes des bancs](REPRODUCE.md) dans des profils jetables, sous un verrou commun et sans autre travail de calcul. Comparer les signatures avant les débits. Vérifier aussi les [profils de passes Metal](PROFILES.md) pour distinguer temps hôte et temps GPU. L’alimentation est indiquée par série. Les essais sur batterie ou sous contention ne sont pas agrégés aux paires sur secteur.
3. Relancer les [tests de la CI](../../../../.github/workflows/ci.yml) et les [contrôles formels](../../../../tools/proofs/README.md). Les runners utilisent des données de test et n’ont pas besoin de poids privés. Le test du moteur réel se fait séparément sur le Mac.
4. Les données portables sont sous [data](data/). Les traces locales supplémentaires, y compris les journaux de garde, résident dans `.bench/nightshift-20261226/logs/` sur le poste de qualification. Les poids, profils, jetons d’accès et conversations restent hors Git.

Le bilan couvre les modèles locaux du [plan](PLAN.md) sur Apple Silicon. Il ne valide pas les modèles absents, CUDA, Windows, la distribution notarialisée ou un parcours exhaustif des interfaces sur chaque version de macOS.

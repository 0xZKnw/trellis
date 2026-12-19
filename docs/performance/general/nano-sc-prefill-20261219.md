# Mistral 5 Nano EXL3-SC : contexte après un outil

## Diagnostic de Desktop 3.0.5, moteur 3.0.2

Sur le tour Agent interrompu avec turboderp 2,12 bpw, Desktop a enregistré
trois lectures de 181,4 s, 189,8 s et 300,1 s. Les compteurs de fin de tour
manquent. Le contexte affiché ne permet pas de retrouver le débit de chaque
requête.

Le moteur réservait le traitement par blocs à l’export MCG de Henk0o.
Le bridge ne conservait que des blocs complets. Sur SC, chaque retour
d’outil provoquait donc une nouvelle lecture depuis le premier token.

## Correctif d’Engine 3.0.3, inclus dans Desktop 3.0.6

Pour les deux exports turboderp, sur M5 avec opérations coopératives
Metal, le moteur regroupe les entrées par blocs de 128 au-delà de 2048
tokens. Il traite les dernières positions token par token. Pour
chaque couche, il charge une seule fois les experts sélectionnés sur une
tranche de 2048 tokens au maximum. Les formats MUL1 entiers (2,12 bpw)
et fractionnaires (2,60 bpw) utilisent des variantes distinctes du shader.

Les prompts courts, les machines sans ces opérations et les fichiers
organisés autrement gardent le calcul séquentiel. `TRELLIS_NANO_BLOCK=0`
le force aussi pour les longs prompts. La valeur `128` force les blocs
sur les matériels et exports compatibles, y compris pour un prompt court.

Dans les deux modes, le bridge SC conserve les états au dernier multiple
de 128 réutilisable et un point de reprise à 2048 si le contexte long
dépasse ce point. À la requête suivante, il compare les identifiants de
tokens, le mode de calcul et le mode d’attention. Si aucun préfixe ne
convient ou si le moteur a été déchargé, le prompt repart de zéro. Cela
peut arriver au premier passage du seuil de 2048 tokens.

`cached_prompt_tokens` indique le préfixe réutilisé. `evaluated_prompt_tokens`
compte le reste du prompt et sert au calcul de `prefill_tps`.
`nano_prefill_tokens` inclut les positions du préfixe déjà en cache dans
le mode par blocs. Il vaut zéro en mode séquentiel, même en cas de reprise.

## Comparaison sur le bridge (essai 62f)

Le test `desktop_reuses_long_prompt_after_tool_result` lance le bridge
sur un répertoire temporaire. Le modèle reçoit un texte synthétique et
doit appeler `read` sur `key.txt`. Une seconde requête reproduit l’appel
et fournit la valeur `CEDAR-42`. Le test vérifie l’appel exact, la réponse
et la répartition des tokens entre le cache et le calcul. Il ne rejoue
aucune conversation personnelle.

La référence utilise le même binaire avec `TRELLIS_NANO_BLOCK=0`, ce qui
conserve le cache séquentiel. Le temps jusqu’au premier token de la première
requête mesure la lecture à froid du contexte dans le processus. La
seconde mesure la reprise après outil. Ces deux requêtes ont des contenus
différents. Les lectures du système de fichiers peuvent être en cache.
Les temps excluent le chargement du modèle et la fenêtre Desktop.

Sur M5, 24 Gio, secteur, budget moteur de 12 Go, le prompt contenait
592 chemins de fichiers dans le message système et une demande utilisateur
séparée. Les cinq passages ont produit l’appel et la réponse attendus.

| Modèle et mode | Premier token, 4 251 entrées | Débit initial | Premier token après outil, 4 270 entrées |
|---|---:|---:|---:|
| 2,12 bpw séquentiel | 186,76 s | 22,76 tok/s | 2,15 s |
| 2,12 bpw automatique | 24,27 / 23,91 s | 175,15 / 177,76 tok/s | 3,13 / 1,40 s |
| 2,60 bpw automatique | 28,00 / 27,37 s | 151,83 / 155,30 tok/s | 2,25 / 2,26 s |

Le délai initial du 2,12 a été divisé par environ 7,7 sur ce pilote.
La référence séquentielle a été exécutée une seule fois, puis les modèles
en automatique dans l’ordre 2,12 / 2,60 / 2,60 / 2,12. Le 2,60 n’a pas
de référence longue séquentielle. Les cinq reprises ont évité de relire
4 224 tokens et en ont traité 46. Sur ce suffixe, les temps du 2,12 varient
de part et d’autre de la référence. Aucun gain de décodage n’a été établi.
Un premier scénario avec 680 répétitions de couleurs a été exclu de la
comparaison : le mode séquentiel n’avait pas appelé l’outil demandé.

## Suite des essais : fin du prompt et décodage (63)

Engine 3.0.3 applique désormais le calcul groupé aux experts à 2,5 bits
du 2,60. Chaque paire occupe 1 985 544 octets dans le fichier. Le cache
compte 2 031 616 octets par paire avec les provisions d’alignement.
Le contrôle de mémoire entre tokens réserve 568 852 480 octets pour
28 couches de dix paires, au lieu de 512 Mio. Le budget reste de 12 Go.
Les [mesures de décodage](../../modeles/nemochonk.md#260-bpw--experts-à-25-bits)
portent sur un prompt court.

Sur les deux SC en mode `scheduled` avec 28 couches groupées, le moteur
traite aussi la fin du prompt avec le décodeur groupé. Les experts ainsi
chargés peuvent resservir pendant la génération de cette réponse. Le test
`sc_scheduled_suffix_preserves_states` a retrouvé les mêmes sorties, états
GDP et pages DSA sur des fins de 8 et 11 tokens. Les tests de reprise et
d’outil sur 4 251 puis 4 270 tokens ont réussi. Le Mac est passé sur batterie
avant la chauffe de la comparaison chronométrée. Le gain supplémentaire
sur ce parcours reste inconnu.

Le seuil automatique reste à plus de 2 048 tokens. Forcer les blocs sur
le test de 240 tokens avec une liste de couleurs a fait répéter la liste
au 2,12 au lieu d’appeler `read`.

## Vérification de l’Agent

Le test Rune `packaged_nano_agent_uses_tools` a utilisé le programme pi
de Desktop 3.0.5 avec le moteur local et les poids SC 2,12. Sur les cinq
tours, l’Agent a notamment lu `CEDAR-7264` puis remplacé `CEDAR` par
`PINE` dans un fichier de test. Les compteurs cumulés sur les requêtes
du tour indiquent 4 736 tokens repris sur 5 393 pour la lecture et 5 504
sur 5 823 pour la modification. Le test déclare la famille MCG côté Rune.
Il ne couvre ni le sélecteur de modèles ni le lancement de la fenêtre.

## Écarts entre les deux modes

Sur M5, 24 Gio, le test `full_prefix_reuse_matches_cold_continuation` a utilisé les deux
[révisions SC](../../modeles/nemochonk.md) avec `TRELLIS_NANO_BLOCK=128`.
Il vérifie le rappel de `CEDAR-42`, la poursuite d’une conversation et une
branche dont le token 2112 change. Les deux modèles reprennent 2304 tokens
sur 2320 pour la même entrée et 2048 pour la branche. Les 262144 premiers
logits sont identiques bit à bit à ceux du même chemin par blocs à froid.
Le test compare aussi les 32 états GDP et les huit pages DSA de la branche
et vérifie l’abandon du cache après annulation.

Ce contrôle isole l’effet de la réutilisation. Le passage du calcul
séquentiel au calcul par blocs change l’ordre de certaines opérations
flottantes et peut modifier le routage ou la réponse. Sur 2320 tokens,
le 2,12 a rendu la même réponse avec les mêmes identifiants mais l’écart
L2 relatif des logits atteignait 5,65 % pour une limite fixée à 2 %.
Les deux modèles ont aussi dépassé cette limite sur des prompts courts.
Sur la question de 13 tokens portant sur la capitale de la France,
le 2,12 a continué après les neuf premiers tokens communs au lieu de
s’arrêter. Les blocs restent désactivés par défaut pour ces prompts.
Le choix du mode rapide sur les longs contextes accepte cette variabilité.

## Reproduction

Sur M5 avec MLX 0.32.2, définir `MLXL3_MLX_ROOT` et `NEMO_TEST_SNAPSHOT`
vers le paquet MLX et l’un des dossiers du modèle. Laisser les réglages
`MLXL3_NEMO_*` et `TRELLIS_NANO_BLOCK` absents. Exécuter séparément :

```sh
cargo test --locked --release --features mlx,chat --lib \
  serial_sc_cache_preserves_logits_and_states -- --ignored --nocapture --test-threads=1
cargo test --locked --release --features mlx,chat --lib \
  full_prefix_reuse_matches_cold_continuation -- --ignored --nocapture --test-threads=1
cargo test --locked --release --features mlx,chat --test nemochonk_cli \
  desktop_reuses_long_prompt_after_tool_result -- --ignored --nocapture --test-threads=1
```

Le pilote local utilise `CARGO_PROFILE_RELEASE_LTO=false` et
`CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`. Pour reproduire la référence
séquentielle, préfixer la dernière commande par `TRELLIS_NANO_BLOCK=0`.

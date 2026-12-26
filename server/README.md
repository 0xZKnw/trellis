# trellis-server

Serveur HTTP de génération de texte, natif Blood, pour le bridge JSONL réel de
`lfm3_blood`. Il écoute par défaut sur `127.0.0.1` et
utilise une copie adaptée de `blood-llm-api` dans `vendor/llm_api/` ainsi
que le paquet officiel Blood `http`.

Ce paquet ne contient ni MLX, ni Python, ni Rust à l'exécution. Le serveur ne
charge pas de modèle : il lance `ENGINE bridge MODEL ...` et parle son protocole
JSONL sur stdin/stdout.

## Arborescence

- [app/main.blood](app/main.blood) relie le serveur HTTP au moteur local.
- [app/protocols/](app/protocols/) regroupe les trois protocoles, le streaming, le raisonnement, les outils et les sorties structurées.
- [app/engine/](app/engine/) contient le bridge, les règles de requête et les tests du moteur simulé.
- [vendor/](vendor/) contient le parseur, sa licence, le correctif et les empreintes des fichiers amont.

## Construction et vérifications

Dans le dossier `server/`, après installation de Blood 0.0.23

```sh
~/.blood/bin/blood pkg fetch
~/.blood/bin/blood check
~/.blood/bin/blood test              # synchronise le store local puis exécute les tests
~/.blood/bin/blood test --frozen     # une fois le store synchronisé
~/.blood/bin/blood lint app
~/.blood/bin/blood build trellis_server.main -o build/trellis-server
# variante optimisée : ajouter --release
```

`make check`, `make test`, `make lint`, `make build`, `make build-release`
enveloppent ces commandes. Les cibles `make verify-vendor` et `make sync-vendor`
vérifient les empreintes des fichiers amont de `../../blood-llm-api/llm_api`,
puis appliquent `vendor/llm_api-local.patch` dans un dossier temporaire. La première
compare le résultat à la copie locale, la seconde actualise cette copie.

Les tests applicatifs sont des tests CPU isolés : le moteur est un
`MockEngine` en mémoire, les requêtes HTTP sont analysées avec `http.next_request`
et les réponses sont lues dans des `Bytes` locaux. Aucun socket, processus
enfant, modèle, GPU ou fenêtre n'est ouvert. La suite vendue `llm_api_tests.blood`
s'exécute aussi avec `blood test`.

## Lancement

```sh
export TRELLIS_BLOOD_SERVER_TOKEN="$(openssl rand -hex 32)"
./build/trellis-server \
  --engine ../build/bin/lfm3_blood \
  --model /chemin/absolu/vers/LFM3-1.7B-EXL3-5bpw \
  --port 8787 \
  --context-length 2048
```

- `--engine` : exécutable du moteur (obligatoire).
- `--model` : répertoire du modèle (obligatoire). Son nom de base est l'identifiant
  exposé par `/v1/models` et renvoyé même si le client utilise un alias.
- `--port` : port TCP, `1..=65535`, défaut `8787`.
- `--context-length` : `0..=327680`, défaut `2048` ; transmis à
  `ENGINE bridge MODEL --context-length N`.

La commande `trellis serve MODEL` accepte aussi un alias du registre et
utilise le port `8000` et le contexte automatique `0` par défaut. Les options
`--dflash-draft DIR --dflash-mode 1..3` activent DFlash2 sur LFM3.
`--draft-width 1..15` permet d'indiquer une largeur explicite. Pour Qwen4,
`--mtp-head DIR` active la tête intégrée au modèle. Ce modèle ne lit pas de
poids externes dans `DIR`. DFlash2 et MTP s'excluent mutuellement.

Le serveur direct exige un jeton. `trellis serve` autorise le mode sans clé
uniquement si le serveur écoute en boucle locale et si l'en-tête `Host`
désigne aussi une adresse locale. Fournir le jeton sur l'entrée standard
avec `--api-key-stdin` ou dans `TRELLIS_BLOOD_SERVER_TOKEN` (1 à 512 caractères
ASCII visibles, sans espace). L'option compatible `--api-key KEY` laisse
le jeton visible dans les arguments du processus. Elle est incompatible
avec `--api-key-stdin`. Le moteur enfant reçoit uniquement
`HOME`, `PATH`, `USER`, `TMPDIR`, `LANG`, `LC_ALL` et `TRELLIS_BLOOD_DFLASH2`
lorsqu’ils sont définis. Cette dernière variable désigne le dossier local
du brouillon BF16 facultatif. Le jeton reste dans le processus serveur.

### Ligne de disponibilité

Une fois le listener, le reactor HTTP et le watcher de signaux
effectivement ouverts, `serve` écrit sur stdout une seule ligne JSONL constante :

```json
{"type":"ready"}
```

Elle ne contient jamais le jeton ni la configuration. `--host` accepte
`localhost`, une adresse IPv4 ou une adresse IPv6 comme `::1`. Une adresse
non locale expose le service sur le réseau choisi. La clé y est obligatoire
et le serveur parle HTTP en clair. Les origines CORS restent locales.

## API

Quand une clé est configurée, chaque requête exige `Authorization: Bearer <clé>`
ou `x-api-key: <clé>`. Si les deux figurent dans la requête, les deux doivent
être valides. Une clé invalide ou un champ d’authentification répété donne
`401`. Le serveur refuse aussi les en-têtes `Origin` répétés ou non locaux
(`403`), y compris lors du précontrôle CORS.

```sh
curl -s http://127.0.0.1:8787/v1/models \
  -H "Authorization: Bearer $TRELLIS_BLOOD_SERVER_TOKEN"

curl -s http://127.0.0.1:8787/v1/chat/completions \
  -H "Authorization: Bearer $TRELLIS_BLOOD_SERVER_TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"model":"LFM3-1.7B-EXL3-5bpw","messages":[{"role":"user","content":"Bonjour"}],"max_tokens":32}'

curl -sN http://127.0.0.1:8787/v1/chat/completions \
  -H "Authorization: Bearer $TRELLIS_BLOOD_SERVER_TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"model":"LFM3-1.7B-EXL3-5bpw","messages":[{"role":"user","content":"Bonjour"}],"stream":true,"stream_options":{"include_usage":true}}'
```

- `GET /v1/models` : un modèle `owned_by: "trellis-blood"`.
- `POST /v1/chat/completions` non-stream : `chat.completion` JSON.
- `POST /v1/chat/completions` stream : `text/event-stream`, chunks
  `chat.completion.chunk`, chunk d'usage si `stream_options.include_usage`,
  puis `data: [DONE]`.
- Une erreur moteur en cours de flux produit `data: {"error":{...}}` suivi de
  `data: [DONE]` dans une même trame SSE, puis ferme le flux.

- `POST /v1/messages` : messages Anthropic, blocs de texte, système, documents texte, images, outils et réflexion,
  réponse JSON ou événements SSE jusqu’à `message_stop`.
- `POST /api/chat` et `POST /api/generate` : texte et images Ollama, NDJSON par défaut,
  JSON avec `stream: false`. Modèle déjà chargé ; `keep_alive` et les options
  d’allocation ne pilotent pas le processus. Ces adaptateurs utilisent le
  modèle unique du serveur. `GET /api/tags`, `/api/ps`, `/api/version` et
  `POST /api/show` décrivent le service. Comme en 3.0.9, les métadonnées
  de taille et les dates du catalogue sont indicatives. Les durées de
  génération sont en nanosecondes : `total_duration` du dépôt de la requête
  moteur à sa fin, `load_duration` nul (processus résident), préremplissage
  et décodage mesurés dans le moteur (absents avec un ancien bridge).
  Le décodage va du premier au dernier jeton, donc zéro pour un seul jeton.
- `GET /v1/capabilities` : reflète dynamiquement les capacités du moteur chargé :
  - `reasoning_effort` (`qwen4_moe`, `nemochonk`, `muse_glimmer`), champs
    `reasoning_content` (OpenAI), bloc `thinking` (Anthropic) et
    `message.thinking` (Ollama). Si le moteur annonce
    `reasoning_effort_supported=false`, demander un effort de raisonnement
    laisse visible une réponse ordinaire. Les phases et balises de réflexion
    explicites restent reconnues.
  - `tool_calls` (`tools`, `tool_choice`, `tool_calls`, `role: "tool"`,
    Anthropic `tool_use`, Ollama `tool_calls`) sur `qwen4_moe` et `nemochonk`.
  - `json_schema` / `validated_json` / `constrained_decoding`
    (`response_format`: `text`, `json_object`, `json_schema` ; Ollama `format`)
    sur `qwen4_moe` et `nemochonk`.
  - `mtp` lorsque le serveur est lancé avec `--mtp` (`--mtp-depth 1..3`) sur
    Qwen4 / Cyber-Frost.
  - `images` / `text_only` : activés dynamiquement lorsque le moteur expose `images_supported: true` (Qwen4 / Cyber-Frost BF16, NemoChonk Pixtral EXL3, Muse-Glimmer 1.5 ViT-G/14 EXL3). Supporte OpenAI `content` en tableau (`image_url` data URLs, max 8 par message) et Ollama `images[]`.
  - `logit_bias: true` : jusqu'à 1 024 entrées `{token_id: bias}` dans `[-100, 100]` (désactive DFlash2/MTP/sortie compacte Muse ; compatible `temperature: 0`).
  - `multiple_choices: true` : `n` dans `1..=4` en mode non-streaming (`stream: true` + `n > 1` refusé), exécution séquentielle avec cumul `usage`.
  - `embeddings` / `chat` : lorsque le serveur charge `LFM2.5-Embedding-350M` (`BF16`, Metal 4 MPP `matmul2d`), il expose `POST /v1/embeddings` (sortie `float` ou `base64` f32 LE, paramètre `dimensions`), `POST /api/embed`, `POST /api/embeddings` et `/api/show` (`["embedding"]`), et refuse les routes de chat en `400 unsupported_feature`. Sur les modèles de chat, les routes d’embedding renvoient `400 unsupported_feature`.

Le serveur vérifie chaque sortie structurée avant de la publier, y compris
en streaming. Un schéma invalide ou non pris en charge donne `400`. Une
réponse invalide du moteur donne `502` ou un événement d'erreur si les
en-têtes sont déjà partis. Les schémas sont limités à 64 Kio et 32 niveaux,
les sorties structurées à 1 Mio. Les requêtes d’embedding utilisent la
même file et les mêmes délais que les conversations.

### Limites par défaut

| Limite | Valeur |
| --- | --- |
| Corps de requête | 16 777 216 octets (défaut serveur ; ligne moteur limitée à 8 000 000 octets) |
| Messages | 128 |
| Octets par message aplati | 8 000 000, puis contrôle de la ligne entière |
| `max_tokens` par défaut | Contexte restant, dans la limite de 327 680 |
| `max_tokens` / `max_completion_tokens` maximal | 327 680, borné ensuite au contexte restant par le moteur |
| Séquences `stop` | 16 (limite `llm_api`), 256 octets chacune |
| Tours simultanés | 1 tour actif, 16 en attente (ordre d’arrivée, 600 s max), puis `429 server_busy` |
| Délai d’un tour | 1 800 s ; 300 s entre deux événements du moteur |
| File SSE par client | 262 144 octets |

Le parseur `llm_api` applique aussi ses contrôles stricts (JSON, clés inconnues
ou dupliquées, types, profondeur, `n`, etc.). Le serveur ajoute les contraintes
du bridge : `n` dans `1..=4` (non-streaming), rôle `developer` refusé,
`system` uniquement en premier, dernier message `user` obligatoire (ou réponse
d'outil sur Qwen4/NemoChonk). Les alias du client sont admis ; la réponse nomme
toujours le modèle chargé.
Température par défaut : 0. `n_predict` est un alias de `max_tokens`, `-1`
sélectionne le contexte restant. Une graine `seed` absente ou nulle en JSON
déclenche un tirage par requête. Le zéro explicite reste déterministe.
Les graines entières signées et non signées conservent leurs 64 bits. Un corps trop grand donne `413 request_too_large`.

## Protocole bridge réel

Le serveur lance l'enfant avec les arguments `bridge`, `MODEL_DIR`,
`--context-length`, `N`, attend `loading` puis `ready` (`bridge_protocol: 1`),
puis envoie une ligne `generate` par tour :

```json
{"type":"generate","request_id":"trellis-1","messages":[...],"temperature":0,"top_p":1,"max_tokens":512,"stop":[],"presence_penalty":0,"seed":0}
```

Les événements `generation_status` de préremplissage Qwen et Nano renouvellent le délai
d’inactivité. En streaming, chacun produit un commentaire SSE `: working` pour
OpenAI ou un événement `ping` pour Anthropic. Les détails de progression
restent internes. Les réponses JSON et les flux Ollama ne changent pas.
Le serveur consomme aussi les événements `context_usage`, `delta` (`phase: "answer"` ou `phase: "thinking"`),
`complete` (`stats.prompt_tokens`, `stats.generated_tokens`, `stop_reason`, `stop_sequence` si reconnue,
`assistant_context`) et `error`. Le texte final doit correspondre exactement à la
concaténation des deltas de réponse. Le champ `stop_reason` devient `stop`, `length` ou `tool_calls`. Toute
dérive de protocole, `request_id` inattendu ou événement inconnu donne
`502 engine_protocol_error`.

## Arrêt, processus et SIGTERM

Les deux commandes `trellis serve` et `lfm3_blood serve` conservent leur PID
et leur entrée standard en remplaçant le processus de lancement. La surveillance
des signaux démarre avant le chargement du modèle. La vérification CPU
`python3 -B tools/cli/test_serve.py ./lfm3_blood server/build/trellis-server`
se lance depuis la racine du dépôt, avec un moteur factice.

- Le serveur et le bridge sont dans **deux groupes de processus différents** :
  `spawn_io(..., SpawnOptions.piped())` place l'enfant dans son propre groupe
  (`own_group = true`). Le pid du bridge est le pgid de son groupe.
- Le serveur surveille `SIGINT` et `SIGTERM` avec `std.sys.Signals`. Un `SIGTERM`
  envoyé au pid du serveur n'arrête pas le processus brutalement : la boucle
  sort, le reactor et le listener sont fermés, puis `Api.shutdown` appelle
  `ChildEngine.shutdown`.
- `ChildEngine.shutdown` ferme d'abord le stdin du bridge (EOF), attend jusqu'à
  `SHUTDOWN_GRACE_MS` (1000 ms) sa sortie, puis appelle `abort()` s'il est encore
  vivant (ce qui tue son groupe et le récolte). Un bridge inactif sort donc
  immédiatement ; un tour en cours peut être interrompu par l'abort après le
  délai.
- Comme le bridge est dans un autre groupe, un `SIGTERM` envoyé à tout le groupe
  du serveur n'atteint pas le bridge directement : c'est l'arrêt gracieux du
  serveur qui le termine. Un `SIGKILL` du serveur ne peut pas s'exécuter : le
  tube stdin se ferme alors et le bridge, après son éventuel tour en cours, lit
  EOF et sort ; sinon il reste orphelin jusqu'à sa fin ou un kill externe.
- Un `SIGTERM` envoyé directement au pid du bridge le termine par le
  comportement par défaut ; le serveur constate EOF/pipe cassé et passe en
  `503 engine_unavailable`.

## Limites connues

- En cas de déconnexion pendant un tour (JSON, SSE ou NDJSON), le serveur
  demande l’annulation par `SIGUSR1` et vide les événements restants du bridge.
  Une déconnexion dans la file retire uniquement la requête concernée.
- Après timeout, EOF ou erreur de protocole, le moteur est marqué indisponible
  (`503 engine_unavailable`), puis le serveur tente automatiquement jusqu’à
  5 redémarrages avec backoff borné (`2..30 s`, compteur réinitialisé après
  60 s de santé) tout en gardant la boucle HTTP active ; l’ancien processus
  est arrêté proprement via `shutdown()`.
- Le streaming interroge le tube du bridge par pas de 5 ms pendant un tour actif
  (pas de thread par connexion ; le tube n'est pas enregistré dans le reactor).
- Pas de TLS, pas d'accès réseau externe.
- La boucle HTTP reste disponible pendant les calculs. `/health` indique
  `busy` et `waiting`. Les réponses générées ferment la connexion après
  écriture. Pour différer le statut HTTP avec le reactor Blood 0.0.23, le
  serveur envoie le préfixe `HTTP/1.1 ` avant la fin d’un tour JSON ou
  l’admission d’un flux en attente.
- La suite Blood teste les échanges HTTP en mémoire. Les essais sur socket
  avec les clients officiels se font séparément, sur un moteur local.

# Oracles de validation de Trellis

Ces 91 fichiers de données proviennent du commit `bc0dff5bab2745eb86b1b15cdc264600f15041ba` de Trellis.
Le [manifeste](manifest.json) donne pour chacun le chemin d’origine, le chemin relatif
à ce dossier, le nombre d’octets et le SHA-256. Ce jeu sert aux comparaisons hors ligne.
Il ne charge aucun modèle et n’embarque aucun moteur ni générateur.

| Répertoire | Référence | Ce que les données permettent de contrôler |
| --- | --- | --- |
| [native-converter](native-converter/golden.json) | PonyExl3 8e7fa6b | Empreintes de 11 préparations, 7 modules et 6 conversions de modèle. Les chemins des mesures sont ceux du commit source. |
| [native-converter-host](native-converter-host/hadamard.json) | Hadamard | 8 cas et 197 888 valeurs par côté, y compris les sous-normaux. L’archive NPZ contient les entrées, les sorties et les échelles, au format F32 little-endian. |
| [native-quantizer](native-quantizer/reference.json) | EXL3 | 21 combinaisons de 2 à 8 bits et trois dictionnaires. Les tuiles F32, les états U16, les valeurs décodées F32 et les mots U16 empaquetés ont des empreintes indépendantes. |
| [qwen](qwen/) | Modèle de conversation, vocabulaire et activation | Gabarit de test Qwen4, liste triée des 79 591 identifiants MTP avant remplissage et contre-exemple GLU Qwen3.6 sur 512 valeurs. Le nom historique qwen35 est conservé. |
| [qtip](qtip/) | Matrices de Hadamard | 12 matrices de signes, bit de poids faible en premier, un bit à 1 désigne −1. Ordres successifs 172, 156, 140, 124, 116, 108, 60, 52, 36, 28, 20 et 12. |
| [fitq](fitq/) | FITQ 1.0 | 19 vecteurs normatifs, fichier de conformité ends et projections attendues A8 et A16. |
| [parsing](parsing/d1_parse_oracle.json) | Extraction D1 | 69 cas numériques et 51 dates avec contexte. |
| [image-input](image-input/) | Import d’images | 4 formats pour la mire rouge. L’image PNG de 8 001 × 8 000 est un cas de rejet à contrôler par ses dimensions avant décodage. |
| [nano](nano/) | NemoChonk | Paramètres et structure des couches, sans poids. |
| [desktop](desktop/) | Carte de modèle | Exemple Markdown et HTML avec références locales fictives pour tester le rendu. |
| [cache](cache/) | Préparation à froid | Trace synthétique à quatre événements, avec succès et défauts de résidence. |
| [benchmarks](benchmarks/) | Références historiques | Deux audits de routage Qwen, deux rapports de préremplissage et trois séries avec outils. |

## Interprétation et intégrité

Les données totalisent 2 390 874 octets hors index, manifeste, attributs Git et licences.
Un seul champ a été modifié. Dans le manifeste du quantificateur, le chemin absolu
de la machine de travail dans `oracle.source` devient `ponyexl3/convert/metal_search.py`.
Les deux empreintes du fichier figurent dans le manifeste global. Les valeurs
numériques et les 64 fichiers binaires restent identiques. Les 227 fins de ligne
CRLF du gabarit Qwen font partie de l’oracle.

Les JSON et JSONL des campagnes historiques servent à retrouver le protocole,
les conditions et les empreintes des sorties. Les expériences 3, 5 et 6 de
[la première série avec outils](benchmarks/tool_prefill_rd_02_12.jsonl)
signalent des divergences d’état et de logits. Les résultats incluent des essais
rejetés. Aucune mesure actuelle de vitesse ou de parité ne se déduit de cet export.
Le contrôle des fichiers ne remplace ni l’exécution des cas par le moteur ni la
comparaison aux résultats attendus.

## Provenance et licences

- [Licence du projet](../../LICENSE) et [licence MIT historique](../../LICENSES/MLXL3-MIT.txt).
- PonyExl3, copyright 2026 Theinruj Toranavikrai. Voir la [notice complète](../../LICENSES/PonyExl3-NOTICE.txt) et la [licence Apache 2.0](../../LICENSES/Apache-2.0.txt).
- Le gabarit [Qwen4](qwen/qwen4-chat-template.jinja) provient de [SourceHat-Labs/Qwen4-35B-A3B-EXL3-2.0bpw à d97dfcd4](https://huggingface.co/SourceHat-Labs/Qwen4-35B-A3B-EXL3-2.0bpw/tree/d97dfcd4), sous Apache 2.0. La liste MTP publique provient de TensorFold, copyright TensorFold contributors, sous Apache 2.0. Voir la [notice et la révision exactes](../../LICENSES/TensorFold-NOTICE.txt).
- Les matrices QTIP reprennent les signes de [Cornell RelaxML, matmul_had.py](https://github.com/Cornell-RelaxML/qtip/blob/e90c6688c8dfae326a3a81b5eb032db7c6680ec0/lib/utils/matmul_had.py), compactés en bits dans Trellis. La [licence amont](https://github.com/Cornell-RelaxML/qtip/blob/e90c6688c8dfae326a3a81b5eb032db7c6680ec0/LICENSE) est référencée dans la notice du commit source.
- FITQ, copyright 2026 Morrowmake. Les vecteurs de la [spécification 1.0](https://github.com/Morrowmake/fitq/blob/06529180b5362799fbd9252a6b619152e55c26aa/FORMAT.md) et le [fichier ends inchangé](https://github.com/Morrowmake/fitq/blob/06529180b5362799fbd9252a6b619152e55c26aa/vectors/ends.fitq) sont sous [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). La transcription JSON provient de [GPTQModel](https://github.com/ModelCloud/GPTQModel/blob/bb6cb7af82942165a9d513ac9e4370bb2e172866/tests/fixtures/fitq_spec_vectors.json). Les projections et tables attendues proviennent du lecteur NumPy indépendant du projet FITQ.

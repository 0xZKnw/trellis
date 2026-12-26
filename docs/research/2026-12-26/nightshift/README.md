# Qualification sur Apple M5 du 26 décembre 2026

Le [bilan de la migration](MORNING_REPORT.md) résume les correctifs, le
paquet local et ses limites. Les [résultats par modèle](RESULTS.md)
distinguent les paires comparables des passages isolés.

Le [journal des expériences](EXPERIMENTS.md) relie chaque résultat à sa
révision et aux mesures brutes. Le [plan](PLAN.md) décrit les conditions de
test. Les [profils Metal](PROFILES.md) détaillent le temps GPU. Le [guide de
reproduction](REPRODUCE.md) conserve les commandes de chaque essai.

| Traces | Contenu |
| --- | --- |
| [Référence](data/reference/) | Premières mesures du moteur texte et comparaison des réponses avec et sans accélération |
| [Metal](data/metal/) | Profils par commande et coût de fermeture des encodeurs |
| [LFM3](data/lfm3/) | Contexte long, ordre de réduction et DFlash2 |
| [Qwen4 et Cyber-Frost](data/qwen4/) | MTP, vérification des propositions, sélection du maximum et projections |
| [Nano](data/nano/) | Échantillonnage, MTP et noyau K2 |
| [Muse](data/muse/) | Essais pilotes, variantes, profils et contrôles sur les autres modèles |
| [Vecteurs LFM2.5](data/embeddings/) | Comparaisons avec Rust et essais d’attention bidirectionnelle |
| [Transport](data/transport/) | Pont du bureau, requêtes HTTP et cache du serveur |
| [Image et SVG](data/media/) | Mesures appariées des deux modes de génération |

Les fichiers JSONL contiennent un enregistrement par ligne. Les fichiers TXT
conservent la sortie des diagnostics. Les essais interrompus ou écartés restent
avec les mesures du même sujet. Le journal explique lesquels entrent dans les
comparaisons.

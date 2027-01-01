# Journal de recherche

Chaque dossier correspond à la date de début d'une recherche. Les sommaires
mensuels donnent accès aux fiches par jour et par sujet.

## 2026

| Mois | Quelques sujets |
| --- | --- |
| [Janvier 2027](2027-01.md) | Muse DFlash2 round 3 (Metal/EXL3 lossless) |
| [Décembre](2026-12.md) | Blood sur M5, Muse Glimmer, Mistral 5 Nano, cache FP8, MTP, Qwen4, Mia, Rune |
| [Novembre](2026-11.md) | Inkling 2 Mini, Agent, Image21, Qwen, Flash, LFM3 |
| [Octobre](2026-10.md) | Flash SSD, DFlash2, mémoire, quantification, Desktop |
| [Septembre](2026-09.md) | Portage Rust et Metal, EXL3, Ling, premiers essais |

## Retrouver un essai

Depuis la racine du dépôt, chercher un identifiant exact, un sujet dans les
titres ou un terme dans les notes d'une journée :

```sh
rg -n -F 'NANO-FP8-300K-20261220' docs/research/
rg -i '^#{1,4} .*dflash' docs/research/
rg -il 'cache' docs/research/2026-12-20/
```

Les fiches conservent les conclusions et les limites de l'époque. Suivre leurs
liens vers les [rapports](../performance/README.md) et les
[mesures](../measurements/README.md) pour vérifier les conditions. Les chemins
écrits entre accents graves partent de la racine du dépôt, sauf mention contraire.
Pour une ancienne référence `opti.md:L…`, consulter `opti.md` à la révision
citée. `git show 0df905853:opti.md` restitue le journal complet avant le
découpage, recherches Nano 67 et 68 incluses.

Si une mesure manque dans le dépôt, chercher son chemin dans
[l’inventaire des archives](../measurements/README.md#archived-raw-evidence).
Certaines traces locales n’ont pas été archivées.

## Ajouter une recherche

1. Lire les [consignes](../../AGENTS.md), la [procédure de qualification](2026-11-01/procedure-de-qualification.md)
   et les essais antérieurs sur le sujet. Vérifier ce qui existe dans le code.
2. Avant le premier essai, copier le [modèle](modele.md) dans
   `AAAA-MM-JJ/sujet.md`. Donner un nom court et précis au fichier, par exemple
   [nano-prefill-fp8-300k-qad.md](2026-12-20/nano-prefill-fp8-300k-qad.md).
   Regrouper les variantes d'une campagne dans la même fiche avec leurs identifiants.
3. Ajouter un lien dans `AAAA-MM.md`, sous la date de début. En début de mois,
   créer le sommaire et le référencer ici.
4. Compléter la fiche après chaque essai, y compris en cas d'échec ou d'arrêt.
   Dater les révisions et conserver les résultats précédents. Utiliser des liens
   relatifs à la fiche, par exemple `../../measurements/…`.

Par exemple, pour une campagne Flash, ajouter au sommaire du mois :

```md
## [2026-12-21](2026-12-21/)

- [Flash · profilage](2026-12-21/flash-profilage.md)
```

Le profileur Flash et son superviseur ajoutent leurs relevés à
`AAAA-MM-JJ/flash-profilage.md` à la date locale de lancement, même si le
profilage se termine le lendemain. Préparer cette fiche et son lien au
sommaire avant le lancement ; les outils ne modifient pas les sommaires.
Relier ces relevés à la fiche de la campagne si elle a commencé plus tôt.
Avant de réutiliser un ancien script archivé dans
`docs/measurements/`, vérifier sa destination d'écriture : certains mentionnent
encore `opti.md`.

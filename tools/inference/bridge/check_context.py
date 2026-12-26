#!/usr/bin/env python3
"""Long-context retrieval check for the native Blood LFM3 JSONL bridge.

Usage:
    check_context.py <binary> <model_dir> <gpu_lock> [--context 8192]

The checker builds two synthetic, single-turn retrieval cases (at roughly 50%
and 95% of the requested context), plus controls for an over-limit prompt and
SIGUSR1 cancellation/resume.  Exact prompt token counts are computed with the
checkpoint's own tokenizer.json through the existing mix-stq1_0 venv; no model
weights are read by this script.  The same GPU lock and RSS guard used by
check_bridge.py protect the native bridge run.
"""

from __future__ import annotations

import argparse
import fcntl
import hashlib
import json
import math
import os
import random
import re
import secrets
import select
import signal
import string
import subprocess
import sys
import time
from contextlib import suppress
from pathlib import Path

sys.dont_write_bytecode = True

if __package__:
    from . import check_bridge
else:
    import check_bridge

Bridge = check_bridge.Bridge
CheckError = check_bridge.CheckError
BRIDGE_RSS_LIMIT = check_bridge.RSS_LIMIT
acquire_lock = check_bridge.acquire_lock
generate_request = check_bridge.generate_request
require_rid = check_bridge.require_rid

CHAT_PREFIX = "<|startoftext|><|im_start|>user\n"
# Spelled with escapes so the literal chat markers are unambiguous.
CHAT_SUFFIX = (
    "<|im_end|>\n<|im_start|>assistant\n"
    + "\x3cthink\x3e\x3c/think\x3e"
)

LOAD_TIMEOUT = 300.0
GEN_TIMEOUT = 360.0
CANCEL_TIMEOUT = 60.0
ERROR_TIMEOUT = 30.0
HELPER_TIMEOUT = 30.0
MAX_NEW_TOKENS = 24
MIN_CONTEXT = 2048

# All model text below is synthetic and generated from this checker's templates.
# No checkpoint strings or weights are embedded here.
FR_CONFIG = {
    "lang": "fr",
    "title": "Rapport synthétique de suivi territorial — dossier",
    "doc_prefix": "RT",
    "intro": (
        "Ce document rassemble les observations de terrain recueillies par les "
        "équipes techniques lors de leur dernière campagne de suivi. Les relevés "
        "sont présentés par secteur et complétés par les notes de contrôle."
    ),
    "topics": [
        "météorologie",
        "hydrologie",
        "parcelles forestières",
        "ouvrages et équipements",
        "observations naturalistes",
        "maintenance et logistique",
        "synthèse des tournées",
    ],
    "heading": "Section {index} — {topic}",
    "needle": (
        "Note de registre : la référence d'archive {key} porte le code de retrait "
        "{value}. Ce code ne s'applique qu'à ce dossier."
    ),
    "question": (
        "Question : dans ce rapport, quel est le code de retrait associé à la "
        "référence d'archive {key} ? Réponds uniquement par ce mot, en minuscules "
        "et sans ponctuation."
    ),
    "cancel_question": (
        "Question : énumère les nombres entiers de 1 à 300, séparés par des "
        "espaces, sans autre explication."
    ),
    "annex": "\n\nAnnexe — empreinte de contrôle :",
    "answer_words": [
        "ardoise", "boussole", "silex", "roseau", "givre", "granit", "chene",
        "bouleau", "genet", "mica", "quartz", "circuit", "compas", "lanterne",
        "cactus", "galet", "jonc", "lierre", "bambou", "corail", "ambre",
        "cuivre", "nickel", "cobalt", "baryum", "safran", "lavande", "menthe",
        "serin", "renard", "blaireau", "castor", "loutre", "faucon", "hibou",
    ],
    "templates": [
        "Le relevé du matin à la station {station} indique {temp} °C, avec un vent {wind} et une humidité relative de {hum} %.",
        "Les techniciens ont contrôlé le capteur {station} vers {hour} h ; les lectures obtenues restent {quality}.",
        "La parcelle {parcel} montre une végétation {veg}, sans trace notable de {issue}.",
        "Le débit de la rivière {river} a été estimé à {flow} mètres cubes par seconde près de {place}.",
        "La brigade {team} a consigné {n} observations pendant la tournée {round} du {day}.",
        "Sur le sentier {trail}, l'équipe a repéré {feature}, puis a poursuivi jusqu'au point {point}.",
        "L'ouvrage {structure} reste {state} ; une vérification visuelle a été consignée dans la fiche {form}.",
        "La nivelle {gauge} indique {level} centimètres au-dessus du repère, un écart {trend} par rapport à la veille.",
        "Les prélèvements d'eau de la zone {zone} présentent une turbidité {quality}, compatible avec les valeurs saisonnières.",
        "Le ciel est resté {sky} durant la matinée, avec une visibilité {vis} depuis le belvédère {place}.",
        "Le groupe de maintenance a remplacé {count} pièces sur l'installation {structure} avant {hour} h.",
        "La hauteur des herbiers dans le secteur {parcel} atteint {height} centimètres, un niveau {trend} pour la saison.",
        "Aucune anomalie majeure n'a été relevée sur le tronçon {trail}, malgré un sol {ground}.",
        "Le responsable {team} a transmis le bordereau {form} au bureau de {place} en fin de journée.",
        "La température de l'eau à {station} est de {temp} °C, tandis que la conductivité demeure {quality}.",
        "Les traces de passage dans la zone {zone} confirment une fréquentation {leveladj} depuis le début du mois.",
        "Un contrôle complémentaire du regard {gauge} a été effectué vers {hour} h ; le résultat est {state}.",
        "La parcelle {parcel} a été rattachée à la tournée {round} du {day}, avec un sol {ground}.",
        "Le niveau du bassin {zone} a varié de {level} centimètres, un mouvement {trend} au cours des dernières {n} heures.",
        "Les agents de la brigade {team} signalent une visibilité {vis} et un ciel {sky} sur l'ensemble du secteur {zone}.",
    ],
    "slots": {
        "station": ["A7", "B4", "C9", "D2", "E6", "F3", "G8", "H5", "J1", "K6"],
        "wind": ["faible", "modéré", "irrégulier", "nul", "soutenu", "variable"],
        "quality": ["stables", "conformes", "normales", "acceptables", "régulières", "comparables"],
        "veg": ["dense", "ouverte", "claircissée", "jeune", "ancienne", "mixte"],
        "issue": ["sécheresse", "érosion", "maladie", "divagation", "tempête", "gel"],
        "river": ["la Vienne", "l'Allier", "la Creuse", "la Dordogne", "le Cher", "l'Indre", "la Sèvre", "le Loir"],
        "place": ["Pont-Neuf", "Val-Joli", "Bois-Clair", "Rive-Basse", "Haut-Village", "Moulin-Vert", "Coteau-Nord", "Pré-Long"],
        "team": ["Alpha", "Bravo", "Delta", "Nord", "Sud", "Est", "Ouest", "Centrale"],
        "round": ["matinale", "de midi", "de l'après-midi", "du soir", "de nuit", "complémentaire"],
        "day": ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"],
        "trail": ["des Sources", "du Plateau", "des Aulnes", "de la Combe", "des Roches", "du Moulin", "des Étangs", "de la Crête"],
        "feature": ["une borne ancienne", "un panneau dégradé", "une clôture ouverte", "un regard de visite", "un petit pont", "une buse obstruée", "un abri de mesure", "un sentier secondaire"],
        "point": ["P-12", "P-27", "P-34", "P-46", "P-58", "P-63", "P-71", "P-89"],
        "structure": ["le seuil de mesure", "la passerelle", "le déversoir", "la prise d'eau", "le bassin tampon", "la vanne aval", "le regard principal", "la pompe de secours"],
        "state": ["en bon état", "opérationnel", "à surveiller", "propre", "stabilisé", "fonctionnel"],
        "form": ["F-104", "F-112", "F-127", "F-138", "F-149", "F-156", "F-168", "F-175"],
        "trend": ["stable", "en légère hausse", "en légère baisse", "comparable", "dans la norme", "à confirmer"],
        "gauge": ["G-03", "G-07", "G-11", "G-14", "G-19", "G-22", "G-26", "G-31"],
        "zone": ["amont", "aval", "centrale", "nord", "sud", "est", "ouest", "riveraine"],
        "sky": ["dégagé", "voilé", "couvert", "brumeux", "variable", "clair"],
        "vis": ["bonne", "excellente", "moyenne", "réduite", "correcte", "stable"],
        "ground": ["humide", "sec", "compact", "meuble", "caillouteux", "recouvert de feuilles"],
        "leveladj": ["faible", "modérée", "régulière", "élevée", "habituelle", "limitée"],
        "parcel": ["P-01", "P-02", "P-03", "P-04", "P-05", "P-06", "P-07", "P-08", "P-09", "P-10", "P-11", "P-12", "P-14", "P-15", "P-16", "P-18"],
    },
}

EN_CONFIG = {
    "lang": "en",
    "title": "Regional monitoring summary report — file",
    "doc_prefix": "RM",
    "intro": (
        "This document collects field observations recorded by the technical "
        "teams during their latest monitoring campaign. Readings are grouped by "
        "sector and followed by the registry notes."
    ),
    "topics": [
        "weather observations",
        "hydrology",
        "forest parcels",
        "structures and equipment",
        "wildlife observations",
        "maintenance and logistics",
        "round summary",
    ],
    "heading": "Section {index} — {topic}",
    "needle": (
        "Registry note: archive reference {key} carries the retrieval code "
        "{value}. This code applies only to that record."
    ),
    "question": (
        "Question: In this report, what is the single-word retrieval code for "
        "archive reference {key}? Reply with only that word, in lowercase and "
        "without punctuation."
    ),
    "cancel_question": (
        "Question: list the integers from 1 to 300 separated by spaces, with no "
        "other explanation."
    ),
    "annex": "\n\nAppendix — control checksum:",
    "answer_words": [
        "slate", "willow", "harbor", "quartz", "copper", "amber", "granite",
        "cedar", "meadow", "falcon", "otter", "heron", "badger", "lantern",
        "compass", "cobalt", "nickel", "saffron", "lavender", "mint", "moss",
        "clover", "birch", "alder", "rowan", "thistle", "pebble", "cairn",
        "beacon", "kestrel", "osprey", "marlin", "walnut", "hazel", "juniper",
        "driftwood", "lighthouse", "marsh",
    ],
    "templates": [
        "The morning reading at station {station} shows {temp} °C, with {wind} wind and {hum} % relative humidity.",
        "Technicians checked sensor {station} around {hour}:00; the recorded values remain {quality}.",
        "Parcel {parcel} has {veg} vegetation, with no notable sign of {issue}.",
        "The flow of river {river} was estimated at {flow} cubic metres per second near {place}.",
        "Team {team} logged {n} observations during the {round} round on {day}.",
        "On trail {trail}, the crew noted {feature}, then continued to point {point}.",
        "Structure {structure} remains {state}; a visual check was entered on form {form}.",
        "Gauge {gauge} reads {level} centimetres above the marker, a {trend} change from the previous day.",
        "Water samples from zone {zone} show {quality} turbidity, consistent with seasonal values.",
        "The sky stayed {sky} through the morning, with {vis} visibility from overlook {place}.",
        "The maintenance group replaced {count} parts on {structure} before {hour}:00.",
        "Herb height in sector {parcel} reached {height} centimetres, a {trend} level for the season.",
        "No major anomaly was found along trail {trail}, despite {ground} ground.",
        "Team leader {team} sent form {form} to the office at {place} at the end of the day.",
        "Water temperature at {station} is {temp} °C, while conductivity remains {quality}.",
        "Field signs in zone {zone} confirm {leveladj} use since the start of the month.",
        "A follow-up check of gauge {gauge} took place around {hour}:00; the result is {state}.",
        "Parcel {parcel} was assigned to the {round} round on {day}, with {ground} ground.",
        "The basin level in zone {zone} changed by {level} centimetres, a {trend} shift over the last {n} hours.",
        "Crew {team} reports {vis} visibility and {sky} skies across zone {zone}.",
    ],
    "slots": {
        "station": ["A7", "B4", "C9", "D2", "E6", "F3", "G8", "H5", "J1", "K6"],
        "wind": ["light", "moderate", "irregular", "calm", "gusty", "variable"],
        "quality": ["stable", "normal", "acceptable", "regular", "consistent", "typical"],
        "veg": ["dense", "open", "thinned", "young", "mature", "mixed"],
        "issue": ["drought", "erosion", "disease", "trampling", "storm damage", "frost"],
        "river": ["the Wye", "the Tarn", "the Arve", "the Somme", "the Aube", "the Isere", "the Loire", "the Oise"],
        "place": ["Stone Bridge", "Green Vale", "Oak Ridge", "Lower Ford", "High Village", "North Bank", "Long Meadow", "Mill Corner"],
        "team": ["Alpha", "Bravo", "Delta", "North", "South", "East", "West", "Central"],
        "round": ["morning", "midday", "afternoon", "evening", "night", "follow-up"],
        "day": ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
        "trail": ["Springs", "Plateau", "Alders", "Hollow", "Rocks", "Mill", "Ponds", "Ridge"],
        "feature": ["an old marker", "a damaged sign", "an open fence", "a inspection chamber", "a small bridge", "a blocked culvert", "a measuring shelter", "a side path"],
        "point": ["P-12", "P-27", "P-34", "P-46", "P-58", "P-63", "P-71", "P-89"],
        "structure": ["the measuring weir", "the footbridge", "the spillway", "the water intake", "the buffer basin", "the lower valve", "the main chamber", "the standby pump"],
        "state": ["in good condition", "operational", "under watch", "clean", "stabilized", "functional"],
        "form": ["F-104", "F-112", "F-127", "F-138", "F-149", "F-156", "F-168", "F-175"],
        "trend": ["stable", "slightly higher", "slightly lower", "comparable", "within range", "to confirm"],
        "gauge": ["G-03", "G-07", "G-11", "G-14", "G-19", "G-22", "G-26", "G-31"],
        "zone": ["upper", "lower", "central", "north", "south", "east", "west", "riverside"],
        "sky": ["clear", "hazy", "overcast", "misty", "variable", "bright"],
        "vis": ["good", "excellent", "moderate", "reduced", "fair", "steady"],
        "ground": ["damp", "dry", "firm", "soft", "stony", "leaf-covered"],
        "leveladj": ["low", "moderate", "regular", "high", "usual", "limited"],
        "parcel": ["P-01", "P-02", "P-03", "P-04", "P-05", "P-06", "P-07", "P-08", "P-09", "P-10", "P-11", "P-12", "P-14", "P-15", "P-16", "P-18"],
    },
}

CONFIGS = {"fr": FR_CONFIG, "en": EN_CONFIG}

HELPER_CODE = r"""
import json
import sys
from tokenizers import Tokenizer

tokenizer = Tokenizer.from_file(sys.argv[1])

for line in sys.stdin:
    try:
        req = json.loads(line)
        op = req.get("op", "count")
        text = req["text"]
        enc = tokenizer.encode(text)
        if op == "count":
            out = {"count": len(enc.ids)}
        elif op == "locate":
            start, end = int(req["start"]), int(req["end"])
            hits = [i for i, (a, b) in enumerate(enc.offsets) if b > start and a < end]
            out = {
                "count": len(enc.ids),
                "first": hits[0] if hits else None,
                "last": hits[-1] if hits else None,
            }
        else:
            raise ValueError(f"unknown tokenizer op: {op}")
        sys.stdout.write(json.dumps(out, ensure_ascii=False) + "\n")
        sys.stdout.flush()
    except Exception as exc:
        sys.stdout.write(json.dumps({"error": f"{type(exc).__name__}: {exc}"}) + "\n")
        sys.stdout.flush()
"""


def _is_int(value):
    return type(value) is int


def _brief(event):
    text = json.dumps(event, ensure_ascii=False, separators=(",", ":"))
    return text if len(text) <= 300 else text[:297] + "..."


def render_prompt(content):
    return CHAT_PREFIX + content + CHAT_SUFFIX


def find_tokenizer_python():
    override = (
        os.environ.get("TRELLIS_CONTEXT_TOKENIZER_PYTHON")
        or os.environ.get("TRELLIS_TOKENIZER_PYTHON")
    )
    if override:
        path = Path(override).expanduser()
        if not path.is_file() or not os.access(str(path), os.X_OK):
            raise CheckError(f"tokenizer Python is not executable: {path}")
        # Do not resolve the venv's python symlink: CPython finds pyvenv.cfg
        # from the invocation path, so resolving it loses the venv packages.
        return path.absolute()
    candidates = [
        Path(__file__).resolve().parents[4] / "mix-stq1_0/.venv/bin/python",
        Path(sys.executable),
    ]
    for path in candidates:
        if path.is_file() and os.access(str(path), os.X_OK):
            return path
    raise CheckError(
        "cannot find mix-stq1_0/.venv/bin/python (set TRELLIS_TOKENIZER_PYTHON)"
    )


class TokenizerHelper:
    """Small stdlib client for the existing venv's tokenizers package."""

    def __init__(self, python, tokenizer_path):
        try:
            self.proc = subprocess.Popen(
                [str(python), "-u", "-c", HELPER_CODE, str(tokenizer_path)],
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                bufsize=0,
                text=False,
            )
        except OSError as exc:
            raise CheckError(f"cannot start tokenizer helper: {exc}") from exc
        self.buf = bytearray()

    def _stderr_tail(self):
        if self.proc.stderr is None:
            return ""
        try:
            fd = self.proc.stderr.fileno()
            os.set_blocking(fd, False)
            chunks = []
            while True:
                try:
                    chunk = os.read(fd, 4096)
                except BlockingIOError:
                    break
                if not chunk:
                    break
                chunks.append(chunk)
            return b"".join(chunks).decode("utf-8", "replace").strip()[-1200:]
        except (OSError, ValueError):
            return ""

    def request(self, obj, timeout=HELPER_TIMEOUT):
        if self.proc.poll() is not None:
            raise CheckError(
                f"tokenizer helper exited before request (status {self.proc.returncode})"
            )
        data = (
            json.dumps(obj, ensure_ascii=False, separators=(",", ":")) + "\n"
        ).encode("utf-8")
        try:
            self.proc.stdin.write(data)
            self.proc.stdin.flush()
        except (BrokenPipeError, OSError, ValueError) as exc:
            tail = self._stderr_tail()
            raise CheckError(
                f"tokenizer helper write failed: {exc}" + (f": {tail}" if tail else "")
            ) from exc
        deadline = time.monotonic() + timeout
        while True:
            nl = self.buf.find(b"\n")
            if nl >= 0:
                raw = bytes(self.buf[:nl])
                del self.buf[: nl + 1]
                if not raw.strip():
                    continue
                try:
                    response = json.loads(raw.decode("utf-8"))
                except (UnicodeDecodeError, json.JSONDecodeError) as exc:
                    raise CheckError(f"tokenizer helper invalid response: {exc}") from exc
                if "error" in response:
                    raise CheckError(f"tokenizer helper error: {response['error']}")
                return response
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                tail = self._stderr_tail()
                raise CheckError(
                    f"tokenizer helper timed out after {timeout:.0f}s"
                    + (f": {tail}" if tail else "")
                )
            try:
                readable, _, _ = select.select(
                    [self.proc.stdout], [], [], min(0.2, remaining)
                )
            except InterruptedError:
                continue
            if not readable:
                if self.proc.poll() is not None:
                    chunk = self.proc.stdout.read() or b""
                    if chunk:
                        self.buf.extend(chunk)
                        continue
                    tail = self._stderr_tail()
                    raise CheckError(
                        f"tokenizer helper exited with status {self.proc.returncode}"
                        + (f": {tail}" if tail else "")
                    )
                continue
            chunk = os.read(self.proc.stdout.fileno(), 65536)
            if not chunk:
                tail = self._stderr_tail()
                raise CheckError(
                    "tokenizer helper closed stdout unexpectedly"
                    + (f": {tail}" if tail else "")
                )
            self.buf.extend(chunk)

    def count_prompt(self, content):
        value = self.request({"op": "count", "text": render_prompt(content)}).get("count")
        if not _is_int(value) or value < 0:
            raise CheckError(f"tokenizer helper returned invalid count {value!r}")
        return value

    def locate(self, rendered, start, end):
        response = self.request(
            {"op": "locate", "text": rendered, "start": start, "end": end}
        )
        count, first, last = response.get("count"), response.get("first"), response.get("last")
        if not _is_int(count) or count <= 0:
            raise CheckError("tokenizer locate returned an invalid token count")
        if first is None or last is None or not _is_int(first) or not _is_int(last):
            raise CheckError("tokenizer locate did not find the needle span")
        if not (0 <= first <= last < count):
            raise CheckError("tokenizer locate returned an out-of-range span")
        return count, first, last

    def close(self):
        proc = getattr(self, "proc", None)
        if proc is None:
            return
        if proc.stdin is not None:
            with suppress(OSError, ValueError):
                proc.stdin.close()
        try:
            proc.wait(timeout=2.0)
        except subprocess.TimeoutExpired:
            with suppress(OSError):
                proc.terminate()
            try:
                proc.wait(timeout=2.0)
            except subprocess.TimeoutExpired:
                with suppress(OSError):
                    proc.kill()
                with suppress(subprocess.TimeoutExpired, OSError):
                    proc.wait(timeout=2.0)
        for stream in (proc.stdout, proc.stderr):
            if stream is not None:
                with suppress(OSError):
                    stream.close()
        self.proc = None

    def __enter__(self):
        return self

    def __exit__(self, exc_type, exc, tb):
        self.close()
        return False


def derive_seed(seed, label):
    digest = hashlib.sha256(f"{seed}:{label}".encode("utf-8")).digest()
    return int.from_bytes(digest[:8], "big")


def _slot_value(rng, cfg, name):
    lang = cfg["lang"]
    if name == "temp":
        sep = "," if lang == "fr" else "."
        return f"{rng.randint(-2, 25)}{sep}{rng.randint(0, 9)}"
    if name == "flow":
        sep = "," if lang == "fr" else "."
        return f"{rng.randint(1, 85)}{sep}{rng.randint(0, 9)}"
    if name == "hum":
        return str(rng.randint(38, 98))
    if name == "hour":
        return f"{rng.randint(6, 18):02d}"
    if name == "n":
        return str(rng.randint(3, 48))
    if name == "level":
        return str(rng.randint(12, 340))
    if name == "height":
        return str(rng.randint(15, 180))
    if name == "count":
        return str(rng.randint(1, 9))
    values = cfg["slots"].get(name)
    if not values:
        raise CheckError(f"internal: missing filler slot {name!r}")
    return rng.choice(values)


def _make_sentence(rng, cfg, index):
    template = cfg["templates"][rng.randrange(len(cfg["templates"]))]
    return re.sub(
        r"\{(\w+)\}",
        lambda match: _slot_value(rng, cfg, match.group(1)),
        template,
    )


def _word_in_text(word, text):
    return re.search(rf"(?<!\w){re.escape(word)}(?!\w)", text, re.IGNORECASE) is not None


def _config_static_text(cfg):
    parts = [
        cfg["title"],
        cfg["intro"],
        cfg["needle"],
        cfg["question"],
        cfg["cancel_question"],
        cfg["annex"],
    ]
    parts.extend(cfg["topics"])
    parts.extend(cfg["templates"])
    for values in cfg["slots"].values():
        parts.extend(values)
    return "\n".join(parts)


def pick_case_spec(master_seed, label, cfg, used_keys, used_values):
    rng = random.Random(derive_seed(master_seed, f"spec:{label}"))
    while True:
        prefix = rng.choice(
            ["AR", "BR", "CR", "DR", "FR", "GR", "KR", "LR", "MR", "NR", "PR", "SR", "TR", "VR", "WR"]
        )
        key = f"{prefix}-{rng.randint(1000, 9999)}"
        if key not in used_keys:
            used_keys.add(key)
            break
    static_text = _config_static_text(cfg)
    choices = [
        word for word in cfg["answer_words"]
        if word not in used_values
        and word.casefold() not in static_text.casefold()
    ]
    if not choices:
        raise CheckError("internal: no unused synthetic answer words available")
    value = rng.choice(choices)
    used_values.add(value)
    case_seed = rng.getrandbits(64)
    return {"key": key, "value": value, "case_seed": case_seed}


def build_document(cfg, case_seed, key, value, n_sentences):
    rng = random.Random(case_seed ^ 0xF111E5)
    doc_id = f"{cfg['doc_prefix']}-{rng.randint(1000, 9999)}"
    header = f"{cfg['title']} {doc_id}.\n{cfg['intro']}"
    sentences = [_make_sentence(rng, cfg, i) for i in range(n_sentences)]
    paragraphs = [
        " ".join(sentences[i : i + 4]) for i in range(0, len(sentences), 4)
    ]
    blocks = [header]
    sec_index = 0
    for offset in range(0, len(paragraphs), 3):
        sec_index += 1
        topic = cfg["topics"][(sec_index - 1) % len(cfg["topics"])]
        heading = cfg["heading"].format(index=sec_index, topic=topic)
        group = paragraphs[offset : offset + 3]
        if group:
            blocks.append(heading + "\n" + group[0])
            blocks.extend(group[1:])
    needle = cfg["needle"].format(key=key, value=value)
    body = "\n\n".join(blocks)
    # Insert the needle near the document midpoint at a paragraph or sentence
    # boundary so even the shorter 2048-token case stays close to 50%.
    candidates = []
    for match in re.finditer(r"\n\n", body):
        candidates.append((match.start(), "paragraph", match.start(), match.start()))
    for match in re.finditer(r"\.\s+(?=[A-ZÀ-ÖØ-Þ])", body):
        start = match.start() + 1
        candidates.append((start, "sentence", start, match.end()))
    if not candidates:
        cut = len(header)
        content = body[:cut] + "\n\n" + needle + body[cut:]
    else:
        _, kind, start, end = min(
            candidates, key=lambda item: abs(item[0] - len(body) / 2.0)
        )
        if kind == "paragraph":
            content = body[:start] + "\n\n" + needle + body[start:]
        else:
            content = body[:start] + "\n\n" + needle + "\n\n" + body[end:]
    return content, needle


def _make_checksum_letters(case_seed, wanted):
    rng = random.Random(case_seed ^ 0xC0DEC0DE)
    letters = [rng.choice(string.ascii_lowercase) for _ in range(128)]
    while len(letters) < wanted:
        letters.extend(rng.choice(string.ascii_lowercase) for _ in range(128))
    return letters


def build_exact_case(helper, cfg, spec, target, locate_needle=False):
    question = cfg["question"].format(key=spec["key"])
    annex = cfg["annex"]
    letters = _make_checksum_letters(spec["case_seed"], max(128, target + 16))
    header_cache = {}

    def make_doc(n):
        doc, needle = build_document(
            cfg, spec["case_seed"], spec["key"], spec["value"], n
        )
        return doc, needle

    def count_with_annex_header(n):
        if n not in header_cache:
            doc, _ = make_doc(n)
            header_cache[n] = helper.count_prompt(doc + annex + "\n\n" + question)
        return header_cache[n]

    if count_with_annex_header(1) > target - 2:
        lo = 0
    else:
        lo = 1
        hi = 2
        while count_with_annex_header(hi) <= target - 2:
            lo = hi
            hi *= 2
            if hi > 20000:
                raise CheckError(f"cannot fit synthetic document to {target} tokens")
        while lo + 1 < hi:
            mid = (lo + hi) // 2
            if count_with_annex_header(mid) <= target - 2:
                lo = mid
            else:
                hi = mid

    built = None
    n = lo
    for _ in range(24):
        doc, needle = make_doc(n)
        base_content = doc + annex + "\n\n" + question
        base_count = helper.count_prompt(base_content)
        gap = target - base_count
        if gap >= 0:
            for delta in (0, -1, 1, -2, 2, -3, 3, -4, 4, -5, 5):
                k = gap + delta
                if k < 0:
                    continue
                tail = annex + (" " + " ".join(letters[:k]) if k else "")
                content = doc + tail + "\n\n" + question
                count = helper.count_prompt(content)
                if count == target:
                    built = (k, tail, content, count, doc, needle)
                    break
            if built is not None:
                break
        if n <= 0:
            break
        n -= 1
    if built is None:
        raise CheckError(f"could not tune synthetic prompt to exactly {target} tokens")

    k, tail, content, count, doc, needle = built
    rendered = render_prompt(content)
    raw = rendered.encode("utf-8")
    if count != target:
        raise CheckError(f"synthetic prompt token mismatch: {count} != {target}")
    if len(re.findall(rf"(?<!\w){re.escape(spec['value'])}(?!\w)", doc, re.IGNORECASE)) != 1:
        raise CheckError("internal: answer word is not unique in synthetic document")
    if doc.count(spec["key"]) != 1:
        raise CheckError("internal: archive key is not unique in synthetic document")
    if not _word_in_text(spec["value"], content[: -len(question)]):
        raise CheckError("internal: answer word missing from document")

    located = None
    if locate_needle:
        needle_start = doc.index(needle)
        needle_end = needle_start + len(needle)
        loc_count, first, last = helper.locate(rendered, needle_start, needle_end)
        if loc_count != target:
            raise CheckError(
                f"needle locate count {loc_count} != expected {target}"
            )
        center = ((first + last + 1) / 2.0) / loc_count
        located = (first, last, center)

    return {
        "content": content,
        "doc": doc,
        "tail": tail,
        "question": question,
        "tokens": count,
        "bytes": len(raw),
        "chars": len(rendered),
        "letters": k,
        "key": spec["key"],
        "value": spec["value"],
        "needle": needle,
        "doc_with_tail": doc + tail,
        "located": located,
    }


def wait_ready(bridge, model_name, context, timeout):
    seen = {"loading": False}

    def handle(event):
        kind = event.get("type")
        if kind == "loading":
            if seen["loading"]:
                raise CheckError("bridge sent more than one loading event")
            if event.get("model") != model_name:
                raise CheckError(
                    f"loading: expected model {model_name!r}, got {event.get('model')!r}"
                )
            seen["loading"] = True
            return None
        if kind == "ready":
            if not seen["loading"]:
                raise CheckError("ready arrived before loading")
            if event.get("model") != model_name:
                raise CheckError(
                    f"ready: expected model {model_name!r}, got {event.get('model')!r}"
                )
            protocol = event.get("bridge_protocol")
            if not _is_int(protocol) or protocol != 1:
                raise CheckError(f"ready: bridge_protocol must be 1, got {protocol!r}")
            limit = event.get("context_limit")
            if not _is_int(limit) or limit != context:
                raise CheckError(
                    f"ready: context_limit {limit!r} != requested {context}"
                )
            model_limit = event.get("model_context_limit")
            if model_limit is not None and (
                not _is_int(model_limit) or model_limit < context
            ):
                raise CheckError(f"ready: invalid model_context_limit {model_limit!r}")
            if "metal_enabled" in event and event.get("metal_enabled") is not True:
                raise CheckError("ready: metal_enabled must be true")
            if "mlx_enabled" in event and event.get("mlx_enabled") is not False:
                raise CheckError("ready: mlx_enabled must be false")
            return event
        if kind == "error":
            raise CheckError(f"bridge startup error: {event.get('message')!r}")
        raise CheckError(f"unexpected event before ready: {_brief(event)}")

    return bridge.wait_until("loading/ready", timeout, handle)


def validate_generation_stats(complete, expected_tokens, context, max_tokens, label):
    stats = complete.get("stats")
    if not isinstance(stats, dict):
        raise CheckError(f"{label}: complete.stats is not an object")
    required = (
        "prompt_tokens",
        "generated_tokens",
        "cached_prompt_tokens",
        "evaluated_prompt_tokens",
        "context_used",
        "context_limit",
    )
    values = {}
    for key in required:
        value = stats.get(key)
        if not _is_int(value) or value < 0:
            raise CheckError(
                f"{label}: stats.{key} must be a non-negative integer, got {value!r}"
            )
        values[key] = value
    if values["prompt_tokens"] != expected_tokens:
        raise CheckError(
            f"{label}: stats.prompt_tokens {values['prompt_tokens']} != tokenizer "
            f"count {expected_tokens}"
        )
    if values["prompt_tokens"] >= context:
        raise CheckError(f"{label}: prompt_tokens must be below context_limit")
    if values["context_limit"] != context:
        raise CheckError(
            f"{label}: stats.context_limit {values['context_limit']} != {context}"
        )
    if values["generated_tokens"] <= 0:
        raise CheckError(f"{label}: stats.generated_tokens must be positive")
    if values["generated_tokens"] > max_tokens:
        raise CheckError(
            f"{label}: stats.generated_tokens {values['generated_tokens']} exceeds "
            f"max_tokens {max_tokens}"
        )
    if values["cached_prompt_tokens"] > values["prompt_tokens"]:
        raise CheckError(f"{label}: cached_prompt_tokens exceeds prompt_tokens")
    if (
        values["evaluated_prompt_tokens"]
        != values["prompt_tokens"] - values["cached_prompt_tokens"]
    ):
        raise CheckError(
            f"{label}: evaluated_prompt_tokens != prompt_tokens - cached_prompt_tokens"
        )
    expected_used = values["prompt_tokens"] + values["generated_tokens"]
    if values["context_used"] != expected_used:
        raise CheckError(
            f"{label}: stats.context_used {values['context_used']} != "
            f"prompt+generated {expected_used}"
        )
    if values["context_used"] > context:
        raise CheckError(
            f"{label}: stats.context_used {values['context_used']} exceeds {context}"
        )
    for key in (
        "ttft_seconds",
        "elapsed_seconds",
        "prefill_tps",
        "decode_tps",
        "prefill_seconds",
        "decode_seconds",
    ):
        if key in stats:
            value = stats[key]
            if (
                isinstance(value, bool)
                or not isinstance(value, (int, float))
                or not math.isfinite(value)
                or value < 0
            ):
                raise CheckError(
                    f"{label}: stats.{key} must be finite and non-negative, got {value!r}"
                )
    if "context_full" in complete:
        flag = complete["context_full"]
        if not isinstance(flag, bool):
            raise CheckError(f"{label}: complete.context_full must be a boolean")
        if flag != (values["context_used"] >= context):
            raise CheckError(f"{label}: complete.context_full disagrees with context_used")
    if "stop_reason" in complete and not isinstance(complete["stop_reason"], str):
        raise CheckError(f"{label}: complete.stop_reason must be a string")
    return values


def collect_generation(bridge, request_id, expected_tokens, context, max_tokens, timeout, label):
    deltas = []
    usage = {"count": 0}

    def handle(event):
        kind = event.get("type")
        if kind == "error":
            raise CheckError(f"{label}: engine error: {event.get('message')!r}")
        require_rid(event, request_id, label)
        if kind == "context_usage":
            if usage["count"]:
                raise CheckError(f"{label}: duplicate context_usage event")
            if deltas:
                raise CheckError(f"{label}: context_usage arrived after delta")
            used, limit = event.get("used_tokens"), event.get("context_limit")
            if not _is_int(used) or used != expected_tokens:
                raise CheckError(
                    f"{label}: context_usage used_tokens {used!r} != tokenizer "
                    f"count {expected_tokens}"
                )
            if not _is_int(limit) or limit != context:
                raise CheckError(
                    f"{label}: context_usage context_limit {limit!r} != {context}"
                )
            usage["count"] = 1
            return None
        if kind == "delta":
            if usage["count"] != 1:
                raise CheckError(f"{label}: delta arrived before context_usage")
            phase, text = event.get("phase"), event.get("text")
            if phase != "answer":
                raise CheckError(f"{label}: delta phase must be 'answer', got {phase!r}")
            if not isinstance(text, str):
                raise CheckError(f"{label}: delta text is not a string")
            deltas.append(text)
            return None
        if kind == "complete":
            if usage["count"] != 1:
                raise CheckError(f"{label}: complete arrived before context_usage")
            return event
        if kind == "cancelled":
            raise CheckError(f"{label}: generation was cancelled unexpectedly")
        raise CheckError(f"{label}: unexpected event {_brief(event)}")

    complete = bridge.wait_until(label, timeout, handle)
    streamed = "".join(deltas)
    if not streamed:
        raise CheckError(f"{label}: no answer delta text was streamed")
    if "assistant_context" in complete:
        answer = complete["assistant_context"]
        if not isinstance(answer, str):
            raise CheckError(f"{label}: complete.assistant_context is not a string")
        if answer != streamed:
            raise CheckError(
                f"{label}: streamed answer {streamed!r} != complete.assistant_context {answer!r}"
            )
    else:
        answer = streamed
    stats = validate_generation_stats(complete, expected_tokens, context, max_tokens, label)
    return answer, streamed, stats


def expect_preinference_error(bridge, request_id, timeout, label):
    def handle(event):
        kind = event.get("type")
        if kind == "error":
            rid = event.get("request_id")
            if rid != request_id:
                raise CheckError(
                    f"{label}: error request_id {rid!r} != {request_id!r} ({_brief(event)})"
                )
            message = event.get("message")
            if not isinstance(message, str) or not message.strip():
                raise CheckError(f"{label}: error event has no message")
            return event
        if kind in ("context_usage", "delta", "complete", "cancelled"):
            raise CheckError(
                f"{label}: expected error before inference, got {kind} ({_brief(event)})"
            )
        raise CheckError(f"{label}: unexpected event {_brief(event)}")

    started = time.monotonic()
    event = bridge.wait_until(label, timeout, handle)
    return event, time.monotonic() - started


def wait_cancel_usage(bridge, request_id, expected_tokens, context, timeout, label):
    def handle(event):
        kind = event.get("type")
        if kind == "error":
            raise CheckError(f"{label}: engine error: {event.get('message')!r}")
        require_rid(event, request_id, label)
        if kind == "context_usage":
            used, limit = event.get("used_tokens"), event.get("context_limit")
            if not _is_int(used) or used != expected_tokens:
                raise CheckError(
                    f"{label}: context_usage used_tokens {used!r} != {expected_tokens}"
                )
            if not _is_int(limit) or limit != context:
                raise CheckError(
                    f"{label}: context_usage context_limit {limit!r} != {context}"
                )
            return event
        if kind in ("delta", "complete", "cancelled"):
            raise CheckError(
                f"{label}: expected context_usage first, got {kind} ({_brief(event)})"
            )
        raise CheckError(f"{label}: unexpected event {_brief(event)}")

    return bridge.wait_until(label, timeout, handle)


def wait_cancelled(bridge, request_id, timeout, label):
    def handle(event):
        kind = event.get("type")
        if kind == "error":
            raise CheckError(f"{label}: engine error: {event.get('message')!r}")
        require_rid(event, request_id, label)
        if kind == "delta":
            if event.get("phase") != "answer" or not isinstance(event.get("text"), str):
                raise CheckError(f"{label}: malformed delta while cancelling")
            return None
        if kind == "context_usage":
            raise CheckError(f"{label}: duplicate context_usage while cancelling")
        if kind == "cancelled":
            return event
        if kind == "complete":
            raise CheckError(f"{label}: generation completed instead of cancelling")
        raise CheckError(f"{label}: unexpected event {_brief(event)}")

    return bridge.wait_until(label, timeout, handle)


def run_retrieval_case(bridge, case, context, seed, label, max_tokens=MAX_NEW_TOKENS):
    rid = f"{label}-{seed}"
    request = generate_request(
        rid,
        f"conv-{label}-{seed}",
        [("user", case["content"])],
        max_tokens=max_tokens,
    )
    bridge.send_json(request)
    answer, streamed, stats = collect_generation(
        bridge, rid, case["tokens"], context, max_tokens, GEN_TIMEOUT, label
    )
    if answer.strip().casefold() != case["value"].casefold():
        raise CheckError(
            f"{label}: retrieval mismatch: expected exact value {case['value']!r}, "
            f"got {answer!r}"
        )
    if streamed != answer:
        raise CheckError(f"{label}: streamed answer and final answer differ")
    return answer, stats


def print_prepared(case, context, label):
    located = case.get("located")
    center_text = ""
    if located is not None:
        first, last, center = located
        center_text = (
            f" needle_tokens={first}..{last} center={center * 100:.2f}%"
        )
    print(
        f"PREPARED {label}: prompt_tokens={case['tokens']} "
        f"ratio={case['tokens'] / context * 100:.2f}% bytes={case['bytes']} "
        f"checksum_letters={case['letters']}{center_text}",
        flush=True,
    )


def _on_sigterm(signum, frame):
    raise KeyboardInterrupt


def main(argv=None):
    parser = argparse.ArgumentParser(
        description=(
            "Long-context retrieval checker for the native Blood LFM3 bridge "
            "(synthetic document, exact tokenizer counts, over-limit and "
            "cancellation controls)."
        )
    )
    parser.add_argument("binary", type=Path, help="path to lfm3_blood executable")
    parser.add_argument("model_dir", type=Path, help="model directory with tokenizer.json")
    parser.add_argument("gpu_lock", type=Path, help="path to serialized GPU lock file")
    parser.add_argument(
        "--context",
        type=int,
        default=8192,
        help="bridge context length (e.g. 2048, 4096, 8192; default: 8192)",
    )
    parser.add_argument(
        "--language",
        choices=("fr", "en"),
        default="fr",
        help="language for the synthetic document and question (default: fr)",
    )
    parser.add_argument(
        "--seed",
        type=int,
        default=None,
        help="optional seed to reproduce a generated document (default: random)",
    )
    args = parser.parse_args(argv)

    if args.context < MIN_CONTEXT:
        parser.error(f"--context must be at least {MIN_CONTEXT}")
    if args.seed is not None and args.seed < 0:
        parser.error("--seed must be non-negative")

    seed = args.seed if args.seed is not None else secrets.randbits(63)
    with suppress(ValueError):
        signal.signal(signal.SIGTERM, _on_sigterm)

    helper = None
    bridge = None
    lock_fd = None
    try:
        binary = args.binary.expanduser().resolve()
        model_dir = args.model_dir.expanduser().resolve()
        lock_path = args.gpu_lock.expanduser()
        if not binary.is_file() or not os.access(str(binary), os.X_OK):
            raise CheckError(f"binary is not executable: {binary}")
        if not model_dir.is_dir():
            raise CheckError(f"model directory does not exist: {model_dir}")
        for name in ("model.safetensors", "tokenizer.json"):
            if not (model_dir / name).is_file():
                raise CheckError(f"missing {name} in model directory {model_dir}")
        basename = model_dir.name
        if not basename:
            raise CheckError(f"invalid model directory: {model_dir}")

        tokenizer_python = find_tokenizer_python()
        tokenizer_path = model_dir / "tokenizer.json"
        context = args.context
        cfg = CONFIGS[args.language]

        print(
            f"CONFIG binary={binary} model_dir={model_dir} lock={lock_path} "
            f"context={context} language={args.language} seed={seed}",
            flush=True,
        )

        helper = TokenizerHelper(tokenizer_python, tokenizer_path)
        used_keys, used_values = set(), set()
        low_target = context // 2
        high_target = (context * 95 + 99) // 100
        over_target = context + 1

        low_spec = pick_case_spec(seed, "low", cfg, used_keys, used_values)
        high_spec = pick_case_spec(seed, "high", cfg, used_keys, used_values)
        over_spec = pick_case_spec(seed, "over", cfg, used_keys, used_values)

        low_case = build_exact_case(
            helper, cfg, low_spec, low_target, locate_needle=True
        )
        high_case = build_exact_case(
            helper, cfg, high_spec, high_target, locate_needle=True
        )
        over_case = build_exact_case(
            helper, cfg, over_spec, over_target, locate_needle=False
        )
        if low_case["tokens"] != low_target:
            raise CheckError("internal: low case token count mismatch")
        if high_case["tokens"] != high_target:
            raise CheckError("internal: high case token count mismatch")
        if over_case["tokens"] != over_target:
            raise CheckError("internal: over-limit case token count mismatch")
        if not (0.48 <= low_case["tokens"] / context <= 0.52):
            raise CheckError("low retrieval case is not near 50% context")
        if not (high_case["tokens"] / context > 0.94):
            raise CheckError("high retrieval case is not above 94% context")
        if high_case["tokens"] + MAX_NEW_TOKENS >= context:
            raise CheckError("high retrieval case leaves no room for the answer")
        if over_case["tokens"] <= context:
            raise CheckError("over-limit control does not exceed context")
        for case, name in ((low_case, "low"), (high_case, "high")):
            if case["located"] is None:
                raise CheckError(f"{name}: missing needle location")
            _, _, center = case["located"]
            if not (0.40 <= center <= 0.60):
                raise CheckError(
                    f"{name}: needle center {center:.3f} is not near document middle"
                )

        cancel_content = (
            low_case["doc_with_tail"] + "\n\n" + cfg["cancel_question"]
        )
        cancel_tokens = helper.count_prompt(cancel_content)
        cancel_max_tokens = min(512, context - cancel_tokens - 2)
        if cancel_tokens >= context or cancel_max_tokens < 16:
            raise CheckError("cancellation control does not fit in the context")

        print_prepared(low_case, context, "low")
        print_prepared(high_case, context, "high")
        print(
            f"PREPARED over-limit: prompt_tokens={over_case['tokens']} "
            f"bytes={over_case['bytes']} (limit={context})",
            flush=True,
        )
        print(
            f"PREPARED cancel: prompt_tokens={cancel_tokens} max_tokens={cancel_max_tokens}",
            flush=True,
        )
        helper.close()
        helper = None

        lock_fd = acquire_lock(lock_path)
        print(f"PASS GPU lock acquired: {lock_path}", flush=True)

        env = os.environ.copy()
        env["TRELLIS_BLOOD_MODEL"] = str(model_dir)
        if not os.path.isabs(env["TRELLIS_BLOOD_MODEL"]):
            raise CheckError("TRELLIS_BLOOD_MODEL must be an absolute directory")
        bridge = Bridge(
            [str(binary), "bridge", basename, "--context-length", str(context)],
            env,
        )
        wait_ready(bridge, basename, context, LOAD_TIMEOUT)
        print(
            f"PASS bridge loading/ready: context_limit={context} "
            f"model={basename}",
            flush=True,
        )

        # Control 1: a prompt at context+1 tokens must fail before context_usage.
        over_rid = f"overlimit-{seed}"
        over_request = generate_request(
            over_rid,
            f"conv-over-{seed}",
            [("user", over_case["content"])],
            max_tokens=1,
        )
        bridge.send_json(over_request)
        error_event, over_elapsed = expect_preinference_error(
            bridge, over_rid, ERROR_TIMEOUT, "over-limit prompt"
        )
        print(
            f"PASS over-limit rejected before inference: "
            f"tokens={over_case['tokens']} elapsed={over_elapsed:.2f}s "
            f"error={error_event['message']!r}",
            flush=True,
        )
        if bridge.proc.poll() is not None:
            raise CheckError("bridge exited after rejecting an over-limit prompt")

        # Control 2: cancel a long-context request right after context_usage,
        # then run the low retrieval on the same process as the resume check.
        cancel_rid = f"cancel-{seed}"
        cancel_request = generate_request(
            cancel_rid,
            f"conv-cancel-{seed}",
            [("user", cancel_content)],
            max_tokens=cancel_max_tokens,
        )
        bridge.send_json(cancel_request)
        wait_cancel_usage(
            bridge,
            cancel_rid,
            cancel_tokens,
            context,
            GEN_TIMEOUT,
            "cancel request start",
        )
        if bridge.proc.poll() is not None:
            raise CheckError("bridge exited before cancellation")
        try:
            os.kill(bridge.proc.pid, signal.SIGUSR1)
        except OSError as exc:
            raise CheckError(f"could not send SIGUSR1: {exc}") from exc
        wait_cancelled(bridge, cancel_rid, CANCEL_TIMEOUT, "SIGUSR1 cancellation")
        print(
            f"PASS SIGUSR1 cancellation at long context: tokens={cancel_tokens} "
            f"(waiting for resume request)",
            flush=True,
        )

        # Actual retrieval cases. The low case doubles as the resume check.
        low_answer, low_stats = run_retrieval_case(
            bridge, low_case, context, seed, "low-retrieval"
        )
        print(
            f"PASS 50% retrieval: prompt={low_stats['prompt_tokens']} "
            f"generated={low_stats['generated_tokens']} "
            f"cached={low_stats['cached_prompt_tokens']} "
            f"context_limit={low_stats['context_limit']} answer={low_answer!r}",
            flush=True,
        )
        if low_stats["cached_prompt_tokens"] != 0:
            raise CheckError(
                "cancellation did not restore a clean cache for the resume request: "
                f"cached_prompt_tokens={low_stats['cached_prompt_tokens']}"
            )
        if bridge.proc.poll() is not None:
            raise CheckError("bridge exited after resume request")

        high_answer, high_stats = run_retrieval_case(
            bridge, high_case, context, seed, "high-retrieval"
        )
        print(
            f"PASS >94% retrieval: prompt={high_stats['prompt_tokens']} "
            f"generated={high_stats['generated_tokens']} "
            f"cached={high_stats['cached_prompt_tokens']} "
            f"context_used={high_stats['context_used']} "
            f"context_limit={high_stats['context_limit']} answer={high_answer!r}",
            flush=True,
        )

        if bridge.peak_rss <= 0:
            raise CheckError("memory guard did not observe bridge RSS")
        if bridge.peak_rss > BRIDGE_RSS_LIMIT:
            raise CheckError(
                f"bridge RSS {bridge.peak_rss / 1024 ** 3:.2f} GiB exceeds guard"
            )
        print(
            f"PASS memory guard: peak_rss={bridge.peak_rss / 1024 ** 2:.1f} MiB "
            f"limit={BRIDGE_RSS_LIMIT / 1024 ** 2:.0f} MiB",
            flush=True,
        )
        print(
            "PASS stats/limit/UTF-8: exact tokenizer counts matched both "
            "context_usage and complete.stats",
            flush=True,
        )
        print("PASS: long-context retrieval checks passed", flush=True)
        return 0

    except CheckError as exc:
        print(f"FAIL: {exc}", file=sys.stderr)
        if bridge is not None:
            tail = bridge.stderr_tail()
            if tail:
                print(f"--- engine stderr ---\n{tail}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("FAIL: interrupted", file=sys.stderr)
        return 130
    finally:
        try:
            if helper is not None:
                helper.close()
        finally:
            try:
                if bridge is not None:
                    bridge.close()
            finally:
                if lock_fd is not None:
                    with suppress(OSError):
                        fcntl.flock(lock_fd, fcntl.LOCK_UN)
                    with suppress(OSError):
                        os.close(lock_fd)


if __name__ == "__main__":
    sys.exit(main())

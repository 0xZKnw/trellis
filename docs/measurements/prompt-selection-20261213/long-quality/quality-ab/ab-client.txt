"""Local document QA through the MLXL3 bridge. Run with python -m benchmarks.eval_prompt_selection."""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import random
import signal
import time
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path
from threading import Timer

from benchmarks.prompt_selection import prepare
from benchmarks.qwen4_ar_sweep import summary, swap_used
from benchmarks.qwen4_mtp_bridge import GREEDY, Bridge, BridgeError


class Client(Bridge):
    first: float | None = None

    def event(self, deadline: float) -> dict:
        event = super().event(deadline)
        if not isinstance(event, dict) or not isinstance(event.get("type"), str):
            raise BridgeError("Malformed event")
        if event["type"] == "delta" and event.get("text") and self.first is None:
            self.first = time.perf_counter()
        return event

    def ask(
        self,
        document: str,
        question: str,
        full: bool,
        budget: int,
        timeout: float,
        *,
        matched_header: bool = False,
        structured_mode: bool = False,
        group_states: bool = True,
    ) -> dict:
        self.first = None
        started = time.perf_counter()
        if structured_mode:
            if full:
                raise ValueError("Full and structured selection are mutually exclusive")
            from benchmarks.context_probe import structured

            text, fallback = structured(document, question, group_states=group_states)
        else:
            text, fallback = prepare(document, question, full=full, matched_header=matched_header)
        prepared = time.perf_counter()
        # A silent child can also block the pipe write on a large document.
        guard = Timer(timeout, self.process.kill)
        guard.start()
        try:
            result = self.generate(
                timeout,
                0,
                budget,
                GREEDY,
                reasoning_effort="none",
                messages=[{"role": "user", "content": text}],
            )
        finally:
            guard.cancel()
            guard.join()
        stats = result["stats"]
        answer = result["text"].strip()
        if (
            not answer
            or not self.first
            or not isinstance(result["token_hash"], str)
            or not result["token_hash"]
        ):
            raise BridgeError("No visible answer or token digest")
        row = summary(stats)
        if any(isinstance(v, float) and not math.isfinite(v) for v in row.values()):
            raise BridgeError("Non-finite statistics")
        for key in (
            "prefill_seconds",
            "ttft_seconds",
            "mlx_peak_bytes",
            "process_lifetime_peak_bytes",
        ):
            if type(row[key]) not in (int, float) or row[key] <= 0:
                raise BridgeError(f"Invalid {key}")
        if (
            any(
                type(stats[k]) is not int
                for k in (
                    "cached_prompt_tokens",
                    "evaluated_prompt_tokens",
                    "prompt_tokens",
                    "generated_tokens",
                )
            )
            or stats["cached_prompt_tokens"] != 0
            or stats["evaluated_prompt_tokens"] != stats["prompt_tokens"]
            or not 0 < stats["generated_tokens"] <= budget
            or stats["prompt_tokens"] <= 0
        ):
            raise BridgeError("Unexpected token counts or cache hit")
        return dict(
            row,
            full=full,
            fallback=fallback,
            answer=answer,
            token_hash=result["token_hash"],
            prepare_client_s=prepared - started,
            first_text_s=self.first - started,
            total_client_s=time.perf_counter() - started,
            prompt_sha256=hashlib.sha256(text.encode()).hexdigest(),
        )


@contextmanager
def connect(args: argparse.Namespace) -> Iterator[Client]:
    os.environ["MLXL3_QWEN4_PREFIX_STORE"] = "0"
    client = Client(args.binary, args.model, [])
    try:
        client.ready(args.timeout)
        yield client
    except BaseException:
        client.process.kill()
        raise
    finally:
        client.close()


def register(size: int) -> tuple[list[str], list[str]]:
    rng = random.Random(137)
    codes = [str(x) for x in rng.sample(range(10000, 100000), size)]
    return [f"Lot {i:04d} : code {code}, centre Nord." for i, code in enumerate(codes)], codes


def lookup(size: int, index: int) -> tuple[str, str, str]:
    lines, codes = register(size)
    return (
        "\n".join(lines),
        f"Quel est le code du lot {index:04d} ? Réponds uniquement par le nombre.",
        codes[index],
    )


def questions() -> Iterator[tuple[str, str, str, str]]:
    for index in (0, 60, 119):
        yield f"lookup-{index}", *lookup(120, index)
    lines, codes = register(120)
    document = "\n".join(lines)
    yield (
        "pair",
        document,
        "Codes des lots 0097 et 0014 dans cet ordre ? Format 12345/67890 uniquement.",
        f"{codes[97]}/{codes[14]}",
    )
    yield (
        "absent",
        document,
        "Code du lot 0500 ? Si introuvable, réponds ABSENT. Rien d'autre.",
        "ABSENT",
    )
    yield "global", document, "Combien de lots au total ? Un nombre uniquement.", "120"
    lines[9] = "Le contrat Quartz est rattaché au dossier Saphir."
    lines[95] = "Dossier Saphir : code 78123."
    yield (
        "link",
        "\n".join(lines),
        "Quel est le code du contrat Quartz ? Le nombre uniquement.",
        "78123",
    )
    lines[95] = "Le bâtiment des pompiers est identifié par le code 94123."
    lines[9] = "La caserne militaire est identifiée par le code 85476."
    yield (
        "paraphrase",
        "\n".join(lines),
        "Code de la caserne des soldats du feu ? Si inconnu, réponds ABSENT. Sinon uniquement le nombre.",
        "94123",
    )
    lines[9] = "La capitale italienne a pour code 49182."
    lines[95] = "Paris porte le numéro 31298."
    yield (
        "semantic-trap",
        "\n".join(lines),
        "Quel est le code de la capitale française ? Si inconnu, réponds ABSENT. Sinon uniquement le nombre.",
        "31298",
    )
    readme = Path(__file__).resolve().parents[1] / "README.md"
    yield (
        "readme",
        readme.read_text(),
        "In the mlxl3 serve example, what port is used? Only the number.",
        "8000",
    )


def holdout() -> Iterator[tuple[str, str, str, str]]:
    root = Path(__file__).resolve().parents[1]
    for path, query, expected in (
        (
            "docs/engine/engine-v1.2.1-validation.md",
            "Taille de MLXL3-Engine-v1.2.1-arm64.tar.gz en octets ? Chiffres uniquement sans espaces.",
            "66827147",
        ),
        (
            "docs/engine/mtp-dense-1.4.0-validation.md",
            "Quel est le numéro de build Desktop ? Le nombre uniquement.",
            "23",
        ),
        (
            "docs/releases/engine/release-engine-v2.0.61.md",
            "How many synthetic pictures had correct answers in the bridge test? Only the number.",
            "12",
        ),
        ("Cargo.toml", "Quelle est la version de fancy-regex ? Seulement la version.", "0.17"),
    ):
        yield path, (root / path).read_text(), query, expected


def challenge() -> Iterator[tuple[str, str, str, str]]:
    """Mixed records, indirect references, exceptions and negative controls."""

    def records(changes: dict[int, str]) -> str:
        lines, _ = register(72)
        for i, line in changes.items():
            lines[i] = line
        return "\n".join(lines)

    yield (
        "chain",
        records(
            {
                3: "Lot 0003 : dossier Opale.",
                21: "Dossier Opale : équipe Mistral.",
                67: "Équipe Mistral : code 83126.",
            }
        ),
        "Quel est le code de l’équipe du lot 0003 ? Le nombre uniquement.",
        "83126",
    )
    yield (
        "reverse",
        records(
            {
                7: "Locker Willow contains a compass.",
                38: "Badge Clover opens locker Willow.",
                69: "Order K754 uses badge Clover.",
            }
        ),
        "What object is in the locker for order K754? One lowercase word.",
        "compass",
    )
    yield (
        "revision",
        records(
            {
                17: "Lot 0017 : code provisoire 40621.",
                18: "Rectification : le code définitif est 72903.",
            }
        ),
        "Quel est le code définitif du lot 0017 ? Réponds uniquement par le nombre.",
        "72903",
    )
    yield (
        "repeated",
        records(
            {
                1: "Lot 0001 : projet Orage.",
                29: "Projet Orage : livraison mardi.",
                59: "Projet Orage : code 94721.",
            }
        ),
        "Code du projet du lot 0001 ? Le nombre uniquement.",
        "94721",
    )
    yield (
        "short-id",
        records(
            {
                5: "Lot Z8 : code 43826.",
                41: "Lot W721 : code 96702.",
            }
        ),
        "Codes des lots W721 et Z8 dans cet ordre ? Format 12345/67890 uniquement.",
        "96702/43826",
    )
    yield (
        "negative",
        records(
            {
                15: "Lot 0015 : dossier Écume.",
                16: "Lot 0016 : code 52673.",
            }
        ),
        "Code du lot 0015 ? Si inconnu, réponds ABSENT. Sinon uniquement le nombre.",
        "ABSENT",
    )
    yield (
        "distractor",
        records(
            {
                32: "Lot 0032 : code 19203.",
                33: "Lot 0033 : code 12093.",
            }
        ),
        "Quel est le code du lot 0032 ? Le nombre uniquement.",
        "19203",
    )
    yield (
        "text",
        records(
            {
                25: "Lot 0025 : ville de livraison Brest.",
                56: "Lot 0056 : ville de livraison Nice.",
            }
        ),
        "Ville de livraison du lot 0025 ? Seulement le nom de la ville.",
        "Brest",
    )


def evaluate(args: argparse.Namespace, report: dict) -> None:
    rows = report["rows"]
    suites = {"quality": questions, "holdout": holdout, "challenge": challenge}
    if args.mode in suites:
        with connect(args) as client:
            cases = list(suites[args.mode]())
            if not cases or len({case[0] for case in cases}) != len(cases):
                raise ValueError("Missing or duplicate cases")
            for index, (name, doc, question, expected) in enumerate(cases):
                for full in (index % 2 == 0, index % 2 != 0):
                    row = client.ask(doc, question, full, 24, args.timeout)
                    rows.append(
                        dict(row, case=name, expected=expected, correct=row["answer"] == expected)
                    )
                    print(name, full, row["answer"], expected, row["prompt_tokens"], flush=True)
        report["regressions"] = sorted(
            {r["case"] for r in rows if r["full"] and r["correct"]}
            - {r["case"] for r in rows if not r["full"] and r["correct"]}
        )
        return
    doc, question, expected = lookup(480, 240)
    # Independent lifetimes so peak counters cannot leak from A into B.
    for full in (True, False, False, True):
        with connect(args) as client:
            small, query, code = lookup(12, 6)
            warm = client.ask(small, query, True, 24, args.timeout)
            if warm["answer"] != code:
                raise BridgeError("Warmup failed")
            row = client.ask(doc, question, full, 24, args.timeout)
            rows.append(dict(row, expected=expected, swap=swap_used()))
            if (
                row["answer"] != expected
                or row["fallback"]
                or row["token_hash"] != rows[0]["token_hash"]
            ):
                raise BridgeError("Wrong answer, fallback or changed output tokens")
            print(full, row["answer"], row["prompt_tokens"], row["first_text_s"], flush=True)


def run(args: argparse.Namespace) -> None:
    if args.mode == "ask":
        document = args.document.read_text()
        with connect(args) as client:
            print(
                json.dumps(
                    client.ask(
                        document,
                        args.question,
                        args.full,
                        256,
                        args.timeout,
                        structured_mode=args.structured,
                    ),
                    ensure_ascii=False,
                )
            )
        return
    report = {
        "status": "running",
        "mode": args.mode,
        "rows": [],
        "model": args.model.name,
        "binary_sha256": hashlib.sha256(args.binary.read_bytes()).hexdigest(),
        "swap_before": swap_used(),
    }
    with args.out.open("x") as output:
        try:
            evaluate(args, report)
            report["status"] = "quality_regression" if report.get("regressions") else "complete"
        except BaseException as exc:
            report.update(status="failed", error=repr(exc))
            raise
        finally:
            json.dump(report, output, indent=2, allow_nan=False)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--model", type=Path, required=True)
    parser.add_argument("--timeout", type=float, default=120)
    modes = parser.add_subparsers(dest="mode", required=True)
    ask = modes.add_parser("ask")
    ask.add_argument("document", type=Path)
    ask.add_argument("question")
    selection = ask.add_mutually_exclusive_group()
    selection.add_argument("--full", action="store_true")
    selection.add_argument(
        "--structured",
        action="store_true",
        help="Experimental structured references and numbered records",
    )
    for mode in ("quality", "holdout", "challenge", "pilot"):
        modes.add_parser(mode).add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    if not math.isfinite(args.timeout) or args.timeout <= 0:
        parser.error("timeout must be positive and finite")
    signal.signal(signal.SIGTERM, signal.default_int_handler)
    run(args)


if __name__ == "__main__":
    main()

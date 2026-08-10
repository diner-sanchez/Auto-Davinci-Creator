#!/usr/bin/env python3
"""Score VibeASR formatted output and the current Whisper Segment JSON."""

from __future__ import annotations

import argparse
import itertools
import json
import re
import unicodedata
from pathlib import Path


VIBE_LINE = re.compile(r"^\[\s*([0-9.]+)\s*-\s*([0-9.]+)\s*\]\s+Speaker\s+([^:]+):\s*(.+)$")


def words(value: str) -> list[str]:
    value = unicodedata.normalize("NFKD", value.casefold())
    value = "".join(char for char in value if not unicodedata.combining(char))
    return re.findall(r"[a-z0-9]+", value)


def edit_distance(left: list[str], right: list[str]) -> int:
    previous = list(range(len(right) + 1))
    for index, left_word in enumerate(left, 1):
        current = [index]
        for other, right_word in enumerate(right, 1):
            current.append(min(current[-1] + 1, previous[other] + 1, previous[other - 1] + (left_word != right_word)))
        previous = current
    return previous[-1]


def parse_vibe(path: Path, fallback_duration: float) -> tuple[list[dict], dict]:
    segments = []
    nonempty = [line.strip() for line in path.read_text(encoding="utf-8", errors="replace").splitlines() if line.strip()]
    for line in nonempty:
        match = VIBE_LINE.match(line)
        if match:
            segments.append({"start": float(match.group(1)), "end": float(match.group(2)), "speaker": match.group(3).strip(), "text": match.group(4).strip()})
    validity = {
        "valid": bool(segments) and len(segments) == len(nonempty),
        "parsedSegments": len(segments),
        "nonEmptyLines": len(nonempty),
        "validLineRatio": (len(segments) / len(nonempty)) if nonempty else 0.0,
    }
    if not segments and nonempty:
        segments = [{"start": 0.0, "end": fallback_duration, "speaker": "", "text": " ".join(nonempty)}]
    return segments, validity


def parse_whisper(path: Path) -> list[dict]:
    return [
        {
            "start": float(item["start"]),
            "end": float(item["end"]),
            "speaker": str(item.get("speaker_id") or ""),
            "text": str(item["text"]),
        }
        for item in json.loads(path.read_text(encoding="utf-8"))
    ]


def overlap(left: dict, right: dict) -> float:
    return max(0.0, min(left["end"], right["end"]) - max(left["start"], right["start"]))


def speaker_error(reference: list[dict], hypothesis: list[dict]) -> float:
    labels = sorted({segment["speaker"] for segment in hypothesis if segment["speaker"]})
    expected = sorted({segment["speaker"] for segment in reference})
    assigned = []
    for item in reference:
        match = max(hypothesis, key=lambda candidate: overlap(item, candidate), default=None)
        assigned.append(match["speaker"] if match and overlap(item, match) > 0 else "")
    best = len(reference)
    for permutation in itertools.permutations(expected, min(len(labels), len(expected))):
        mapping = dict(zip(labels, permutation))
        errors = sum(mapping.get(actual) != item["speaker"] for item, actual in zip(reference, assigned))
        best = min(best, errors)
    return best / max(1, len(reference))


def timestamp_error(reference: list[dict], hypothesis: list[dict]) -> float | None:
    errors = []
    for item in reference:
        expected_words = set(words(item["text"]))
        ranked = []
        for candidate in hypothesis:
            candidate_words = set(words(candidate["text"]))
            union = expected_words | candidate_words
            similarity = len(expected_words & candidate_words) / len(union) if union else 0.0
            temporal_overlap = overlap(item, candidate)
            ranked.append((int(temporal_overlap > 0), temporal_overlap, similarity, candidate))
        if ranked:
            candidate = max(ranked, key=lambda value: (value[0], value[1], value[2]))[3]
            errors.append((abs(item["start"] - candidate["start"]) + abs(item["end"] - candidate["end"])) / 2.0)
    return sum(errors) / len(errors) if errors else None


def score(reference: list[dict], hypothesis: list[dict], hotwords: list[str]) -> dict:
    reference_words = words(" ".join(item["text"] for item in reference))
    hypothesis_text = " ".join(item["text"] for item in hypothesis)
    hypothesis_words = words(hypothesis_text)
    present = [term for term in hotwords if " ".join(words(term)) in " ".join(reference_words)]
    recognized = [term for term in present if " ".join(words(term)) in " ".join(hypothesis_words)]
    return {
        "wer": edit_distance(reference_words, hypothesis_words) / max(1, len(reference_words)),
        "referenceWordCount": len(reference_words),
        "hypothesisWordCount": len(hypothesis_words),
        "speakerAttributionError": speaker_error(reference, hypothesis),
        "meanTimestampErrorSeconds": timestamp_error(reference, hypothesis),
        "hotwordTermsPresent": present,
        "hotwordTermsRecognized": recognized,
        "hotwordRecall": len(recognized) / max(1, len(present)),
        "segmentCount": len(hypothesis),
    }


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--reference", type=Path, required=True)
    parser.add_argument("--vibe", type=Path, required=True)
    parser.add_argument("--vibe-hotwords", type=Path, required=True)
    parser.add_argument("--whisper", type=Path, required=True)
    parser.add_argument("--hotwords", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--duration-limit", type=float)
    args = parser.parse_args()
    reference_doc = json.loads(args.reference.read_text(encoding="utf-8"))
    reference = reference_doc["segments"]
    duration = float(args.duration_limit or reference_doc["durationSeconds"])
    reference = [{**item, "end": min(float(item["end"]), duration)} for item in reference if float(item["start"]) < duration]
    hotwords = [line.strip() for line in args.hotwords.read_text(encoding="utf-8").splitlines() if line.strip()]
    vibe, vibe_validity = parse_vibe(args.vibe, duration)
    vibe_hotwords, vibe_hotwords_validity = parse_vibe(args.vibe_hotwords, duration)
    whisper = [{**item, "end": min(item["end"], duration)} for item in parse_whisper(args.whisper) if item["start"] < duration]
    result = {
        "schemaVersion": 1,
        "corpus": {
            "durationSeconds": duration,
            "speakerCount": reference_doc["speakerCount"],
            "sourceParquetSha256": reference_doc["sourceParquetSha256"],
        },
        "whisperBaseDiarization": score(reference, whisper, hotwords),
        "vibeAsr": {**score(reference, vibe, hotwords), "whoWhenWhat": vibe_validity},
        "vibeAsrHotwords": {**score(reference, vibe_hotwords, hotwords), "whoWhenWhat": vibe_hotwords_validity},
    }
    baseline = result["whisperBaseDiarization"]
    candidate = result["vibeAsr"]
    relative_wer = (baseline["wer"] - candidate["wer"]) / baseline["wer"] if baseline["wer"] else 0.0
    speaker_delta = candidate["speakerAttributionError"] - baseline["speakerAttributionError"]
    result["thresholds"] = {
        "validOutput": bool(candidate["whoWhenWhat"]["valid"]),
        "relativeWerImprovement": relative_wer,
        "speakerAttributionDelta": speaker_delta,
        "passes": bool(candidate["whoWhenWhat"]["valid"] and relative_wer >= 0.10 and speaker_delta <= 0.05),
    }
    args.output.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(result["thresholds"], ensure_ascii=False))


if __name__ == "__main__":
    main()

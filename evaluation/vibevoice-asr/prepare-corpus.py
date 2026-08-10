#!/usr/bin/env python3
"""Build an anonymous, alternating three-speaker Spanish Common Voice corpus."""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import tempfile
import unicodedata
import wave
from collections import Counter, defaultdict, deque
from pathlib import Path

import pyarrow.parquet as pq


TARGET_TERMS = (
    "Álvaro Uribe",
    "Bogotá",
    "Colombia",
    "Congreso",
    "Estados Unidos",
    "Gustavo Petro",
    "Madrid",
    "México",
    "Simón Bolívar",
    "Venezuela",
)


def normalized(value: str) -> str:
    decomposed = unicodedata.normalize("NFKD", value.casefold())
    return "".join(char for char in decomposed if not unicodedata.combining(char))


def matching_terms(sentence: str) -> list[str]:
    value = normalized(sentence)
    return [term for term in TARGET_TERMS if normalized(term) in value]


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("parquet", type=Path)
    parser.add_argument("output_dir", type=Path)
    parser.add_argument("--ffmpeg", default="ffmpeg")
    parser.add_argument("--target-seconds", type=float, default=600.0)
    parser.add_argument("--sample-rate", type=int, default=24_000)
    parser.add_argument("--silence-seconds", type=float, default=0.25)
    parser.add_argument("--max-clips-per-speaker", type=int, default=220)
    return parser.parse_args()


def choose_speakers(parquet: pq.ParquetFile) -> list[str]:
    counts: Counter[str] = Counter()
    term_counts: Counter[str] = Counter()
    for batch in parquet.iter_batches(columns=["client_id", "sentence"], batch_size=2048):
        clients = batch.column(0).to_pylist()
        sentences = batch.column(1).to_pylist()
        for client, sentence in zip(clients, sentences):
            if not client or not sentence:
                continue
            client = str(client)
            counts[client] += 1
            term_counts[client] += len(matching_terms(str(sentence)))
    eligible = [speaker for speaker, count in counts.items() if count >= 5]
    eligible.sort(key=lambda speaker: (-int(term_counts[speaker] > 0), -term_counts[speaker], -counts[speaker], speaker))
    if len(eligible) < 3:
        raise RuntimeError("The parquet shard does not contain three speakers with enough clips")
    return eligible[:3]


def collect_rows(parquet: pq.ParquetFile, speakers: list[str], limit: int) -> dict[str, deque[dict]]:
    selected = set(speakers)
    rows: dict[str, list[dict]] = defaultdict(list)
    row_number = 0
    for batch in parquet.iter_batches(columns=["client_id", "sentence", "audio"], batch_size=256):
        for row in batch.to_pylist():
            row_number += 1
            speaker = str(row.get("client_id") or "")
            sentence = str(row.get("sentence") or "").strip()
            audio = row.get("audio") or {}
            payload = audio.get("bytes") if isinstance(audio, dict) else None
            if speaker not in selected or not sentence or not payload or len(rows[speaker]) >= limit:
                continue
            rows[speaker].append(
                {
                    "sentence": sentence,
                    "bytes": payload,
                    "path": str(audio.get("path") or "clip.mp3"),
                    "source_row": row_number,
                    "terms": matching_terms(sentence),
                }
            )
        if all(len(rows[speaker]) >= limit for speaker in speakers):
            break
    result = {}
    for speaker in speakers:
        if not rows[speaker]:
            raise RuntimeError("A selected speaker has no decodable audio rows")
        rows[speaker].sort(key=lambda row: (-len(row["terms"]), row["source_row"]))
        result[speaker] = deque(rows[speaker])
    return result


def convert_clip(ffmpeg: str, payload: bytes, suffix: str, output: Path, sample_rate: int) -> None:
    with tempfile.NamedTemporaryFile(suffix=suffix, delete=False) as source:
        source.write(payload)
        source_path = Path(source.name)
    try:
        subprocess.run(
            [
                ffmpeg,
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-i",
                str(source_path),
                "-ar",
                str(sample_rate),
                "-ac",
                "1",
                "-c:a",
                "pcm_s16le",
                str(output),
            ],
            check=True,
        )
    finally:
        source_path.unlink(missing_ok=True)


def main() -> None:
    args = parse_args()
    args.output_dir.mkdir(parents=True, exist_ok=True)
    parquet = pq.ParquetFile(args.parquet)
    speakers = choose_speakers(parquet)
    rows = collect_rows(parquet, speakers, args.max_clips_per_speaker)
    aliases = {speaker: f"speaker-{index + 1}" for index, speaker in enumerate(speakers)}
    output_wav = args.output_dir / "common-voice-es-3-speakers-10m.wav"
    reference_path = args.output_dir / "reference.json"
    hotwords_path = args.output_dir / "hotwords.txt"
    silence_frames = int(args.sample_rate * args.silence_seconds)
    silence = b"\x00\x00" * silence_frames
    segments = []
    used_terms: set[str] = set()
    cursor_frames = 0
    speaker_turn = 0
    repetitions: Counter[int] = Counter()
    unique_source_rows: set[int] = set()

    with tempfile.TemporaryDirectory(prefix="phase6-corpus-") as temporary, wave.open(str(output_wav), "wb") as destination:
        destination.setnchannels(1)
        destination.setsampwidth(2)
        destination.setframerate(args.sample_rate)
        while cursor_frames / args.sample_rate < args.target_seconds:
            speaker = speakers[speaker_turn % len(speakers)]
            speaker_turn += 1
            if not rows[speaker]:
                if not any(rows.values()):
                    break
                continue
            row = rows[speaker].popleft()
            rows[speaker].append(row)
            suffix = Path(row["path"]).suffix or ".mp3"
            converted = Path(temporary) / "converted.wav"
            try:
                convert_clip(args.ffmpeg, row["bytes"], suffix, converted, args.sample_rate)
                with wave.open(str(converted), "rb") as clip:
                    if clip.getnchannels() != 1 or clip.getsampwidth() != 2 or clip.getframerate() != args.sample_rate:
                        raise RuntimeError("FFmpeg produced an unexpected WAV format")
                    frames = clip.readframes(clip.getnframes())
                    frame_count = len(frames) // 2
            except (subprocess.CalledProcessError, wave.Error):
                continue
            finally:
                converted.unlink(missing_ok=True)
            if frame_count == 0:
                continue
            start = cursor_frames / args.sample_rate
            destination.writeframesraw(frames)
            cursor_frames += frame_count
            end = cursor_frames / args.sample_rate
            segments.append(
                {
                    "start": round(start, 3),
                    "end": round(end, 3),
                    "speaker": aliases[speaker],
                    "text": row["sentence"],
                    "sourceRow": row["source_row"],
                    "repetitionIndex": repetitions[row["source_row"]],
                    "hotwordTerms": row["terms"],
                }
            )
            repetitions[row["source_row"]] += 1
            unique_source_rows.add(row["source_row"])
            used_terms.update(row["terms"])
            destination.writeframesraw(silence)
            cursor_frames += silence_frames

    duration = cursor_frames / args.sample_rate
    if duration < args.target_seconds * 0.95 or len({segment["speaker"] for segment in segments}) != 3:
        raise RuntimeError(f"Corpus is incomplete: {duration:.1f} seconds, {len(segments)} clips")
    reference = {
        "schemaVersion": 1,
        "source": "Mozilla Common Voice Spanish",
        "license": "CC0-1.0",
        "sourceParquet": args.parquet.name,
        "sourceParquetSha256": sha256(args.parquet),
        "durationSeconds": round(duration, 3),
        "sampleRate": args.sample_rate,
        "speakerCount": 3,
        "identificationAttempted": False,
        "alternation": "round-robin",
        "uniqueClipCount": len(unique_source_rows),
        "clipsRepeatedToTargetDuration": True,
        "segments": segments,
    }
    reference_path.write_text(json.dumps(reference, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    hotwords_path.write_text("\n".join(sorted(used_terms, key=normalized)) + "\n", encoding="utf-8")
    print(json.dumps({"wav": str(output_wav), "reference": str(reference_path), "durationSeconds": duration, "segments": len(segments), "hotwords": sorted(used_terms)}, ensure_ascii=False))


if __name__ == "__main__":
    main()

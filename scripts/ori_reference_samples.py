"""Synthetic input-side v1.2 encoder; not the external ori-ir implementation."""

import json
import sys
from pathlib import Path


def sample(subject, coord, modality, payload):
    return dict(subject=subject, axes=dict(dims=[], metric=None),
                time=dict(source_coord=coord, ingest_mono_ns=101, ingest_wall_ns=201),
                modality=modality, payload=payload,
                evidence=dict(source_locator="fixture:" + subject, excerpt="", timestamp_ns=200,
                              projected_from=None, projected=False, redacted=False),
                trust="UntrustedExternal", actor=dict(actor={"Sensor": subject}, ttl=None))


def encode():
    keyboard = sample("keyboard", {"Offset": dict(partition="session-42", offset=7)},
                      "Text", {"Struct": {"key": {"Str": "fixture-key"}}})
    audio = sample("audio", {"Segment": dict(start_ns=10, end_ns=20)},
                   "Auditory", {"Series": [[10, 0.5], [20, 0.25]]})
    screen = sample("screen", {"Metric": dict(metric_ts_ns=33, host="fixture", metric="frame")},
                    "Visual", {"Frame": dict(stream_id="screen", frame_index=5, pts_ns=33)})
    screen["axes"]["dims"] = [dict(name=n, unit="Pixel", min=None, max=None) for n in "xy"]
    return json.dumps([keyboard, audio, screen], indent=2, sort_keys=True, allow_nan=False) + "\n"


if __name__ == "__main__":
    data = encode()
    if sys.argv[1:] == ["--check"]:
        fixture = Path(__file__).resolve().parents[1] / "crates/sen-core/tests/fixtures/ori-v1.2.json"
        sys.exit(0 if fixture.read_bytes() == data.encode() else "fixture drift")
    if sys.argv[1:]:
        sys.exit("usage: ori_reference_samples.py [--check]")
    sys.stdout.write(data)

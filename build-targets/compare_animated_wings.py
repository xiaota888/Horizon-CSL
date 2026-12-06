#!/usr/bin/env python3
"""Compare the fixed Rust animation sequence with Java's static per-frame compositor."""
import argparse
import json
from pathlib import Path
import subprocess

from PIL import Image

from compare_pack_wings import java_oracle, tally


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("upstream", type=Path)
    parser.add_argument("frames", type=Path)
    parser.add_argument("--java", default="java")
    args = parser.parse_args()
    oracle = args.frames / "CapeOracle.java"
    java_oracle(args.upstream, oracle)
    wing_file = args.frames / "wings.png"
    command = [args.java, str(oracle)]
    for tick in range(8):
        command += [str(args.frames / f"{tick}-input.png"), str(wing_file),
                    str(args.frames / f"{tick}-java.png")]
    subprocess.run(command, check=True)
    rows = []
    with Image.open(wing_file) as wing:
        for tick, frame in enumerate([2, 2, 0, 0, 0, 1, 1, 2]):
            with Image.open(args.frames / f"{tick}-java.png") as expected, \
                    Image.open(args.frames / f"{tick}-input.png") as cape, \
                    Image.open(args.frames / f"{tick}-oracle-input-rust.png") as composed, \
                    Image.open(args.frames / f"{tick}-upload.png") as uploaded:
                expected, cape, composed, uploaded = (
                    im.convert("RGBA") for im in (expected, cape, composed, uploaded))
                rows.append(dict(tick=tick, frame=frame,
                                 static_compositor=tally(expected, composed, composed),
                                 animation_upload=tally(expected, uploaded, uploaded),
                                 separate_sprite_nearest_model=tally(expected, cape, wing)))
    assert all(not row["static_compositor"]["cape_mismatches"] and
               not row["static_compositor"]["wing_mismatches"] for row in rows)
    assert all(row["separate_sprite_nearest_model"]["wing_mismatches"] == 3640 for row in rows)
    assert all(value == 0 for row in rows for key, value in row["animation_upload"].items()
               if key.endswith("_mismatches"))
    (args.frames / "comparison.json").write_text(json.dumps(rows, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()

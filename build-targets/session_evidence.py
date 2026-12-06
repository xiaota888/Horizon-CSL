"""Summarize a CSL diagnostic JSONL without accessing launcher data or raw profiles."""
import argparse
from collections import Counter
import json
from pathlib import Path


def summarize(file):
    events = Counter()
    atlas = Counter()
    maxima = {}
    changes = []
    last = {}
    version = None
    partial_lines = 0
    keys = ("uuid", "epoch", "revision", "property_sha256", "signature_sha256",
            "status", "slot", "location", "width", "height", "signed_skin")
    for raw in file:
        if not raw.strip():
            continue
        try:
            row = json.loads(raw)
        except ValueError:
            partial_lines += 1
            continue
        event = row.get("event")
        events[event] += 1
        if event == "client_setup":
            version = row.get("version")
        if event == "atlas_window":
            for key in ("frame_count", "diagnostic_sample_count", "animation_update_skips",
                        "lock_contention_skips", "revision_skips", "poisoned_lock_skips",
                        "animation_resources_released", "dropped_events", "animation_uploads", "animation_bytes"):
                atlas[key] += row[key]
            for key in ("max_active_textures", "max_active_animations", "max_update_ns"):
                if row.get(key) is not None:
                    maxima[key] = max(maxima.get(key, 0), row[key])
        elif event in ("login", "roster_add", "roster_remove", "profile_checked",
                       "signed_texture_decoded", "tab_skin_changed", "spectator_view", "spectator_exit"):
            item = {key: row[key] for key in (*keys, "entity", "cape", "skins_revision") if key in row}
            group = (event, row.get("uuid"), row.get("slot"))
            if event in ("login", "roster_remove"):
                last.clear()
            if last.get(group) != item:
                changes.append({"event": event, **item})
                last[group] = item
    return {"version": version, "events": events, "window_totals": atlas, "window_maxima": maxima,
            "partial_or_invalid_lines": partial_lines, "transitions": changes}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("diagnostics", type=Path)
    args = parser.parse_args()
    with args.diagnostics.open(encoding="utf-8") as stream:
        print(json.dumps(summarize(stream), ensure_ascii=False, indent=2))

#!/usr/bin/env python3
"""Generate THIRD_PARTY_LICENSES.md from `cargo metadata`.

Lists every crate compiled into the Windows executable (normal and build
dependencies, not dev-dependencies) with its version, license and source.

Usage:  python3 scripts/gen_third_party.py > THIRD_PARTY_LICENSES.md
"""

import json
import subprocess
import sys

TARGET = "x86_64-pc-windows-gnu"


def main() -> None:
    meta = json.loads(
        subprocess.check_output(
            ["cargo", "metadata", "--format-version", "1", "--filter-platform", TARGET]
        )
    )
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    root = meta["resolve"]["root"]
    seen, stack = set(), [root]
    while stack:
        pkg = stack.pop()
        if pkg in seen:
            continue
        seen.add(pkg)
        for dep in nodes[pkg]["deps"]:
            if any(k["kind"] in (None, "build") for k in dep["dep_kinds"]):
                stack.append(dep["pkg"])

    pkgs = sorted(
        (p for p in meta["packages"] if p["id"] in seen and p["id"] != root),
        key=lambda p: (p["name"], p["version"]),
    )
    out = sys.stdout
    out.write("# Third-party software\n\n")
    out.write(
        "Discord Activity Studio is built from the Rust crates below "
        f"({len(pkgs)} crates, target `{TARGET}`). Each crate is distributed under the "
        "license shown; the full license texts are included in each crate's source "
        "package on crates.io.\n\n"
    )
    out.write(
        "Fonts: `epaint_default_fonts` embeds Ubuntu-Light (Ubuntu Font Licence 1.0), "
        "Hack (MIT/Bitstream Vera), Noto Emoji (SIL OFL 1.1) and emoji-icon-font / egui-icons (MIT)"
        ". Thai text uses a font already installed with Windows "
        "(Leelawadee UI or Tahoma); no Thai font is redistributed.\n\n"
    )
    out.write(
        "Discord is a trademark of Discord Inc. This project is not affiliated with "
        "or endorsed by Discord Inc.\n\n"
    )
    out.write("| Crate | Version | License | Repository |\n|---|---|---|---|\n")
    for p in pkgs:
        lic = (p.get("license") or "see crate").replace("|", "/")
        repo = p.get("repository") or ""
        out.write(f"| {p['name']} | {p['version']} | {lic} | {repo} |\n")


if __name__ == "__main__":
    main()

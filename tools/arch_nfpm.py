"""Expand packaging/nfpm.yaml's `type: tree` entry into explicit file entries
for Arch Linux packaging.

nfpm 2.46.3's Arch packager leaks Go's synthetic `fs.ModeDir` bit
(`020000000000` octal) into `.MTREE` directory modes (`mode=20000000755`) when
walking a `type: tree` content entry. Pacman then prints a spurious
`warning: directory permissions differ on /usr/... filesystem: 755 package: 755`
for every directory in the tree during `pacman -S` / `pacman -U`.

Listing each staged file explicitly lets nfpm synthesize parent directory
entries with clean `mode=755` while keeping `packaging/nfpm.yaml` (metadata and
dependencies) and `tools/package.py --system-layout` (staged `/usr` tree) as
the single sources of truth. Standard library only.
"""

from __future__ import annotations

import argparse
from pathlib import Path
import stat
import sys


def render_arch_nfpm(base_yaml: str, stage_usr: Path) -> str:
    marker = "\ncontents:\n"
    head, sep, _ = base_yaml.partition(marker)
    if not sep:
        raise ValueError("base nfpm config is missing a top-level `contents:` block")
    if not stage_usr.is_dir():
        raise ValueError(f"staged /usr directory not found: {stage_usr}")

    entries: list[str] = []
    for path in sorted(stage_usr.rglob("*")):
        if path.is_dir() and not path.is_symlink():
            continue
        rel = path.relative_to(stage_usr).as_posix()
        src = path.as_posix()
        dst = f"/usr/{rel}"
        if path.is_symlink():
            entries.append(f"  - src: {path.readlink().as_posix()}\n    dst: {dst}\n    type: symlink\n")
        else:
            mode = stat.S_IMODE(path.stat().st_mode)
            entries.append(f"  - src: {src}\n    dst: {dst}\n    file_info:\n      mode: 0{mode:o}\n")

    if not entries:
        raise ValueError(f"no files found under {stage_usr}")
    return f"{head}{marker}" + "".join(entries)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("base_config", type=Path, help="path to packaging/nfpm.yaml")
    parser.add_argument("stage_usr", type=Path, help="path to staged /usr root (e.g. target/deb-root/usr)")
    parser.add_argument("output", type=Path, help="path to write the expanded Arch nfpm config")
    args = parser.parse_args(argv)
    rendered = render_arch_nfpm(args.base_config.read_text(), args.stage_usr)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(rendered)
    return 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""Atualiza a versão do Catholic Lyrics em Cargo.toml, Cargo.lock e no instalador.

Uso:
    python scripts/bump_version.py                 # incrementa o patch (1.0.0 -> 1.0.1)
    python scripts/bump_version.py --bump minor    # incrementa o minor (1.0.0 -> 1.1.0)
    python scripts/bump_version.py --bump major    # incrementa o major (1.0.0 -> 2.0.0)
    python scripts/bump_version.py --set 1.2.3    # define uma versão específica
    python scripts/bump_version.py --dry-run      # só mostra o que seria feito

Também pode ser controlado pela variável de ambiente VERSION_BUMP=patch|minor|major.

O hook .githooks/pre-commit chama este script a cada commit (basta ativar uma vez
com `git config core.hooksPath .githooks`), garantindo que toda nova commit e
push tenha a versão atualizada. Para pular um commit específico, use
`SKIP_VERSION_BUMP=1 git commit ...`.
"""
from __future__ import annotations

import argparse
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CARGO_TOML = ROOT / "Cargo.toml"
CARGO_LOCK = ROOT / "Cargo.lock"
INSTALLER = ROOT / "installer" / "CatholicLyrics.iss"
PACKAGE_NAME = "catholic-lyrics"

VERSION_RE = re.compile(r'^version = "(\d+)\.(\d+)\.(\d+)"', re.MULTILINE)


def read_cargo_version(text: str) -> tuple[int, int, int]:
    match = VERSION_RE.search(text)
    if not match:
        raise SystemExit("Cargo.toml: campo [package] version não encontrado.")
    return int(match.group(1)), int(match.group(2)), int(match.group(3))


def bump(version: tuple[int, int, int], kind: str) -> tuple[int, int, int]:
    major, minor, patch = version
    if kind == "major":
        return major + 1, 0, 0
    if kind == "minor":
        return major, minor + 1, 0
    if kind == "patch":
        return major, minor, patch + 1
    raise SystemExit(f"Incremento inválido: {kind} (use patch, minor ou major).")


def parse_set(value: str) -> tuple[int, int, int]:
    match = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)", value.strip())
    if not match:
        raise SystemExit(f"Versão inválida: {value} (use o formato X.Y.Z).")
    return int(match.group(1)), int(match.group(2)), int(match.group(3))


def format_version(version: tuple[int, int, int]) -> str:
    return f"{version[0]}.{version[1]}.{version[2]}"


def update_cargo_toml(text: str, new_version: str) -> str:
    return VERSION_RE.sub(f'version = "{new_version}"', text, count=1)


def update_cargo_lock(text: str, new_version: str) -> str:
    """Atualiza a versão do pacote raiz no Cargo.lock."""
    pattern = re.compile(
        r'(name = "' + re.escape(PACKAGE_NAME) + r'"\s*\nversion = ")([^"]+)(")'
    )
    updated, count = pattern.subn(r"\g<1>" + new_version + r"\g<3>", text, count=1)
    if count == 0:
        # Cargo.lock ainda sem o pacote (será gerado pelo cargo build).
        return text
    return updated


def update_installer(text: str, new_version: str) -> str:
    text = re.sub(
        r'^#define AppVersion "[^"]*"',
        f'#define AppVersion "{new_version}"',
        text,
        count=1,
        flags=re.MULTILINE,
    )
    text = re.sub(
        r"^OutputBaseFilename=.*$",
        "OutputBaseFilename=Catholic-Lyrics-Setup-{#AppVersion}",
        text,
        count=1,
        flags=re.MULTILINE,
    )
    text = re.sub(
        r"^VersionInfoVersion=.*$",
        f"VersionInfoVersion={new_version}.0",
        text,
        count=1,
        flags=re.MULTILINE,
    )
    return text


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--bump",
        choices=["patch", "minor", "major"],
        default=os.environ.get("VERSION_BUMP", "patch"),
        help="Qual parte da versão incrementar (padrão: patch).",
    )
    parser.add_argument(
        "--set",
        dest="set_version",
        help="Define uma versão específica no formato X.Y.Z.",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="Mostra a nova versão sem gravar os arquivos.",
    )
    args = parser.parse_args()

    toml_text = CARGO_TOML.read_text(encoding="utf-8")
    current = read_cargo_version(toml_text)
    new = parse_set(args.set_version) if args.set_version else bump(current, args.bump)
    current_text = format_version(current)
    new_text = format_version(new)

    if new == current and not args.set_version:
        raise SystemExit(f"Versão sem alteração: {current_text}.")
    if args.dry_run:
        print(f"Versão: {current_text} -> {new_text} (dry-run, nada gravado)")
        return 0

    CARGO_TOML.write_text(
        update_cargo_toml(toml_text, new_text), encoding="utf-8", newline="\n"
    )
    if CARGO_LOCK.exists():
        lock_text = CARGO_LOCK.read_text(encoding="utf-8")
        CARGO_LOCK.write_text(
            update_cargo_lock(lock_text, new_text), encoding="utf-8", newline="\n"
        )
    if INSTALLER.exists():
        installer_text = INSTALLER.read_text(encoding="utf-8")
        INSTALLER.write_text(
            update_installer(installer_text, new_text), encoding="utf-8", newline="\n"
        )
    print(f"Versão atualizada: {current_text} -> {new_text}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

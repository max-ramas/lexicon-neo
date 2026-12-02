#!/usr/bin/env python3
"""Flatten workspace path crates into a single-package tree for crates.io."""

from __future__ import annotations

import re
import shutil
import sys
import tomllib
from pathlib import Path

INTERNAL = [
    ("lexn-core", "lexn_core"),
    ("lexn-i18n", "lexn_i18n"),
    ("lexn-highlight", "lexn_highlight"),
    ("lexn-io", "lexn_io"),
    ("lexn-tui", "lexn_tui"),
]

SKIP = {
    "lexn-core",
    "lexn-i18n",
    "lexn-highlight",
    "lexn-io",
    "lexn-tui",
    "lexn_core",
    "lexn_i18n",
    "lexn_highlight",
    "lexn_io",
    "lexn_tui",
}


def parse_section(toml: str, section: str) -> dict[str, str]:
    pattern = rf"^\[{re.escape(section)}\]\n(.*?)(?=^\[|\Z)"
    match = re.search(pattern, toml, flags=re.MULTILINE | re.DOTALL)
    if not match:
        return {}
    deps: dict[str, str] = {}
    for line in match.group(1).splitlines():
        line = line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        name, _, value = line.partition("=")
        deps[name.strip()] = value.strip()
    return deps


def merge(existing: str | None, new: str) -> str:
    if existing is None:
        return new
    if "optional" in new and "optional" not in existing:
        return new
    if "features" in new and "features" not in existing:
        return new
    if len(new) > len(existing):
        return new
    return existing


def with_optional(concrete: str, member: str) -> str:
    """The workspace dependency, keeping the member's `optional` flag."""
    if "optional" not in member or "optional" in concrete:
        return concrete
    if concrete.startswith("{"):
        return concrete.rstrip(" }") + ", optional = true }"
    return f"{{ version = {concrete}, optional = true }}"


def collect_deps(root: Path) -> tuple[dict[str, str], dict[str, str]]:
    ws = (root / "Cargo.toml").read_text(encoding="utf-8")
    workspace_deps = parse_section(ws, "workspace.dependencies")

    deps: dict[str, str] = {}
    for pkg, _ in INTERNAL:
        text = (root / "crates" / pkg / "Cargo.toml").read_text(encoding="utf-8")
        for name, value in parse_section(text, "dependencies").items():
            if name in SKIP or "path" in value:
                continue
            if "workspace" in value:
                concrete = workspace_deps.get(name)
                if concrete is None:
                    raise SystemExit(f"missing workspace.dependencies.{name}")
                value = with_optional(concrete, value)
            deps[name] = merge(deps.get(name), value)

    # Umbrella non-path deps
    umb = (root / "crates" / "lexn" / "Cargo.toml").read_text(encoding="utf-8")
    for name, value in parse_section(umb, "dependencies").items():
        if name in SKIP or "path" in value:
            continue
        if "workspace" in value:
            value = with_optional(workspace_deps[name], value)
        deps[name] = merge(deps.get(name), value)

    unix = parse_section(umb, "target.'cfg(unix)'.dependencies")
    return deps, unix


def rewrite_rs(text: str, module_name: str, siblings: list[str]) -> str:
    text = re.sub(r"\bcrate::", f"crate::{module_name}::", text)
    for sib in siblings:
        if sib == module_name:
            continue
        text = re.sub(rf"\b{sib}::", f"crate::{sib}::", text)
        text = re.sub(rf"\buse {sib};", f"use crate::{sib};", text)
        text = re.sub(rf"\buse {sib} as ", f"use crate::{sib} as ", text)
        text = re.sub(rf"\buse {sib}::", f"use crate::{sib}::", text)
    return text


def copy_internal(root: Path, stage: Path, pkg: str, module: str, siblings: list[str]) -> None:
    src = root / "crates" / pkg / "src"
    dest = stage / "src" / module
    if dest.exists():
        shutil.rmtree(dest)
    shutil.copytree(src, dest)
    for path in dest.rglob("*.rs"):
        path.write_text(
            rewrite_rs(path.read_text(encoding="utf-8"), module, siblings),
            encoding="utf-8",
        )


def rewrite_umbrella(stage: Path, siblings: list[str]) -> None:
    internal = set(siblings)
    for path in (stage / "src").rglob("*.rs"):
        rel = path.relative_to(stage / "src")
        if rel.parts and rel.parts[0] in internal:
            continue
        text = path.read_text(encoding="utf-8")
        new = text
        for m in siblings:
            new = re.sub(rf"\b{m}::", f"crate::{m}::", new)
            new = re.sub(rf"\buse {m};", f"use crate::{m};", new)
            new = re.sub(rf"\buse {m} as ", f"use crate::{m} as ", new)
            new = re.sub(rf"\buse {m}::", f"use crate::{m}::", new)
        new = new.replace("crate::crate::", "crate::")
        if new != text:
            path.write_text(new, encoding="utf-8")


def inline_modules(path: Path, mods: str) -> None:
    """Insert module declarations after the module doc, before the first item."""
    text = path.read_text(encoding="utf-8")
    insert_at = None
    for pat in (r"^mod ", r"^use ", r"^const ", r"^#\[", r"^struct ", r"^fn "):
        m = re.search(pat, text, flags=re.MULTILINE)
        if m and (insert_at is None or m.start() < insert_at):
            insert_at = m.start()
    if insert_at is None:
        raise SystemExit(f"{path.name}: cannot find insertion point for inlined mods")
    path.write_text(text[:insert_at] + mods + "\n\n" + text[insert_at:], encoding="utf-8")


def write_cargo_toml(
    root: Path, stage: Path, deps: dict[str, str], unix: dict[str, str]
) -> None:
    ws = (root / "Cargo.toml").read_text(encoding="utf-8")
    metadata = tomllib.loads(ws)["workspace"]["package"]
    ver = metadata["version"]
    rust_version = metadata["rust-version"]

    lines = [
        "# Generated by scripts/flatten-for-crates-io.py — do not edit.",
        "",
        "[package]",
        'name = "lexicon-neo"',
        'description = "Lexicon Neo — modern editor with classic Lexicon UX"',
        f'version = "{ver}"',
        'edition = "2024"',
        'license = "AGPL-3.0-only"',
        'repository = "https://github.com/max-ramas/lexicon-neo"',
        'homepage = "https://rms-ds.com"',
        'authors = ["Maksim Ramzaev <max@rms-ds.com>"]',
        f'rust-version = "{rust_version}"',
        'readme = "README.md"',
        'keywords = ["editor", "tui", "lexicon", "far", "terminal"]',
        'categories = ["command-line-utilities", "text-editors", "development-tools"]',
        "",
        "[[bin]]",
        'name = "lexn"',
        'path = "src/main.rs"',
        "",
        "[[bin]]",
        'name = "lexnm"',
        'path = "src/mini.rs"',
        'required-features = ["mini"]',
        "",
        "[package.metadata.binstall]",
        'pkg-url = "{ repo }/releases/download/v{ version }/lexn_{ version }_{ target }.tar.gz"',
        'bin-dir = "{ bin }{ binary-ext }"',
        'pkg-fmt = "tgz"',
        "",
        "[package.metadata.binstall.overrides.x86_64-pc-windows-msvc]",
        'pkg-url = "{ repo }/releases/download/v{ version }/lexn_{ version }_{ target }.zip"',
        'pkg-fmt = "zip"',
        "",
        "[features]",
        'default = ["tree-sitter", "builtin-tls"]',
        "tree-sitter = [",
        '    "dep:tree-sitter",',
        '    "dep:tree-sitter-rust",',
        '    "dep:tree-sitter-python",',
        '    "dep:tree-sitter-javascript",',
        '    "dep:tree-sitter-typescript",',
        '    "dep:tree-sitter-json",',
        '    "dep:tree-sitter-toml-ng",',
        '    "dep:tree-sitter-bash",',
        '    "dep:tree-sitter-md",',
        '    "dep:tree-sitter-c",',
        '    "dep:tree-sitter-cpp",',
        '    "dep:tree-sitter-go",',
        '    "dep:tree-sitter-html",',
        '    "dep:tree-sitter-css",',
        '    "dep:tree-sitter-swift",',
        "]",
        'syntect = ["dep:syntect"]',
        'full = ["tree-sitter", "syntect", "builtin-tls"]',
        'builtin-tls = ["dep:ureq"]',
        "lite = []",
        'mini = ["lite"]',
        "",
        "[dependencies]",
    ]
    for name in sorted(deps):
        lines.append(f"{name} = {deps[name]}")
    lines.append("")

    if unix:
        lines.append("[target.'cfg(unix)'.dependencies]")
        for name, value in sorted(unix.items()):
            if "workspace" in value:
                lines.append(f'{name} = "0.2"')
            else:
                lines.append(f"{name} = {value}")
        lines.append("")

    lines.extend(
        [
            "[profile.release]",
            "lto = true",
            "codegen-units = 1",
            "strip = true",
            "",
            "[profile.mini]",
            'inherits = "release"',
            'opt-level = "z"',
            "",
        ]
    )
    (stage / "Cargo.toml").write_text("\n".join(lines), encoding="utf-8")


def main() -> None:
    if len(sys.argv) != 3:
        raise SystemExit(f"Usage: {sys.argv[0]} <repo-root> <staging-dir>")
    root = Path(sys.argv[1]).resolve()
    stage = Path(sys.argv[2]).resolve()
    stage.mkdir(parents=True, exist_ok=True)

    siblings = [m for _, m in INTERNAL]

    src = stage / "src"
    if src.exists():
        shutil.rmtree(src)
    shutil.copytree(root / "crates" / "lexn" / "src", src)

    for name in ("README.md", "LICENSE", "CHANGELOG.md"):
        p = root / name
        if p.exists():
            shutil.copy2(p, stage / name)

    for pkg, module in INTERNAL:
        copy_internal(root, stage, pkg, module, siblings)

    # Binary-only package: `crate::` in every bin root must see the inlined modules.
    # (A separate lib.rs would make `crate::` in a bin refer to the bin crate root.)
    mods = "\n".join(f'#[path = "{m}/lib.rs"]\nmod {m};' for m in siblings)
    for name in ("main.rs", "mini.rs"):
        inline_modules(stage / "src" / name, mods)
    rewrite_umbrella(stage, siblings)
    deps, unix = collect_deps(root)
    write_cargo_toml(root, stage, deps, unix)
    print(f"Flattened publish tree at {stage}", flush=True)


if __name__ == "__main__":
    main()

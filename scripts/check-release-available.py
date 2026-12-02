#!/usr/bin/env python3
"""Refuse to rebuild or overwrite a GitHub release that already exists."""

import os
import re
import sys
from urllib.error import HTTPError
from urllib.request import Request, urlopen


def require_unused_release(repository: str, tag: str, token: str) -> None:
    if not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", repository):
        raise ValueError("invalid repository")
    if not re.fullmatch(r"v\d+\.\d+\.\d+", tag):
        raise ValueError("invalid release tag")
    request = Request(
        f"https://api.github.com/repos/{repository}/releases/tags/{tag}",
        headers={
            "Authorization": f"Bearer {token}",
            "Accept": "application/vnd.github+json",
            "User-Agent": "lexn-release-guard",
            "Cache-Control": "no-cache",
        },
    )
    try:
        with urlopen(request, timeout=30):
            pass
    except HTTPError as error:
        if error.code == 404:
            return
        raise RuntimeError(f"cannot verify release availability: HTTP {error.code}") from None
    raise RuntimeError(
        f"{tag} already exists in {repository}; refusing to replace its files or manifests. "
        "Use a new version for a new build."
    )


def main() -> int:
    try:
        require_unused_release(
            os.environ["GITHUB_REPOSITORY"], sys.argv[1], os.environ["GH_TOKEN"]
        )
    except (KeyError, IndexError, ValueError, RuntimeError, OSError) as error:
        print(f"Release guard: {error}", file=sys.stderr)
        return 1
    print(f"Release {sys.argv[1]} is available.")
    return 0


if __name__ == "__main__":
    sys.exit(main())

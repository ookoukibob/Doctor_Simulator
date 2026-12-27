#!/usr/bin/env python3
"""Enumerate the local static publication according to wrangler's asset root
and .assetsignore, then check the index.html/CSS dependency closure.

This is a read-only local check, not a Cloudflare deployment or remote inventory.
"""
import argparse
import json
import os
import posixpath
import re
import subprocess
import sys
import tempfile
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
PRIVATE_DIRS = {".git", ".github", ".cargo", "engine", "database", "docs", "legacy", "tests", "tools", "node_modules"}
PRIVATE_FILES = {".assetsignore", ".npmrc", ".gitignore", "wrangler.jsonc", "runtime-assets.json", "README.md"}


def load_root(project):
    config = json.loads((project / "wrangler.jsonc").read_text(encoding="utf-8"))
    root = (project / config["assets"]["directory"]).resolve()
    if root != project.resolve() and project.resolve() not in root.parents:
        raise ValueError("wrangler assets.directory must stay inside the project")
    if not root.is_dir():
        raise ValueError(f"missing assets.directory: {root}")
    return root


class IgnoreMatcher:
    """Reuse Git's ignore-pattern implementation (same documented pattern syntax)
    inside an empty temporary repository, not the user's Git config or index."""
    def __init__(self, root, temp):
        self.temp = Path(temp)
        subprocess.run(["git", "-C", temp, "-c", "init.templateDir=", "init", "-q", "--template="], check=True)
        ignore = root / ".assetsignore"
        if not ignore.is_file():
            raise ValueError(f"missing {ignore}")
        (self.temp / ".gitignore").write_bytes(ignore.read_bytes())

    def ignored(self, paths):
        if not paths:
            return set()
        result = subprocess.run(
            ["git", "-C", str(self.temp), "-c", "core.excludesFile=/dev/null",
             "check-ignore", "--no-index", "-z", "--stdin"],
            input=b"\0".join(os.fsencode(p) for p in paths) + b"\0", capture_output=True,
        )
        if result.returncode not in (0, 1):
            raise ValueError(f"cannot evaluate .assetsignore: {os.fsdecode(result.stderr)}")
        return {os.fsdecode(p) for p in result.stdout.split(b"\0") if p}


def list_assets(root):
    result = set()
    with tempfile.TemporaryDirectory(prefix="clinic-assets-ignore-") as temp:
        matcher = IgnoreMatcher(root, temp)
        for directory, dirs, files in os.walk(root, followlinks=False):
            path = Path(directory)
            candidates = [(path / d).relative_to(root).as_posix() + "/" for d in dirs]
            ignored = matcher.ignored(candidates)
            dirs[:] = [d for d, candidate in zip(dirs, candidates) if candidate not in ignored]
            # Do not follow symlinks outside the local static asset root.
            for d in dirs:
                if (path / d).is_symlink():
                    raise ValueError(f"unexpected runtime symlink: {(path / d).relative_to(root)}")
            file_paths = [(path / f).relative_to(root).as_posix() for f in files]
            excluded = matcher.ignored(file_paths)
            for name in file_paths:
                if name not in excluded:
                    if (root / name).is_symlink():
                        raise ValueError(f"unexpected runtime symlink: {name}")
                    result.add(name)
    return result


class References(HTMLParser):
    def __init__(self):
        super().__init__()
        self.urls = []

    def handle_starttag(self, tag, attrs):
        attrs = dict(attrs)
        if tag == "base" and "href" in attrs:
            # The closure is resolved relative to the actual source file. A
            # base override changes browser resolution and is unsupported.
            raise ValueError("file:// entry must not use base href")
        if tag == "script":
            if (attrs.get("type") or "").strip().lower() == "module":
                raise ValueError("file:// entry must use classic scripts, not module scripts")
            if attrs.get("src"):
                self.urls.append(attrs["src"])
        elif tag == "link" and set((attrs.get("rel") or "").lower().split()) & {
            "stylesheet", "preload", "icon", "modulepreload"
        }:
            if attrs.get("href"):
                self.urls.append(attrs["href"])
        elif tag in ("img", "source", "audio", "video"):
            if attrs.get("src"):
                self.urls.append(attrs["src"])
            if tag == "video" and attrs.get("poster"):
                self.urls.append(attrs["poster"])


def css_references(source):
    source = re.sub(r"/\*.*?\*/", "", source, flags=re.S)
    for match in re.finditer(r"url\(\s*(?:\"([^\"]*)\"|'([^']*)'|([^\s)]+))\s*\)", source, flags=re.I):
        yield next(x for x in match.groups() if x is not None)
    for match in re.finditer(r"@import\s+(?:\"([^\"]+)\"|'([^']+)')", source, flags=re.I):
        yield next(x for x in match.groups() if x is not None)


def resolve_ref(source, value):
    value = value.strip()
    if not value or value.startswith(("#", "data:")):
        return None
    url = urlsplit(value)
    if url.scheme or url.netloc or url.path.startswith("/"):
        raise ValueError(f"{source}: non-relative runtime resource {value!r}; file:// must remain self-contained")
    name = posixpath.normpath(posixpath.join(posixpath.dirname(source), unquote(url.path)))
    if name in ("", ".", "..") or name.startswith("../"):
        raise ValueError(f"{source}: runtime dependency escapes asset root: {value}")
    return name


def required_assets(root, dynamic=()):
    pending = ["index.html", *dynamic]
    seen = set()
    while pending:
        name = pending.pop()
        if name in seen:
            continue
        seen.add(name)
        path = root / name
        if not path.is_file():
            raise ValueError(f"missing runtime asset: {name}")
        if root not in path.resolve().parents:
            raise ValueError(f"runtime asset escapes publication root: {name}")
        if path.suffix.lower() == ".html":
            parser = References()
            parser.feed(path.read_text(encoding="utf-8"))
            references = parser.urls
        elif path.suffix.lower() == ".css":
            references = css_references(path.read_text(encoding="utf-8"))
        else:
            references = []
        for ref in references:
            target = resolve_ref(name, ref)
            if target is not None:
                pending.append(target)
    return seen


def dynamic_assets(project):
    # Explicit exceptions for assets referenced only by runtime JS rather than
    # index/CSS; do not silently publish an arbitrary unlinked file.
    manifest = project / "runtime-assets.json"
    if not manifest.exists():
        return []
    value = json.loads(manifest.read_text(encoding="utf-8"))
    if value.get("schemaVersion") != 1 or not isinstance(value.get("dynamic"), list):
        raise ValueError("runtime-assets.json: expected schemaVersion 1 and dynamic path list")
    dynamic = []
    for name in value["dynamic"]:
        if not isinstance(name, str):
            raise ValueError("runtime-assets.json: dynamic path must be a string")
        path = resolve_ref("index.html", name)
        if not path or path != name or path in dynamic:
            raise ValueError(f"runtime-assets.json: invalid or duplicate relative asset {name!r}")
        dynamic.append(path)
    return dynamic


def audit(project=ROOT):
    root = load_root(project)
    assets = list_assets(root)
    required = required_assets(root, dynamic_assets(project))
    not_published = required - assets
    if not_published:
        raise ValueError(f".assetsignore excludes required runtime assets: {sorted(not_published)}")
    if "web/generated/engine.js" not in required:
        raise ValueError("index.html must include the embedded web/generated/engine.js")
    private = {
        name for name in assets
        if set(Path(name).parts) & PRIVATE_DIRS or Path(name).name in PRIVATE_FILES
        or Path(name).name.startswith((".env", ".dev.vars"))
    }
    if private:
        raise ValueError(f"development-only files would be published: {sorted(private)}")
    unreferenced = assets - required
    if unreferenced:
        raise ValueError(f"unreferenced publication assets (exclude them or declare a dynamic runtime dependency): {sorted(unreferenced)}")
    return {"published": sorted(assets), "required": sorted(required)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--project", type=Path, default=ROOT)
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()
    try:
        result = audit(args.project)
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        sys.exit(f"Static asset validation failed: {error}")
    if args.json:
        print(json.dumps(result, ensure_ascii=False, indent=2))
    else:
        print(f"OK: {len(result['published'])} local published assets; {len(result['required'])} index/CSS runtime dependencies")
        for name in result["published"]:
            print(f"  {name}")


if __name__ == "__main__":
    main()

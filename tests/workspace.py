"""Short-lived test workspaces. Never adopt a project or follow a directory link."""

import argparse
import atexit
import os
import re
import shutil
import stat
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
FAILED = ".rave-failed"
WEEK = 7 * 24 * 60 * 60


def checked(path):
    info = path.lstat()
    if (
        stat.S_ISLNK(info.st_mode)
        or getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT
    ):
        raise ValueError(f"Link or junction: {path}")
    return info


def inside(root, path):
    current = root
    for part in path.relative_to(root).parts:
        current /= part
        checked(current)
    if path.resolve(strict=True) != path or path == root:
        raise ValueError(f"Unexpected cleanup path: {path}")


def size(path):
    info = checked(path)
    if path.name.lower() in (".git", "unitylockfile"):
        raise ValueError(f"Protected file: {path}")
    if stat.S_ISDIR(info.st_mode):
        return sum(size(child) for child in path.iterdir())
    return info.st_size


def clean(root, *, dry_run=False, deep=False):
    runs = root / ".build/runs"
    candidates = []
    if runs.exists():
        inside(root, runs)
        for path in runs.iterdir():
            if not re.fullmatch(r"(ab|pty|e2e)-[a-z0-9_]{8}", path.name):
                continue
            try:
                inside(root, path)
                marker = path / FAILED
                if (
                    marker.exists()
                    and checked(marker).st_mtime < time.time() - WEEK
                    and marker.read_bytes() == path.name.encode()
                ):
                    candidates.append(path)
            except (ValueError, OSError) as err:
                print("Skipped", err)
    debug = root / "target/debug"
    if deep and debug.exists():
        inside(root, debug)
        recognized = (debug / ".fingerprint").is_dir() or (
            (debug / ".cargo-build-lock").is_file() and (debug / "build").is_dir()
        )
        if not ((debug / ".cargo-lock").is_file() and recognized):
            raise ValueError(f"Unrecognized Cargo output: {debug}")
        candidates.append(debug)
    total = 0
    for path in candidates:
        try:
            inside(root, path)
            count = size(path)
        except (ValueError, OSError) as err:
            print("Skipped", err)
            continue
        if not dry_run:
            shutil.rmtree(path)
        print("Would remove" if dry_run else "Removed", path, count, "bytes")
        total += count
    return total


class Run:
    def __init__(self, suite, keep=False, *, root=ROOT):
        if suite not in ("ab", "pty", "e2e"):
            raise ValueError(suite)
        self.root = root
        runs = root / ".build/runs"
        for folder in (runs.parent, runs):
            folder.mkdir(exist_ok=True)
            inside(root, folder)
        clean(root)
        self.path = Path(tempfile.mkdtemp(prefix=suite + "-", dir=runs))
        self.keep = keep
        self.identity = self.path.stat()
        print("Fixture", self.path, flush=True)
        if not keep:
            atexit.register(self.failed)

    def validate(self):
        inside(self.root, self.path)
        if not os.path.samestat(self.identity, self.path.stat()):
            raise ValueError(f"Test folder was replaced: {self.path}")

    def failed(self):
        self.validate()
        with (self.path / FAILED).open("xb") as marker:
            marker.write(self.path.name.encode())
        print("Retaining failed run for seven days:", self.path)

    def finish(self):
        if self.keep:
            return
        self.validate()
        size(self.path)
        atexit.unregister(self.failed)
        shutil.rmtree(self.path)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--deep", action="store_true")
    print("Total bytes:", clean(ROOT, **vars(parser.parse_args())))

"""Publish a single GitHub release after the three platform builds pass."""

import hashlib
import json
import os
from pathlib import Path
import plistlib
import re
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[2]
INSTALL = """## Installation

- Windows x64 with WebView2 — run Ultimate-Karaoke-x64-Setup.exe. Windows may show an unknown publisher warning.
- Apple Silicon with macOS {minimum} or newer — open the DMG and drag Ultimate Karaoke into Applications. Apple has not notarized this build.
- Linux x86_64 — allow the AppImage to run as a program and open it. Requires GTK 3, WebKitGTK 4.1 and FUSE.

The JSON files and Mac tar archive are for automatic updates.
"""


def output(*args):
    return subprocess.check_output(args, text=True).strip()


def check(tag):
    app = ROOT / "apps/desktop/src-tauri"
    version = json.loads((app / "tauri.conf.json").read_text())["version"]
    cargo = tomllib.loads((app / "Cargo.toml").read_text())["package"]["version"]
    mac = plistlib.loads((ROOT / "tools/mac/Info.plist").read_bytes())["CFBundleShortVersionString"]
    if version != cargo or version != mac:
        raise ValueError("Desktop, Cargo and Mac versions must agree")
    if not re.fullmatch(r"v" + re.escape(version) + r"(-(preview|rc)\.[1-9][0-9]*)?", tag):
        raise ValueError(f"Expected v{version}, v{version}-preview.N or v{version}-rc.N")
    return version


def assets(folder, tag):
    files = [folder / "verified-mac" / f"Ultimate-Karaoke-{tag}-arm64.dmg"]
    for build, manifest, payload in [
        ("verified-mac", "macos-arm64.json", "Ultimate-Karaoke-arm64.app.tar.gz"),
        ("windows-x64", "windows-x86_64.json", "Ultimate-Karaoke-x64-Setup.exe"),
        ("linux-x86_64", "linux-x86_64.json", "Ultimate-Karaoke-x86_64.AppImage"),
    ]:
        path = folder / build / manifest
        data = json.loads(path.read_text())
        if data.get("version") != tag[1:] or not data.get("signature"):
            raise ValueError(f"Invalid manifest {manifest}")
        if build == "verified-mac":
            minimum = data["minimum"]
        files.extend([path, folder / build / payload])
    if not all(p.is_file() and p.stat().st_size for p in files):
        raise ValueError("Missing or empty release asset")
    return files, minimum


def verify(draft, files, tag):
    if not draft["isDraft"] or draft["tagName"] != tag or draft["isPrerelease"] != ("-" in tag):
        raise ValueError("Unexpected release or channel")
    expected = {}
    for path in files:
        with path.open("rb") as stream:
            expected[path.name] = "sha256:" + hashlib.file_digest(stream, "sha256").hexdigest()
    uploaded = {a["name"]: a["digest"] for a in draft["assets"] if a["state"] == "uploaded"}
    if uploaded != expected or len(draft["assets"]) != len(files):
        raise ValueError("Draft differs from verified files. Inspect the draft before retrying.")


def publish(tag, folder):
    files, minimum = assets(folder, tag)
    ref = f"refs/tags/{tag}"
    notes = ""
    if output("git", "cat-file", "-t", ref) == "tag":
        notes = output("git", "for-each-ref", "--format=%(contents:subject)%0a%(contents:body)", ref)
    commit = output("gh", "api", f"repos/{{owner}}/{{repo}}/commits/{tag}", "--jq", ".sha")
    if commit != output("git", "rev-parse", "HEAD"):
        raise ValueError("Remote tag moved during the build")
    notes_file = folder / "notes.md"
    notes_file.write_text((notes or f"Ultimate Karaoke {tag}") + "\n\n" + INSTALL.format(minimum=minimum))
    flags = ["--prerelease"] if "-" in tag else []
    output("gh", "release", "create", tag, "--verify-tag", "--draft", *flags,
           "--title", f"Ultimate Karaoke {tag}", "--notes-file", notes_file, *files)
    draft = json.loads(output("gh", "release", "view", tag, "--json", "isDraft,isPrerelease,tagName,assets"))
    verify(draft, files, tag)
    print(output("gh", "release", "edit", tag, "--draft=false", *flags))


if __name__ == "__main__":
    tag = os.environ["GITHUB_REF_NAME"]
    check(tag)
    if output("git", "rev-parse", f"refs/tags/{tag}^{{commit}}") != output("git", "rev-parse", "HEAD"):
        raise ValueError("Tag does not match the checkout")
    if sys.argv[1:] == ["publish"]:
        publish(tag, ROOT / "local/assets")

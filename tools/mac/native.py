"""Bundle the Homebrew dependency graph and re-sign only the private copies."""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

contents = Path(sys.argv[1])
brew = Path("/opt/homebrew/opt")
resources = contents / "Resources"
frameworks = contents / "Frameworks"
seen = {}
sources = {}


def notices(path):
    keg = next(parent for parent in path.parents if (parent / ".brew").is_dir())
    if keg in sources:
        return
    name = keg.parent.name
    dest = resources / "Licenses" / name
    dest.mkdir(parents=True, exist_ok=True)
    for file in [*keg.iterdir(), *keg.glob(".brew/*.rb")]:
        if file.is_file() and (file.suffix == ".rb" or file.name.lower().startswith(("license", "copying", "copyright"))):
            shutil.copyfile(file, dest / file.name)
    package = json.loads((keg / "sbom.spdx.json").read_text())["packages"][0]
    sources[keg] = f'{name} {keg.name} {package["downloadLocation"]}'


def bundle(path, target):
    original = path.resolve(strict=True)
    if target in seen:
        if seen[target] != original:
            raise ValueError(f"Conflicting libraries: {original} and {seen[target]}")
        return
    seen[target] = original
    notices(original)
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(original, target)
    target.chmod(0o755)
    links = subprocess.check_output(["otool", "-L", str(original)], text=True).splitlines()[1:]
    changes = []
    if target.suffix == ".dylib":
        changes.extend(["-id", "@rpath/" + target.name])
        links = links[1:]  # LC_ID_DYLIB
    for line in links:
        dep = line.strip().split(" (compatibility")[0]
        if dep.startswith(("/usr/lib/", "/System/Library/")):
            continue
        source = Path(dep)
        if dep.startswith(("@rpath/", "@loader_path/")):
            source = original.parent / source.name
            if not source.exists():
                source = brew.parent / "lib" / source.name
        if not str(source).startswith("/opt/homebrew/"):
            raise ValueError(f"Unresolved dependency of {original}: {dep}")
        local = frameworks / Path(dep).name
        bundle(source, local)
        changes.extend(["-change", dep, "@loader_path/" + os.path.relpath(local, target.parent)])
    if changes:
        subprocess.run(["install_name_tool", *changes, target], check=True)
    subprocess.run(["codesign", "--force", "--sign", "-", target], check=True)


for name in ["ffmpeg", "ffprobe"]:
    bundle(brew / "ffmpeg/bin" / name, resources / "natives" / name)
for formula, name in [("mpv", "libmpv.2.dylib"), ("portaudio", "libportaudio.2.dylib")]:
    bundle(brew / formula / "lib" / name, frameworks / name)
for lib in (brew / "ffmpeg@7/lib").glob("*.dylib"):
    if re.fullmatch(r"lib\w+\.\d+\.dylib", lib.name):
        bundle(lib, frameworks / lib.name)
        codec = resources / "codec"
        codec.mkdir(exist_ok=True)
        (codec / lib.name).symlink_to("../../Frameworks/" + lib.name)
# SDL2 compatibility loads SDL3 with dlopen, so otool cannot see this edge.
if (frameworks / "libSDL2-2.0.0.dylib").exists():
    bundle(brew / "sdl3/lib/libSDL3.dylib", frameworks / "libSDL3.dylib")
(resources / "Licenses/Sources.txt").write_text("\n".join(sorted(sources.values())) + "\n")

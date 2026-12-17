"""Write down what the engine runs on: the installed packages of this environment and the model files in use.

    cd backend
    ../.venv/bin/python -m eval.lockfile --models-dir <data folder>/models

Writes requirements-lock/<platform>.txt and requirements-lock/models.json. Models that aren't on this computer are listed
with their pinned size and checksum and `"checked": false`.
"""

import argparse
import hashlib
import json
import os
import platform
import sys
from importlib import metadata

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
LOCKS = os.path.join(os.path.dirname(HERE), "requirements-lock")


def platform_name() -> str:
    machine = {"AMD64": "x86_64", "arm64": "aarch64"}.get(platform.machine(), platform.machine())
    return f"{sys.platform}-{machine}-py{sys.version_info.major}.{sys.version_info.minor}"


def installed_packages() -> list:
    found = {d.metadata["Name"].lower().replace("_", "-"): f"{d.metadata['Name']}=={d.version}" for d in metadata.distributions()}
    return [found[name] for name in sorted(found)]


def sha256(path: str) -> str:
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 22), b""):
            digest.update(block)
    return digest.hexdigest()


def describe(name: str, used_for: str, revision: str, path: str = None, expected: tuple = (None, None)) -> dict:
    """One model file: measured when it is here (and compared with what the code pins), else as pinned."""
    size, checksum = expected
    here = bool(path) and os.path.isfile(path)
    entry = {"file": name, "used_for": used_for, "revision": revision,
             "bytes": os.path.getsize(path) if here else size, "sha256": sha256(path) if here else checksum, "checked": here}
    if here and checksum and entry["sha256"] != checksum:
        raise SystemExit(f"{name} isn't the file the code pins: {entry['sha256']} instead of {checksum}")
    return entry


# What nltk/nltk_data's gh-pages branch served on 2026-12-16 (WhisperX fetches it unpinned)
PUNKT_TAB = (4_319_076, "e57f64187974277726a3417ca6f181ec5403676c717672eef6a748a7b20e0106")


def _nltk_zip():
    try:
        import nltk
        return next((path for path in (os.path.join(folder, "tokenizers", "punkt_tab.zip") for folder in nltk.data.path)
                     if os.path.isfile(path)), None)
    except ImportError:
        return None


def model_files(models_dir: str) -> list:
    from huggingface_hub import scan_cache_dir
    from services import forced_alignment as fa, game_notes as game, pitch_detection as pitch, roformer_separation as rs
    from services.model_mirror import MODEL_REPO, MODEL_REVISION, cached_path
    out = []
    for model, used_for in ((fa.SUNG_MODEL, "alignment (ctc)"), (pitch.FCPE_MODEL, "pitch (fcpe)")):
        out.append(describe(f"{MODEL_REPO}/{model['path']}", used_for, MODEL_REVISION, cached_path(model),
                            (model["bytes"], model["sha256"])))
    for name, expected in game.MODEL_FILES.items():
        out.append(describe(f"GAME-{game.MODEL_VERSION}/{name}", "notes (game)", f"v{game.MODEL_VERSION}",
                            os.path.join(game.model_folder(models_dir), name), expected))
    out.append(describe(os.path.basename(rs.model_path(models_dir)), "separation (roformer, optional)",
                        os.path.basename(os.path.dirname(rs.MODEL_FILE)),
                        rs.model_path(models_dir), (rs.MODEL_BYTES, rs.MODEL_SHA256)))
    torch_dir = os.path.join(os.environ.get("TORCH_HOME") or os.path.expanduser("~/.cache/torch"), "hub", "checkpoints")
    for name, used_for in (("955717e8-8726e21a.th", "separation (demucs htdemucs)"),
                           ("wav2vec2_fairseq_base_ls960_asr_ls960.pth", "WhisperX word times, English (legacy alignment)")):
        out.append(describe(name, used_for, name, os.path.join(torch_dir, name)))
    out.append(describe("punkt_tab.zip", "WhisperX word times (NLTK sentence data)", "gh-pages", _nltk_zip(), PUNKT_TAB))
    try:
        repos = scan_cache_dir().repos
    except Exception:   # no Hugging Face cache on this computer
        repos = []
    for repo in sorted(repos, key=lambda r: r.repo_id):
        if "faster-whisper" not in repo.repo_id:
            continue
        for revision in repo.revisions:
            for file in sorted(revision.files, key=lambda f: f.file_name):
                if file.file_name in (".gitattributes", "README.md"):
                    continue
                out.append(describe(f"{repo.repo_id}/{file.file_name}", "transcription (Whisper)", revision.commit_hash,
                                    str(file.file_path)))
    return out


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--models-dir", default=os.path.join(os.path.dirname(HERE), "models"))
    args = parser.parse_args()
    os.makedirs(LOCKS, exist_ok=True)
    packages = os.path.join(LOCKS, f"{platform_name()}.txt")
    with open(packages, "w") as f:
        f.write(f"# Installed packages ({platform.python_implementation()} {platform.python_version()}, "
                f"{platform_name()}). Written by eval/lockfile.py.\n" + "\n".join(installed_packages()) + "\n")
    with open(os.path.join(LOCKS, "models.json"), "w") as f:
        json.dump(model_files(os.path.expanduser(args.models_dir)), f, indent=1)
        f.write("\n")
    print(packages)
    return 0


if __name__ == "__main__":
    sys.exit(main())

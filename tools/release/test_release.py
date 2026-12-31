import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import release


class ReleaseTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        config = release.ROOT / "apps/desktop/src-tauri/tauri.conf.json"
        self.base = "v" + json.loads(config.read_text())["version"]
        self.tag = self.base + "-preview.1"
        for name, manifest, payload in (
            ("windows-x64", "windows-x86_64.json", "Ultimate-Karaoke-x64-Setup.exe"),
            ("linux-x86_64", "linux-x86_64.json", "Ultimate-Karaoke-x86_64.AppImage"),
            ("verified-mac", "macos-arm64.json", "Ultimate-Karaoke-arm64.app.tar.gz"),
        ):
            folder = self.root / name
            folder.mkdir()
            (folder / payload).write_text("test")
            (folder / manifest).write_text(json.dumps(dict(version=self.tag[1:], signature="test", minimum="15")))
        (self.root / "verified-mac" / f"Ultimate-Karaoke-{self.tag}-arm64.dmg").write_text("test")
        self.draft = dict(isDraft=True, tagName=self.tag, isPrerelease=True, assets=[
            dict(name=p.name, state="uploaded", digest="sha256:" + hashlib.sha256(p.read_bytes()).hexdigest())
            for p in self.root.glob("*/*")
        ])

    def test_channels(self):
        for tag in [self.base, self.tag, self.base + "-rc.2"]:
            release.check(tag)
        for tag in ["v99.1.1", self.base + "-macos.3", self.base + "-preview.01", self.tag + "/x"]:
            with self.assertRaises(ValueError):
                release.check(tag)

    def test_missing_package_or_wrong_version_blocks_publication(self):
        with patch.object(release, "output") as run:
            with self.assertRaises(ValueError):
                release.publish(self.base, self.root)
            (self.root / "windows-x64/Ultimate-Karaoke-x64-Setup.exe").unlink()
            with self.assertRaises(ValueError):
                release.publish(self.tag, self.root)
            run.assert_not_called()

    def test_publish_only_after_matching_all_seven_hashes(self):
        for valid in (True, False):
            if not valid:
                self.draft["assets"][0]["digest"] = "sha256:wrong"
            with patch.object(release, "output", side_effect=[
                "tag", "Notes", "commit", "commit", "", json.dumps(self.draft), "url",
            ]) as run:
                if valid:
                    release.publish(self.tag, self.root)
                    self.assertIn("--draft=false", run.call_args.args)
                    self.assertIn("--prerelease", run.call_args.args)
                else:
                    with self.assertRaises(ValueError):
                        release.publish(self.tag, self.root)
                    self.assertNotIn("--draft=false", run.call_args.args)
                created = run.call_args_list[4].args
                self.assertIn("--draft", created)
                self.assertEqual(len(created[-7:]), 7)

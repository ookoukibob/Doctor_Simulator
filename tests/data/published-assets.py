#!/usr/bin/env python3
"""Local publication and offline dependency regression, with no deployment."""
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TOOL = ROOT / "tools/published_assets.py"


class PublishedAssetsTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="clinic-assets-fixture-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        shutil.copy(ROOT / ".assetsignore", self.root)
        self.write("wrangler.jsonc", '{"assets":{"directory":"."}}')
        self.write("index.html", '<script src="web/generated/engine.js"></script><link rel="stylesheet" href="web/styles/main.css"><script src="web/ui/main.js"></script>')
        self.write("web/generated/engine.js", "// embedded engine fixture")
        self.write("web/ui/main.js", "// nested classic script fixture")
        self.write("web/styles/main.css", '@import "nested/more.css"; .title { background: url(../art.png) }')
        self.write("web/styles/nested/more.css", '.other { color: #fff }')
        self.write("web/art.png", "synthetic image")
        for name in ("docs/audit.md", ".cargo/config.toml", "tests/test.cjs", "database/cases.json",
                     "engine/src/lib.rs", "tests/legacy/index.html", "tools/dev.py", ".env.local",
                     ".dev.vars", ".npmrc", "web/node_modules/package/index.js"):
            self.write(name, "not a published file")

    def write(self, path, value):
        target = self.root / path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(value, encoding="utf-8")

    def result(self, root=None):
        return subprocess.run([sys.executable, str(TOOL), "--project", str(root or self.root), "--json"],
                              text=True, capture_output=True)

    def reject(self, expected):
        result = self.result()
        self.assertNotEqual(result.returncode, 0, result.stdout)
        self.assertIn(expected, result.stderr, result.stderr)

    def test_real_project_required_runtime_is_published(self):
        result = self.result(ROOT)
        self.assertEqual(result.returncode, 0, result.stderr)
        assets = json.loads(result.stdout)
        self.assertIn("index.html", assets["required"])
        self.assertIn("web/generated/engine.js", assets["required"])
        self.assertFalse(any(n.startswith(("docs/", ".cargo/", "tests/", "engine/", "database/")) for n in assets["published"]))

    def test_nested_runtime_directory_and_css_closure(self):
        result = self.result()
        self.assertEqual(result.returncode, 0, result.stderr)
        assets = json.loads(result.stdout)
        expected = {"index.html", "web/generated/engine.js", "web/ui/main.js", "web/styles/main.css", "web/styles/nested/more.css", "web/art.png"}
        self.assertEqual(set(assets["required"]), expected)
        self.assertEqual(set(assets["published"]), expected)

    def test_missing_asset_detected_before_opening_page(self):
        (self.root / "web/art.png").unlink()
        self.reject("missing runtime asset: web/art.png")

    def test_ignored_nested_runtime_detected(self):
        with (self.root / ".assetsignore").open("a") as out:
            out.write("\nweb/ui/\n")
        self.reject("excludes required runtime assets")

    def test_missing_doc_exclusion_detected(self):
        # Red control: exactly the formerly missing explicit docs exclusion.
        p = self.root / ".assetsignore"
        p.write_text(p.read_text().replace("docs/\n", ""), encoding="utf-8")
        self.reject("development-only files would be published")

    def test_unreferenced_file_requires_explicit_runtime_declaration(self):
        self.write("web/extra.png", "dynamic asset fixture")
        self.reject("unreferenced publication assets")
        self.write("runtime-assets.json", json.dumps({"schemaVersion": 1, "dynamic": ["web/extra.png"]}))
        result = self.result()
        self.assertEqual(result.returncode, 0, result.stderr)
        assets = json.loads(result.stdout)
        self.assertIn("web/extra.png", assets["required"])
        self.assertNotIn("runtime-assets.json", assets["published"])

    def test_external_module_or_root_absolute_runtime_breaks_file_entry(self):
        for html, expected in [
            ('<script type="module" src="web/ui/main.js"></script>', "classic scripts"),
            ('<script src="https://example.invalid/script.js"></script>', "non-relative runtime resource"),
            ('<script src="/web/generated/engine.js"></script>', "non-relative runtime resource"),
        ]:
            with self.subTest(html=html):
                self.write("index.html", html)
                self.reject(expected)


    def test_module_case_and_base_href_cannot_bypass_complete_closure(self):
        original = (self.root / "index.html").read_text(encoding="utf-8")
        for html, expected in [
            (original.replace('<script src="web/generated/engine.js">', '<script type="MODULE" src="web/generated/engine.js">'), "classic scripts"),
            (original.replace('<script src="web/generated/engine.js">', '<script type="  MoDuLe  " src="web/generated/engine.js">'), "classic scripts"),
            ('<base href="./web/">' + original, "base href"),
        ]:
            with self.subTest(html=html):
                self.write("index.html", html)
                self.reject(expected)



if __name__ == "__main__":
    unittest.main(verbosity=2)

import json
import pathlib
import re
import shutil
import subprocess
import tempfile
import unittest


ROOT = pathlib.Path(__file__).resolve().parents[1]


class DocumentationBuild(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = pathlib.Path(work.name)
        # Simulate a checkout without local notes or generated HTML.
        for source in [
            "tools/build_docs.js", "tools/vendor/marked.cjs", "site/index.html",
            "site/assets/style.css", "site/assets/docs.css", "site/assets/docs.js",
            "docs/external-spec.md", "docs/manifest.json", "examples/clock/moon.pkg",
            "examples/clock/main.mbt", "examples/reload/main.mbt", "pkg.generated.mbti",
            "internal/engine/pkg.generated.mbti", "loader/pkg.generated.mbti",
            "extensions/commands/pkg.generated.mbti", "adapters/async_driver/pkg.generated.mbti",
            *(p.relative_to(ROOT) for p in (ROOT / "core").glob("*/pkg.generated.mbti")),
        ]:
            dest = self.root / source
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / source, dest)
        self.spec = self.root / "docs/external-spec.md"
        self.local = self.root / ".docs/crystarium/local/外部仕様書_Crystarium.md"
        self.output = self.root / "site/docs"

    def build(self, *args, error=None):
        result = subprocess.run(
            ["node", "tools/build_docs.js", *args], cwd=self.root,
            timeout=15, capture_output=True, text=True,
        )
        if error is None:
            self.assertEqual(result.returncode, 0, result.stderr)
        else:
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(error, result.stderr)

    def test_only_the_spec_is_rendered_and_all_pages_are_reproducible(self):
        (self.root / "docs/internal-spec.md").write_text("## Not for the site\n")
        self.build()
        self.build("--check")
        pages = json.loads((self.root / "docs/manifest.json").read_text())["pages"]
        self.assertEqual({p.stem for p in self.output.iterdir()}, {p["slug"] for p in pages})
        for page in pages:
            html = (self.output / (page["slug"] + ".html")).read_text()
            self.assertEqual(html.count("<h1 "), 1)
            self.assertIn(page["section"] + "</h1>", html)
            self.assertNotIn("Not for the site", html)
        (self.output / "internal-spec.html").write_text("stale")
        self.build("--check", error="生成対象外")

    def test_only_explicit_local_build_updates_the_snapshot(self):
        self.local.parent.mkdir(parents=True)
        before = self.spec.read_text()
        self.local.write_text(before + "\n```text\n## Not a page\n```\n\n[API](#operation)\n")
        self.build(error="--from-local")
        self.build("--check", error="--from-local")
        self.assertEqual(self.spec.read_text(), before)
        self.build("--from-local")
        self.assertEqual(self.spec.read_bytes(), self.local.read_bytes())
        html = (self.output / "compatibility.html").read_text()
        self.assertIn("## Not a page", html)
        self.assertIn('href="operation.html#operation"', html)
        self.build("--check")

    def test_rejects_unmapped_sections_ambiguous_ids_and_nonpublic_links(self):
        original = self.spec.read_text()
        for extra, message in [
            ("## New page", "manifest.json"),
            ("### Operation", "重複"),
            ("[Missing](#missing-target)", "参照する節がありません"),
            ("[Private](internal-spec.md)", "公開対象外"),
        ]:
            with self.subTest(extra=extra):
                self.spec.write_text(original + "\n" + extra + "\n")
                self.build(error=message)

    def test_api_and_example_drift_block_local_publication(self):
        self.local.parent.mkdir(parents=True)
        before = self.spec.read_text()
        for old, new, message in [
            ("Runtime::new(Driver)", "Runtime::new(Unit)", "公開 API の差分"),
            ('install(fixed_clock, "12:00")', 'install(fixed_clock, "15:00")', "実行例"),
        ]:
            with self.subTest(old=old):
                self.local.write_text(before.replace(old, new))
                self.build("--from-local", error=message)
                self.assertEqual(self.spec.read_text(), before)

    def test_asset_urls_change_with_their_contents(self):
        self.build()
        html = (self.output / "runtime.html").read_text()
        before = re.search(r"docs\.css\?v=([0-9a-f]{10})", html).group(0)
        (self.root / "site/assets/docs.css").write_text("/* changed */\n")
        self.build()
        after = re.search(
            r"docs\.css\?v=([0-9a-f]{10})", (self.output / "runtime.html").read_text()
        ).group(0)
        self.assertNotEqual(before, after)

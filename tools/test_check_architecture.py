import pathlib
import tempfile
import unittest

from check_architecture import violations


class ArchitectureChecks(unittest.TestCase):
    def check_manifest(self, source, package="core/event"):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            path = root / package
            path.mkdir(parents=True, exist_ok=True)
            (path / "moon.pkg").write_text(source)
            return list(violations(root))

    def test_import_with_a_comment_still_rejects_another_domain(self):
        errors = self.check_manifest('import // dependency\n{ "ktmage/crystarium/core/service", }')
        self.assertEqual(len(errors), 1)
        self.assertIn("core/event -> core/service", errors[0])

    def test_commented_import_does_not_create_a_dependency(self):
        self.assertEqual(self.check_manifest('// import { "ktmage/crystarium/core/service", }'), [])

    def test_string_contents_do_not_create_a_dependency(self):
        self.assertEqual(self.check_manifest('description = "import { \\"ktmage/crystarium/core/service\\" }"'), [])

    def test_test_only_dependencies_remain_allowed_with_comments(self):
        source = 'import { "ktmage/crystarium/core/service", } for // test mode\n"test"'
        self.assertEqual(self.check_manifest(source), [])

    def test_normal_import_after_test_import_is_still_checked(self):
        source = 'import { "ktmage/crystarium/core/service", } for "test"\nimport { "ktmage/crystarium/core/lifecycle", }'
        self.assertEqual(len(self.check_manifest(source)), 1)

    def test_public_api_can_use_engine_and_core_contracts(self):
        source = 'import { "ktmage/crystarium/internal/engine", "ktmage/crystarium/core/service", }'
        self.assertEqual(self.check_manifest(source, package="."), [])

    def test_public_api_cannot_depend_on_loader_or_adapter(self):
        for target in ("loader", "adapters/async_driver"):
            errors = self.check_manifest(
                f'import {{ "ktmage/crystarium/{target}", }}', package="."
            )
            self.assertEqual(len(errors), 1)

    def test_extension_commands_only_depends_on_public_api(self):
        self.assertEqual(
            self.check_manifest('import { "ktmage/crystarium", }', package="extensions/commands"),
            [],
        )
        errors = self.check_manifest(
            'import { "ktmage/crystarium/core/service", }', package="extensions/commands"
        )
        self.assertEqual(len(errors), 1)

    def test_loader_only_depends_on_public_api(self):
        self.assertEqual(
            self.check_manifest('import { "ktmage/crystarium", }', package="loader"),
            [],
        )
        errors = self.check_manifest(
            'import { "ktmage/crystarium/internal/engine", }', package="loader"
        )
        self.assertEqual(len(errors), 1)

    def test_examples_may_use_public_api_adapter_and_loader(self):
        source = (
            'import { "ktmage/crystarium", '
            '"ktmage/crystarium/adapters/async_driver", '
            '"ktmage/crystarium/loader", }'
        )
        self.assertEqual(self.check_manifest(source, package="examples/clock"), [])
        errors = self.check_manifest(
            'import { "ktmage/crystarium/core/service", }', package="examples/clock"
        )
        self.assertEqual(len(errors), 1)

    def test_engine_cannot_depend_on_public_api(self):
        self.assertEqual(
            self.check_manifest(
                'import { "ktmage/crystarium/core/service", }',
                package="internal/engine",
            ),
            [],
        )
        errors = self.check_manifest(
            'import { "ktmage/crystarium", }', package="internal/engine"
        )
        self.assertEqual(len(errors), 1)

    def test_engine_can_only_rely_on_core_contracts(self):
        errors = self.check_manifest(
            'import { "ktmage/crystarium/adapters/async_driver", }',
            package="internal/engine",
        )
        self.assertEqual(len(errors), 1)


if __name__ == "__main__":
    unittest.main()

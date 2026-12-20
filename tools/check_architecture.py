#!/usr/bin/env python3
import json
import pathlib
import re
import sys


ROOT = pathlib.Path(__file__).resolve().parents[1]
CORE_CONTRACTS = {
    "core/dependency",
    "core/lifecycle",
    "core/service",
    "core/event",
    "core/identity",
}
CORE_DOMAINS = {"dependency", "lifecycle", "service", "event"}
EXAMPLES_ALLOWED = {"", "adapters/async_driver", "loader"}


def imports(source):
    tokens = re.findall(r'//[^\n]*|/\*[\s\S]*?\*/|"(?:\\.|[^"\\])*"|[A-Za-z_]\w*|[{}]', source)
    tokens = [token for token in tokens if not token.startswith(("//", "/*"))]
    index = 0
    while index < len(tokens):
        if tokens[index:index + 2] != ["import", "{"]:
            index += 1
            continue
        index += 2
        depth = 1
        paths = []
        while index < len(tokens) and depth:
            token = tokens[index]
            depth += (token == "{") - (token == "}")
            if token.startswith('"'):
                paths.append(json.loads(token))
            index += 1
        if tokens[index:index + 1] == ["for"]:
            if tokens[index + 1:index + 2] in [['"test"'], ['"wbtest"']]:
                continue
        yield from paths


def local_target(imported):
    if imported == "ktmage/crystarium":
        return ""
    prefix = "ktmage/crystarium/"
    if imported.startswith(prefix):
        return imported[len(prefix):]
    return None


def allowed_targets(package):
    if package == ".":
        return CORE_CONTRACTS | {"internal/engine"}
    if package == "internal/engine":
        return CORE_CONTRACTS
    if package in {"extensions/commands", "loader"}:
        return {""}
    if package.startswith(("examples/", "benchmarks/", "poc/")):
        return EXAMPLES_ALLOWED
    if package == "adapters/async_driver":
        return {"core/lifecycle"}
    if package == "test_support/manual_driver":
        return {"core/lifecycle", "adapters/async_driver"}
    return None


def violations(root):
    for manifest in sorted(root.rglob("moon.pkg")):
        relative = manifest.relative_to(root)
        if any(part in {".mooncakes", "_build", ".docs"} for part in relative.parts):
            continue
        package = relative.parent.as_posix()
        for imported in imports(manifest.read_text()):
            target = local_target(imported)
            if target is None:
                continue
            if target.startswith("test_support/") and not package.startswith(
                ("test_support/", "tests/")
            ):
                yield f"{relative}: 製品コードがテスト補助コードを参照しています: {target}"
            if package.startswith("core/"):
                domain = package.split("/")[1]
                if domain == "identity":
                    yield f"{relative}: core/identity は他のパッケージを参照しません: {target}"
                elif not target.startswith("core/") or target.split("/")[1] != "identity":
                    yield f"{relative}: 許可されていない依存です: {package} -> {target}"
                continue
            allowed = allowed_targets(package)
            if allowed is not None and target not in allowed:
                label = target if target else "crystarium"
                yield f"{relative}: 許可されていない依存です: {package} -> {label}"


if __name__ == "__main__":
    errors = list(violations(ROOT))
    for error in errors:
        print(error, file=sys.stderr)
    if errors:
        sys.exit(1)
    print("パッケージ間の依存方向を確認しました。")

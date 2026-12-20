import json
import os
from pathlib import Path
import shutil
import subprocess


ROOT = Path(__file__).resolve().parent
REPOSITORY = ROOT.parent.parent
DIST = ROOT / "dist"
JCO = ROOT / "node_modules/.bin/jco"
PYTHON_COMPONENT = ROOT / ".venv/bin/componentize-py"


def run(*arguments, cwd=ROOT, env=None):
    print("+ " + " ".join(str(argument) for argument in arguments), flush=True)
    subprocess.run([str(argument) for argument in arguments], cwd=cwd, env=env, check=True)


def build_rust():
    compiler = subprocess.check_output(
        ["rustup", "which", "--toolchain", "1.94.0", "rustc"], text=True
    ).strip()
    run("rustup", "run", "1.94.0", "cargo", "build", "--manifest-path", "rust/Cargo.toml",
        "--target", "wasm32-wasip2", "--release", "--locked", "--target-dir", "target",
        env={**os.environ, "RUSTC": compiler})
    shutil.copyfile(ROOT / "target/wasm32-wasip2/release/crystarium_poc_rust.wasm", DIST / "rust.wasm")


def build_typescript():
    staged_wit = DIST / "typescript-wit"
    if staged_wit.exists():
        shutil.rmtree(staged_wit)
    shutil.copytree(ROOT / "wit", staged_wit)
    run(JCO, "componentize", "typescript/plugin.ts", "--wit", staged_wit,
        "--world-name", "plugin", "--disable", "all", "-o", DIST / "typescript.wasm")


def build_python():
    bindings = DIST / "python-bindings"
    if bindings.exists():
        shutil.rmtree(bindings)
    run(PYTHON_COMPONENT, "-d", "wit", "-w", "plugin", "bindings", bindings)
    run(PYTHON_COMPONENT, "-d", "wit", "-w", "plugin", "componentize",
        "-p", "python", "-p", bindings, "plugin", "-o", DIST / "python.wasm")


def main():
    DIST.mkdir(exist_ok=True)
    build_rust()
    build_typescript()
    build_python()
    for language in ("rust", "typescript", "python"):
        run(JCO, "wit", DIST / f"{language}.wasm", "-o", DIST / f"{language}.wit")
        run(JCO, "transpile", DIST / f"{language}.wasm", "-o", DIST / language,
            "--name", "plugin", "--instantiation", "async", "--no-wasi-shim", "--quiet")
    result = subprocess.check_output(
        ["moon", "run", "poc/wasm-plugins/crystarium", "--target", "js", "--release", "--build-only", "--deny-warn"],
        cwd=REPOSITORY, text=True,
    )
    artifacts = json.loads(result)["artifacts_path"]
    if len(artifacts) != 1:
        raise RuntimeError("Crystariumの実行ファイルを特定できませんでした。")
    shutil.copyfile(artifacts[0], DIST / "crystarium.js")


if __name__ == "__main__":
    main()

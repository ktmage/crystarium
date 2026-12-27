#!/bin/sh
set -eu

expected="0.64.1"
actual="$(wit-bindgen --version)"
case "$actual" in
  *"$expected"*) ;;
  *)
    printf 'wit-bindgen %s is required, found: %s\n' "$expected" "$actual" >&2
    exit 1
    ;;
esac

wit-bindgen moonbit wit \
  --world core \
  --out-dir component \
  --project-name ktmage/crystarium/component \
  --ignore-module-file \
  --derive-eq

# The generated packages need the core implementation packages. Keep these
# imports when the bindings are regenerated.
node <<'EOF'
const fs = require("node:fs");
const patches = [
  {
    path: "component/gen/interface/crystarium/core/operations/moon.pkg",
    imports: [
      '  "ktmage/crystarium/internal/core" @core,',
      '  "ktmage/crystarium/core/identity" @identity,',
      '  "ktmage/crystarium/core/service" @service,',
      '  "ktmage/crystarium/core/dependency" @dependency,',
      '  "ktmage/crystarium/core/lifecycle" @lifecycle,',
      '  "ktmage/crystarium/component/interface/crystarium/runtime/host" @host,',
      '  "ktmage/crystarium/internal/loader" @loader,',
      '  "ktmage/crystarium/internal/engine" @engine,',
      '  "moonbitlang/core/json" @json,',
    ],
  },
  {
    path: "component/gen/interface/crystarium/core/host/moon.pkg",
    imports: [
      '  "ktmage/crystarium/component/gen/interface/crystarium/core/operations" @operations,',
    ],
  },
  {
    path: "component/gen/interface/crystarium/plugin/context/moon.pkg",
    imports: [
      '  "ktmage/crystarium/internal/core" @core,',
      '  "ktmage/crystarium/component/interface/crystarium/runtime/host" @host,',
    ],
    target: true,
  },
];
for (const patch of patches) {
  let text = fs.readFileSync(patch.path, "utf8");
  let changed = false;
  for (const line of patch.imports) {
    if (!text.includes(line.trim())) {
      if (text.includes("import {\n")) {
        text = text.replace("import {\n", `import {\n${line}\n`);
      } else {
        text = `import {\n${line}\n}\n\n${text}`;
      }
      changed = true;
    }
  }
  if (patch.target && !text.includes("supported_targets")) {
    text += '\nsupported_targets = "wasm"\n';
    changed = true;
  }
  if (changed) {
    fs.writeFileSync(patch.path, text);
  }
}
EOF

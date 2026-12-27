#!/bin/sh
set -eu

root="$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
cd "$root"

moon build --target wasm --release component/gen

plugin_dir="$root/tests/plugins/basic"
plugin_target="${CRYSTARIUM_PLUGIN_TARGET_DIR:-$root/_build/rust-plugin-target}"
(cd "$plugin_dir" && CARGO_TARGET_DIR="$plugin_target" cargo build --target wasm32-wasip2 --release)
plugin_wasm="$plugin_target/wasm32-wasip2/release/crystarium_test_basic_plugin.wasm"
wasm-tools validate "$plugin_wasm"

for crate in provider consumer optional-consumer; do
  (cd "$root/tests/plugins/echo/$crate" && CARGO_TARGET_DIR="$plugin_target" cargo build --target wasm32-wasip2 --release)
done
provider_wasm="$plugin_target/wasm32-wasip2/release/crystarium_test_echo_provider.wasm"
consumer_wasm="$plugin_target/wasm32-wasip2/release/crystarium_test_echo_consumer.wasm"
optional_consumer_wasm="$plugin_target/wasm32-wasip2/release/crystarium_test_echo_optional_consumer.wasm"
wasm-tools validate "$provider_wasm"
wasm-tools validate "$consumer_wasm"
wasm-tools validate "$optional_consumer_wasm"
wasm-tools component wit "$provider_wasm" | grep -q "export test:echo/provider@0.1.0"
wasm-tools component wit "$provider_wasm" | grep -q "export test:echo/service@0.1.0"
wasm-tools component wit "$consumer_wasm" | grep -q "import test:echo/client@0.1.0"
wasm-tools component wit "$optional_consumer_wasm" | grep -q "import test:echo/optional-client@0.1.0"
(cd "$root/tests/plugins/echo-v2/consumer" && CARGO_TARGET_DIR="$plugin_target" cargo build --target wasm32-wasip2 --release)
echo_v2_consumer_wasm="$plugin_target/wasm32-wasip2/release/crystarium_test_echo_v2_consumer.wasm"
wasm-tools validate "$echo_v2_consumer_wasm"
wasm-tools component wit "$echo_v2_consumer_wasm" | grep -q "import test:echo/client@0.2.0"
wasm-tools component wit "$root/tests/plugins/echo-v2/wit" >/dev/null
(cd "$root/tests/plugins/minimal" && CARGO_TARGET_DIR="$plugin_target" cargo build --target wasm32-wasip2 --release)
minimal_wasm="$plugin_target/wasm32-wasip2/release/crystarium_test_minimal_plugin.wasm"
wasm-tools validate "$minimal_wasm"
wasm-tools component wit "$minimal_wasm" | grep -q "export crystarium:plugin/start@0.1.0"
if wasm-tools component wit "$minimal_wasm" | grep -Eq "export crystarium:plugin/(stop|cleanup|validate)@0.1.0"; then
  echo "minimal plugin unexpectedly exports stop, cleanup, or validate" >&2
  exit 1
fi
(cd "$root/tests/plugins/no-start" && CARGO_TARGET_DIR="$plugin_target" cargo build --target wasm32-wasip2 --release)
no_start_wasm="$plugin_target/wasm32-wasip2/release/crystarium_test_no_start_plugin.wasm"
wasm-tools validate "$no_start_wasm"
wasm-tools component wit "$no_start_wasm" | grep -q "export crystarium:plugin/stop@0.1.0"
wasm-tools component wit "$no_start_wasm" | grep -q "export crystarium:plugin/cleanup@0.1.0"
if wasm-tools component wit "$no_start_wasm" | grep -Eq "export crystarium:plugin/(start|validate)@0.1.0"; then
  echo "no-start plugin unexpectedly exports start or validate" >&2
  exit 1
fi
for crate in sender receiver; do
  (cd "$root/tests/plugins/events/$crate" && CARGO_TARGET_DIR="$plugin_target" cargo build --target wasm32-wasip2 --release)
done
sender_wasm="$plugin_target/wasm32-wasip2/release/crystarium_test_event_sender.wasm"
receiver_wasm="$plugin_target/wasm32-wasip2/release/crystarium_test_event_receiver.wasm"
wasm-tools validate "$sender_wasm"
wasm-tools validate "$receiver_wasm"
wasm-tools component wit "$sender_wasm" | grep -q "import test:tick-events/tick@0.1.0"
wasm-tools component wit "$receiver_wasm" | grep -q "import test:tick-events/tick-subscribe@0.1.0"
wasm-tools component wit "$receiver_wasm" | grep -q "export test:tick-events/tick-handler@0.1.0"
wasm-tools component wit "$root/tests/plugins/events/wit" >/dev/null

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

wasm-tools component embed wit _build/wasm/release/build/component/gen/gen.wasm \
  --world core --encoding utf16 -o "$tmp/core.embed.wasm"
wasm-tools component new "$tmp/core.embed.wasm" -o "$tmp/core.component.wasm"
wasm-tools validate "$tmp/core.component.wasm"
CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/_build/rust-target}" \
  cargo test --quiet --manifest-path tests/host/Cargo.toml
CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/_build/rust-target}" \
  cargo run --quiet --manifest-path tests/host/Cargo.toml -- \
  "$tmp/core.component.wasm" "$plugin_wasm" "$provider_wasm" "$consumer_wasm" "$optional_consumer_wasm" "$minimal_wasm" "$no_start_wasm" "$sender_wasm" "$receiver_wasm" "$echo_v2_consumer_wasm"

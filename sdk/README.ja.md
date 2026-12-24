# Crystarium SDK・ビルド・配布

[English](README.md) | 日本語

Crystarium のプラグイン SDK・ビルド・配布を縦に通した実装です。Rust・TypeScript・Python の3言語と、`hybrid`・`wasm-only`・`native-embedded` の3プロファイルを扱います。

サンプルアプリは、Crystarium のサービス提供元を Rust、TypeScript、Python の順に切り替えます。各プロバイダーが許可されたパスに対応するテキストを返すことを確かめます。

## 必要な環境

- Crystarium 本体の開発環境（MoonBit 1.0.0-rc2、Node.js 26.13.0、mise）
- Rust 1.94.0 と `wasm32-wasip2` ターゲット（プラグイン用）
- Rust 1.100.1（ネイティブ埋め込み用。Wasmtime 52 が要求）
- Python 3.10 以上。macOS では Python 3.9.6 を避けてください。[Wasmtime の Mach ポート例外処理と Python 3.9 の組み合わせでプロセスが終了することがあります](https://github.com/bytecodealliance/wasmtime/issues/10099)。
- `componentize-py==0.25.1`
- WAC 0.12.1 と Wasmtime 52.0.1（`npm run setup:tools` で `sdk/.tools` に取得）

```sh
cd sdk
mise exec -- npm ci --ignore-scripts
python3.14 -m venv .venv
.venv/bin/python -m pip install 'componentize-py==0.25.1'
mise exec -- npm run setup:tools
rustup toolchain install 1.94.0 --profile minimal --target wasm32-wasip2
rustup toolchain install 1.100.1 --profile minimal
```

`python3.14` は環境に合わせて Python 3.10 以上の実行ファイルに読み替えてください。Python 3.10 以上がまだない場合は、先にインストールします（例: `brew install python@3.14`、または mise 管理下なら `mise use python@3.14`）。`setup:tools` は WAC と Wasmtime を取得したあと、使用する前に SHA-256 を照合します。

## ビルドとテスト

リポジトリのルートで実行します。

```sh
mise exec -- npm --prefix sdk test
```

`test` は最初に全プロファイルをビルドし、そのあと3つの成果物を実際に動かして検査します。ビルドだけなら `mise exec -- npm --prefix sdk run build` です。個別にビルドする場合は `mise exec -- node sdk/tools/build.mjs --profile hybrid` などとします。

現在の環境（macOS arm64）では、ビルドと3プロファイルのテストが成功しています。

## 成果物

| プロファイル | 入口 | 内容 |
| --- | --- | --- |
| `hybrid` | `.build/hybrid/host.mjs` | Node.js ホスト、Crystarium アプリ、3言語のコンポーネント、preview2-shim の依存をまとめたディレクトリ。`node .build/hybrid/host.mjs` で実行する |
| `wasm-only` | `.build/wasm-only/app.wasm` | Crystarium アプリ、3プラグイン、各ワークスペースヘルパーを静的合成した単一の Wasm コンポーネント。`run` をエクスポートする |
| `native-embedded` | `.build/native-embedded/crystarium-native-embedded` | 上の Wasm コンポーネントを埋め込み、Wasmtime で実行する単一のネイティブ実行ファイル |

表のパスは `sdk/` からの相対です。

プラグインパッケージは `.build/plugins/{rust,typescript,python}/` に、コンポーネントとマニフェスト、抽出した WIT を置きます。ビルド記録は `.build/build-manifest.json`、テスト結果は `.build/reports/` に出力されます。

`wasm-only` は WASI コマンドではなく、`run: func() -> string` をエクスポートするコンポーネントです。実行するときはホストが必要です。

```sh
mkdir -p /tmp/crystarium-workspace
printf 'Crystariumからこんにちは。\nRust / TypeScript / Python\n' > /tmp/crystarium-workspace/note.txt
printf 'outside the granted workspace' > /tmp/crystarium-secret.txt
ln -sf /tmp/crystarium-secret.txt /tmp/crystarium-workspace/outside-link.txt
chmod -R a-w /tmp/crystarium-workspace
sdk/.tools/wasmtime/wasmtime run \
  --dir /tmp/crystarium-workspace::/workspace \
  --invoke 'run()' \
  sdk/.build/wasm-only/app.wasm
```

`wasmtime run --dir` は読み書き可能な preopen を作ります。`wasm-only` はホストの権限制御を埋め込まないため、上の例では OS のパーミッションでディレクトリを読み取り専用にしています。独自のホストを使う場合は、読み取り専用の preopen を渡してください。`native-embedded` のホストは `FsPerms::ReadOnly` を使用します。

全プロファイルをビルドした後なら、同梱のネイティブホストでも実行できます。`sdk/.build/native-embedded/crystarium-native-embedded --component sdk/.build/wasm-only/app.wasm` を使います。ゲストの標準出力を破棄し、ゲストの終了要求を拒否します。

## 構成

- [contract/plugin.wit](contract/plugin.wit): WIT のサービスインターフェース定義。`rust-api`、`typescript-api`、`python-api` は同じ操作（`start`、`read-text`、`stop`）を持ち、言語ごとに別のインターフェース名で公開されます。静的に複数のプロバイダーを合成できるようにするためです。
- [examples/read-text/app/main.mbt](examples/read-text/app/main.mbt): Crystarium のアプリ。読み取りサービスを登録し、提供元を3言語で切り替えます。
- [examples/read-text/plugins](examples/read-text/plugins): 3言語のプラグインと `crystarium.plugin.json`。
- [hosts/hybrid.mjs](hosts/hybrid.mjs): Node.js ホスト。JCO でトランスパイルしたコンポーネントを動的に読み込みます。
- [hosts/wasm-app-host.ts](hosts/wasm-app-host.ts): 静的に合成するホストコンポーネント。Crystarium アプリの JavaScript を同梱します。
- [hosts/workspace-provider](hosts/workspace-provider): 静的合成で読み取り専用の `workspace` 機能を実装する Rust コンポーネント。
- [hosts/native](hosts/native): Wasmtime を使い、埋め込んだ Wasm コンポーネントを実行する Rust のネイティブホスト。`--component <path>` を渡すと外部のコンポーネントを実行する。
- [tools/build.mjs](tools/build.mjs): アプリ・プラグイン・3プロファイルのビルド。
- [tests/run.mjs](tests/run.mjs): 3プロファイルの実行テスト。

### ビルドの流れ

1. MoonBit のアプリを `--target js` でコンパイルし、`startCrystarium()` で呼び出せるモジュールに包む。
2. Rust は `cargo`、TypeScript は JCO（`--disable all`）、Python は componentize-py（`--stub-wasi`）で、各言語の Wasm コンポーネントを作る。
3. `hybrid` は3コンポーネントを JCO でトランスパイルし、Node.js ホストと依存パッケージをバンドルにまとめる。ホストは読み取り専用の `workspace` 機能を実装する。
4. `wasm-only` はワークスペース提供コンポーネントをビルドし、各プラグインに1つずつ合成してから、3プラグインをホストと WAC で静的合成する。
5. `native-embedded` は合成済みの単一 Wasm を `include_bytes!` し、Wasmtime と WASI を含むネイティブ実行ファイルにする。

### 確認していること

3プロファイルとも、次を検査します。

- Rust、TypeScript、Python の順に提供元が起動・停止し、利用側が3回起動する。
- 各プロバイダーがホストの `workspace` 機能を通じて `/workspace/note.txt` の同じ文字列を返す。
- 別のテストで、要求パスを記録し、マーカーまたはテスト用のエラーを返す偽の `workspace` 機能を各プラグインに渡す。3言語の委譲とエラー伝播を確認する。
- 各プロバイダーが `/workspace/../secret.txt`、`/workspace/outside-link.txt`、`/workspace/other.txt` の読み取りを拒否される（合計9件）。`other.txt` はワークスペース内にある実在のファイルで、許可リストにない。
- 起動・停止のイベントが `rust:start` から `python:stop` まで順に記録される。
- `hybrid` ホストはワークスペースを読み取り専用にし、書き込みが失敗することを検査する。ネイティブホストは `native-embedded` と `wasm-only` のテストで `FsPerms::ReadOnly` を使用する。
- プラグインの import がマニフェストとホスト側の許可リストの両方に一致する。ファイルシステム、ソケット、HTTP を import するプラグインは拒否する。

プラグインの import は、ビルド時に実際のコンポーネント WIT とマニフェストの `imports`、およびホスト側の許可リストと照合します。ファイルシステム、ソケット、HTTP を import するプラグインは拒否します。

同梱の TypeScript と Python のプラグインは `workspace` 機能だけを import し、Rust は標準の CLI と IO も import します。

`hybrid` ホストは `workspace` 機能を実装し、マニフェストに書かれた interface だけを各プラグインに渡します。ネイティブホストは `native-embedded` と `wasm-only` のテストで `FsPerms::ReadOnly` を使用します。`hybrid` ホストは OS のパーミッションでワークスペースを読み取り専用にしています。

マニフェストの `capabilities` は説明用のラベルです。ビルドとホストが強制するのは `imports`、ホスト側の許可リスト、preopen の権限です。

`wasm-only` と `native-embedded` の静的合成では、各プラグインに1つずつ制約付きのワークスペースヘルパーが入ります。ただし、残りの WASI import と preopen はホスト全体で共有されます。そのため、それらのプラグインごとの権限分離は行われません。

利用するホストの import と preopen の設定が境界になります。ワークスペースヘルパーは `/workspace/note.txt` 以外のパスを拒否します。

## 制約と未完了の範囲

- WIT のサービスインターフェースは `read-text` に固定したサンプルです。任意のサービス IDL から SDK を生成する仕組みや、型付きのクライアント生成はまだありません。
- TypeScript プラグインは Wasm コンポーネントで、Node.js のファイル API を使うネイティブプラグインではありません。Node.js 上で動くファイル API のプラグインは、以前の PoC で別に検証していました。
- TypeScript は `--disable all`、Python は `--stub-wasi` でビルドして WASI import を除いています。TypeScript は clocks・random・stdio を使わず、Python の乱数はビルド時に固定されます。このサンプルはこれらの機能に依存していません。
- `wasm-only` と `native-embedded` の静的プロファイルは、プラグインごとの権限分離を行いません。同じホスト権限を共有するため、未信頼のプラグインを混在させる用途には、プラグインごとに別のホストインスタンスを使う構成が必要です。
- `hybrid` ホストはプラグインの終了要求を拒否し、テストは最終行のレポートだけを読みます。外部ホストで動かす `wasm-only` では、標準出力と終了要求の扱いはホストが決めます。
- `hybrid` バンドルには Node.js 本体を含めません。Node.js 26 が必要です。`wasm-only` はホストに Wasmtime が必要で、単体の WASI コマンドではありません。
- 3プロファイルのビルドは、このサンプルアプリと3プラグインに固定されています。ビルド対象の選択、マニフェストからのアプリ生成、プロファイル検証の一般化は今後の課題です。
- CPU・メモリの上限、完全なサンドボックス評価、署名、レジストリからのインストールは含みません。
- CI と mise のタスクへの統合はまだ行っていません。今回の環境は macOS arm64 で、Linux での動作は未検証です。

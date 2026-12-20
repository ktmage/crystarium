# Rust・TypeScriptのWasmプラグイン

[English](README.md) | 日本語

別々にビルドした2言語のWasm Componentを読み込み、Crystariumの起動・停止へ接続するPoCです。各プラグインは、その言語で普段使うファイルAPIで同じUTF-8ファイルを読みます。Crystariumでサービスの提供元をRustからTypeScriptに切り替えると、利用側も起動し直します。

[ビルドスクリプト](build.mjs)とホストはNode.jsで動きます。CrystariumをMoonBitからJavaScriptへコンパイルし、各Componentを`jco transpile`でcore WasmモジュールとJSの接続コードへ変換します。WasmモジュールはNodeのWasmエンジンが実行します。TypeScriptのComponentにはStarlingMonkeyが入ります。今回確かめるのはNode.js上での言語間の接続で、Wasm専用ランタイムの性能測定は含みません。

## 実行する

Crystariumの[開発環境](../../README.ja.md#開発環境の準備)に加えて、[rustup](https://rustup.rs/)を用意します。このディレクトリの[Rust設定](rust-toolchain.toml)でコンパイラーとターゲットを固定しています。以下は、このディレクトリで実行します。

```sh
mise exec -- npm ci --ignore-scripts
rustup toolchain install 1.94.0 --profile minimal --target wasm32-wasip2
mise exec -- npm run build
mise exec -- npm test
```

テストは一時ディレクトリを作り、終了時に削除します。成功すると2言語の結果、利用側が2回起動したこと、TypeScriptへファイルの提供機能を渡さなければ読み取りを拒否することを表示します。期待結果と異なれば異常終了します。`dist/results.json`には結果と圧縮前のComponentサイズを記録します。サイズには言語の処理系も含まれ、実行速度を示す値ではありません。

## 何がどこで動くか

| 部分 | 実装と役割 |
| --- | --- |
| [Crystariumのサンプル](crystarium/main.mbt) | 読み取りサービスと利用側を登録し、提供元を変更してから終了する |
| [ホスト](host/run.mjs) | Componentを実体化し、外部関数と一時ファイルを提供して結果を検査する |
| [Rustプラグイン](rust/src/lib.rs) | `std::fs::read_to_string`からWASIのファイルAPIを呼ぶ |
| [TypeScriptプラグイン](typescript/plugin.ts) | `node:fs.readFileSync`からjcoのNode互換層を経由し、ホストの`jco:node/fs`を呼ぶ |

共通の[WIT仕様](wit/plugin.wit)には、`start`、`read-text`、`stop`と、起動・停止の記録をホストへ渡す関数を定義しています。各言語で処理を実装し、ビルドツールが接続コードを生成します。処理系が追加で要求する外部関数は言語ごとに異なります。ビルド後の`dist/{language}.wit`で、実際の要求と公開する関数を確認できます。

RustはWASIのpreopenを使い、`/workspace`を一時ディレクトリ内の作業領域として読み取ります。TypeScriptには`/workspace/note.txt`の読み取りだけを実装した提供機能を渡し、ほかのファイル操作はjcoの既定の拒否動作を維持します。この提供機能は検証用ファイルに限定した実装です。

## 確認する動作と制約

macOS arm64で固定したツールを使い、[記録した実行](results/reference.json)はすべて成功しました。再実行した結果は`dist/results.json`へ出力し、この記録は変更しません。

テストは実行ごとに次の動作を確かめます。

- 両方のプラグインが、日本語と改行を含む同じUTF-8の内容を返す。
- ホストに実在する許可範囲外のファイル、`..`を含むパス、外向きシンボリックリンクの読み取りが、WITの`result`で定義したエラーになる。
- CrystariumはRustを停止してからTypeScriptを起動し、終了時にTypeScriptも停止する。利用側は手動で登録し直さずに2回起動する。
- TypeScriptへファイルの提供機能を渡さなければ、許可対象のファイルでも読めない。

現在の接続は同期関数を呼びます。両方のComponentをCrystariumの起動前に実体化し、ホストの終了まで参照を保持します。Crystariumのプラグイン停止は`stop`を呼びますが、Wasmインスタンスの破棄までは行いません。HTTP、非同期I/O、既存パッケージの互換性、Wasmtime、プラグインごとのCPU・メモリ制限は今後の検証です。上記のアクセス検査だけで、サンドボックス全体の安全性を評価したことにはなりません。

固定したnpmツールには、jcoの依存を通じた`minimatch`の中程度の脆弱性通知があります（[GHSA-g3hv-75wg-m249](https://github.com/advisories/GHSA-g3hv-75wg-m249)）。今回の検証用コードはglob APIを呼びません。本番で外部の入力を扱う前に、ツールの更新または影響の評価が必要です。

## 検証を拡張する

プラグインの操作を増やす場合は、共通WITと両方のプラグインの実装を変更してビルドし直します。ホストから渡す権限や機能は`componentImports`と提供機能の実装へ、プラグインの寿命や依存関係はMoonBitのサンプルへ加えます。接続層は実験用で、Crystariumの安定したプラグインABIや公開SDKとして定めたものではありません。

実装には公式の[Rust Component作成手順](https://component-model.bytecodealliance.org/language-support/building-a-simple-component/rust.html)と[jcoのファイルAPI](https://bytecodealliance.github.io/jco/interop/nodejs-builtins/supported-modules/fs.html)を使っています。

<h1 align="center">
  <img src="site/assets/readme-banner.svg" width="100%" alt="Crystarium">
</h1>
<p align="center">
  <strong>WIT を境界にした Wasm Component のプラグイン基盤コア</strong><br>
  ホストを動かしたまま、Wasm Component のプラグインを登録・交換・停止できます。
</p>
<p align="center">
  <a href="https://github.com/ktmage/crystarium/actions/workflows/ci.yml"><img src="https://github.com/ktmage/crystarium/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="mise.toml"><img src="https://img.shields.io/badge/MoonBit-1.0.0--rc2-6956E8.svg" alt="検証環境: MoonBit 1.0.0-rc2"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="ライセンス: MIT"></a>
  <img src="https://img.shields.io/badge/Status-Experimental-orange.svg" alt="開発状況: 実験段階">
</p>
<p align="center">
  <a href="wit/world.wit">WIT 契約</a> ·
  <a href="docs/requirements.md">要件定義書</a> ·
  <a href="docs/design-decisions.md">設計判断</a> ·
  <a href="docs/internal-spec.md">内部仕様書</a> ·
  <a href="CONTRIBUTING.ja.md">開発に参加する</a>
</p>
<p align="center"><a href="README.md">English</a> | 日本語</p>

> [!WARNING]
> Crystarium は実験段階です。公開境界は WIT の契約とコアの Wasm Component です。API の安定性、セキュリティ上の安全性、継続的な保守は保証していません。

Crystarium は Wasm Component Model のプラグイン基盤コアです。コアは Wasm Component で、プラグインも Wasm Component です。両者の境界は言語固有の API ではなく WIT で定めます。

コアは、依存解決、提供元の選択、起動・停止の順序、イベントの配信順序と方式、取り消しの契機を決めます。ホストランタイムは、Component の読み込みと instantiate、import のリンク、OS 機能の提供とサンドボックス、コアが指定した呼び出しの実行を担当します。Crystarium は SDK、公式サンプル、プラグインの manifest、ビルドツールを提供しません。WIT ファイルとコアが公式の境界です。

以前の JavaScript・native ターゲット、SDK・ビルド・配布の試作、実験用のホスト、サンプルは削除しました。公開する境界は WIT で、MoonBit のパッケージは内部実装として残ります。

## 主な機能

- コアの操作は WIT の関数として公開します。実行時、スコープ、登録、ローダー、Operation、再試行、終了処理からの再開を扱います。
- プラグイン定義はホストが所有します。安定した同一性は最終的な Component のバイト列の SHA-256 で、メタデータには提供・要求するサービスとライフサイクルの有無が入ります。
- コアはサービスの依存関係を解決し、提供元が更新されたときは利用側を再起動します。
- テスト用の echo サービスでは、ホストがコアから選ばれた提供元と service context を取得し、provider の `create` を呼び、service resource を consumer に橋渡しします。ホストランタイムは、実行環境が service resource の直接渡しを支持する場合は直接渡し、そうでない場合は consumer 向けの service resource を実装して provider へ呼び出しを転送します。テスト用の契約では `client.get`、`optional-client.get`、service の操作を async にしています。ホストは今のところ、コアの service context の layers をホストの service context に写します。layers は `get` で渡した利用条件の後に、`scope.intercept` で付けたスコープの利用条件を外側から内側の順に並べます。任意依存だけを持つ consumer は provider なしで起動し、provider が現れるとコアが consumer を起動し直して `optional-client.get` が `Some` を返します。provider の `create` が失敗したときは、ホストがエラーを `client.get` に返し、service context を破棄します。テスト用ホストはこの破棄を確かめます。consumer は終了処理中も service を取得して呼び出せ、その間 provider は起動したままです。
- ホストは、コアが登録・更新・交換を適用する前にプラグインの検証を呼びます。停止や cleanup の失敗は `retry_stop` で失敗した段階から再開します。
- プラグインはライフサイクルの export を省略できます。テスト用ホストは開始だけを export するプラグインと、開始を export しないプラグインを動かし、省略された段階を完了したものとして扱います。
- コアはイベントの購読を記録し、優先度の小さい順、同じ優先度では登録順に並べます。テスト用の送信・受信プラグインは emit 方式の `test:tick-events` 契約を使います。ホストは型付き handler を呼び、購読 resource を drop すると次のイベントから届かなくなり、activation の停止時にはその activation の購読が解除されます。
- `loader` リソースは、安定した宣言 ID ごとのエントリーを適用します。変更された定義や設定を交換し、エントリーごとのスナップショットを返し、close で管理するエントリーを解除します。
- プラグイン向けコンテキストはコアが作り、ホストランタイムがプラグインの import へ橋渡しします。プラグインはコンテキストを通じて effect を登録し、子プラグインを登録し、future を受け取り、stream を消費または drop できます。ホストは cleanup の前に effect を dispose し、子プラグインを親 activation に紐付け、drop された stream を取り消します。
- コア、ホストランタイム、プラグインは、WIT から生成した resource、async、future、stream のバインディングを使います。テスト用の基本プラグインは effect、子プラグイン登録、future、stream、取り消しを確かめます。
- 参照ホストのクレートは `host/` にあり、プラグインの読み込みと、実行時・登録・更新・解除・close の操作を行う `ReferenceHost` API を公開します。設定は WASI のポリシー、資源の上限、fuel、epoch によるタイムアウト、許可するサービス契約とイベント契約を扱います。ホストは診断を記録し、drop で epoch のティッカーを止めます。テストのシナリオは `tests/host/` からこのクレートを使います。Crystal Harness の Wasmtime 版ホストは、この参照ホストのクレートを土台に Crystal Harness 側のリポジトリで実装します。
- コアは JavaScript と native のターゲットを持ちません。参照ホストとテスト用プラグインは Rust と Wasmtime で作り、テストのシナリオは `tests/` 配下に置きます。

## 移行状況

次の機能は実装済みで、コンポーネントテストで確認しています。実行時・スコープ・登録・ローダー・Operation のコア WIT 操作、非同期操作、ホスト所有の定義と登録がなくなった定義の利用終了をコアが通知すること、通知を受けたホストによる定義とコンポーネントインスタンスの解放と再利用時の再生成、登録ごとの Component インスタンス、設定検証、停止・cleanup 失敗からの再開、プラグイン向けコンテキストの橋渡しと effect・子プラグイン登録・future・stream・取り消し、ローダーによる宣言した構成の差分適用、ライフサイクルの任意 export、型付きの送信・受信プラグインを使った emit 方式のイベント購読・配信とイベント scope の分離、テスト用の echo サービスでの提供元選択、スコープの利用条件を含む service context と optional-client の取得、provider の create と型付き service 呼び出し、ホストによる service resource のブリッジ、provider の create 失敗時の service context 破棄、終了処理中の service 取得、v0.1.0 と v0.2.0 の echo 契約の橋渡し、ホストが対応するサービス契約とイベント契約の集合のコアによる取得、サービスの依存解決、提供元の更新に伴う利用側の再起動です。

## ドキュメント

- [WIT 契約](wit/)
- [要件定義書](docs/requirements.md)
- [設計判断](docs/design-decisions.md)
- [内部仕様書](docs/internal-spec.md)

公開ドキュメントは、WIT 境界の外部仕様書から生成します。

## 対応ターゲット

コアの対応ターゲットは Wasm だけです。JavaScript と native のターゲットは提供しません。

コンポーネントの検査には、MoonBit 1.0.0-rc2、参照ホストの Rust 1.100.1、テスト用プラグインの Rust 1.94.0 と `wasm32-wasip2`、wit-bindgen 0.64.1、wasm-tools 1.264.0、Wasmtime 52.0.1、ドキュメント検査の Node.js 26.13.0 を使います。

## 開発環境の準備

[mise.toml](mise.toml) は MoonBit、Node.js、actionlint を管理しています。コア、ホスト、プラグインのビルドには Rust と WIT ツールも必要です。

[mise](https://mise.jdx.dev/getting-started.html) と rustup を用意してから、次を実行します。

```sh
mise trust
mise install
mise exec -- moon update
rustup toolchain install 1.100.1
rustup toolchain install 1.94.0 --target wasm32-wasip2
cargo +1.100.1 install --locked --version 0.64.1 wit-bindgen-cli
cargo +1.100.1 install --locked --version 1.264.0 wasm-tools
```

参照ホストのクレートは [host/](host/) にあり、[host/rust-toolchain.toml](host/rust-toolchain.toml) で Rust のツールチェーンを選びます。テスト用のバイナリは [tests/host/](tests/host/) にあります。テスト用プラグインのクレートは Rust 1.94.0 と `wasm32-wasip2` ターゲットを選びます。

## コンポーネントテストの実行

リポジトリのルートから、コンポーネントテストを実行します。

```sh
sh tools/test_component.sh
```

このスクリプトは、MoonBit でコアの Wasm Component をビルドし、WIT のメタデータを埋め込み、基本プラグイン、echo サービスの provider と必須・任意の consumer、開始専用プラグイン、開始を export しないプラグイン、イベントの送信・受信プラグインのテスト用プラグインを Rust でビルドします。wasm-tools で Component を検証し、参照ホストの単体テストを実行し、Rust と Wasmtime のテストのシナリオを参照ホスト経由で動かします。ホストのテストは、登録、更新、解除、登録ごとの Component インスタンス、設定検証、停止・cleanup 失敗からの再開、サービスの依存解決、consumer の `client.get` によるコアの提供元選択、service context 付きの provider の create、型付きの echo 呼び出し、service resource と service context の破棄、提供元の更新に伴う利用側の再起動、provider なしで起動して provider の追加で再起動する任意依存の consumer、service context の層に入るスコープの利用条件、provider の create 失敗時の service context 破棄、終了処理中の service 取得、コアが定義の利用終了を通知すること、通知を受けたホストが定義とコンポーネントインスタンスを解放し再利用時に再生成すること、コアがホストの対応契約集合を取得すること、ローダーによる構成の適用と設定変更の交換、検証失敗の拒否、stop・cleanup・validate を export しない開始専用プラグインと、開始を export しないプラグインのライフサイクル、送信・受信プラグインによる型付きイベント配送、優先度順、登録順、購読 resource の drop、activation 停止時の購読解除、イベント scope の分離を確認します。

WIT から MoonBit のバインディングを作り直す場合は、先に次を実行します。

```sh
sh tools/generate_component.sh
```

## テストと静的検査

CI と同じ検査は次のコマンドで実行します。

```sh
mise run ci
```

このタスクは、保守しているパッケージの MoonBit の整形、参照ホスト、テスト用バイナリ、テスト用プラグインの Rust の整形、ワークフローの構文、ドキュメントツールのテストと生成結果、Component バインディングの再生成、MoonBit ワークスペースの Wasm 向け型検査、コンポーネントテストを確認します。

旧 MoonBit テストと、それに依存していた検証ツールは削除しました。`tests/` の WIT 境界のテストをテスト一式とします。

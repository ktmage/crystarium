<h1 align="center">
  <img src="site/assets/readme-banner.svg" width="100%" alt="Crystarium">
</h1>
<p align="center">
  <strong>MoonBit 向けのプラグイン基盤</strong><br>
  アプリケーションを動かしたまま、プラグインを追加・交換・停止できます。
</p>
<p align="center">
  <a href="https://github.com/ktmage/crystarium/actions/workflows/ci.yml"><img src="https://github.com/ktmage/crystarium/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="mise.toml"><img src="https://img.shields.io/badge/MoonBit-1.0.0--rc2-6956E8.svg" alt="検証環境: MoonBit 1.0.0-rc2"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="ライセンス: MIT"></a>
  <img src="https://img.shields.io/badge/Status-Experimental-orange.svg" alt="開発状況: 実験段階">
</p>
<p align="center">
  <a href="https://ktmage.github.io/crystarium/docs/getting-started.html"><strong>はじめる</strong></a> ·
  <a href="https://ktmage.github.io/crystarium/docs/">ドキュメント</a> ·
  <a href="https://ktmage.github.io/crystarium/docs/external-spec.html">API リファレンス</a> ·
  <a href="https://ktmage.github.io/crystarium/?lang=ja">公式サイト</a> ·
  <a href="CONTRIBUTING.ja.md">開発に参加する</a>
</p>
<p align="center"><a href="README.md">English</a> | 日本語</p>

> [!WARNING]
> Crystariumは実験段階のライブラリです。機能やドキュメントの整備が追いつかない場合があります。APIの安定性、セキュリティ上の安全性、継続的な保守は保証していません。

プラグインは、操作とその取り消し方をコンテキストに登録します。たとえば、別々のプラグインが`help`と`echo`を登録した場合、`help`を登録した方を止めても、`echo`はそのまま使えます。

プラグインがほかのプラグインへ公開する関数や値を、サービスとして扱います。Crystariumは必要なサービスが揃うまで起動を待ち、提供元の設定や実装が変わると、そのサービスを使うプラグインも起動し直します。

コマンドラインツールやデスクトップアプリケーションなどに組み込めます。CrystariumはCordisの[Context Paradigm](https://arxiv.org/pdf/2608.25512v1)に基づいていますが、CordisとのAPI互換性はありません。

## 主な機能

- 同じプラグインを複数登録し、それぞれ異なる設定と状態で使用できます。
- サービスを型付きのキーで識別し、関数や値をほかのプラグインから取得できます。
- `ctx.with_effect`で操作を入れ子にまとめ、`EffectHandle.dispose()`でその操作だけを取り消せます。タスク、資源、購読、子プラグインをまとめて回収できます。
- `scope.child()`で寿命をまとめ、`scope.isolate(key.realm())`でキーごとの参照先を分けます。同じ領域を渡せば、兄弟スコープでも提供元を共有できます。
- `scope.intercept`でサービスの利用条件を指定できます。サービス独自の操作も、`ServiceContext.effect`で呼び出し元の寿命に結び付けられます。
- イベントを送ると、受信する関数を順番に、または並行して呼び出せます。途中で呼び出しを打ち切る方式や、各関数が次の処理を呼ぶ方式も選べます。
- プラグインの停止時に、通信などの非同期処理へ中断を求めます。実際に処理が終わり、ファイルを閉じるなどの終了処理が完了するまで待ちます。
- 終了処理に失敗した場合は、失敗した箇所から再試行できます。既に完了した処理は繰り返さず、停止していた設定の更新や登録解除を続けます。
- 宣言した構成をローダーへ渡すと、安定したIDを使って差分を適用します。変更のない実行は維持し、適用に失敗した場合は前の構成の復元を試みます。
- プラグインの状態、参照しているサービス、エラー、設定変更などの結果を取得できます。

コードの読み込みは、ホストが`Resolver`へ実装します。`Loader.reload`は全定義の準備後に交換し、読み込み失敗では現在の構成を維持します。ファイル監視や任意のJS／Wasmバイナリーの読み込みは同梱していません。

取り消しが元の変更を回収することと、独立した操作の順序を交換できることは、サービス作者の契約です。Crystariumはその取り消しの保持と実行を管理します。外部へ送信済みのデータや、管理外の共有状態を自動で巻き戻すものではありません。順序に意味があるイベントでは、優先度とインスタンスの登録順を再起動後も維持します。

## ドキュメント

[ドキュメントサイト](https://ktmage.github.io/crystarium/docs/)では、[外部仕様書](docs/external-spec.md)を節ごとに読めます。各ページから同じ内容の英語版に切り替えられます。

- [時計プラグインを動かす](https://ktmage.github.io/crystarium/docs/getting-started.html)
- [API リファレンス](https://ktmage.github.io/crystarium/docs/external-spec.html)
- [起動と停止の規則](https://ktmage.github.io/crystarium/docs/lifecycle.html)
- [エラーと回復](https://ktmage.github.io/crystarium/docs/errors.html)

ページの更新方法は[ドキュメントの生成手順](docs/README.md)を参照してください。

## 対応環境

CIの検証環境は **MoonBit 1.0.0-rc2**（`moonc`のビルド`ca74ebe6d`）です。JavaScript（`js`）はNode.js 26.13.0、WebAssembly（`wasm`）はMoonBit付属の`moonrun`でテストします。MoonBitの[最低対応バージョン](https://ktmage.github.io/crystarium/docs/compatibility.html)は未定です。

## 開発環境の準備

[mise.toml](mise.toml)でMoonBit、Node.js、actionlint、turtles、Z3のバージョンとインストール方法を定めています。この設定とCIは、Apple Siliconを搭載したmacOSを対象にしています。

[mise](https://mise.jdx.dev/getting-started.html)をインストールし、リポジトリを取得します。`mise trust`を実行する前に、`mise.toml`の内容を確認してください。

```sh
git clone https://github.com/ktmage/crystarium.git
cd crystarium
mise trust
mise install
mise exec -- moon update
```

## サンプルの実行

[時計サービスのサンプル](examples/clock/main.mbt)では、時刻を提供するプラグインと、その時刻を端末に出力するプラグインを登録します。

```sh
mise exec -- moon run examples/clock --target js
mise exec -- moon run examples/clock --target wasm
```

どちらのコマンドも、次の結果を出力します。

```text
12:00
13:00
```

出力するプラグインを先に登録しても、時計サービスが登録されるまで起動を待ちます。時計を登録すると`12:00`を出力し、設定を変更すると起動し直して`13:00`を出力します。最後に、登録したプラグインをすべて終了します。

必要なパッケージの指定は、サンプルの[moon.pkg](examples/clock/moon.pkg)を参照してください。`Runtime`、`Plugin`、`ServiceKey`は、モジュール直下の公開APIパッケージ`ktmage/crystarium`から読み込みます。`adapters/async_driver`は、`Driver`契約をMoonBitのタスクグループで実装し、Crystariumが要求した非同期処理の開始と中断を行います。

[リビジョン更新のサンプル](examples/reload/main.mbt)では、同じ構成の再適用で再起動せず、リビジョンを変えたときだけサービスと利用側を更新します。用意済みの定義からリビジョンを選ぶResolverで、JSとWasm共通の更新経路を示します。

```sh
mise exec -- moon run examples/reload --target js
mise exec -- moon run examples/reload --target wasm
```

出力はどちらも`v1`、`v2`の2行です。[コマンドレジストリ](extensions/commands/commands.mbt)は、本体を変更せず、サービス経由で登録した操作を利用側の停止時に取り消す拡張例です。

`child()`は参照先を分けません。以前の親へのフォールバックが必要なコードは`shadow()`へ、厳密に分離するコードは`isolate()`へ移行します。イベントの通知先を分ける場合は`isolate_events()`を使います。

## 他言語のWasmプラグイン

[実験用のPoC](poc/wasm-plugins/README.ja.md)では、RustとTypeScriptで別々にビルドしたComponentをCrystariumへ接続します。Node.jsのホスト上で、普段のファイルAPIによる読み取り、アクセスの拒否、サービス提供元の変更、終了処理を確かめます。準備とテストは、以下のコアの検査とは別に実行します。

[SDK・ビルド・配布の試作](sdk/README.ja.md)では、Rust・TypeScript・Pythonの3言語と、`hybrid`・`wasm-only`・`native-embedded`の3プロファイルを実装しています。ビルドとテストは、以下のコアの検査とは別に実行します。

## テストと静的検査

Crystariumリポジトリのルートディレクトリから、次のコマンドを実行してください。CIでも同じコマンドを使います。

```sh
mise run ci js
mise run ci wasm
```

[miseの`ci`タスク](mise.toml)は、整形とワークフローの構文を検査し、検証ツール自体をテストします。パッケージ間の依存方向を検査し、型宣言とドキュメントが最新であることを確かめてから、指定した実行環境でテストとサンプルを実行します。

テストの種類と、そこで確かめる内容は次のとおりです。

| テスト | 確かめる内容 |
| --- | --- |
| 各パッケージのテスト | 個々の機能が期待する結果を返すこと |
| [公開APIを組み合わせるテスト](tests/integration/) | 登録、設定の変更、停止などを続けて行ったときの動作 |
| [操作順序を生成するテスト](tests/sequences/) | 終了処理を待つ間に更新や解除が重なっても、処理の終了を待ち、関係のないプラグインを止めないこと |
| [型の誤用を検出するテスト](tests/compile_fail/) | 誤った型や公開されていないフィールドを使うコードを、コンパイラーが拒否すること |
| [ミューテーションテスト](tools/mutations.mbt) | 識別子の上限判定とローダーの差分判定にturtlesが加えた変更を、テストが検出すること |
| [本体の関数の形式証明](tools/proofs.mbt) | 次の識別子を計算する関数と、状態から次の操作を選ぶ関数が、すべての入力で事後条件を満たすこと |
| [Context Paradigmの形式証明](tests/context_paradigm/) | 各操作を直前の状態に戻せるなら、逆順に取り消すと最初の状態に戻ること。独立した操作なら、どれから取り消してもよいこと |

`mise run prove`で形式証明だけを実行できます。CIではJSジョブで一度だけ実行します。操作の取り消しは[履歴のモデル](docs/internal-spec.md#形式証明)で証明し、`help`を解除した後も`echo`を実行できることは[実際のコマンド登録](extensions/commands/composition_test.mbt)でテストします。

テストは、予定した件数と完了した件数を照合します。型の誤用を検出するテストでは、正しく使ったコードを先にコンパイルします。その上で、誤ったコードが想定した箇所と理由で拒否されることを確認します。

[GitHub Actions](.github/workflows/ci.yml)では、コードをpushしたときや、プルリクエストを作成・更新したときに検査します。JavaScriptとWebAssemblyを別々のジョブで実行し、それぞれの結果を確認できます。手動実行にも対応しています。

## ソースコードの構成

| ディレクトリ | 役割 |
| --- | --- |
| [loader](loader/) | 宣言した構成を差分適用し、リビジョン更新と失敗時の復元を進める |
| [extensions/commands](extensions/commands/) | 可逆なコマンド登録をサービスとして提供する |
| [docs](docs/) | 外部仕様書とページ構成、サイトには展開しない開発資料を管理する |
| [tools](tools/) | 本体とは別のMoonBitモジュールで検査・計測を行い、Node.jsでドキュメントを生成する |
| [crystarium（モジュール直下）](./) | プラグイン作者とホスト向けの公開API。`Runtime`、`Plugin`、`Context`、`Scope`、`Handle`とサービス・イベントの契約を提供する |
| [internal/engine](internal/engine/) | ランタイムの状態、変更のスケジューリング、起動・停止、復旧を担当する |
| [core/dependency](core/dependency/) | サービスの提供元を探し、依存関係から停止する順序を決める |
| [core/service](core/service/) | サービスの値を保持し、型に合った参照を返す |
| [core/lifecycle](core/lifecycle/) | 非同期処理へ中断を求め、完了を待って終了処理を実行する |
| [core/event](core/event/) | イベントを受信する関数を登録し、指定した方式で呼び出す |
| [core/identity](core/identity/) | プラグインや操作などを区別する識別子を発行する |
| [adapters/async_driver](adapters/async_driver/) | MoonBitのタスクグループを使って非同期処理を実行する |

各パッケージの`pkg.generated.mbti`に、公開する型と関数の一覧があります。

通信やファイル操作、設定の保存は、Crystariumを組み込むアプリケーションが実装します。Crystarium自体が設定や診断情報を外部へ送信することはありません。

## 開発に参加する

[Issue](https://github.com/ktmage/crystarium/issues/new/choose)とプルリクエストは日本語・英語のどちらでも歓迎します。不具合の再現手順の書き方、テストの絞り込み、ドキュメントの更新方法は[参加ガイド](CONTRIBUTING.ja.md)を参照してください。脆弱性については、公開せずに[セキュリティ上の問題の報告方法](SECURITY.md#日本語)に従ってください。

## ライセンス

[MIT License](LICENSE)。著作権者はktmageです。

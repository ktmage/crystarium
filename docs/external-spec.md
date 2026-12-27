# 外部仕様書_Crystarium

## Crystarium を使う

Crystarium は、Wasm Component で作ったプラグインを組み合わせてアプリケーションの機能を構成するためのプラグイン基盤である。プラグインは、ほかのプラグインから使えるサービスと、イベントの受信を WIT の契約として定義する。コアは Wasm Component として、登録、起動、停止、交換、構成の差分適用を管理する。

最初に [WIT の例を動かす](#wit-の例を動かす)で参照ホストとプラグインを動かす。WIT の契約から調べる場合は [API リファレンス](#api-リファレンス)を開く。実装済みの範囲と対応環境は [移行状況と未決事項](#移行状況と未決事項)にある。

### 目的から探す

| やりたいこと | 読むところ |
| --- | --- |
| WIT の例を動かす | [WIT の例を動かす](#wit-の例を動かす) · [登録から終了までの流れ](#登録から終了までの流れ) |
| コアとホストの契約を調べる | [API リファレンス](#api-リファレンス) · [コアの操作](#コアの操作) · [ホストランタイム](#ホストランタイム) |
| プラグインを書く | [プラグイン](#プラグイン) · [サービスと依存関係](#サービスと依存関係) · [イベント](#イベント) |
| 構成をまとめて更新する | [ローダーと構成の更新](#ローダーと構成の更新) |
| 起動や停止の失敗から回復する | [起動と停止の規則](#起動と停止の規則) · [エラーと回復](#エラーと回復) |
| 対応環境と実装範囲を確認する | [実行環境と互換性](#実行環境と互換性) · [移行状況と未決事項](#移行状況と未決事項) |

### 対象と範囲

対象は `ktmage/crystarium` 0.1.0 の開発版である。アプリケーションのホストがプラグインと設定を選び、プラグインがサービス、イベント処理、資源の解放方法を定義する。Crystarium は登録した処理を管理する。通信の中断方法、コードの取得、状態の保存や画面表示はホスト側で用意する。

公式の境界は WIT とする。Crystarium はコアと WIT を提供し、言語別の SDK、公式サンプル、独自のビルドツール、プラグインの manifest を提供しない。プラグインは、wit-bindgen、wasm-tools、JCO、componentize-py など、各言語の既存のツールチェーンで作る。

### 配布しないもの

- 静的合成の wasm-only、hybrid、native-embedded の配布プロファイル
- プラグインの manifest と独自のビルドツール
- 公式のサンプルと SDK

ホストが複数の Wasm Component を読み込んで実行中の交換を行う形だけを対象にする。参照ホストは `host/`、テスト用のシナリオとプラグインは `tests/` に置く。製品のサンプルや SDK ではない。

## WIT の例を動かす

`host` の参照ホストと `tests/plugins` のテスト用プラグインを使って、WIT の境界を実際に動かす。参照ホストは Rust と Wasmtime、プラグインは Rust で作り、コアは MoonBit から Wasm Component に生成する。テストのシナリオは `tests/host` に置く。Crystal Harness の Wasmtime 版ホストは、この参照ホストのクレートを土台に、Crystal Harness 側のリポジトリで実装する。

### 実行環境

| 項目 | 内容 |
| --- | --- |
| コアのビルド | MoonBit 1.0.0-rc2 |
| 参照ホスト | Rust 1.100.1 |
| テスト用プラグイン | Rust 1.94.0、`wasm32-wasip2` |
| WIT バインディング | wit-bindgen 0.64.1 |
| Component の検証 | wasm-tools 1.264.0 |
| 実行 | Wasmtime 52.0.1 |

### 参照ホストを動かす

リポジトリのルートで、コア、テスト用プラグイン、参照ホストをビルドして実行する。

```sh
sh tools/test_component.sh
```

このコマンドは WIT の生成物を Component に埋め込み、ホストとプラグインのテストを実行する。WIT の契約を変えたときは、先に `sh tools/generate_component.sh` でバインディングを作り直す。

### 最小のプラグイン

開始だけを実装するプラグインは、次の world を持つ。

```wit
package crystarium:test-minimal@0.1.0;

world plugin-minimal {
  import crystarium:plugin/context@0.1.0;
  export crystarium:plugin/start@0.1.0;
}
```

プラグインはコアとホストランタイムの WIT を直接 import しない。プラグインが使うのは、プラグイン向けのコンテキスト、サービス契約、イベント契約である。

### 登録と更新のコード

参照ホストは、Component のバイト列からプラグイン定義を作り、コアの `scope.install`、`registration.update`、`registration.replace` を呼ぶ。登録や交換の前に、プラグインが `validate` を export していれば設定を検証する。変更の結果は `operation` の `wait` で待ち、`snapshot` で状態を読む。手順は[登録から終了までの流れ](#登録から終了までの流れ)に、サービス取得は[サービスと依存関係](#サービスと依存関係)に示す。

## 用語

この仕様で使う主な言葉を示す。

| 用語 | 意味 |
| --- | --- |
| コア | Wasm Component として動く Crystarium の本体。登録、起動、停止、依存解決、イベントの配信順序を決める |
| ホストランタイム | Component の読み込み、instantiate、import のリンク、OS 機能の提供、コアの指示の実行を担当する |
| プラグイン | サービスやイベントの処理を提供する Wasm Component。manifest を持たない |
| プラグイン定義 | ホストが Component の WIT から作るリソース。同一性は Component のバイト列の SHA-256 |
| 登録 | スコープに定義と設定を結び付けたもの。ホストが ID で参照し、コアが状態を持つ |
| アクティベーション | 登録を一回起動した実行単位。ホストが作り、終了処理の後に解放する |
| インスタンス | 登録ごとにホストが作るプラグインの Component インスタンス |
| Operation | 登録、起動、停止、閉鎖などの結果を待つためのコアのリソース |
| service resource | サービスの操作を持つ WIT のリソース。provider プラグインがサービス取得ごとに作る |
| service context | サービス取得ごとの利用条件の層を持つ WIT のリソース。provider が service resource に保持する |
| イベント契約 | 送る側の emitter、受け取る側の handler、購読の subscribe を定める WIT のパッケージ |
| サービス ID | WIT のパッケージ名と `service` interface 名。イベント ID はパッケージ名と emitter interface 名 |
| ローダー | 宣言した登録の一覧を比較し、コアの操作で差分を適用するコアのリソース |

## 登録から終了までの流れ

アプリケーションのホストが、プラグインを読み込んでから終了するまでの流れを示す。

1. ホストはプラグインの Wasm Component を読み込み、バイト列の SHA-256 を計算する。WIT の import と export からサービス、要求、ライフサイクル、イベントの import と export を読む。
2. ホストは対応するサービス契約とイベント契約の版を確かめ、対応しない契約を持つ Component を拒否する。対応する場合はプラグイン定義のリソースを作る。
3. コアは設定を検証し、定義と設定をスコープへ登録する。登録ごとに、ホストはプラグインの Component インスタンスを作る。
4. コアは依存関係を解決し、必要な provider を起動する。provider が利用可能になると consumer を起動する。
5. ホストはプラグインの `start` を呼ぶ。プラグインはプラグイン向けのコンテキスト、サービス、イベントの購読を使う。
6. 設定の変更、定義の交換、停止の要求は登録に対する変更になる。コアは検証の後に適用し、必要なら consumer を起動し直す。
7. 停止では、ホストはプラグインの `stop` を呼び、成功したら `cleanup` を呼ぶ。両方が成功した後に、アクティベーションとコンテキストを解放する。

変更の途中で失敗したときは、[起動と停止の規則](#起動と停止の規則)と[エラーと回復](#エラーと回復)に従う。宣言した構成をまとめて適用するときは、[ローダーと構成の更新](#ローダーと構成の更新)を使う。

## API リファレンス

Crystarium の公式な API は WIT の契約である。各パッケージの役割は次のとおり。

| パッケージ | 役割 |
| --- | --- |
| `crystarium:core` | コアが公開する操作と、実行時、スコープ、登録、Operation、ローダーのリソース |
| `crystarium:runtime` | ホストランタイムがコアに提供するプラグイン定義、アクティベーション、検証、イベント配送のコマンド |
| `crystarium:plugin` | プラグインが実装するライフサイクル、プラグイン向けコンテキスト、共通のエラーと設定 |
| `crystarium:<service>` | 各サービスの契約。service resource、provider、client、optional-client |
| `crystarium:<name>-events` | 各イベントの契約。emitter、handler、subscribe |

`crystarium:` 名前空間は Crystarium の契約に予約する。第三者のサービス契約とイベント契約は独自の名前空間を使う。

### 版の互換性

各パッケージは版を持つ。ホストはプラグインを起動する前に、要求された版と提供された版を照合する。同じメジャー版を互換とし、0.x の間は同じマイナー版を互換とする。ホストは対応する契約と版の集合を持ち、その集合の中でも型付きコードを持たない契約は受け付けない。

### 契約の詳細

コアの操作は[コアの操作](#コアの操作)に、ホストのコマンドは[ホストランタイム](#ホストランタイム)に、プラグインの実装は[プラグイン](#プラグイン)に示す。サービスとイベントの契約は[サービスと依存関係](#サービスと依存関係)と[イベント](#イベント)に示す。

## Wasm Component と WIT

Crystarium のコアは Wasm Component であり、コアとホストランタイム、プラグインの境界を WIT で定める。コアの公開操作は `crystarium:core/operations` に置く。

### プラグインの形

プラグインは、提供するサービスの service resource と provider interface、受け取るイベントの handler interface を実装し、必要なサービスの client interface と、イベントの emitter interface と subscribe interface を import する Wasm Component である。プラグインは、コアとホストランタイムの WIT を直接 import しない。サービスがどのプラグインやホストから提供されるか、起動と停止の順序、依存関係の解決方法を知らない。

同じプラグインを別の設定で複数登録するときは、登録ごとに新しい Wasm Component のインスタンスを作る。

### WIT パッケージ

WIT は `crystarium:` 名前空間を使い、コア、ホストランタイム、プラグイン、各サービス、各イベントのパッケージに分ける。Crystarium 自身のサービス契約は `crystarium:<service>`、イベント契約は `crystarium:<name>-events` に置く。

各サービスのパッケージには、`service` interface の service resource、`provider` interface、必須依存用の `client` interface、任意依存用の `optional-client` interface を置く。イベント契約のパッケージには、イベントごとに emitter interface、handler interface、subscribe interface を置く。サービス ID はパッケージ名と `service` interface 名、イベント ID はパッケージ名と emitter interface 名で表す。

### 信頼境界と資源

プラグインの Wasm Component は信頼しないコード、コアとホストランタイムは信頼するコードとする。プラグインの WIT import は権限の要求であり、対象には OS 機能、サービス契約、イベント契約の import を含む。ホストランタイムは、登録ごとの Component インスタンスを生成するときに、宣言された import のうち許可したものだけを渡す。サービス契約とイベント契約の利用許可は、プラグイン定義の作成時ではなく、登録ごとのインスタンス生成時に判定する。プラグイン定義を作るときには、ホストが対応しないサービス契約とイベント契約を拒否する。

コアは、ホストが許可した契約の範囲でサービスの依存解決と提供元選択を行う。許可の判断と記録、成果物の来歴の確認はホスト製品の責任とし、Crystarium は manifest、署名、検証形式を定めない。ホストランタイムは future と stream を含む資源上限と背圧を強制する。具体的な上限値と方式は製品ごとに決める。

### 資源の所有

プラグイン定義はホストランタイムが作り、所有する。コアは登録・更新の呼び出しでプラグイン定義の借用ハンドルを受け取って読み、ハンドルを保持しない。コアは定義を使う登録がなくなったことを `crystarium:runtime/host` の `definition-unused` でホストに伝え、ホストが最後の利用後に定義を解放する。アクティベーションはホストが作り、コアは ID で開始・停止・解放を指示する。アクティベーションは一回の実行ごとにホストが作り、終了処理の完了後に解放する。

登録、Operation、プラグイン向けコンテキスト、service context はコアが作る WIT のリソースである。service resource は provider が consumer の service 取得ごとに作る。実装した側の破棄処理と、受け取った側の解放の責任を一致させる。

## コアの操作

コアは Wasm Component として、実行時の作成、プラグインの登録・更新・解除、構成の差分適用、状態の参照、閉鎖、起動の再試行、終了処理の再開を WIT で公開する。Operation を作る操作は async 関数で、ホストが await してハンドルと Operation を受け取る。Operation の `wait` は async 関数である。

### リソースと関数

| 名前 | 役割 |
| --- | --- |
| `runtime` | 実行時を作る。`root` でルートスコープを返し、`close` で閉じる |
| `scope` | `install` で登録し、`child` で子スコープを作り、`intercept` で利用条件を付けたスコープを作り、`isolate-events` でイベント scope を分け、`close` で閉じる |
| `registration` | `id`、`update`、`replace`、`remove`、`retry`、`retry-stop`、`snapshot` を持つ |
| `operation` | `id`、`wait`、`outcome` を持ち、結果と状態を返す |
| `loader` | `reconcile`、`snapshots`、`close` を持つ。`create-loader` でスコープに結び付ける |
| `acquire-service` | consumer の activation と service ID、利用条件を受け取り、provider の activation と service context を返す |
| `acquire-optional-service` | consumer の activation と service ID、利用条件を受け取り、provider がなければ none、あれば provider の activation と service context を返す |
| `event-subscribe` | activation、イベント ID、優先度を渡して購読 ID を得る |
| `event-dispatch` | イベント ID と token を渡して、登録された handler に配送する |
| `event-dispatch-decision` | bail 方式または serial 方式のイベントを優先度順に配送し、最初の stop の値を返す |
| `event-dispatch-parallel` | parallel 方式のイベントを各購読へ並行に配送し、結果の一覧を返す |
| `event-dispatch-waterfall` | waterfall 方式のイベントを開始し、handler の継続呼び出しに応じて配送を続け、終端値を返す |
| `event-waterfall-continue` | waterfall の継続 resource から渡された値で配送を再開する |
| `event-unsubscribe` | 購読 ID を解除する |

ホストは `crystarium:core/host` の `context-for` を呼び、起動トークンからプラグイン向けのコンテキストを得る。コアは `crystarium:core/host` の `context-for` と、プラグイン向けの `crystarium:plugin/context`、`crystarium:plugin/types` を export する。

### Operation と Snapshot

Operation の結果は、成功した snapshot の一覧、失敗した段階と失敗の一覧、取り消しの原因を返す。登録の状態は待機、起動中、実行中、停止中、失敗、解除のいずれかである。snapshot は実行時、スコープ、登録、activation、Operation、状態、失敗、終了待ちの登録とタスクの数を返す。

snapshot と失敗の activation は、ホストが発行した activation ID を返す。コアは内部の activation ID とホスト発行 ID を開始時に対応付け、ホストがまだ発行していない内部 activation は返さない。

## ホストランタイム

ホストランタイムは Wasm Component の読み込み、instantiate、import のリンク、OS 機能の提供、サンドボックス、コアが指定した呼び出しの実行を担当する。依存解決、提供元の選択、起動と停止の順序、イベントの配信、取り消しの契機は決めない。

### プラグイン定義

ホストは Component の WIT の import と export から、サービス、要求、ライフサイクル、イベントの import と export を読む。定義の同一性は、読み込んだ最終的な Wasm Component のバイト列の SHA-256 とする。登録 ID、設定、有効・無効、ファイルパス、インスタンス ID は含めない。同じバイト列なら同じ定義、コードが変われば別の定義になる。

ホストは定義のリソースを作り、所有する。コアは登録・更新の呼び出しで借用ハンドルを受け取って読み、保持しない。コアは定義を使う登録がなくなったことを `definition-unused` で伝える。ホストは、その通知を受けた後に、最後の利用が終わった定義を解放する。

### アクティベーションと終了処理

ホストは登録ごとに Component インスタンスを作り、起動のたびにアクティベーションを作る。コアはホストの `start-activation`、`validate-config`、`stop-activation`、`cleanup-activation` を呼ぶ。ホストはプラグインの `start`、`stop`、`cleanup`、`validate` の export を呼ぶ。export がない段階は、その段階を完了したものとして扱う。

停止では、ホストは `stop` を呼び、成功したら `cleanup` を呼ぶ。`stop` が失敗したときは `cleanup` を呼ばない。成功済みの段階を呼び直さず、失敗した段階から再開する。アクティベーションとプラグイン向けコンテキストは、両方が成功した後に解放する。

### サービスとイベントのホスト実装

ホストはプラグインのコンテキスト import をコアの export にリンクし、サービス契約の client interface を実装する。consumer が service を取得するたびに、ホストはコアから provider の activation と service context を受け取り、コアが選んだ provider の `create` を呼び、service resource を consumer に返す。

ホストはイベント契約の emitter interface と subscribe interface を実装し、コアの指示で handler interface を型付きで呼ぶ。購読 resource はホストが実装し、プラグインが drop すると、その購読を解除する。ホストは、コアが登録と解除を判断できるように購読をコアへ伝える。

### 許可と資源

ホストは、登録ごとの Component インスタンスを生成するときに、宣言された import のうち許可したものだけを渡す。許可しない import は満たさない。ホストが対応しないサービス契約とイベント契約を持つプラグインは起動しない。許可の記録、成果物の来歴、資源の上限と背圧はホスト製品の責任とする。

## プラグイン

プラグインは Wasm Component であり、WIT の import と export だけでサービス、イベント、ライフサイクルを表す。プラグインは manifest を持たず、コアやホストランタイムのパッケージを直接 import しない。

### ライフサイクル

ライフサイクルの export はすべて任意である。

- `start: async func(context: context, config: config) -> result<_, error>`
- `stop: async func() -> result<_, error>`
- `cleanup: async func(context: context) -> result<_, error>`
- `validate: async func(config: config) -> result<_, error>`

`start` と `cleanup` はプラグイン向けのコンテキストを受け取る。`start` は設定も受け取る。`validate` は設定を検証し、コアが登録・更新・交換を適用する前に呼ぶ。`stop` と `cleanup` は逆順ではなく、停止してから終了処理の順に呼ぶ。プラグインは終了処理でサービスやイベントの購読を解放する。終了処理中も client interface で service を取得して呼び出せる。

### プラグイン向けコンテキスト

プラグインは `crystarium:plugin/context` の context resource を import する。起動と終了処理の呼び出しで context を受け取る。context は `activation-id` に加えて、次の操作を持つ。

- `effect`: 現在の activation に effect を作らせる。ホストはプラグインが export する `crystarium:plugin/effect` の `create` を呼び、返された effect を保持する。ホストは activation の cleanup で、プラグインの cleanup を呼ぶ前に effect の `dispose` を新しい順に呼ぶ。テスト用の基本プラグインは effect を export し、cleanup で dispose 済みかを検証する。
- `install`: ホストが許可した名前に対応する子プラグインを、現在の activation の所有する scope に登録する。子プラグインは親 activation の停止と cleanup に従う。ホストは名前をプラグイン定義に対応付け、コアの `install-child` で登録する。参照ホストは基本プラグインの child 設定で子プラグインを登録する。
- `activation-future`: activation ID で解決する future を返す。
- `activation-stream`: activation ID を一度だけ流して終わる stream を返す。プラグインは future や stream を WIT の値として受け取り、await や next で消費する。stream を途中で drop すると取り消される。テスト用の基本プラグインは future の値、stream の値と終端、stream の drop を確かめる。

終了処理中は client interface で service を取得できる。

### サービスとイベントの実装

provider のプラグインは、`crystarium:<service>/provider` の `create` と、`crystarium:<service>/service` の service resource を export する。consumer のプラグインは、`client` または `optional-client` の interface を import して service resource を受け取る。

受け取る側のプラグインは、イベント契約の `<event>-handler` interface を export し、`<event>-subscribe` interface を呼んで購読 resource を受け取る。送る側のプラグインは、`<event>` emitter interface を import する。

## サービスと依存関係

サービスの契約には、次の役割を置く。

- service resource: `service` interface に置く service resource。サービスの操作を持つ。provider が consumer の取得ごとに作る。
- consumer は service resource を受け取り、呼び出しは provider に届く。ホストが consumer 向けの service resource を実装する場合は、provider の service resource へ転送する。
- provider interface: provider のプラグインが export する。`create` は service 取得ごとの service resource を作る。ホストがコアの指示で呼ぶ。
- client interface: ホストが実装し、consumer のプラグインが import する。`get` で service resource を受け取る。`get` の引数で利用条件を渡す。
- optional-client interface: 任意依存用の client。`get` は `option<service>` を返す。

### サービス ID と選択

サービス ID は WIT のパッケージ名と `service` interface 名で表す。コアは consumer の定義が要求するサービスを、スコープと提供元の関係から解決する。必須の依存は provider が起動するまで consumer の起動を待つ。provider が更新されたときは、依存する consumer を止め、新しい provider を起動してから consumer を起動し直す。

### service context

コアは consumer の service 取得ごとに service context を作る。service context は、consumer が `get` で渡した利用条件とスコープの利用条件を、順序付きの層として持つ。provider は service resource に service context を保持し、呼び出し時にサービス契約の合成規則で層を合成する。利用条件はプラグイン定義のリソースには入れない。

### 参照ホストの取得と転送

テスト用の echo 契約では、ホストがコアの非同期操作と provider の呼び出しを待てるように、`client.get`、`optional-client.get`、service の操作を async にする。ホストは必須の `client.get` ではコアの `acquire-service` を、任意の `optional-client.get` では `acquire-optional-service` を呼ぶ。必須で provider が起動していなければ取得はエラーになり、任意で provider が起動していなければ `none` を受けて service resource を作らない。取得できたときは、ホストがコアの service context から layers を読んでホストの service context に写し、選ばれた provider の `create` を呼び、provider の service resource を包んで consumer に返す。service context の layers は、consumer が `get` で渡した利用条件の後に、`scope.intercept` で付けたスコープの利用条件を外側から内側の順に並べる。provider の `create` が失敗したときは、ホストはそのエラーを `client.get` に返し、service resource を作らずに service context を破棄する。consumer の起動は失敗する。テスト用の echo provider は設定で `create` を失敗させ、この破棄を確かめる。consumer の終了処理中も service を取得して呼び出せる。ホストは consumer の終了処理が終わるまで provider を止めない。参照ホストは provider を起動したまま consumer を削除し、cleanup で service を取得して echo を呼び出す。

参照ホストは Wasmtime を使う。Wasmtime 52 のホストリンカは、ある Component の service resource の export を別の Component の import に直接結ぶ API を持たず、`ResourceAny` を service resource として直接対応付けることもできない。そのため参照ホストは provider の service resource をホスト所有の service resource で包み、consumer の呼び出しを転送する。ホストランタイムの要件では、実行環境が直接渡しを支持する場合は直接渡し、そうでない場合はホストが service resource を実装して転送する。どちらの場合も consumer の service 呼び出しはコアを通らない。consumer が service resource を drop すると、ホストは provider の service resource を解放待ちに積み、次の activation 操作または service 取得で解放する。provider の service resource の破棄で service context も解放する。

参照ホストは、`test:echo@0.1.0` と `test:echo@0.2.0` の二つの版に対応する。v0.2.0 の service は `echo(message, suffix)` を持ち、v0.2.0 の consumer は v0.2.0 の client interface を使う。ホストは v0.1.0 の provider を選び、その service resource を v0.2.0 の service resource として包み、`echo(message, suffix)` を v0.1.0 の `echo(message + ":" + suffix)` に橋渡しする。ホストは対応する版の集合を `supported-services` でコアへ示す。

## イベント

イベントの契約には、次の役割を置く。

- emitter interface: イベント `<event>` の interface。送る側のプラグインが import し、ホストが実装する。`emit` を持つ。
- handler interface: `<event>-handler` interface。受け取る側のプラグインが export し、`handle` を持つ。
- subscribe interface: `<event>-subscribe` interface。ホストが実装し、`subscription` resource と `subscribe` を持つ。

イベント契約のパッケージは `crystarium:<name>-events` で、複数のイベントを置ける。イベント ID はパッケージ名と emitter interface 名で表す。

### テスト用の emit 契約

テスト用の `test:tick-events` では、emitter、handler、subscribe を次のように定める。

```wit
package test:tick-events@0.1.0;

interface tick {
  use crystarium:plugin/types@0.1.0.{error};
  emit: async func(value: u32) -> result<_, error>;
}

interface tick-handler {
  use crystarium:plugin/types@0.1.0.{error};
  handle: async func(value: u32) -> result<_, error>;
}

interface tick-subscribe {
  use crystarium:plugin/types@0.1.0.{error};
  resource subscription {}
  subscribe: async func(priority: s32) -> result<own<subscription>, error>;
}
```

受け取る側のプラグインは handler interface を export し、subscribe interface を呼んで購読 resource を受け取る。一つのプラグインは同じイベントに一つの handler interface を export できる。複数の異なる handler が必要なら、プラグイン内で振り分けるか、同じプラグインを複数登録する。同じ handler に対する複数の購読は登録できる。

### テスト用の bail と serial 契約

テスト用の `test:tick-events` には、bail 方式のイベント `tick-bail` と serial 方式のイベント `tick-serial` を置く。どちらも emitter と handler は、`continue` または `stop(u32)` を返す `decision` を使う。

```wit
interface tick-bail {
  use crystarium:plugin/types@0.1.0.{error};
  variant decision { continue, stop(u32), }
  emit: async func(value: u32) -> result<decision, error>;
}

interface tick-bail-handler {
  use crystarium:plugin/types@0.1.0.{error};
  variant decision { continue, stop(u32), }
  handle: async func(value: u32) -> result<decision, error>;
}
```

購読は `tick-bail-subscribe` と `tick-serial-subscribe` の subscription resource と `subscribe` を使い、形は emit 方式と同じである。送る側は emitter の `emit` を呼び、受け取る側は handler の `handle` を export する。`tick-serial` の interface の形は `tick-bail` と同じである。bail と serial は、WIT の handler がどちらも非同期であるため、コアは `event-dispatch-decision`、ホストは `dispatch-handler-decision` で共通に配送し、イベント定義の方式で区別する。

### テスト用の parallel 契約

テスト用の `test:tick-events` には、parallel 方式のイベント `tick-parallel` も置く。emitter は handler ごとの結果の一覧を返し、handler は値またはエラーを返す。

```wit
interface tick-parallel {
  use crystarium:plugin/types@0.1.0.{error};
  variant outcome { success(u32), failed(error), cancelled, skipped, }
  emit: async func(value: u32) -> result<list<outcome>, error>;
}

interface tick-parallel-handler {
  use crystarium:plugin/types@0.1.0.{error};
  handle: async func(value: u32) -> result<u32, error>;
}
```

購読は `tick-parallel-subscribe` の subscription resource と `subscribe` を使う。コアは `event-dispatch-parallel` で購読ごとに並行に handler を呼び、購読の順序で `event-outcome` の一覧を返す。handler がエラーを返したときは、その購読の結果を `failed` にする。ホストの `dispatch-handler-parallel` は型付き handler を呼び、成功値を文字列で返す。参照ホストは、エラーを返す receiver と値を返す receiver を登録し、送る側が購読順に失敗と成功を受け取ることを確かめる。

### テスト用の waterfall 契約

テスト用の `test:tick-events` には、waterfall 方式のイベント `tick-waterfall` も置く。waterfall の handler は、ホストが作る継続 resource を受け取り、後続の handler を呼ぶか、自分の値を返す。

```wit
interface tick-waterfall-next {
  use crystarium:plugin/types@0.1.0.{error};
  resource next {
    call: async func(value: u32) -> result<u32, error>;
  }
}

interface tick-waterfall {
  use crystarium:plugin/types@0.1.0.{error};
  emit: async func(value: u32, terminal: u32) -> result<u32, error>;
}

interface tick-waterfall-handler {
  use crystarium:plugin/types@0.1.0.{error};
  use tick-waterfall-next.{next};
  handle: async func(value: u32, next: own<next>) -> result<u32, error>;
}
```

購読は `tick-waterfall-subscribe` の subscription resource と `subscribe` を使う。送る側の `emit` は入力値と、handler がすべて後続へ渡したときに返す終端値を受け取る。コアは `event-dispatch-waterfall` で最初の handler を呼び、継続 resource の持ち主であるホストに継続 ID を渡す。handler が `next.call` を呼ぶと、ホストはコアの `event-waterfall-continue` を呼び、コアは次の handler を選んで配送を続ける。後続の handler がなくなったときは終端値を返す。handler が `next.call` を呼ばずに値を返したときは、その値が送り手への結果になる。参照ホストは、値を足して次へ渡す二つの handler と終端値を使い、連続して次へ渡した場合と、途中の handler が次へ渡さずに返した場合の両方を確かめる。

### 配送と解除

送る側のプラグインが emitter interface を呼ぶと、コアは購読を優先度の小さい順、同じ優先度では登録順に並べ、ホストに handler activation、イベント ID、token を渡す。ホストは型付き handler を呼ぶ。テスト用の emit 契約では、すべての handler を呼んだ後に最初のエラーを返す。

bail 方式と serial 方式では、コアは同じ順序で handler を一つずつ呼び、`stop` を返した最初の handler で打ち切り、stop の値をイベントの送り手へ返す。`continue` の間は次の handler へ進む。stop の値はコアとホストの間では文字列として渡し、ホストがイベント契約の型に変換する。テスト用の `tick-bail` と `tick-serial` では stop の値を u32 として扱う。handler がエラーを返したときは、そのエラーを送り手へ返す。参照ホストは、bail では優先度の異なる二つの receiver に、最初の値では優先度の小さい receiver が stop し、次の値では両方が呼ばれて後の receiver が stop する入力を使って、打ち切りと stop 値の受け渡しを確かめる。serial では別の receiver と送信側で、stop 値が送り手へ返ることを確かめる。

parallel 方式では、コアは各購読の handler を並行に呼び、handler の成功値またはエラーを結果として集める。結果の並びは購読の順序に従う。参照ホストは、エラーを返す receiver と値を返す receiver を使って、`failed` と `success` が購読順に返ることを確かめる。

waterfall 方式では、最初の handler が継続 resource を呼ぶたびに、コアは次の購読の handler を呼び、後続の handler がなくなるか、handler が継続を呼ばずに戻るまで続ける。参照ホストは、二つの handler が連続して次へ渡す場合と、最初の handler が次へ渡さずに値を返す場合を確かめる。

購読は activation とイベント scope に属し、優先度は購読時に決める。イベント scope は `scope.isolate-events` で分け、通常の子スコープは親のイベント scope を継承する。コアは、送信元の activation と同じイベント scope に属する購読だけに配信する。購読 resource を drop すると、ホストは次のイベント配送の前にコアへ解除を伝える。drop 後に送られたイベントはその購読に届かない。activation の停止時には、コアがその activation の購読を解除する。

## ローダーと構成の更新

ローダーは `crystarium:core/operations` の `loader` resource で提供する。`create-loader` でスコープに結び付け、`reconcile` に宣言 ID、プラグイン定義の借用ハンドル、JSON 設定、有効・無効の一覧を渡す。

`reconcile` は定義の同一性と設定を比較し、ホスト経由で検証してから、登録・交換・解除をコアの操作で適用する。変更の適用に失敗したときは、直前の宣言へ戻す。`snapshots` は宣言 ID 順のエントリーと登録のスナップショットを返す。`close` はローダーが管理する登録を解除し、渡されたスコープ自体は閉じない。

ローダーが受け取るプラグイン定義はホストが所有する。コアは定義を使う登録がなくなったことをホストに伝え、ホストが最後の利用後に定義を解放する。

## 起動と停止の規則

登録の状態と、変更要求の結果は別々に変化する。停止では、処理への中断要求と、その処理が実際に終了した確認を区別する。

### 状態

| 状態 | 意味 |
| --- | --- |
| 待機 | 必須のサービスや依存先が揃うのを待っている |
| 起動中 | 依存先を起動し、プラグインを起動している |
| 実行中 | プラグインの起動が完了し、サービスを利用できる |
| 停止中 | 依存する利用側の終了を待ち、プラグインを停止している |
| 失敗 | 起動、変更、停止の途中で失敗した |
| 解除 | 登録と資源を解放した |

### 停止と cleanup

ホストはプラグインの `stop` を呼び、成功したら `cleanup` を呼ぶ。`stop` が失敗したときは `cleanup` を呼ばず、`retry-stop` で `stop` から再開する。`cleanup` が失敗したときは、成功した `stop` を呼び直さず、`cleanup` から再開する。成功した段階を呼び直さない。

アクティベーションとプラグイン向けコンテキストは、`stop` と `cleanup` の両方が成功した後に解放する。provider は、依存する consumer がすべて停止して service resource を解放するまで停止しない。consumer の終了処理が失敗して再開待ちの間も、service resource と provider を残す。

### ライフサイクルの省略

`start`、`stop`、`cleanup`、`validate` の export は任意である。ホストは存在しない export を呼ばず、その段階を完了したものとして扱う。停止のみを実装するプラグイン、開始のみを実装するプラグインも起動できる。

## エラーと回復

コアとホストの間の設定は JSON の値として渡す。エラーは、種類と詳細を持つ共通の WIT 型で返す。サービス固有のエラーはサービス契約で定義し、呼び出し元へ直接返す。

### 失敗の段階

失敗は、起動、実行、停止、要求、観測の段階と、失敗した登録、activation、原因を記録する。Operation の結果には、失敗した段階と失敗の一覧を含める。設定の検証に失敗した要求は、登録や変更を増やさない。

### 再試行

起動の再試行は、失敗した登録に対して `retry` を呼ぶ。停止の再試行は `retry-stop` で、失敗した `stop` または `cleanup` から再開する。ホストの `stop` と `cleanup` は冪等で、成功済みの関数を呼び直さない。Operation の `wait` は、完了を待つときに呼ぶ。待機のタイムアウトはホストが決め、コアの `wait` には付けない。

## 実行環境と互換性

コアのターゲットは Wasm だけである。Crystarium は JavaScript と native のターゲット、SDK、公式サンプル、プラグインの manifest、独自のビルドツールを提供しない。参照ホストは `host/`、プラグインは `tests/` に置き、製品のサンプルや SDK ではない。

### 対応環境

| 項目 | 内容 |
| --- | --- |
| コアのビルド | MoonBit 1.0.0-rc2 |
| 参照ホスト | Rust 1.100.1、Wasmtime 52.0.1 |
| テスト用プラグイン | Rust 1.94.0、`wasm32-wasip2` |
| WIT バインディング | wit-bindgen 0.64.1 |
| Component の検証 | wasm-tools 1.264.0 |
| ドキュメント検査 | Node.js 26.13.0 |

### WIT の版

ホストは、対応するサービス契約とイベント契約、それらの版の集合をビルド時に固定する。同じメジャー版を互換とし、0.x の間は同じマイナー版を互換とする。ホストは対応するサービス契約とイベント契約、それらの版を `crystarium:runtime/host` の `supported-services` と `supported-events` でコアへ示し、プラグイン作者にはホスト製品がドキュメントなどで対応する契約の集合を示す。版が異なる interface の橋渡しは、ホストが対応する版の型付きコードと互換アダプタを持つ場合に行う。参照ホストは、v0.1.0 の echo provider と v0.2.0 の echo consumer の間をアダプタで橋渡しする。ホストの実装言語と対応環境は製品ごとに選ぶ。

## 移行状況と未決事項

Crystarium の公開境界は WIT に移行済みである。コア、参照ホスト、テスト用プラグイン、テスト、CI、内部仕様書は WIT 境界に合わせて更新した。MoonBit の実装パッケージは internal の下に置いた。旧 MoonBit テスト、旧検証ツール、SDK、poc、examples は削除した。

### 実装済み

- コアの公開操作と、実行時、スコープ、登録、Operation、ローダーのリソース
- プラグイン定義と定義の利用終了通知、定義とインスタンスの解放と再利用、アクティベーション、設定検証、停止と cleanup の再開
- ホストが対応するサービス契約とイベント契約、それらの版のコアへの提示
- 任意のライフサイクル export
- 終了処理に渡すプラグイン向けコンテキスト、effect、子プラグイン登録、future、stream、取り消し
- ローダーによる構成の差分適用と設定変更の交換
- イベントの emit 方式、bail 方式、serial 方式、parallel 方式、waterfall 方式の購読、配送、購読解除、activation 停止時の解除、イベント scope の分離
- コアの provider 選択、スコープの利用条件を含む service context の取得、optional-client の取得、provider の create、型付き service 呼び出し、provider の create 失敗時の service context 破棄、終了処理中の service 取得
- ホストランタイムによる service resource のブリッジ（実行環境が直接渡しを支持する場合は直接渡し、そうでない場合は転送）
- v0.1.0 と v0.2.0 の echo 契約の橋渡し
- 参照ホストとテスト用プラグイン、Rust の単体テスト、WIT 境界のコンポーネントテスト
- MoonBit の実装パッケージの internal 化
- WIT 境界の外部仕様書

### 未決の事項

ホストの実装言語と実行環境、対応ホストの最低バージョンは製品ごとに選ぶ。

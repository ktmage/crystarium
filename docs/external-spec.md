# 外部仕様書_Crystarium

## Crystarium を使う

Crystariumは、MoonBitでアプリケーションの機能をプラグインとして組み合わせるライブラリである。プラグインは、ほかのプラグインから使える関数や値をサービスとして提供する。Crystariumは必要なサービスが揃うとプラグインを起動し、停止や交換のときには関係する処理の終了を待つ。

最初は[時計プラグインを動かす](#時計プラグインを動かす)と、提供元を後から追加したときや、設定を変えたときの動作を確認できる。型やメソッドから調べる場合は [API リファレンス](#api-リファレンス)へ進む。

### 目的から探す

| やりたいこと | 読むところ |
| --- | --- |
| アプリケーションに組み込む | [登録から終了までの流れ](#登録から終了までの流れ) · [Runtime と Scope](#runtime-と-scope) |
| プラグインを書き、終了時に資源を解放する | [Plugin](#plugin) · [Context と終了処理](#context-と終了処理) |
| プラグイン同士をつなぐ | [サービスと依存関係](#サービスと依存関係) · [イベント](#イベント) · [コマンドサービス](#コマンドサービス) |
| 設定や実装を交換する | [Handle](#handle) · [Loader と構成の更新](#loader-と構成の更新) |
| 変更の結果と現在の状態を調べる | [Operation](#operation) · [Snapshot と状態通知](#snapshot-と状態通知) |
| 起動しない理由を調べ、失敗から回復する | [起動と停止の規則](#起動と停止の規則) · [エラーと回復](#エラーと回復) |
| 実行環境を用意する | [非同期ドライバー](#非同期ドライバー) · [実行環境と互換性](#実行環境と互換性) |
| 好きな言語でプラグインを書き、ビルドして配布する（予定） | [プラグイン SDK・ビルド・配布](#プラグイン-sdk-ビルド-配布) |

### 対象と範囲

対象は `ktmage/crystarium` 0.1.0 の開発版。アプリケーション（ホスト）がプラグインと設定を選び、プラグインがサービス、イベント処理、資源の解放方法を定義する。Crystariumは登録した処理を管理する。通信の中断方法、コードの取得、状態の保存や画面表示はホスト側で用意する。

動作の基礎は、[実行単位](#登録と起動)に取り消し処理を結び付けること、依存先の変化に応じて起動し直すこと、[コンテキスト](#操作と結果)を通して複数の操作をまとめることにある。これらはCordisのContext Paradigmに基づく。既存のTypeScriptプラグインをそのまま実行する互換層ではない。

> 実験段階のため、APIの安定性やセキュリティ、継続的な保守は保証しない。[検証している環境と未決の条件](#実行環境と互換性)を確認してから利用する。

## 時計プラグインを動かす

時計の値を表示するプラグインを先に登録し、値を提供するプラグインを後から追加する。ホストが時計の設定を一度変更し、表示も切り替わることを確かめる。

### 実行環境を準備する

Gitとmiseを導入したApple Silicon搭載のmacOSで、リポジトリに含まれるサンプルを実行する。設定を確認してから `mise trust` で許可し、MoonBitとNode.jsを用意する。

```sh
git clone https://github.com/ktmage/crystarium.git
cd crystarium
mise trust
mise install
mise exec -- moon update
mise exec -- moon run examples/clock --target js
```

WebAssemblyで試す場合は最後のコマンドを `mise exec -- moon run examples/clock --target wasm` に替える。出力はどちらも次の2行になる。

```text
12:00
13:00
```

### パッケージの指定

`examples/clock/moon.pkg` で公開APIと[非同期ドライバー](#非同期ドライバー)を読み込む。サンプルはリポジトリ内のモジュールを使うため、別途パッケージを公開する必要はない。

```text
import {
  "ktmage/crystarium",
  "ktmage/crystarium/adapters/async_driver",
}

pkgtype(kind: "executable")
```

### 登録と更新のコード

`examples/clock/main.mbt` の全体を示す。`clock` は時刻そのものではなく、提供側と利用側で共有するキーである。`wait_for_change` は例を短くするため、失敗や中止が起きるとプログラムを打ち切る。

```moonbit
///|
async fn wait_for_change(operation : @crystarium.Operation) -> Unit {
  match operation.wait() {
    @crystarium.OperationResult::Succeeded(_) => ()
    @crystarium.OperationResult::Failed(_, _) => abort("change failed")
    @crystarium.OperationResult::Cancelled(_, _) => abort("change cancelled")
  }
}

///|
async fn main {
  @async_driver.with_driver(driver => {
    let runtime = @crystarium.Runtime::new(driver)
    let clock : @crystarium.ServiceKey[String] = @crystarium.ServiceKey::new(
      "clock",
    )
    let display : @crystarium.Plugin[Unit] = @crystarium.Plugin::new(
      (ctx, _) => println(ctx.service(clock).call(time => time)),
      requires=[{ key: clock.id(), required: true, }],
    )
    let fixed_clock : @crystarium.Plugin[String] = @crystarium.Plugin::new(
      (ctx, time) => ctx.provide(clock, time),
      provides=[clock.id()],
    )
    let (_, waiting) = runtime.root().install(display, ())
    wait_for_change(waiting)
    let (handle, installed) = runtime.root().install(fixed_clock, "12:00")
    wait_for_change(installed)
    wait_for_change(handle.update(fixed_clock, "13:00"))
    wait_for_change(runtime.close())
  })
}
```

### 出力の読み方

1. 表示側の `display` だけを登録する。必須の時計がないので `Waiting` となり、まだ何も表示しない。ここで最初の `wait_for_change` は戻る。登録の完了と起動の完了は異なる。
2. `fixed_clock` が `ctx.provide(clock, time)` で値を用意する。起動に成功すると表示側がその値を読み、`12:00` を出力する。
3. [設定を変える update](#設定を変える-update) で時刻を変える。表示側もいったん停止し、新しい値で起動し直して `13:00` を出力する。表示側を再登録する必要はない。
4. `runtime.close()` が返す [Operation](#operation) の完了を待ってからドライバーを抜ける。

表示されない場合は、最初の登録で `let (display_handle, waiting) = …` のようにハンドルも受け取り、`display_handle.snapshot().missing` を調べる。表示名が同じでも別々に作ったキーは一致しない。[キーと型](#typed-keys)を参照。

## 用語

プラグインを登録したとき、起動したとき、変更を要求したときに区別する対象を示す。登録は一つでも、設定変更のたびに新しい実行が始まる。

### 機能とプラグイン間のやり取り

| 用語 | 意味 | 例 |
| --- | --- | --- |
| プラグイン | アプリケーションに追加する機能の実装。Crystariumに登録し、個別に起動・停止する | 時計を読む機能を実装した「時計プラグイン」 |
| サービス | プラグインがほかのプラグインへ公開する関数や値 | 時計から現在時刻を取得する関数 |
| イベント | プラグイン間で送る、出来事の通知や処理の依頼。Crystariumが受信関数を呼び出し、送られたデータを渡す | 時計が現在時刻「12:00」を通知し、画面表示が受け取る |
| キー | サービスまたはイベントを識別する値。サービス用とイベント用があり、扱うデータの型も定める | 時刻通知用のclock&#95;tickを、送るコードと受け取るコードで共有する |
| 依存先 | プラグインが使うサービスの提供元 | 時刻を表示するプラグインにとっての、時計プラグイン |

<a id="イベントとキーの使い方"></a>
<details>
<summary>イベントとキーの使い方</summary>

画面表示のコードは、時刻通知用のキー`clock_tick`を指定して、時刻を受け取る関数を登録する。時計のコードが同じ`clock_tick`を指定して「12:00」を送ると、Crystariumは登録された関数に「12:00」を渡す。

次に送る時刻が「12:01」に変わっても、キーは同じものを使う。`clock_tick`はどのイベントかを識別し、「12:00」や「12:01」はその通知で渡すデータになる。

</details>

### 登録と起動

| 用語 | 意味 | 例 | 対応する識別子 |
| --- | --- | --- | --- |
| ホスト | Crystariumを組み込み、プラグインの登録や設定変更を要求するアプリケーション | 時計と画面表示の機能を組み合わせたアプリケーション |  |
| プラグイン定義 | 使うサービスと提供するサービスのキー、設定の検証方法、起動時に呼ぶ関数を指定したもの | タイムゾーンの設定を検証し、起動時に時計を用意する定義 |  |
| インスタンス | プラグイン定義を一回登録すると作られる対象。設定と状態を持ち、再起動しても同じ登録として扱う | 時計を登録すると一つできる。設定を変えて再起動しても同じインスタンスを使う |  |
| アクティベーション | インスタンスの起動処理から終了処理の完了までを含む、一回の実行 | 同じ時計インスタンスを停止してから起動し直すと、新しいアクティベーションになる |  |
| ランタイム | インスタンスをまとめて管理し、必要なサービスの有無を確かめて起動・停止するオブジェクト | 時計と画面表示の起動・停止を、同じランタイムで管理する | <code>Runtime</code> |
| スコープ | ランタイム内でインスタンスの寿命をまとめる範囲。親を閉じると子も閉じる。サービスの参照先やイベントの通知先は別に指定できる | 画面を閉じると、その画面に属するプラグインも終了する | <code>Scope</code> |
| サービスの領域 | 同じサービスキーの提供元を共有する範囲。寿命の親子関係と独立し、同じ領域を指定したスコープは提供元を共有する |  | <code>ServiceRealm</code> |

時計のキーに別々のサービスの領域を指定すると、東京用とロンドン用で異なる時計を使える。寿命をまとめるスコープの作成だけでは、参照先を分けない。[サービスを探す規則](#scope-contract)で参照できる提供元を定める。

プラグインは、必須のサービスが揃うと起動できる。スコープによって変わるのは、そのサービスをどの提供元から取得するかである。

### 操作と結果

| 用語 | 意味 | 例 | 対応する識別子 |
| --- | --- | --- | --- |
| コンテキスト | 実行中にサービスやイベントを使い、操作の取り消しを所有者へ登録するオブジェクト。入れ子の操作には、その操作を所有するコンテキストを渡す | 画面表示のコードが、時計サービスを取得するために使う | <code>Context</code> |
| サービスの呼び出し用のコンテキスト | 一回のサービス呼び出しで、提供元の依存先と利用条件を取得し、操作の取り消しを呼び出し元へ登録するオブジェクト。呼び出しが戻ると無効になる | 終了時に呼ばれたログサービスが、時計サービスを取得するために使う | <code>ServiceContext</code> |
| ハンドル | 登録済みの対象を操作するために返される値 | 登録した時計の設定変更や、通知の受け取りの解除に使う | <code>Handle</code> |
| オペレーション | 一件の登録・変更・解除の要求について、進行状況と完了結果を調べるために返される値 | 時計の設定変更を要求した後、その完了を待つために使う | <code>Operation</code> |
| 可逆な副作用 | 登録や資源の取得による変更と、その変更を取り消す処理の組。所有者の終了時、または個別の要求で取り消す |  | <code>EffectHandle</code> |

### 状態の名前

インスタンスの起動や停止がどこまで進んだかを、次の状態で表す。

| 用語 | 意味 | 対応する識別子 |
| --- | --- | --- |
| 起動待ち | 登録は済んでいるが、必要なサービスが揃わず起動を待っている | <code>Waiting</code> |
| 起動中 | 起動時の処理を実行している。提供するサービスはまだ公開していない | <code>Starting</code> |
| 実行中 | 起動が完了し、サービスの提供とイベントの受け取りが有効になっている | <code>Active</code> |
| 停止中 | 新しい呼び出しを受け付けず、実行中の処理と終了処理が完了するのを待っている | <code>Stopping</code> |
| エラー発生 | 起動・実行・停止のいずれかでエラーが起きた。発生した処理と、終了処理が済んだかも返す | <code>Failed</code> |
| 登録解除済み | 登録の解除と終了処理が完了した。再登録すると別のハンドルが返る | <code>Removed</code> |

## 登録から終了までの流れ

<a id="業務の流れ"></a>

ホストは登録を管理し、プラグインは一回の起動で取得したものを終了時に解放する。[時計の例](#時計プラグインを動かす)をもとに、それぞれがどの時点で何をするかを示す。

### プラグインを実装するとき

アプリケーション開発者は、プラグイン間で使うサービスとイベントのキーを定義する。それぞれの実装から同じキーを参照できるようにする。型と識別方法は[キーと型](#typed-keys)に示す。

1. [Plugin](#plugin) で、提供するキーを `provides` に、必要なキーと必須・任意の区別を `requires` に指定する。
2. 起動関数が受け取った [Context](#context-と終了処理) から、宣言したサービスを取得・提供する。取得する資源には解放方法を、継続して動かすタスクには中断を受け取れる処理を用意する。
3. 起動関数が正常に戻るとサービスとイベントの受信関数が公開される。必須のサービスが不足している間は起動関数自体が呼ばれない。起動関数が失敗したときは[起動エラーと終了エラー](#原因と次の操作)を区別して扱う。

### プラグインを登録・交換するとき

アプリケーションは、ランタイムとスコープを作り、プラグイン定義と設定を登録する。Crystariumは必須のサービスが揃ってから、プラグイン定義に指定した関数へコンテキストを渡し、起動処理を実行する。

設定変更や交換の要求を受けると、Crystariumは変更前の処理の終了を待ってから、新しい設定や定義で起動する。停止・起動の結果はオペレーションから確認できる。

この図では、アプリケーションがランタイムとスコープを作成済みとする。サービスを使うプラグインを提供元より先に登録する場合と、その提供元を交換する場合を示す。

```mermaid
sequenceDiagram
    participant H as Crystariumを組み込むアプリケーション
    participant O as Crystarium
    participant P as サービスを提供するプラグイン
    participant C as サービスを使うプラグイン
    rect rgba(128, 128, 128, 0.12)
        H->>O: observeで状態を受け取る関数を登録
        H->>O: サービスを使うプラグインをinstall
        O-->>H: HandleとOperationを返す
        H->>O: operation.wait()
        O-->>H: 起動待ち（Waiting）と不足するサービスを含む結果
        H->>O: サービスの提供元を登録
        O->>P: コンテキストを渡して起動処理を実行
        P->>O: サービスを提供する（ctx.provide）
        P-->>O: 起動処理の完了を返す
        O->>C: コンテキストを渡して起動処理を実行
        O-->>H: 状態が「実行中」（Active）になったことを通知
        H->>O: replaceで提供元の交換を要求
        O-->>H: Operationを返す
        H->>O: operation.wait()
        O->>C: 停止を要求し、終了処理の完了を待つ
        O->>P: 停止を要求し、終了処理の完了を待つ
        O->>P: 新しい定義で起動
        O->>C: 新しい提供元のサービスを使える状態で再起動
        O-->>H: 交換要求の完了結果を返す
    end
```

図は、停止と起動がどちらも完了する場合を示す。処理は`replace`を受け付けたときに進み始める。`wait()`は、その結果を待つために呼ぶ。エラーが起きた場合の状態と再実行の方法は、[エラーと回復](#error-contract)に示す。

### アプリケーションを終了するとき

一つの登録だけを外すには `handle.remove()`、画面や作業単位をまとめて閉じるには `scope.close()`、アプリケーション全体を終了するには `runtime.close()` を呼ぶ。いずれも返されたオペレーションの完了を待つ。`Cancelled` や待機の時間切れを終了完了と見なさない。停止に失敗した場合は[終了処理を再開](#終了処理を再実行した後の状態)する。完了時に保証する範囲は[状態と完了](#state-contract)に示す。

## API リファレンス

<a id="操作"></a>

基本の型は `ktmage/crystarium` から読み込む。ホストは設定と登録を管理し、プラグインは起動時に渡される `Context` からサービスやイベントを使う。以下は目的別の公開API一覧である。各リンク先に型、引数、結果、失敗時の条件を示す。

### ホストが行う登録・変更・解除

| 機能 | 入口 | 結果と確認方法 |
| --- | --- | --- |
| F-001 実行環境の接続 | [with_driver / Driver](#非同期ドライバー) · [Runtime](#runtime-の作成と終了) | タスクを起動・中断できるランタイムを作る |
| F-002 登録範囲の選択 | [Scope](#scope-contract) | 寿命、サービスの参照先、イベントの通知先を選ぶ |
| F-003 登録と解除 | [Scope.install](#scope-への登録) · [Handle.remove](#登録の識別と解除) | 設定を検証して登録。解除時は終了処理まで待つ |
| F-004 設定と実装の交換 | [Handle.update](#設定を変える-update) · [Handle.replace](#定義を交換する-replace) | 同じ登録で実行を切り替える。依存する側も再起動する |
| F-005 完了確認 | [Operation / OperationResult](#operation) | 変更ごとに成功・失敗・中止を区別する |
| F-006 状態の取得 | [Handle.snapshot / Snapshot](#snapshot-と状態通知) | 不足キー、依存先、エラー、残る処理を取得する |
| F-007 変更の購読 | [Runtime.observe / StateChange](#状態通知の条件) | 通知を受け取り、不要になったら購読を解除する |
| F-008 障害からの回復 | [Handle.retry / retry_stop](#起動の再試行と停止の再開) | 起動のやり直しと未完了の終了処理を区別する |
| F-009 構成の反映 | [Loader / Entry](#宣言した構成の反映) · [Resolver](#コードの読み込みとhmr) | 宣言の差分を適用し、失敗時は元の構成の復元を試みる |

### プラグインからの操作

| 機能 | 入口 | 結果と確認方法 |
| --- | --- | --- |
| F-010 起動条件の宣言 | [Plugin / Requirement](#プラグイン定義と設定) | 必須依存が揃うまで起動を待つ |
| F-011 サービスの提供・利用 | [ServiceKey / ServiceRealm](#typed-keys) · [ServiceRef](#提供と呼び出し) | 型と宣言に合う値だけを使う |
| F-012 呼び出しごとの利用条件 | [ServiceContext](#サービスの利用条件) · [Commands](#コマンドサービス) | 設定を合成し、操作の取り消しを呼び出し元へ登録する |
| F-013 イベントの購読・送信 | [イベントキーと受信関数](#イベントキーと受信関数) · [送信方式](#イベントの呼び出し方式) | 結果の配列、打ち切り、後続処理を使い分ける |
| F-014 タスクと資源の管理 | [Context / TaskHandle](#タスクの開始と中断) · [CleanupContext](#cleanupcontext) | 実際の終了を待ち、取得した資源を解放する |
| F-015 操作の合成 | [子の登録](#子の登録と所有者) · [EffectHandle](#入れ子の操作と個別の取り消し) | 親と一緒に、または指定したまとまりだけを終了する |

### シグネチャの読み方

`pub fn` で始まるブロックは型を示す宣言で、実行コードではない。`Self` は見出しの型、先頭の `Self` 引数はメソッドの呼び出し先を指す。例えば `Scope::install(Self, Plugin[C], C)` は `scope.install(plugin, config)` と呼び、`C` はその定義で決まる設定の型である。`async` は非同期、`raise` は同期の呼び出しから例外を返し得ることを表す。非同期処理でも待機中に例外を受け取ることがある。

`name? : T` は省略可能な名前付き引数、`T?` は `Some(value)` または `None`。読みやすさのため型のパッケージ修飾は省略した。`Loader` は `ktmage/crystarium/loader`、`Commands` は `ktmage/crystarium/extensions/commands`、`with_driver` は `ktmage/crystarium/adapters/async_driver` から読み込む。例外名は[エラーと回復](#エラーと回復)に示す。

### 識別子の使い分け

識別子は同じ型の値同士で比較する。例えば `snapshot.instance == handle.id()` は同じ登録かを表す。再起動の前後を区別するには、さらに `snapshot.activation` を比較する。`KeyId` はキーや定義、`RealmId` はサービスの領域、`RegistrationId` は取り消し処理の登録を識別する。`RuntimeId`、`ScopeId`、`OperationId` はそれぞれランタイム、スコープ、変更要求に対応する。

`fresh()` は新しい識別子を作るだけで、対応する対象を登録しない。既存の登録を調べるときは、新たに作った識別子でなく、対象から取得した値を使う。内部表現やプロセスをまたぐ同一性には依存しない。

<details>
<summary>識別子の生成関数</summary>

```mbti
pub fn ActivationId::fresh() -> Self
pub fn InstanceId::fresh() -> Self
pub fn KeyId::fresh() -> Self
pub fn OperationId::fresh() -> Self
pub fn RealmId::fresh() -> Self
pub fn RegistrationId::fresh() -> Self
pub fn RuntimeId::fresh() -> Self
pub fn ScopeId::fresh() -> Self
```

</details>

## Runtime と Scope

`Runtime` は一つのアプリケーションでプラグインを管理する単位、`Scope` はその中で登録をまとめて終了する単位である。別のランタイムの提供元やイベントは見えない。

### Runtime の作成と終了

```mbti
pub fn Runtime::new(Driver) -> Self
pub fn Runtime::id(Self) -> RuntimeId
pub fn Runtime::root(Self) -> Scope
pub fn Runtime::close(Self) -> Operation
```

ホストは[ドライバー](#非同期ドライバー)を `Runtime::new(driver)` に渡す。`runtime.id()` でランタイムを識別し、`runtime.root()` で同じルートスコープを取得する。別のスコープを作る操作ではない。

`runtime.close()` はルートを含む全スコープの閉鎖を要求する。`close()` が戻っただけでは終了していない。ホストで `runtime.close().wait()` の[結果](#operationresult-の読み方)を調べる。閉鎖に失敗した場合は同じ `close()` で残りを再試行できる。閉じたランタイムを再度開く操作はない。

実行中の監視には [Runtime.observe](#状態通知の条件)、プラグインが作った要求の完了待ちには [Runtime.observe_operation](#プラグインからホストに待機を引き継ぐ) を使う。

### Scope への登録

```mbti
pub fn Scope::id(Self) -> ScopeId
pub fn[C] Scope::install(Self, Plugin[C], C) -> (Handle, Operation) raise
pub fn Scope::close(Self) -> Operation
```

`scope.install(plugin, config)` は開いたスコープに [Plugin](#plugin) とその設定を登録する。設定の型が一致しなければコンパイルできない。[受付時の検証](#変更を受け付ける条件)で例外が起きたら登録は増えない。受け付けると一つの登録を操作する [Handle](#handle) と、最初の要求を追う [Operation](#operation) を返す。

次は[時計の例](#登録と更新のコード)のホストで、画面ごとに表示側の寿命を分ける場合の抜粋である。`screen.close()` はその画面と子スコープを閉じるが、ルートに登録した時計は解除しない。

```moonbit
let screen = runtime.root().child()
let (display_handle, first) = screen.install(display, ())
wait_for_change(first)
let current = display_handle.snapshot()
assert_true(current.scope == screen.id())
wait_for_change(screen.close())
```

<a id="scope-contract"></a>
### スコープ

```mbti
pub fn Scope::child(Self) -> Self raise
pub fn[T] Scope::isolate(Self, ServiceRealm[T]) -> Self raise
pub fn Scope::shadow(Self) -> Self raise
pub fn Scope::isolate_events(Self) -> Self raise
pub fn[T] Scope::intercept(Self, ServiceKey[T], Json) -> Self raise
```

`Scope`の親子関係は終了の単位を定める。`child()`で作った子は親と同じサービスの領域、同じイベントの通知先を継承するため、兄弟スコープのプラグイン同士もサービスを使える。片方のスコープを閉じると、そこに属する提供元が終了し、別のスコープの利用側も依存先の変化を受ける。

サービスの参照先を分ける場合は、`key.realm()`で領域を作り、`scope.isolate(realm)`へ渡す。隔離は指定したキーだけに適用する。領域に提供元がなければ、そのサービスは利用できない。親側へ戻らない。二つの兄弟スコープに同じ領域を渡せば、寿命を分けたままサービスを共有できる。

| 登録先の作り方 | 時計の参照先 | 別のサービスキー | イベントの通知先 |
| --- | --- | --- | --- |
| `root.child()` | ルートと共有 | ルートと共有 | ルートと共有 |
| `root.isolate(clock.realm())` | 新しい領域。未提供なら必須の利用側は待つ | ルートと共有 | ルートと共有 |
| `root.isolate(shared_realm)` | 同じ`shared_realm`を指定した登録先と共有 | ルートと共有 | ルートと共有 |
| `root.isolate_events()` | ルートと共有 | ルートと共有 | 新しい独立した通知先 |
| `root.shadow()` | 子の提供元を優先 | 子の提供元を優先 | ルートと共有 |
| `root.intercept(clock, metadata)` | 同じ提供元に[利用条件](#サービスの利用条件)を渡す | ルートと共有 | ルートと共有 |

親側へのフォールバックが必要な用途では`scope.shadow()`を明示する。そこで公開中の提供元がなければ、継承した参照先を使う。さらに外側の`isolate`を越えては探さない。これは厳密な隔離とは異なる操作である。

いずれの操作も新しい子スコープを返し、元のスコープは変えない。閉鎖中の親からの作成は `ClosedScope`、親の登録が残っていなければ `UnknownScope` となる。プラグインが所有するスコープでは `child()` を使えない（`ContractViolation`）。プラグイン側では [ctx.child_scope()](#子の登録と所有者) を使う。

## Plugin

`Plugin[C]` は起動時の処理と設定の型 `C` をまとめた定義である。作成だけでは起動しない。ホストは同じ定義を複数回登録できる。

### プラグイン定義と設定

```mbti
pub fn[C] Plugin::new(async (Context, C) -> Unit, provides? : Array[KeyId], requires? : Array[Requirement], intercepts? : Array[(KeyId, Json)], validate? : (C) -> Unit raise) -> Self[C]
pub fn[C] Plugin::id(Self[C]) -> KeyId
pub fn[C] Plugin::validate(Self[C], C) -> Unit raise
```

`Plugin::new(start, provides=..., requires=..., intercepts=..., validate=...)` で定義を作る。`plugin.id()` は定義ごとに異なる。`start` と `validate` に渡す `config` は、[scope.install](#scope-への登録) や [handle.update](#設定を変える-update) で指定した値である。設定が不要なら `Plugin[Unit]` と `()` を使う。

| 入力 | 型と指定方法 | 省略した場合 |
| --- | --- | --- |
| `start` | 非同期の`async (Context, C) -> Unit`。起動ごとにコンテキストと設定を受け取る | 必須 |
| `provides` | 提供するキーのIDの配列。たとえば`[clock.id()]` | 空の配列 |
| `requires` | `Requirement { key : KeyId, required : Bool }` の配列。`true` は必須、`false` は任意依存 | 空の配列 |
| `intercepts` | `(サービスキーのID, JSON)`の配列。[サービスの利用条件](#サービスの利用条件)で使う宣言 | 空の配列 |
| `validate` | 同期の`(C) -> Unit raise`。設定に不備があれば例外を返す | 追加の検証を行わない |

`required: true`のキーは`ctx.service(key)`、`false`のキーは`ctx.optional_service(key)`で取得する。任意依存が未提供なら`None`を返す。提供元がある場合は、どちらも`ServiceRef.call`を通じて使う。

同じ定義を同じスコープへ複数登録しても、インスタンスとアクティベーションは別になる。ただし、提供キーの競合は重複提供として拒否する。異なる提供元を並行して使う場合は、そのキーのサービスの領域を分ける。

プラグインの設定型は定義ごとに持つ。JSON等から型付き設定への変換はロード側で行い、Crystariumへ渡す前に型と値を検証する。別のプロセスへキーを渡す方法や、TypeScript・Wasm Componentとのデータの受け渡し方は未決である。

### 検証するタイミング

`plugin.validate(config)` は起動も登録もせずに設定と宣言を検査する。検証関数が返した例外は `InvalidConfig(原因)` になる。`provides` 内または `requires` 内で同じキーを重複指定すると `ContractViolation` になる。検証に成功しても、登録先の提供元との競合や依存の循環までは保証しない。

次は空文字列を拒否する時計の定義である。`clock` は[時計の例](#登録と更新のコード)と同じキーとする。最後の行では検証だけを行うため、サービスはまだ公開されない。

```moonbit
let checked_clock : @crystarium.Plugin[String] = @crystarium.Plugin::new(
  (ctx, time) => ctx.provide(clock, time),
  provides=[clock.id()],
  validate=fn(time) raise { guard !time.is_empty() else { fail("empty time") } },
)
checked_clock.validate("12:00")
```

検証関数は登録や交換の際にも呼ばれる。何度呼ばれてもよいようにし、資源の取得は `start` に置く。起動中に宣言したサービスを一つでも用意せずに戻ると、[起動失敗](#プラグインの起動と終了)となる。

## Handle

`Handle` は一回の登録を指す。ホストはスコープへの登録で取得したハンドルを保持し、設定の変更、定義の交換、障害からの回復、登録解除に使う。現在の状態は [handle.snapshot()](#観測できる情報) で調べる。

### 登録の識別と解除

```mbti
pub fn Handle::id(Self) -> InstanceId
pub fn Handle::remove(Self) -> Operation
```

`handle.id()` が返す `InstanceId` は再起動や交換でも変わらない。`handle.remove()` は依存する側を先に止め、対象の終了処理が終わるまで登録解除を完了しない。解除後は `Removed` になり、再度の `remove()` で取り消し処理を繰り返さない。もう一度使うには新たに登録する。

`remove()` や以下の変更は [Operation](#operation) を返す。例では[時計のホスト](#登録と更新のコード)と同じ `wait_for_change` で結果を確認している。

### 設定を変える update

```mbti
pub fn[C] Handle::update(Self, Plugin[C], C) -> Operation raise
```

`handle.update(plugin, config)` は現在の定義を維持して設定を差し替える。例えば `wait_for_change(handle.update(fixed_clock, "13:00"))` では、変更前の時計と表示側の終了処理を待ち、時計を新しい値で起動してから表示側を起動する。

同じコードで作り直した定義も別物であり、`update` では `ContractViolation` になる。設定が同じなら再起動を省きたい場合は、直接 `update` を要求せず [Loader](#宣言した構成の反映) に宣言を渡す。

### 定義を交換する replace

```mbti
pub fn[C] Handle::replace(Self, Plugin[C], C) -> Operation raise
```

`handle.replace(plugin, config)` は新しい定義と、その定義に合う設定を渡す。以前と異なる設定型も使える。例えば先ほどの時計を、整数の時刻を受け取る定義に交換する場合は次のように書く。

```moonbit
let hourly : @crystarium.Plugin[Int32] = @crystarium.Plugin::new(
  (ctx, hour) => ctx.provide(clock, "\{hour}:00"),
  provides=[clock.id()],
)
wait_for_change(handle.replace(hourly, 14))
```

表示側は `14:00` を出力する。交換後に設定を変えるときは `handle.update(hourly, 15)` を使う。交換先の起動失敗では旧定義に自動で戻らない。[失敗した時点](#失敗した時点を見分ける)と現在の状態を確認してから対処する。

### 起動の再試行と停止の再開

```mbti
pub fn Handle::retry(Self) -> Operation raise
pub fn Handle::retry_stop(Self) -> Operation
```

| 判断する条件 | 操作と結果 |
| --- | --- |
| 起動・実行に失敗し、前の実行が終了済み | `handle.retry()` でエラーを解除して起動を試す。必須のサービスが不足していれば `Waiting` |
| 終了処理が失敗し、処理が残っている | `handle.retry_stop()` で失敗した処理から再開する。`retry()` は `StopFailed` になる |
| 必須のサービスを待っているだけ | 提供元を登録する。`retry()` は不要 |

`retry()` は実行が残っている間は待たずに `StopFailed`、登録解除を求めた後は `Closed` になる。`retry_stop()` は単なる再起動ではない。[変更の目的別の再開先](#終了処理を再実行した後の状態)を確認する。

<a id="operation-contract"></a>

### 変更を受け付ける条件

Crystariumは、変更を受け付けるときに設定と登録先を検証する。次のいずれかに当てはまる場合は、変更を適用せずエラーを返す。

- 設定に不備がある。
- 登録先のスコープが閉じている。
- 同じサービスの提供元が重複する。

受付時だけでなく、待機していた要求を適用し始める前にも、提供元の重複や登録先を検証する。設定を更新する`update`では、渡された定義がその時点でも現在の定義と一致することを確かめる。先行する`replace`が別の定義へ交換していた場合、更新を適用せず、`Failure.phase=Request`、原因`ContractViolation`の`Failed`を返す。受付後に別の要求が同じキーを確保した場合は、オペレーションの結果を`Failed`とし、原因を`Failure.phase=Request`で返す。この時点では変更前の実行を停止していない。

サービスの依存関係が循環する構成も受け付けない。たとえば、プラグインAの起動には、Bが提供するサービスが必要になる。Bの起動にも、Aが提供するサービスが必要になる。この場合は両方が相手を待ち、どちらも起動できない。依存先をたどると元のプラグインに戻る、この関係を循環する依存関係と呼ぶ。三つ以上のプラグインを経由して戻る場合も含む。

不足していたサービスの提供元を後から登録するときも、この依存関係を調べる。その登録によってサービスの依存関係が循環する場合は、追加の要求を拒否し、それまでの構成を維持する。

## Operation

`Operation` は一件の変更要求を追跡する。登録の現在の状態を返す `Handle` とは異なり、完了後に別の変更が起きてもこの要求の結果は変わらない。

### 構成の変更と完了の確認

```mbti
pub fn Operation::id(Self) -> OperationId
pub fn Operation::result(Self) -> OperationResult?
pub fn Operation::resumed_from(Self) -> OperationId?
pub async fn Operation::wait(Self, timeout_ms? : Int32) -> OperationResult
```

変更を受け付けると処理が進み始める。`wait()` を呼ぶまで開始を保留するわけではない。ホストはすぐに結果を調べたいときに `operation.result()`、結果が確定するまで待つときに `operation.wait()` を使う。`result()` は未確定なら `None`、確定後は `Some(result)` を返す。

`operation.id()` は要求を区別する。`operation.resumed_from()` は再開元があれば `Some(元のOperationId)`、なければ `None` である。同じ登録に対する要求でも、元の失敗と回復の成功は別々に記録できる。

### OperationResult の読み方

いずれの結果も第1引数は影響を受けた登録の `Array[Snapshot]`。`Failed` の第2引数は今回の `Array[Failure]`、`Cancelled` の第2引数は中止を引き起こした要求の `OperationId` である。[現在のスナップショット](#snapshot-の項目)とは取得した時点が違う。

| 結果を返す条件 | 今回のオペレーションの結果 |
| --- | --- |
| 必要な終了処理が済み、変更の影響を受けるインスタンスがすべて`Active`、`Waiting`、`Removed`になった | `Succeeded`。各インスタンスの状態を返す |
| 起動・実行のエラー後に`retry_stop()`で終了処理だけを完了した | `Succeeded`。インスタンスは終了処理が済んだ`Failed`とし、以前のエラーを残す |
| 今回の変更や再試行でエラーが確定した | `Failed`。今回のエラーと未完了の処理を返す |
| 登録解除・閉鎖の要求により、進行中の変更が中止された | `Cancelled`。中止した時点の状態を返す。終了処理の完了を意味しない |

必須のサービスが足りないときは `Succeeded` の中に `Waiting` が含まれる。提供元が現れるまで `wait()` が戻らないわけではない。後から起動したことを知るには [Runtime.observe](#状態通知の条件) を使う。

終了処理だけを再試行する場合は、以前の起動エラーが残っても、その終了処理が済めば`wait()`は成功を返す。新しい起動へ進む再試行では、その起動の結果まで待つ。続けてどの処理を行うかは、[終了処理を再実行した後の状態](#終了処理を再実行した後の状態)に従う。

### 待ち時間を制限する

`wait(timeout_ms=1000)`のようにミリ秒で待ち時間を指定できる。時間切れは待つことだけを終える。元のオペレーションや終了処理を取り消さず、同じオペレーションで観測を続けられる。

次はホストの非同期処理で、時間切れの後も同じ要求を待つ例である。`timeout_ms` を省略した2回目の待機には期限がない。ここで `update()` などをもう一度呼ぶと、再観測ではなく別の要求になる。

```moonbit
let result = operation.wait(timeout_ms=1000) catch {
  @crystarium.CrystariumError::WaitTimeout => operation.wait()
  error => raise error
}
```

### プラグインからホストに待機を引き継ぐ

```mbti
pub fn Runtime::observe_operation(Self, Operation) -> Operation raise
```

`Operation.wait()`はホスト向けの操作とする。プラグイン内では、次の処理から同じランタイムのオペレーションを待たない。

- 起動処理
- 終了処理
- Crystariumに登録した非同期タスク
- サービスとして提供する関数
- イベントを受け取る関数

プラグインから構成の変更を求める場合は、要求をホストへ渡し、現在の処理から戻る。プラグイン内で作ったオペレーションをホストへ渡す場合、ホストは、そのオペレーションを作ったランタイムの`observe_operation(operation)`で待機できる参照を取得する。別のランタイムでこの操作を行うと`ContractViolation`を返す。ランタイムが管理する呼び出し経路で不正な待機を検出した場合は`ReentrantOperation`を返す。ホストの参照を管理外の経路で持ち込む使い方は、この再入管理の契約に含めない。

終了済みの対象に対する`remove()`と`close()`は、完了済みの結果を返す。失敗したオペレーションの結果は後から成功へ書き換えず、再試行は新しいオペレーションとして記録する。

## Snapshot と状態通知

`Snapshot` は指定した時点の記録である。現在の状態だけが必要ならハンドルから取得し、変化を追いたいときはランタイムに観測関数を登録する。

### 観測できる情報

```mbti
pub fn Handle::snapshot(Self) -> Snapshot
```

`handle.snapshot()`は、呼び出した時点での、そのインスタンスの状態を返す。取得した時点の状態をまとめたこの情報を、ここではスナップショットと呼ぶ。起動を待っている理由や、どのサービスを使っているか、直近のエラーを調べるために使う。

### Snapshot の項目

| フィールド | 型 | 確認できること |
| --- | --- | --- |
| `runtime` / `scope` | `RuntimeId` / `ScopeId` | どのランタイムのどのスコープに登録したか |
| `instance` | `InstanceId` | 登録を識別する。`handle.id()` と照合する |
| `activation` | `ActivationId?` | 一回の実行の識別子。対象の実行が残っていなければ `None` |
| `operation` | `OperationId?` | 関連付けられた直近の要求。進行中かどうかは [Operation.result](#構成の変更と完了の確認) で調べる |
| `state` | `State` | [起動待ちから登録解除までの状態](#状態の名前) |
| `dependencies` | `Array[Selection]` | `key : KeyId` ごとに選んだ `provider : InstanceId?`。実行がなければ空配列 |
| `missing` | `Array[KeyId]` | 起動に足りない必須キー。未提供の任意依存とは区別する |
| `failures` | `Array[Failure]` | 失敗した対象と時点、原因。[失敗の読み方](#失敗した時点を見分ける)を参照 |
| `pending_cleanup` | `Array[RegistrationId]` | まだ完了していない取り消しの識別子。`EffectHandle.id()` と照合する |
| `pending_tasks` | `Int32` | 実行中のタスクや呼び出しなど、終了を待つ処理の件数 |

例えば表示側が `Waiting` なら、`display_handle.snapshot().missing` に `clock.id()` が含まれるかを調べる。`Failed` なら `failures` の `phase` を先に確認する。`pending_tasks` がゼロでも、終了処理が済んだとは限らない。

### 状態通知の条件

```mbti
pub fn Runtime::observe(Self, (StateChange) -> Unit raise) -> Observation
pub fn Runtime::observation_errors(Self) -> Array[Error]
```

```mbti
pub fn Observation::remove(Self) -> Unit
```

`runtime.observe(callback)` は今後の通知を購読する。登録時に現在の全状態を送る操作ではない。起動・停止の進行、不足するキーの変化、変更要求の適用開始を知らせる。`StateChange` の `sequence : Int64` はランタイム内の順序番号、`snapshot : Snapshot` は変化が起きた時点の記録である。

```moonbit
let observation = runtime.observe(change => {
  if change.snapshot.state == @crystarium.State::Waiting {
    println(change.sequence)
  }
})
// ここで登録や更新を行う
observation.remove()
```

同じ状態名でも複数回通知され得る。通知は順序番号で区別する。タスク数や終了関数の登録など、全フィールドの変更が通知されるわけではない。履歴の保存と表示はホストが行う。設定やサービスの値そのものを通知に含めない。

観測関数は同期で短く処理する。例外が起きてもほかの観測関数やプラグインの制御は止まらない。`runtime.observation_errors()` は観測エラーがなければ空配列、あれば直近の1件を返す。`observation.remove()` はその購読だけを解除する。

## Context と終了処理

`Context` は起動関数に渡され、その実行で取得した資源や開始した処理をまとめる。停止後に以前の `ctx` を使い回さない。スコープの閉鎖後なら `Closed`、スコープが開いていても実行が無効なら `StaleContext` になる。

サービスの読み書きには [service / provide](#提供と呼び出し)、通知の送受信には [on_emit / emit など](#イベント)を使う。ここでは、それらの操作を誰がいつ取り消すかを扱う。

### 子の登録と所有者

```mbti
pub fn Context::child_scope(Self) -> Scope raise
pub fn[C] Context::install(Self, Plugin[C], C) -> (Handle, Operation) raise
pub fn[T] Context::publish(Self, ServiceKey[T], T) -> (Handle, Operation) raise
```

| 呼び出し | 登録されるもの | 所有者が終了するとき |
| --- | --- | --- |
| `ctx.child_scope()` | 現在の実行が所有する子スコープ | 子スコープの登録も終了する |
| `ctx.install(plugin, config)` | 子プラグイン。設定の検証は [Scope.install](#scope-への登録) と同じ | 子を停止してから親の終了処理を進める |
| `ctx.publish(key, value)` | `value` を提供する子プラグイン。`T` はキーで決まる | サービスの利用側が参照を解放するまで待って提供を取り消す |

`install` と `publish` が返す `Handle` は子の登録、`Operation` はその登録要求を指す。`with_effect` の内側で呼んだ場合は、そのまとまりに属する。必須依存が不足している子は `Waiting` になる。プラグイン内では[ホストに待機を引き継ぐ](#プラグインからホストに待機を引き継ぐ)。

`provide` と `provide_with` は起動関数が直接受け取ったコンテキストで使う。入れ子の操作や起動後の提供には `publish` または `install` を使う。

### タスクの開始と中断

```mbti
pub fn Context::spawn(Self, async () -> Unit) -> TaskHandle raise
```

```mbti
pub fn TaskHandle::cancel(Self) -> Unit
pub fn TaskHandle::cancel_requested(Self) -> Bool
pub fn TaskHandle::on_cancel(Self, () -> Unit) -> Unit
pub fn TaskHandle::result(Self) -> Completion[Unit]?
pub async fn TaskHandle::wait(Self) -> Completion[Unit]
```

`ctx.spawn(body)` はこの実行と一緒に終了する非同期タスクを開始する。`task.cancel()` は中断を要求するだけで、`task.cancel_requested()` が `true` でも実行中の場合がある。`task.on_cancel(notify)` は要求時に同期で `notify()` を呼ぶ。既に要求済みなら登録時に呼び、要求のないまま完了したタスクには登録しない。

`task.result()` は未完了なら `None`、完了すれば `Some(結果)`。`task.wait()` は実際の終了を待って `Succeeded(())`、`Failed(原因)`、`Cancelled` のいずれかを返す。これはタスクの `Completion[Unit]` であり、構成変更に対する [OperationResult](#operationresult-の読み方) ではない。

次は起動関数内で非同期の `watch()` に中断を求め、終了まで待つ抜粋である。中断できない外部I/Oには、ホストで別途中断方法を用意する。

```moonbit
let task = ctx.spawn(() => watch())
task.cancel()
let outcome = task.wait()
```

`ctx.spawn`が返したタスクの`cancel()`で個別に中断を求めた場合、`ExecutionCancelled`、`AcquisitionCancelled`、`DispatchCancelled`のいずれかを返すタスクは`Cancelled`で完了する。これらの例外を理由にプラグイン全体を失敗させない。中断を求めていないタスクがこれらの例外を返した場合や、それ以外の例外を返した場合は、タスクの失敗として扱う。

### 資源の取得と解放

```mbti
pub async fn[T] Context::acquire(Self, async () -> T, async (T) -> Unit) -> T
pub fn Context::effect(Self, async (CleanupContext) -> Unit) -> EffectHandle raise
```

`ctx.acquire(open, release)` は `open()` が返した値を `release` に渡すよう登録してから、その値を返す。既に取得済みのものや独自の操作には `ctx.effect(dispose)` で終了関数を登録する。次は `open_file()` と `close_file(file)` をアプリケーションが実装した場合の抜粋である。

```moonbit
let file = ctx.acquire(() => open_file(), file => close_file(file))
let flush = ctx.effect(_ => flush_file(file))
```

終了時には後から登録した `flush_file` が先に実行される。失敗すればファイルを開いたままにし、[再試行](#終了処理が残るとき)で書き出しに成功してから閉じる。

ファイルや接続などを非同期に取得する場合は`ctx.acquire`を使う。取得中に停止を求められた場合は、後から取得できてもプラグインへ渡さず、登録された終了処理に渡して閉じる。取得が中断された場合や、停止中に取得が成功した場合、呼び出し元には`AcquisitionCancelled`を返す。取得する関数からエラーを受け取った場合は、その例外をそのまま返す。

取得する関数がエラーやキャンセルを返す場合は、その関数内で開いたファイルや接続などを閉じてから返す。Crystariumに渡されなかったものや、中断する手段がない処理について、Crystariumが自動で発見して終了させることは保証しない。

### CleanupContext

```mbti
pub fn[T] CleanupContext::service(Self, ServiceKey[T]) -> ServiceRef[T] raise
pub fn[T] CleanupContext::optional_service(Self, ServiceKey[T]) -> ServiceRef[T]? raise
```

終了時に呼ぶ関数には、専用の`CleanupContext`を渡す。そのアクティベーションが使っていたサービスの提供元だけを参照でき、新しいタスク、イベントを受け取る関数、提供するサービスは登録できない。通常のコンテキストは停止時に無効になるが、`CleanupContext`では終了処理に必要なサービスを使える。サービスの提供元を新たに探し直すことはない。

### 入れ子の操作と個別の取り消し

```mbti
pub async fn[T] Context::with_effect(Self, async (Self) -> T) -> (T, EffectHandle)
```

```mbti
pub fn EffectHandle::id(Self) -> RegistrationId
pub async fn EffectHandle::dispose(Self) -> Unit
pub fn EffectHandle::unregister(Self) -> Unit raise LifecycleError
```

`effect.id()` は終了処理を示す識別子。`effect.dispose()` は今すぐ取り消して完了を待つ。`effect.unregister()` は終了関数を呼ばずに登録を外すので、別の経路で資源を解放する場合にだけ使う。停止中の解除は `Stopping`、実行中の取り消しの解除は `CleanupInProgress` になる。

次は一時的な購読だけを先に外す例である。`tick` は `EmitKey[String, Unit]`。`dispose()` の後も外側の `ctx` に登録した購読は残る。

```moonbit
let (_, group) = ctx.with_effect(child => {
  ignore(child.on_emit(tick, time => println(time)))
})
group.dispose()
```

`ctx.with_effect(body)`は、親と同じ依存先を持つ子コンテキストを`body`へ渡す。子からのタスク、取得した資源、イベント購読、子プラグイン、サービス経由の可逆な操作は、返るハンドルに属する。親の停止でも、`handle.dispose()`でも取り消せる。成功した取り消しは繰り返さず、同じ処理への並行した要求は進行中の試行の結果を待つ。失敗した取り消しは残り、次の`dispose()`か親の終了処理で再試行する。

取り消しでは購読の公開を止め、タスクへ中断を求める。実際のタスク終了後、登録と逆の順に終了処理を実行する。終了関数から自分自身、または自分の完了を待っている親の`dispose()`を待ってはならない。

`body`が失敗すると、登録済みの操作を取り消してから元の例外を返す。取り消しも失敗した場合は`EffectFailed(元の例外, 終了の例外)`を返し、未完了の取り消しを親に残す。中断された場合も取り消しの完了を待つ。子の取り消し開始後、その子コンテキストから新しい操作は行えない。

## サービスと依存関係

プラグイン同士で値や関数を共有するには、同じ `ServiceKey[T]` を使う。提供側と利用側はキーの識別子を[プラグイン定義](#プラグイン定義と設定)に、実際の読み書きには型付きキーを渡す。

<a id="typed-keys"></a>
### キーと型

```mbti
pub fn[T] ServiceKey::new(String, initial_metadata? : Json, merge? : (Json, Json) -> Json raise) -> Self[T]
pub fn[T] ServiceKey::id(Self[T]) -> KeyId
pub fn[T] ServiceKey::name(Self[T]) -> String
pub fn[T] ServiceKey::realm(Self[T]) -> ServiceRealm[T]
pub fn[T] ServiceKey::metadata(Self[T], Array[Json]) -> Json raise
pub fn[T] ServiceRealm::id(Self[T]) -> RealmId
pub fn[T] ServiceRealm::key(Self[T]) -> KeyId
```

サービスキーを作るときは、提供する値の型を指定する。

```moonbit
let clock : @crystarium.ServiceKey[String] = @crystarium.ServiceKey::new("clock")
```

`clock.name()` は表示名、`clock.id()` は定義で参照する `KeyId` を返す。`clock.realm()` はこのキー用の新しい領域を作り、`realm.id()` で領域、`realm.key()` で対応するキーを識別する。[Scope.isolate](#scope-contract) に同じ領域を渡した場合は、寿命を分けたまま時計だけを共有できる。

`ServiceKey[T]`と、方式ごとの型付きイベントキーを使う。キーを生成すると不透明な識別子が割り当てられ、利用側と提供側は同じキーを共有する。表示名は診断用であり、同じ文字列から別に生成したキーを同じキーとは見なさない。

### 提供と呼び出し

```mbti
pub fn[T] Context::provide(Self, ServiceKey[T], T) -> Unit raise
pub fn[T] Context::provide_with(Self, ServiceKey[T], (ServiceContext) -> T raise) -> Unit raise
pub fn[T] Context::service(Self, ServiceKey[T]) -> ServiceRef[T] raise
pub fn[T] Context::optional_service(Self, ServiceKey[T]) -> ServiceRef[T]? raise
```

```mbti
pub async fn[T, R] ServiceRef::call(Self[T], async (T) -> R) -> R
```

| 呼び出し | 使える条件 | 結果 |
| --- | --- | --- |
| `ctx.provide(key, value)` | 起動関数で宣言済みのキーに値を一度設定する | 起動成功後、各呼び出しで同じ値を渡す |
| `ctx.provide_with(key, factory)` | 同じ条件で、値を作る同期関数を登録する | 呼び出しごとに `ServiceContext` を渡して値を作る |
| `ctx.service(key)` | `required: true` と宣言した依存 | この実行が使う `ServiceRef[T]` |
| `ctx.optional_service(key)` | `required: false` と宣言した依存 | 提供元があれば `Some(参照)`、なければ `None` |
| `ref.call(operation)` | 有効なサービス参照 | 値 `T` に対して非同期処理を行い、その結果 `R` または例外を呼び出し元へ返す |

依存の種類を取り違えたり、未宣言のサービスを提供したりすると `ContractViolation` になる。未宣言のキーは、`optional_service` を使っても `None` にはならない。同じキーの二重設定は `DuplicateValue`。サービスの参照は[依存先の変更](#service-contract)をまたいで使わない。

例えば [時計の利用側](#登録と更新のコード)で `let time = ctx.service(clock).call(value => value)` と書くと、`time` は `String` になる。サービスに関数を渡す場合も、呼び出しは `call` の内側で終える。

サービスの関数を呼ぶときは`ServiceRef.call`を使う。Crystariumは、その呼び出しが終わるまで提供元と呼び出し元の終了を待つ。

コールバックに渡されたサービスの値を保存して、コールバックの外から直接呼ぶ場合、この終了待ちは保証しない。また、コンテキストを保存し、取得元とは別のアクティベーションから使う場合も、Crystariumが使用を拒否したり、その処理の終了を待ったりすることは保証しない。

### サービスの利用条件

```mbti
pub fn ServiceContext::metadata(Self) -> Json raise
```

プラグインの`intercepts`と`Scope.intercept(key, metadata)`は、指定したキーのサービスへ渡す利用条件をJSONで指定する。たとえば、コマンド名に付ける接頭辞をスコープから指定できる。サービス実装は`ServiceContext.metadata()`で合成済みの値を読む。値を共有する`provide`ではなく、呼び出しごとの`provide_with`を使う。

合成順は、キーの `initial_metadata`（既定は `{}`）、プラグインの宣言順、スコープの外側から内側の順とする。`key.metadata(layers)` では、初期値から `layers` の各要素を順に `merge` へ渡した結果を取得できる。既定の合成はJSONオブジェクトの浅い統合で、同名フィールドは後の指定を優先する。オブジェクト以外を統合すると `InvalidMetadata` となる。ネストしたJSONを再帰的に統合する規則ではない。

例えばプラグインが `{"prefix":"dev-","locale":"ja"}`、外側のスコープが `{"prefix":"team-"}`、内側が `{"prefix":"app-"}` と指定した場合、サービスは `{"prefix":"app-","locale":"ja"}` を読む。

サービス作者は`ServiceKey::new`の`initial_metadata`と`merge`を指定し、独自の合成を定められる。`initial_metadata`は単位元、`merge`は結合則を満たす純粋な操作として実装する。この性質は作者の契約であり、Crystariumは任意の関数について証明しない。設定とメタデータは渡した後に直接変更しない。

### 終了処理からも使うサービス

```mbti
pub fn[T] ServiceContext::service(Self, ServiceKey[T]) -> ServiceRef[T] raise
pub fn[T] ServiceContext::optional_service(Self, ServiceKey[T]) -> ServiceRef[T]? raise
pub fn ServiceContext::ensure(Self) -> Unit raise CrystariumError
```

表示プラグインの終了時に、ログサービスを呼んで時刻を記録したいとする。ログプラグインは、記録に必要な時刻を時計サービスから取得する。このように、終了処理からの呼び出しが複数のサービスを経由する場合もある。

このようなサービスは`ctx.provide_with(key, factory)`で提供する。Crystariumは`ServiceRef.call`ごとに`factory`を呼び、サービスを提供するプラグインの依存先を取得する`ServiceContext`を渡す。通常の呼び出しでも、終了処理からの呼び出しでも、同じサービスの実装を使える。値を共有するだけのサービスには`ctx.provide`を使う。

`factory`の型は同期の`(ServiceContext) -> T raise`である。通信などの非同期処理は、`factory`が返すサービス関数の中に書く。`factory`が例外を返した場合は、`ServiceRef.call`の呼び出し元へそのまま伝える。この例外だけで、サービスを提供するプラグインを停止させることはない。

`ServiceContext.service(key)`と`optional_service(key)`は、提供するプラグインが宣言した依存先を取得する。必須・任意の区別は通常のコンテキストと同じである。`effect`でサービス独自の可逆な操作を呼び出し元へ登録できる。タスクの開始、イベントの登録、提供するサービスの追加は、このコンテキストでは行わない。

このコンテキストと、そこから得たサービス参照は、一回の`ServiceRef.call`が戻ると無効になる。保存して後から取得・呼び出しを試みると`StaleContext`を返す。渡されたサービスを使う処理は、`call`のコールバックから戻る前に完了を待つ。

<details>
<summary>ログサービスが時計を使う実装例</summary>

次は、ログプラグインの起動処理に書くコードである。`clock_key`は整数の時刻を提供するキー、`log_key`は`async () -> Int32`のキーとし、プラグイン定義で時計への依存とログの提供を宣言しておく。

```moonbit
ctx.provide_with(log_key, call => {
  let clock = call.service(clock_key)
  () => clock.call(time => time)
})
```

表示プラグインは、終了関数へ渡されるコンテキストでログを呼ぶ。

```moonbit
ignore(ctx.effect(cleanup => {
  let time = cleanup.service(log_key).call(log => log())
  println(time)
}))
```

起動時の`ctx.service(clock_key)`で得た通常の参照を保存して使う実装では、ログプラグインの停止後は呼び出しを拒否する。スコープが開いていれば`StaleContext`、閉鎖を受け付けた後なら`Closed`を返す。終了処理の呼び出しを受けたことだけで、通常の参照が再び有効になることはない。

</details>

### サービス独自の可逆な操作

```mbti
pub fn[T] ServiceContext::effect(Self, () -> (T, async () -> Unit) raise) -> (T, async () -> Unit) raise
```

`ServiceContext.effect(apply)`は、同期の`apply`から`(値, 非同期の取り消し関数)`を受け取り、`(値, 個別の取り消し関数)`を返す。登録先は呼び出し元の副作用である。サービスがさらに別のサービスを呼ぶ場合も、所有者を提供元へ移さない。提供元の依存先を取得する規則は変わらない。

`apply`が途中で失敗する場合、値を返す前に起こした変更は`apply`自身が回復させる。取り消し関数は他の登録を消さず、失敗後の再試行で残る変更を回収できなければならない。終了処理から新しい副作用を登録することは拒否する。サービスが返す関数は`ServiceContext.ensure()`で呼び出しの有効性を確認できる。

[コマンドサービス](#コマンドサービス)はこのAPIで登録と解除を実装する。登録名が異なる操作は導入順を変えても同じコマンド集合になり、一つの利用側を終了しても他のコマンドは残る。共有状態の任意の書き換えや送信済みデータの撤回は、Crystariumが自動で実現する性質ではない。

## イベント

`Context` から型付きキーを共有して、同じ通知先にいるプラグインの受信関数を呼ぶ。全員の結果が必要なら `emit` または `parallel`、途中で打ち切るなら `bail` または `serial`、前後に処理を挟むなら `waterfall` を選ぶ。

### イベントの呼び出し方式

イベントでは、次の方式で登録済みの関数を呼ぶ。

| 方式 | 実行と戻り値 | 失敗時 |
| --- | --- | --- |
| `emit` | 同期の受信関数を登録順に呼ぶ。非同期関数は登録できない | 残りも実行し、失敗を含む `Outcome` の配列を返す |
| `parallel` | 受信関数を並行実行し、すべての終了を待つ。結果の並びは登録順 | 各呼び出しの成功・失敗を集約する |
| `serial` | 非同期の受信関数を登録順に待つ。`Continue`なら続行し、`Stop(value)`で終了する | 最初の失敗で止め、それ以降を呼ばない |
| `bail` | `serial`と同じ打ち切りを同期関数で行う | 最初の失敗で止める |
| `waterfall` | ミドルウェアが`next`を通して後続処理を包み、戻り値を返す | 失敗を呼び出し元へ伝える。下流が実行済みの副作用は巻き戻さない |

### イベントキーと受信関数

イベントキーでは、入力と結果の型を`I`と`O`で指定する。呼び出し方ごとに、異なるキーを使う。次の型は公開APIパッケージ`ktmage/crystarium`から読み込む。`name`は診断用の表示名を表す文字列である。

| 型 | 生成する操作 | 対応する受信関数 |
| --- | --- | --- |
| `EmitKey[I, O]` | `EmitKey::new(name)` | 同期の`(I) -> O raise` |
| `BailKey[I, O]` | `BailKey::new(name)` | 同期の`(I) -> Decision[O] raise` |
| `ParallelKey[I, O]` | `ParallelKey::new(name)` | 非同期の`async (I) -> O` |
| `SerialKey[I, O]` | `SerialKey::new(name)` | 非同期の`async (I) -> Decision[O]` |
| `WaterfallKey[I, O]` | `WaterfallKey::new(name)` | 非同期の`async (I, async (I) -> O) -> O` |

`Decision`は`Continue`または`Stop(value)`を返す型である。`WaterfallKey`で登録する受信関数には、二つ目の引数として、後続を呼ぶ`next`を渡す。呼び出し順と結果は[イベントの呼び出し方式](#イベントの呼び出し方式)に従う。

各キーは `new(name : String)` で作り、`id()` は `KeyId`、`name()` は診断用の `String` を返す。送受信側には同じキーの値を渡す。名前だけが一致する別のキーには届かない。

<details>
<summary>キーの生成、識別子と表示名の取得</summary>

```mbti
pub fn[I, O] EmitKey::new(String) -> Self[I, O]
pub fn[I, O] EmitKey::id(Self[I, O]) -> KeyId
pub fn[I, O] EmitKey::name(Self[I, O]) -> String
pub fn[I, O] BailKey::new(String) -> Self[I, O]
pub fn[I, O] BailKey::id(Self[I, O]) -> KeyId
pub fn[I, O] BailKey::name(Self[I, O]) -> String
pub fn[I, O] ParallelKey::new(String) -> Self[I, O]
pub fn[I, O] ParallelKey::id(Self[I, O]) -> KeyId
pub fn[I, O] ParallelKey::name(Self[I, O]) -> String
pub fn[I, O] SerialKey::new(String) -> Self[I, O]
pub fn[I, O] SerialKey::id(Self[I, O]) -> KeyId
pub fn[I, O] SerialKey::name(Self[I, O]) -> String
pub fn[I, O] WaterfallKey::new(String) -> Self[I, O]
pub fn[I, O] WaterfallKey::id(Self[I, O]) -> KeyId
pub fn[I, O] WaterfallKey::name(Self[I, O]) -> String
```

</details>

### 購読と解除

```mbti
pub fn[I, O] Context::on_emit(Self, EmitKey[I, O], (I) -> O raise, priority? : Int32) -> Subscription raise
pub fn[I, O] Context::on_parallel(Self, ParallelKey[I, O], async (I) -> O, priority? : Int32) -> Subscription raise
pub fn[I, O] Context::on_bail(Self, BailKey[I, O], (I) -> Decision[O] raise, priority? : Int32) -> Subscription raise
pub fn[I, O] Context::on_serial(Self, SerialKey[I, O], async (I) -> Decision[O], priority? : Int32) -> Subscription raise
pub fn[I, O] Context::on_waterfall(Self, WaterfallKey[I, O], async (I, async (I) -> O) -> O, priority? : Int32) -> Subscription raise
```

```mbti
pub fn Subscription::new(() -> Unit) -> Self
pub fn Subscription::remove(Self) -> Unit
```

`ctx.on_emit(key, callback, priority=0)` などの `on_*` は、対応するキーと受信関数を受け付けて `Subscription` を返す。数値が小さい優先度から呼ばれる。[同じ優先度での順序](#event-contract)は登録の時点で決まる。`subscription.remove()` はこの購読だけを外す。外さなかった購読も所有者の停止時に取り消される。

`Subscription::new(remove)` は独自の解除関数を包む。これだけではイベントの購読を登録しない。Crystariumのイベントを購読したいときは `on_*` を使う。

次の `tick` を別々のプラグインで共有する。受信側の起動が完了した後、同じ通知先の送信側が `ctx.emit(tick, "12:00")` を呼ぶと、受信側は時刻を出力する。受信関数がこの一つだけなら結果は `[Success(())]` である。

```moonbit
let tick : @crystarium.EmitKey[String, Unit] = @crystarium.EmitKey::new("tick")
// 受信側の起動関数内
let subscription = ctx.on_emit(tick, time => println(time), priority=0)
```

### イベントを送る

```mbti
pub fn[I, O] Context::emit(Self, EmitKey[I, O], I) -> Array[Outcome[O]] raise
pub async fn[I, O] Context::parallel(Self, ParallelKey[I, O], I) -> Array[Outcome[O]]
pub fn[I, O] Context::bail(Self, BailKey[I, O], I) -> Decision[O] raise
pub async fn[I, O] Context::serial(Self, SerialKey[I, O], I) -> Decision[O]
pub async fn[I, O] Context::waterfall(Self, WaterfallKey[I, O], I, async (I) -> O) -> O
```

送信するプラグインは、自分のコンテキストから、キーに対応する方式の操作を呼ぶ。`input`にはそのキーで定めた型の値を渡す。通知先は、送信元と同じイベントの通知先を共有するスコープに登録された関数である。方式や型の異なるキーは渡せない。

送信は`Starting`または`Active`の間に行える。起動中の送信でも、受け取るのは公開済みの関数だけであり、送信元の未公開の関数は呼ばれない。スコープの閉鎖を受け付けていれば、送信を`Closed`で拒否する。スコープが開いていても、通常のコンテキストが停止で無効になっていれば`StaleContext`を返す。`CleanupContext`にはイベントを送る操作を設けない。

### waterfall の戻り先

`ctx.waterfall(key, input, terminal)`の`terminal`は、その送信で最後に行う関数である。キーには保存せず、送信ごとに必ず渡す。登録済みの関数は入力と`next`を受け取り、続行する場合は`next(input)`を呼ぶ。後続へ渡す入力もキーの型に合わせる。最後まで進むと`terminal(input)`を呼ぶ。途中で`next`を呼ばずに戻った場合は、終端関数も呼ばない。登録済みの関数と終端関数は非同期でもよく、キーで定めた型の値を返す。

`next`を呼んだ関数は、後続から受け取った値を加工して返せる。戻り先は次のとおりである。

| 結果を待つ呼び出し | 受け取る値 |
| --- | --- |
| 登録済みの関数内の`next(input)` | 次の関数が返した値。最後の`next`なら終端関数が返した値 |
| 登録済みの関数があるときの`ctx.waterfall(...)` | 最初に呼ばれた関数が返した値。後続や終端の値をその関数が加工した場合は、加工後の値 |
| 登録済みの関数がないときの`ctx.waterfall(...)` | 終端関数が返した値 |

途中で打ち切った関数の戻り値も、その関数を呼んだ`next`へ返す。最初の関数で打ち切った場合は、送信操作の結果として返す。

非同期の送信では、呼び出し元は戻り値を待って結果を受け取る。呼び出した関数と終端関数は送信中の処理として追跡し、中断の要求と終了待ちの対象に含める。各方式の結果と中断の扱いは、次の規則に従う。

<a id="event-contract"></a>
### イベントの呼び出し規則

イベントキーは、入力・戻り値の型と呼び出し方式を定義時に固定する。以下で使う登録順は、`priority`の昇順、インスタンスの作成順、同じ実行内の受信関数の登録順で決まる。`on_*`の`priority`は省略時に0とする。同じインスタンスの再起動や交換では順番を維持する。解除して登録し直したインスタンスは別の位置になる。`waterfall`のように順序で結果が変わる操作について、任意の並べ替えによる同値性は保証しない。

各方式の基本的な動作と戻り値は、[イベントの呼び出し方式](#イベントの呼び出し方式)に示す。

`serial`と`bail`では、値の真偽ではなく`Continue`と`Stop(value)`で継続を区別する。受信関数がない場合、`emit`と`parallel`は空の成功結果、`serial`と`bail`は`Continue`を返す。`waterfall`は必須の終端関数をそのまま呼ぶ。

`ctx.parallel`、`ctx.serial`、`ctx.waterfall`を含め、送信操作を呼び出し、最初に非同期処理を待つ前に受信関数の一覧を確定する。送信中の受信関数の追加は次回から有効とし、呼び出す前に登録を解除された関数はスキップする。開始済みの非同期コールバックは、登録元のプラグインの停止時にキャンセルと終了待ちの対象になる。

`emit`と`parallel`の報告は、送信を始めた時点の登録順に一要素ずつ保持する。各要素を`Success(value)`、`Failed(error)`、`Cancelled`、`Skipped`で区別し、開始前に解除された受信関数を配列から取り除かない。プラグインの停止で実行が中止された関数には、`Cancelled`を記録する。残る関数についても結果を集める。

### 送信と受信の中断

`serial`と`waterfall`では、開始済みの受信関数がキャンセルされたら`DispatchCancelled`で送信を終え、それ以降を開始しない。非同期の`parallel`、`serial`、`waterfall`では、送信元がキャンセルされると、その送信に属する実行中の処理にも中断を伝える。終了を待ってから、送信元の呼び出しには`ExecutionCancelled`を返す。

イベントの送信中断では、送信元の中断を優先する。中断後に受信関数が返したエラーを、送信元タスクの失敗へ置き換えることはしない。取得関数の例外をそのまま返す`ctx.acquire`とは、この点が異なる。

非同期の受信関数は、内側の送信が返した`DispatchCancelled`をそのまま伝えられる。この例外を受信関数が自分で返した場合も、中断を伝えるものとして扱う。同期の受信関数が返す例外は、種類によらず`DispatchFailed`として発生元と原因を保持する。

`waterfall`では、登録元の停止に伴って実行中の受信関数へ中断を要求した時点で、その一回の送信全体にも中断を伝える。受信関数の終了を待ってから伝えることはしない。中断を求める対象は、その送信内の次の処理である。

- 実行中の後続の関数。
- 実行中の終端関数。
- `next`の完了を待つ前の関数。

それらが終了してから`DispatchCancelled`を返す。同じプラグインの別のタスクや、別の送信は、この中断の対象に含めない。

`waterfall`の`next`は、受け取ったコールバック内で最大1回呼び、呼んだ場合は完了を待つ。呼ばずに戻ることで後続を打ち切れる。2回目は`NextAlreadyCalled`、受信関数が戻った後は`NextAfterReturn`を返す。`next`の完了を待たずに受信関数が戻った場合は、後続に中断を求め、実際の終了を待ってから`NextNotAwaited`を返す。これらの例外も`DispatchFailed`の原因として受信元とともに返す。

これらはCrystariumの型付きAPIである。[Cordisの呼び出し方式](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/cordis-primer.md#dispatch-modes)とは、同期・非同期の区別や失敗の集約などに差がある。

## Loader と構成の更新

ホストが「この登録を交換する」と個別に指示する場合は [Handle](#handle) を使う。必要な登録の一覧を毎回渡して差分を反映したい場合は `Loader` を使う。渡す配列は変更分だけではなく、反映後に残す構成全体である。

### 宣言した構成の反映

```mbti
pub fn Loader::new(Scope) -> Self
pub fn Entry::new(String, Plugin[Json], Json, enabled? : Bool) -> Self
pub async fn Loader::reconcile(Self, Array[Entry]) -> Unit
pub fn Loader::snapshots(Self) -> Array[EntrySnapshot]
pub async fn Loader::close(Self) -> Unit
```

`ktmage/crystarium/loader`の`Loader::new(scope)`に、ホストが管理する開いたスコープを渡す。`reconcile(entries)`は`Entry::new(id, plugin, config, enabled=true)`の配列を受け取り、完了まで待つ。プラグインは`Plugin[Json]`で指定する。空のID、同じ要求内のIDの重複、設定検証の失敗は、構成を変更する前に拒否する。

`id : String` はホストが同じ登録に使い続ける名前、`config : Json` は起動時に渡す設定である。`enabled : Bool` を省略すると `true`。例では、既に作った `plugin : Plugin[Json]` に対して、同じIDで有効から無効へ切り替える。

```moonbit
let loader = @loader.Loader::new(runtime.root())
let entry = @loader.Entry::new("clock", plugin, { "time": "12:00" })
loader.reconcile([entry])
loader.reconcile([{ ..entry, enabled: false }])
let records = loader.snapshots()
loader.close()
```

`snapshots()` は宣言ID順の `Array[EntrySnapshot]` を返す。各要素の `id : String` と `enabled : Bool` は宣言、`instance : Snapshot?` は実際の登録を示す。例の2回目の適用後、`clock` は `enabled: false` で `instance: None`。`reconcile([])` の後なら一覧に残らない。

| 宣言の変化 | 動作 |
| --- | --- |
| ID、定義の同一性、JSON設定、有効状態が同じ | 実行を維持する。配列の並べ替えだけでは再起動しない。ただし有効な登録が `Failed` の場合は交換を試みる |
| 有効な同じIDの定義または設定が変化 | 同じインスタンスで交換する。提供元の実行が変わる利用側も再起動する |
| 新しいIDを有効にする | 登録する。必須のサービスが不足していれば`Waiting`で完了できる |
| 無効にする、またはIDを配列から除く | 終了と登録解除を待つ。無効のIDは宣言として保持する |
| 無効のIDを有効に戻す | 同じ宣言IDの下に新しいインスタンスを作る |

### 適用できなかったとき

エラーの識別には `@loader.LoaderError` を使う。`InvalidEntry(id)` は空または重複した宣言IDである。設定検証の例外も適用前に返る。適用中にオペレーションが成功しなかったときは、`ApplyFailed(id, result)` が失敗の原因に含まれる。ここでの `result` は [OperationResult](#operationresult-の読み方) である。

適用中の失敗では、直前に成功した宣言全体の復元を試みる。`ReconcileFailed(cause, None)`は復元成功、`ReconcileFailed(cause, Some(rollback))`は復元も未完了である。後者では未完了の終了処理を保持し、次の要求で前回の構成の復元から再開する。この回復が再び失敗した場合は`RecoveryFailed(cause)`を返し、新しい構成の適用へ進まない。`snapshots()`で宣言IDと実際の状態を照合できる。

復元は終了と再起動による。途中の状態変化は観測でき、取り消したインスタンスのIDや外部への出力まで元通りになるトランザクションではない。異なるエントリーが提供キーを交換するような変更は、順番によって競合し得るため、いったん無効化した構成を適用してから有効にする。

同じローダーへの要求は直列に処理する。適用開始後は呼び出し元の中断で終了処理を放置しないよう、適用または復元まで待つ。管理するハンドルやスコープを、他の経路で同時に変更しない。`close()` は管理する全エントリーを解除するが、ホストから渡されたスコープ自体は閉じない。成功後は新しい要求を `Closed` で拒否し、再度の `close()` では何もしない。

### コードの読み込みとHMR

```mbti
pub fn Resolver::new(async (ModuleRef) -> Plugin[Json]) -> Self
pub async fn Loader::reload(Self, Array[ModuleEntry], Resolver) -> Unit
```

`loader.reload(entries, resolver)` は `ModuleEntry` の配列を受け取る。`id : String`、`config : Json`、`enabled : Bool` に加えて、プラグイン定義の代わりに `module_ref : ModuleRef` を指定する。`ModuleRef` の `source : String` は読み込む対象、`revision : String` はその版を識別する。ホストは `Resolver::new` に参照から `Plugin[Json]` を返す非同期関数を渡す。Crystariumは必要な定義の解決と検証を済ませてから差分を適用する。準備中の失敗や中断は、現在の実行を停止させない。

同じ`source`と`revision`は同じ定義として再利用する。新しいコードには新しい`revision`を付ける。最後に成功した`reload`で参照する定義だけをキャッシュに残す。無効のエントリーも解決・検証するため、準備するコードの不備を有効化前に検出できる。

コードの取得、変更検知、実行形式への読み込みはホストが受け持つ。Resolverで定義を準備するときは資源を常駐させず、実際の取得はプラグインの起動処理へ置く。Crystariumは任意のJSファイルやWasmバイナリーを直接読み込むアダプターを同梱しない。リビジョンの差分適用、停止、再起動、構成の復元はJSとWasm共通のローダーで行う。

### リビジョンを変える例

[実行環境の準備](#実行環境を準備する)を済ませ、リポジトリ直下で `mise exec -- moon run examples/reload --target js` または `mise exec -- moon run examples/reload --target wasm` を実行する。`examples/reload` は時計の例と同じパッケージに加えて `ktmage/crystarium/loader` を読み込む。

次のコードでは同じ宣言を2回渡した後、版だけを変更する。2回目は表示側を再起動しないため、出力は `v1` と `v2` の2行になる。

```moonbit
///|
async fn main {
  @async_driver.with_driver(driver => {
    let runtime = @crystarium.Runtime::new(driver)
    let loader = @loader.Loader::new(runtime.root())
    let key : @crystarium.ServiceKey[String] = @crystarium.ServiceKey::new(
      "version",
    )
    let display : @crystarium.Plugin[Unit] = @crystarium.Plugin::new(
      (ctx, _) => println(ctx.service(key).call(version => version)),
      requires=[{ key: key.id(), required: true, }],
    )
    ignore(runtime.root().install(display, ()).1.wait())
    let resolver = @loader.Resolver::new(reference => {
      @crystarium.Plugin::new(
        (ctx, _) => ctx.provide(key, reference.revision),
        provides=[key.id()],
      )
    })
    let entry : @loader.ModuleEntry = {
      id: "version-service",
      module_ref: { source: "version", revision: "v1", },
      config: null,
      enabled: true,
    }
    loader.reload([entry], resolver)
    loader.reload([entry], resolver)
    loader.reload(
      [{ ..entry, module_ref: { source: "version", revision: "v2", }, }],
      resolver,
    )
    loader.close()
    ignore(runtime.close().wait())
  })
}
```

## コマンドサービス

`ktmage/crystarium/extensions/commands` は、文字列を受け取って文字列を返す関数を名前で登録する拡張である。コマンドラインの起動や解析は行わない。[呼び出し元の終了時に登録を取り消す](#サービス独自の可逆な操作)サービスの例でもある。

### レジストリの提供

```mbti
pub fn CommandRegistry::new() -> Self
pub fn CommandRegistry::plugin(Self, ServiceKey[Commands]) -> Plugin[Unit]
```

ホストはレジストリごとに登録名を管理する。次は `runtime` のルートでサービスを提供する抜粋である。利用側は同じ `key.id()` を `required: true` で宣言しておく。

```moonbit
let key : @crystarium.ServiceKey[@commands.Commands] = @crystarium.ServiceKey::new("commands")
let registry = @commands.CommandRegistry::new()
let (_, installed) = runtime.root().install(registry.plugin(key), ())
wait_for_change(installed)
```

### コマンドの登録と呼び出し

```mbti
pub fn Commands::register(Self, String, (String) -> String raise) -> (async () -> Unit) raise
pub fn Commands::execute(Self, String, String) -> String raise
pub fn Commands::names(Self) -> Array[String] raise
```

`register(name, run)` は、その登録だけを取り消す非同期関数を返す。利用側の起動関数で以下を実行すると `hello` と表示し、その場で登録を外す。明示的に取り消さなくても、登録した側の終了時に取り消される。

```moonbit
ctx.service(key).call(commands => {
  let remove = commands.register("echo", input => input)
  println(commands.execute("echo", "hello"))
  remove()
})
```

`execute(name, input)` は同期関数 `run(input)` の結果または例外を返す。`register` と `execute` は[利用条件](#サービスの利用条件)に文字列の `prefix` があれば名前の前に付ける。`names()` はレジストリ全体の接頭辞付きの名前を昇順で返す。`prefix` はアクセス制御ではない。

`CommandError` の `DuplicateCommand(name)` は登録済みの名前、`UnknownCommand(name)` は未登録の名前、`InvalidPrefix` は文字列以外の接頭辞を示す。別の登録を削除して回復しようとせず、名前と利用条件を確認する。取り消した後に同名のコマンドが再登録されても、以前の取り消し関数が新しい登録を消すことはない。

## 非同期ドライバー

`Driver` は、ホストの実行環境で非同期処理を開始し、中断を要求し、実際の完了を受け取るための接点である。通常は同梱のアダプターを利用する。

### 標準のドライバーを使う

```mbti
pub async fn[T] with_driver(async (Driver) -> T) -> T
```

`ktmage/crystarium/adapters/async_driver` の `@async_driver.with_driver(body)` は、MoonBitのタスクグループを使うドライバーを `body` に渡し、処理の結果 `T` を返す。ホストは `body` の中で [Runtime](#runtime-と-scope) を作り、戻る前に全体を閉じる。`with_driver` を抜けた後にドライバーを再利用しない。

```moonbit
@async_driver.with_driver(driver => {
  let runtime = @crystarium.Runtime::new(driver)
  // ここでプラグインを登録し、アプリケーションを実行する
  wait_for_change(runtime.close())
})
```

`wait_for_change` は[時計の例](#登録と更新のコード)で定義した関数である。終了処理に失敗したときは、実際のアプリケーションでは[未完了の処理](#終了処理が残るとき)を確認する。

### 実行環境を接続する

```mbti
pub fn Driver::new((async () -> Unit, (Completion[Unit]) -> Unit) -> CancelHandle) -> Self
pub fn Driver::start(Self, async () -> Unit, (Completion[Unit]) -> Unit) -> CancelHandle
pub fn CancelHandle::new(() -> Unit) -> Self
pub fn CancelHandle::cancel(Self) -> Unit
```

1. ホストは `Driver::new(launch)` に同期関数を渡す。Crystariumが `driver.start(body, completed)` を呼ぶと、`launch` は非同期の `body()` を開始し、`CancelHandle::new(cancel)` を返す。
2. `cancel_handle.cancel()` が呼ばれたら、ホストは対象の処理へ中断を伝える。中断を求めたことだけを理由に完了を報告しない。
3. 処理が実際に終了したら `completed` を一度だけ呼ぶ。正常終了は `Completion::Succeeded(())`、例外は `Completion::Failed(error)`、中断して終了した場合は `Completion::Cancelled` を渡す。

完了が通知されなければ、Crystariumはその処理の終了を確認できない。対応する終了処理や交換も先に進めない。[待機期限](#待ち時間を制限する)はホストが結果を待つ時間であり、タスクの強制終了機能ではない。

## プラグイン SDK・ビルド・配布

この節は、プラグイン作者が自分の言語とライブラリでプラグインを書き、ビルドして配布するために、Crystariumが提供する予定の仕組みを定める。現在の0.1.0の開発版には含まれない。サービス、コンテキスト、起動・停止・交換の基本的な動作は、既存の[登録から終了までの流れ](#登録から終了までの流れ)から[実行環境と互換性](#実行環境と互換性)までの節に定める。

リポジトリには、この節の一部を実装した SDK・ビルド・配布の試作が `sdk/` にある。Rust・TypeScript・Python の3言語と、`hybrid`・`wasm-only`・`native-embedded` の3プロファイルを扱い、ワークスペース機能とホスト側の許可リストで権限を制限している。詳細は [日本語 README](https://github.com/ktmage/crystarium/blob/main/sdk/README.ja.md) と [English README](https://github.com/ktmage/crystarium/blob/main/sdk/README.md) を参照。試作は SDK の生成や一般的なアプリ生成を含まず、この節の仕様全体を実装したものではない。

### プラグインの書き方

プラグイン作者は、対応する言語のSDKとサービス契約を使う。サービス契約は、サービスの名前、型付きの入出力、エラー、イベント、利用条件、バージョンを定める。プラグインは、提供するサービス契約と利用するサービス契約を宣言し、SDKはサービス契約から生成される。SDKは型付きのサービス呼び出し、イベント、起動・終了、取り消し、必要な権限の宣言を提供する。

作者は、自分の言語のライブラリを使ってサービスの処理を書く。別のプラグインのサービスを呼び出すときに、相手の言語、実行方式、接続先、直列化の形式、起動順序を書かない。Crystariumは、必要なサービスが揃うまでプラグインの起動を待ち、提供元の停止・交換に合わせて利用側を停止・再起動する。

サービス契約は、提供側と利用側で同じものを使う。利用側は、提供元の言語と実行方式を知らなくても、同じサービス契約のSDKから呼び出せる。提供元の実装言語は、SDKの型とメソッドの意味を変えない。既存のプラグインをそのまま実行する互換層ではない。

### プラグインのパッケージ

プラグインパッケージは、マニフェスト、サービス契約、実行成果物、必要な権限、実行方式をまとめたものである。マニフェストは、少なくとも次の情報を持つ。項目の名前とファイル形式は未決である。

| 項目 | 内容 |
| --- | --- |
| 名前とバージョン | パッケージを識別する名前と、サービス契約・実装のバージョン |
| 提供するサービス | このプラグインが実装するサービス契約とバージョン |
| 利用するサービス | このプラグインが必要とするサービス契約とバージョン |
| 必要な権限 | ファイル、ネットワーク、子プロセスなど、ホストに求める機能 |
| 実行方式 | Wasmコンポーネント、ネイティブホストのどちらで動くか、対応するSDKと必要なランタイム |
| 実行成果物 | コンポーネント本体、ネイティブホストのプログラム、設定や資産 |
| ビルド情報 | 使用したツールチェーンと、サービス契約のバージョン |

### ビルドとテスト

プラグイン作者は、プラグインパッケージをビルドし、ローカルのテストホストで試してから配布する。ビルドとテストの操作は、次の結果を返す。

| 操作 | 入力 | 結果 |
| --- | --- | --- |
| プラグインのビルド | サービス契約、マニフェスト、プラグインのソース | プラグインパッケージ |
| プラグインのテスト | プラグインパッケージ、モックのサービス | 登録・起動・停止・交換のテスト結果 |
| アプリケーションのビルド | 使うプラグイン、配布プロファイル | アプリケーションの成果物 |

プラグインのビルドは、サービス契約からその言語向けのSDKを作り、言語のツールチェーンで実行成果物を作る。実行成果物が宣言したサービス契約を提供し、利用するサービス契約の型と合うことを確かめてから、パッケージを完成させる。Crystariumは言語のコンパイラやパッケージ管理を置き換えず、言語ごとのツールチェーンを呼び出す。

アプリケーションのビルドは、使うプラグインと配布プロファイルを選び、必要なサービス、権限、ホストの機能、実行方式が、そのプロファイルで満たせるかを確かめる。満たせない場合は、どのプラグインと条件が合わないかを返し、成果物を完成させない。

テストホストは、ほかのプラグインの代わりにモックのサービスを渡し、実際のアプリケーションを組み立てずに、登録・起動・停止・交換を確認できるようにする。ビルドとテストの操作名、コマンドライン、エラーの識別子は未決である。

### 配布プロファイル

アプリケーションの成果物は、配布プロファイルによって次の形になる。

| 配布プロファイル | プラグイン | 最終成果物 | 動く場所 | 条件 |
| --- | --- | --- | --- | --- |
| wasm-only | すべてWasmコンポーネント | Crystariumとプラグインをまとめた一つのWasm成果物 | 対応するWasmホスト | すべてのプラグインがWasmコンポーネントで、必要なホストのimportが提供される。ネイティブホストのプラグインは含められない |
| hybrid | Wasmコンポーネントとネイティブホストのプラグイン | Crystariumのホスト、すべてのプラグインの実行成果物、ネイティブホストのランタイムをまとめた一つのバンドル | 対象OS | 対象OSと、ネイティブホストのランタイムが必要。単一のWasm成果物ではない |
| native-embedded | Wasmコンポーネント | CrystariumのホストとWasmコンポーネントをまとめた一つのネイティブ実行ファイル | 対象OS | ホストがWasmコンポーネントを実行する機能を内蔵する。Wasm環境への配布ではない |

SDKの種類によって、ビルドされる実行成果物と選べる配布プロファイルが変わる。次の表は想定する組み合わせの例であり、最初に対応する言語とSDKは未決である。

| SDKの種類 | ビルドされる実行成果物 | 選べる配布プロファイル |
| --- | --- | --- |
| Wasm向けSDK（Rust、MoonBitなど） | Wasmコンポーネント | wasm-only、hybrid、native-embedded |
| Node.js向けSDK（TypeScriptなど） | Node.jsのホストで動く実行成果物 | hybrid |
| Python向けSDK | Pythonのホストで動く実行成果物 | hybrid |

クライアント（CLI、TUI、Web画面）は、アプリケーションの成果物に含まれない。クライアントは、ホストが提供するAPIを通して接続する。

### 単一 Wasm 成果物の条件

一つのWasm成果物は、`.wasm`ファイルとして配布できるが、実行環境そのものではない。Crystariumとプラグインを実行するWasmホストに読み込まれ、ホストが提供するimportを通じて、ファイル、ネットワーク、子プロセスなどを使う。ホストが提供しない機能は使えない。

一つのWasm成果物にできるのは、すべてのプラグインがWasmコンポーネントとしてビルドされ、必要なサービス契約とホストのimportが揃っている場合だけである。Node.jsやPythonのネイティブなライブラリ、GPUを直接使うコード、ネイティブホストでしか動かないSDKのプラグインは含められない。必要な機能がホストにあるかどうかは、アプリケーションのビルド時に確認する。

一つのWasm成果物に静的にまとめた場合、Crystariumの実行中のプラグイン交換・再起動は保証しない。これらが必要な場合は、ホストが複数のWasmコンポーネントを動的に読み込む配布形式を選ぶ。hybridは、そのようなホストとプラグインを一つのバンドルにまとめたものである。CrystariumとプラグインをWasmにまとめても、ホストが提供するOSの機能とクライアントAPIは残る。

### ビルドと実行のエラー

ビルドと実行では、条件を満たさない場合に次のように振る舞う。

| 条件 | 分かる時点 | 振る舞い |
| --- | --- | --- |
| プラグインの実行方式が配布プロファイルと合わない | アプリケーションのビルド時 | 成果物を完成させない |
| 利用するサービス契約の提供元が、選択したプラグインにもホストの機能にもない | アプリケーションのビルド時 | 成果物を完成させない |
| 必要な権限またはホストの機能がない | ビルド時、または起動前 | ビルドでは成果物を完成させず、起動時はプラグインを起動しない |
| サービス契約、プラグイン、Crystariumのバージョンが合わない | ビルド時、または起動前 | 成果物を完成させないか、プラグインを起動しない |
| 利用するサービスがまだ提供されていない | 起動時 | プラグインを待たせ、提供元が起動すると起動する |
| サービス呼び出しの相手が停止した、または通信に失敗した | 呼び出し時 | 呼び出し元にエラーを返す。終了処理は[起動と停止の規則](#起動と停止の規則)に従う |

ビルドの誤りは、どのプラグイン、サービス契約、権限、実行方式、配布プロファイルが条件を満たさないかを示す。サービス契約の記述形式と、ビルド操作のエラー名は未決である。

### 未決事項

- サービス契約の記述形式と、各言語のSDKを生成する方法。
- 最初に対応するSDKの言語と、その後の対応順序。
- ビルドとテストの操作名、コマンドライン、マニフェストとパッケージのファイル形式。
- ネイティブホストとCrystariumの間の通信方法と、サービス、イベント、取り消し、ストリームの受け渡し。
- wasm-onlyで実行中のプラグイン交換と再起動を扱う方法。
- 単一Wasmの対象とするWasmホスト環境と最低バージョン。
- ビルド結果の再現性と、同じ入力から同じ成果物を作れる範囲。
- 各配布プロファイルの実行環境と最低バージョン。

## 起動と停止の規則

登録の状態と、登録に対する[変更要求の結果](#operationresult-の読み方)は別々に変化する。停止では、処理への中断要求と、その処理が実際に終了したという確認を区別する。

<a id="起きること"></a>

<a id="state-contract"></a>
### 状態と完了

状態名と意味は[状態の名前](#状態の名前)に示す。次の図は、登録を保ったまま設定・定義・依存先を変更する場合を示す。矢印はインスタンスの状態の変化を表し、起動と終了はエラーなく完了するものとする。

```mermaid
stateDiagram-v2
    state "起動待ち（Waiting）" as Waiting
    state "起動中（Starting）" as Starting
    state "実行中（Active）" as Active
    state "停止中（Stopping）" as Stopping
    Waiting --> Starting: 必要なサービスが揃う
    Starting --> Active: 起動が完了する
    Active --> Stopping: 設定・定義・依存先が<br/>変わる
    Stopping --> Starting: 終了処理が完了し、必要なサービスが揃う
    Stopping --> Waiting: 終了処理が完了し、必要なサービスが不足する
```

エラーが起きた場合の状態と再実行は、[エラーと回復](#error-contract)に従う。

依存不足だけなら`Waiting`とし、提供元が現れると自動的に再評価する。起動・実行に失敗したインスタンスは、依存元が復帰しただけでは無制限に再試行せず、`retry()`、`update()`または`replace()`を待つ。`retry()`は前の実行と終了処理が残っていれば`StopFailed`で拒否する。終了に失敗していれば先に`retry_stop()`を求め、進行中ならその結果を待つ。

`Removed`になると、そのインスタンスがCrystariumを通じて開始・登録したタスク、関数の呼び出し、イベントの受け取り、子スコープ、終了時に呼ぶ関数はすべて終了している。`runtime.close()`が正常に完了した場合は、すべてのスコープについて同じことを保証する。Crystariumに登録せずホストが実行する処理については、停止を保証しない。

<a id="service-contract"></a>
### 依存先と差し替え

- 必須依存がすべて利用可能になったら起動する。任意依存は欠けていても起動できる。
- 必須・任意のいずれも、取得したサービスの提供元が変わると、依存する側を終了して再評価する。任意依存の未提供から提供への変化も含む。
- 同じサービスの領域で同じキーを複数のインスタンスが提供することは拒否する。
- 依存する側を先に終了し、その後に提供側を終了する。終了中の利用側は、既に確保した提供元を終了処理のために使用できる。
- 交換前の処理がすべて終了するまで、交換先のサービスを公開しない。`Handle.replace`単独では旧定義への自動復帰を行わない。宣言した構成の復元は[ローダー](#宣言した構成の反映)が行う。
- `ServiceRef`は、取得時のアクティベーションだけで使える。終了したアクティベーションからの新しい呼び出しは拒否し、次のアクティベーションへ黙って付け替えない。

### プラグインの起動と終了

起動を完了するには、プラグイン定義で提供すると指定したサービスをすべて用意する。起動中にエラーが起きた場合はサービスを公開せず、開いたファイルや接続などを閉じる終了処理を行う。

イベントを受け取る関数は、`Active`になってから呼び出しの対象になる。起動中に開始したタスクもそのアクティベーションに属し、起動に失敗した場合は終了させる。

宣言していない依存へのアクセスと、宣言していないサービスの提供はエラーにする。サービスの提供元が変わる場合は、アクティベーションを終了して再起動する。実行中のプラグインが、いつの間にか別の提供元を使い始めることはない。

### 変更が重なるとき

いったん停止を始めた実行は、オペレーションが中止されたり、別の要求が対象を引き継いだりしても終了を続ける。終了処理が既に失敗していれば、引き継いだ要求にもその失敗を返し、`retry_stop()`で再開できるようにする。再試行中は「停止中」となり、終了関数が戻るまで完了を返さない。依存するプラグインが終了するまで、提供元は終了処理で使うサービスを保持する。

通常の構成の変更は受け付けた順に適用する。影響範囲が重なる要求は、先の変更の結果が確定するまで待つ。影響範囲が重ならない要求は、先の起動・停止が終わる前でも進められる。登録解除・閉鎖は、[起動中でも終了を求める規則](#起動中に登録解除や閉鎖を求める)に従い、先行する変更の完了を待たずに停止を始める。

### 起動中に登録解除や閉鎖を求める

`handle.remove()`、`scope.close()`、`runtime.close()`を受け付けたら、対象への新しい登録や変更を止め、進行中の起動にも中断を求める。サービスの依存関係に応じた停止の順序は保つ。すでに実行中の終了処理には中断を求めず、その完了を待つ。

これにより完了できなくなった先行オペレーションは、`Cancelled`で確定する。中止の原因となったオペレーションの識別子と、その時点の状態を返す。確定済みの結果は変更しない。閉鎖の範囲外で続行できる処理は続け、中止された要求に属していたことだけを理由に停止しない。

終了を求めたオペレーションは、対象と、先に終了させるべき処理がすべて終わるまで待つ。起動から遅れて成功の通知が届いても、終了対象のサービスを公開しない。終了処理に失敗したら、そのオペレーションは`Failed`を返す。原因となった例外を`Failure`へ記録し、未完了の処理を保持する。

次の図は、起動中の通信が中断に応じ、終了処理も成功する場合を示す。登録の中止と、ランタイムの終了完了は別の結果になる。

```mermaid
sequenceDiagram
    participant H as ホスト
    participant R as Crystarium
    participant P as 起動中のプラグイン
    H->>R: install
    R->>P: 起動処理を開始
    Note over P: 通信の応答を待つ
    H->>R: runtime.close
    R-->>H: installの結果はCancelled
    R->>P: 起動中の処理へ中断を要求
    P-->>R: 中断と終了処理の完了
    R-->>H: closeの完了
```

## エラーと回復

<a id="error-contract"></a>

まず呼び出しが例外で戻ったか、受け付けられた変更が失敗したかを確認する。`Waiting` は依存待ちであり、`WaitTimeout` は待機の時間切れである。どちらも、それだけでは変更の失敗を示さない。

### 失敗した時点を見分ける

要求を受け付けられない場合は、その呼び出しから例外を返す。受け付けた後の失敗は`OperationResult::Failed`で返し、`Failure`に対象、実行の識別子、エラーが起きた処理、原因を含める。状態を取得したときにも、この記録を確認できる。表示メッセージの完全一致は契約に含めない。

`Failure.instance : InstanceId` と `activation : ActivationId?` で対象を絞り、`phase : Phase` と `cause : Error` を調べる。`Request` は変更の適用条件、`Start` は起動、`Run` は実行、`Stop` は終了を表す。`Phase` には `Observe` もあるが、観測関数自身が返した例外は [observation_errors](#状態通知の条件) から取得する。

イベントの `EventFailure` には `runtime`、`scope`、`instance`、`activation`、`key` の各識別子と `cause : Error` が入る。変更要求の `Failure` とは異なり、どの受信側でどのイベントが失敗したかを調べるために使う。

同じ原因でも、拒否する時点によって返し方と残る実行が異なる。

| 検証する時点 | 返し方 | 変更前の実行 |
| --- | --- | --- |
| 要求を受け付ける前 | 呼び出しから例外を返す | そのまま続ける |
| 受け付けた要求の適用を始める前 | `Failed`。`Failure.phase`は`Request` | そのまま続ける |
| 終了後に交換先の定義を反映するとき | `Failed`。`Failure.phase`は`Request` | 終了済み。自動では元へ戻さない |

### 原因と次の操作

`@crystarium.CrystariumError` で判別できるのは `Closed`、`StaleContext`、`InvalidConfig(Error)`、`ContractViolation(String)`、`StopFailed`、`ReentrantOperation`、`WaitTimeout`、`ExecutionCancelled`、`DispatchFailed(EventFailure)` である。例えば待機だけをやめた場合は [WaitTimeout を捕捉する](#待ち時間を制限する)。

以下には、依存関係、イベント、資源取得などに由来する別のエラーや、失敗と間違えやすい状態も含めた。[ローダーの適用失敗](#適用できなかったとき)と[コマンドのエラー](#コマンドの登録と呼び出し)は各パッケージで扱う。

| 条件・分類 | 見える結果・状態 | 回復と保持されるもの |
| --- | --- | --- |
| 設定不正 `InvalidConfig` | 要求を受付拒否 | 設定を直す。稼働中の旧構成を保つ |
| 提供元の重複 `ProviderConflict` | [検証した時点](#失敗した時点を見分ける)に応じ、例外または要求の失敗を返す | [サービスの領域](#scope-contract)または構成を直す。他の登録が確保したキーを奪わない |
| サービスの依存関係が循環する `DependencyCycle` | 要求を拒否し、どのプラグインの依存関係が循環するかを返す | プラグインが必要とするサービスを見直す。停止を始める前の拒否なら、それまでの実行を続ける |
| 必須のサービスが不足する | `Waiting`と不足するキーを返す | 提供元を登録すると自動的に再評価する |
| 宣言違反 `ContractViolation` | 失敗した操作を返す。起動中なら起動失敗として扱う | 定義や呼び出しを修正する。起動中に開いたファイルや接続などは閉じる |
| 起動中のエラー | 状態は`Failed`。`Failure.phase`は`Start` | 終了処理が完了した後に`retry`、`update`または`replace`する |
| `ctx.spawn`で開始したタスクのエラー | その実行を停止し、状態を`Failed`にする。`Failure.phase`は`Run` | 依存する側も停止する。無関係な稼働は保つ |
| イベントのエラー `DispatchFailed(EventFailure)` | 呼び出し方式に応じた失敗結果 | 実行済みの副作用は保持される。イベント失敗だけで自動再実行しない |
| 受信関数の実行中の中断 `DispatchCancelled` | 呼び出し方式に応じたキャンセル結果 | 実行済みの副作用は保持される。再送信は呼び出し元が判断する |
| 終了処理のエラー | 状態は `Failed`、`Failure.phase` は `Stop`。`CleanupFailed(登録ID, 原因)` と `pending_cleanup` を照合する | 同じコンテキストの終了処理は最初の失敗で止める。まだ閉じていないファイルや接続などは保持する |
| 終了の要求による変更の中止 `Cancelled` | 中止された要求の結果と、中止の原因となった要求の識別子 | 終了を求めたオペレーションで完了を待つ。中止された要求の結果は変更しない |
| 取得中の中断 `AcquisitionCancelled` | `ctx.acquire`が値を返さずに終了する | 後から取得できた値も、登録した終了処理で閉じる |
| 非同期イベントの送信元の停止 `ExecutionCancelled` | その送信内の実行が終了してから例外を返す | 再送信するかはアプリケーションが判断する |
| 完了待ちの時間切れ `WaitTimeout` | オペレーションは進行中のまま | 同じオペレーションを再観測する。停止完了や巻き戻しを意味しない |
| 終了済みの参照 `StaleContext` | 新しい操作を拒否 | 現在のアクティベーションで取得し直す。旧参照を次のアクティベーションへ転用しない |
| 閉鎖済み `Closed` | 登録・更新・発行を拒否 | 新しいランタイムまたはスコープを作る |
| 不正な再入 `ReentrantOperation` | Crystariumが呼ぶプラグインの関数から、同じランタイムのオペレーションを待つ操作を拒否 | ホストへ変更要求を渡し、現在の処理が戻ってから行う |
| 未完了の停止 `StopFailed` | 終了が必要な実行が残っている、または変更の再開が必要 | [retry と retry_stop](#起動の再試行と停止の再開)を使い分ける |
| 入れ子の処理と取り消しがともに失敗 `EffectFailed` | 元の例外と取り消しの例外を保持 | 親の終了時に残る取り消しを再試行する |
| メタデータの合成失敗 `InvalidMetadata` | 既定の規則でオブジェクト以外を合成した | [利用条件](#サービスの利用条件)を修正するか、独自の `merge` を定義する |

### 終了処理が残るとき

停止が完了したと確認できないアクティベーションは、次のアクティベーションへ置き換えない。終了処理で使うサービスの提供元も保持する。終了時に呼ぶ関数から例外を受け取った場合、どこまで進んだかは確定できない。その終了処理は未完了として扱う。

プラグイン開発者は、終了時に呼ぶ関数を、途中で失敗しても再実行できるように実装する。同じコンテキストで登録した関数は、登録した順と逆の順で、一つずつ実行する。

再実行するときは、完了済みの関数を呼ばず、失敗した関数から再開する。それより前に取得したファイルや接続などは、再実行の際にも使う可能性があるため、先に閉じない。アプリケーションが行った書き込みや通信を、Crystariumが自動で元に戻すことはない。

### 終了処理を再実行した後の状態

`retry_stop()`の結果は、そのハンドルに関連する変更の状態で決まる。

| 呼び出した時点 | 返す結果 |
| --- | --- |
| 終了の失敗で変更が止まっている | 未完了の終了処理と変更全体を再開する、新しいオペレーション |
| 変更が進行中 | 同じオペレーション。もう一つの再試行は始めない |
| 関連する変更がない | 現在のスナップショットを含む完了済みの`Succeeded`。新しく起動・停止しない |

終了に失敗していた場合、元の失敗結果は残し、再試行の結果には再開元のオペレーションの識別子と、影響するインスタンスを含める。新しい起動へ進む場合、その起動が落ち着くまで待つ。

提供元Pの交換で、先に停止するプラグインCの終了処理が失敗した場合を考える。PとCのどちらのハンドルから`retry_stop()`を呼んでも、同じ交換を再開する。今回のオペレーションは、次の順で処理を進めて結果を返す。

1. Cの未完了の終了処理を再試行する。
2. Pを停止し、新しい定義で起動する。
3. Cを再起動するか、サービスが足りなければ起動待ちにする。

Cだけを終了して、Pの交換を保留したまま成功を返すことはない。

同じ変更を再試行中に、別のハンドルからも`retry_stop()`を呼んだ場合は、進行中の同じオペレーションを返す。失敗した変更の残りがある間は、影響する対象への新しい更新・交換を`StopFailed`で拒否する。登録解除・閉鎖を求めた場合は、その対象の再起動を取りやめ、終了を進める。失敗した対象だけを解除して元の変更を続けられるようになった場合は、残る対象について新しいオペレーションを作って続行する。その識別子は状態通知とスナップショットで取得でき、再開元の失敗結果は変更しない。

次の表は、一緒に止まったプラグイン個別の理由ではなく、再開する変更の目的に適用する。

| 最初に停止を求めた理由 | 終了処理が完了した後 |
| --- | --- |
| 起動中や、Crystariumを通じて開始したタスクでのエラー | 終了処理を完了した`Failed`に戻り、今回のオペレーションは成功を返す。再び起動するには、`retry`などを別に要求する |
| 依存先の変化 | 現在の依存を再評価し、起動または`Waiting`へ進む |
| `update`・`replace` | 受付済みの新しい設定・定義で起動を試す |
| `remove`・スコープまたはランタイムの閉鎖 | 登録解除を完了する |

交換先の起動と、その後の終了処理がともに失敗した場合は、表の「起動中や、Crystariumを通じて開始したタスクでのエラー」を適用する。`retry_stop()`では終了処理だけを再試行し、完了すればインスタンスを`Failed`のまま残して成功を返す。交換要求をきっかけに始めた起動でも、再び起動するには`retry()`などを別に求める。閉鎖オペレーションが終了失敗になった場合は、同じ`close()`の再要求で未完了分の回復を試せる。

## 実行環境と互換性

対象はMoonBitモジュール `ktmage/crystarium` の開発版である。実行環境ごとにI/Oの実装は異なるが、サービスの選択、停止・交換の順序、イベントと変更の結果の読み方は共通である。

### 実行環境と停止

プラグインは、Crystariumを通じて開始したタスクと、ファイルや接続などを閉じる終了処理を登録する。CPU処理はキャンセルを受け取れる実行点を持ち、外部I/Oの中断・終了はホストが提供する手段へ接続する。

JavaScriptの`js`ターゲットではNode.js、WebAssemblyの`wasm`ターゲットではMoonBit付属の`moonrun`を使う。非同期処理には標準ライブラリの`moonbitlang/core/async`を使い、両方で同じ公開APIと非同期処理を検証する。この版はMoonBit 1.0.0-rc2で検証している。`wasm-gc`、native、ブラウザーでのI/Oは検証に含めない。正式版1.0と最低バージョンでの検証は未定である。

非同期処理は[ドライバー](#非同期ドライバー)を介して開始する。環境を替える場合は、同じ[時計の例](#時計プラグインを動かす)と[リビジョン更新](#リビジョンを変える例)の出力に加え、停止した処理が終了してから解放関数を呼ぶことを確認する。

### 保証の範囲

| 観点 | 確認方法と制約 |
| --- | --- |
| 操作の独立性 | [別名のコマンド](#コマンドの登録と呼び出し)を登録し、片方の解除後にもう片方を実行できる。順序に意味があるイベントや外部への送信は、自由に並べ替えたり取り消したりできない |
| 障害の影響 | 失敗したプラグインのサービスを使う側と、所有する子をたどって停止する。依存関係も所有関係もない登録が動き続けることを [Snapshot](#snapshot-の項目) で確認できる |
| 記録と再試行 | 元の要求と再試行の結果を [OperationId](#構成の変更と完了の確認) で区別する。プロセス終了後の履歴はホストが保存する |
| 性能 | 登録数、依存の数、購読数を変え、登録から起動、送信から受信、交換・停止の所要時間と反復時のメモリを測る。サービス自身の処理時間や外部I/Oの待ち時間は別に扱う。保証する上限値は未決である |

### バージョンと配布

ライセンスはMIT。配布方式とリリース間で公開APIの互換性を保つ方針は未決である。SDK・ビルド・配布で定める配布プロファイルも、まだ実装していない計画である。現時点の[実行手順](#実行環境を準備する)はリポジトリに含まれるサンプルを対象とする。

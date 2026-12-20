# 内部仕様書

## 位置づけ

Crystariumを実装・保守する開発者に向けて、コードの分割、各部品が保持するデータ、部品間の呼び出しを定める。Crystariumは、アプリケーションからプラグインの登録や変更を受け付け、必要なサービスに応じて起動と停止を進める。

公開APIはモジュール直下の`crystarium/`に置き、内部エンジンは`internal/engine/`に分ける。公開APIの`Runtime`、`Plugin`、`Context`、`Scope`、`Handle`は、内部エンジンの`Engine`と`ActivationPort`を包み、利用者から見える操作と結果を提供する。以下の内部の説明では、特に断らない限りエンジンの型を中心に記す。

内部の仕事を三つに分ける。

- 登録内容と依存関係を保持する。
- 保持した情報から、次の動作を決める。
- プラグインが実装した関数を実行し、結果を返す。

状態を書き換える処理と、通信などの完了を待つ処理は分ける。プラグインの処理を待っている間も、別の要求や完了の通知を受け付けるためである。

| 接続する相手 | Crystariumが受け取るもの | Crystariumから渡すもの |
| --- | --- | --- |
| Crystariumを組み込むアプリケーション | 使うプラグインの定義と設定、登録・変更・終了の要求 | 登録した対象を操作する値、要求の進行状況と結果 |
| プラグインの実装 | 提供するサービス、イベントや終了時に呼ぶ関数 | 起動時と終了時に使うサービス、起動・終了の呼び出し |
| JavaScriptやWebAssemblyで非同期処理を実行する部品 | 処理の完了とエラーの通知 | 処理の開始、中断、終了を待つ要求 |

プラグインのコードを取得して読み込む処理、認証情報の保管、通信やファイル操作は、アプリケーションやプラグインが実装する。

## 用語

### 機能とプラグイン間のやり取り

| 用語 | 意味 | 例 |
| --- | --- | --- |
| プラグイン | アプリケーションに追加する機能の実装。Crystariumに登録し、個別に起動・停止する | 時計を読む機能を実装した「時計プラグイン」 |
| サービス | プラグインがほかのプラグインへ公開する関数や値 | 時計から現在時刻を取得する関数 |
| イベント | プラグイン間で送る、出来事の通知や処理の依頼。Crystariumが受信関数を呼び出し、送られたデータを渡す | 時計が現在時刻「12:00」を通知し、画面表示が受け取る |
| キー | サービスまたはイベントを識別する値。サービス用とイベント用があり、扱うデータの型も定める | 時刻通知用のclock&#95;tickを、送るコードと受け取るコードで共有する |
| 依存先 | プラグインが使うサービスの提供元 | 時刻を表示するプラグインにとっての、時計プラグイン |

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

スコープの親子関係は、一緒に終了する範囲を表す。サービスの解決には、キーとサービスの領域の組を使う。東京用とロンドン用に時計を分ける場合は、時計キーに異なる領域を指定する。寿命の親子関係、サービスの参照先、選択済みの依存関係は別々に記録する。

### 操作と結果

| 用語 | 意味 | 例 | 対応する識別子 |
| --- | --- | --- | --- |
| コンテキスト | 実行中にサービスやイベントを使い、操作の取り消しを所有者へ登録するオブジェクト。入れ子の操作には、その操作を所有するコンテキストを渡す | 画面表示のコードが、時計サービスを取得するために使う | <code>Context</code> |
| サービスの呼び出し用のコンテキスト | 一回のサービス呼び出しで、提供元の依存先と利用条件を取得し、操作の取り消しを呼び出し元へ登録するオブジェクト。呼び出しが戻ると無効になる | 終了時に呼ばれたログサービスが、時計サービスを取得するために使う | <code>ServiceContext</code> |
| ハンドル | 登録済みの対象を操作するために返される値 | 登録した時計の設定変更や、通知の受け取りの解除に使う | <code>Handle</code> |
| オペレーション | 一件の登録・変更・解除の要求について、進行状況と完了結果を調べるために返される値 | 時計の設定変更を要求した後、その完了を待つために使う | <code>Operation</code> |
| 可逆な副作用 | 登録や資源の取得による変更と、その変更を取り消す処理の組。所有者の終了時、または個別の要求で取り消す |  | <code>EffectHandle</code> |

## コードの構成

### 内部エンジンの分担

`crystarium/`は公開APIを提供し、`internal/engine/`がアプリケーションからの要求とプラグインの起動・停止をつなぐ。次の図は、内部エンジンの部品と呼び出し方向を示す。プラグインの非同期処理が終わると、完了を記録する関数をキューへ渡し、再び次の動作を判断する。

```mermaid
%%{init: {"flowchart": {"wrappingWidth": 360}}}%%
flowchart TB
    Commands["要求の受付と検証<br/>runtime・registration・commands"] -->|変更する関数を渡す| Queue["状態の更新を順に実行<br/>command_queue"]
    Queue -->|再評価を呼ぶ| Scheduling["適用順と起動・停止の進行<br/>scheduling・change_application"]
    Scheduling -->|次の動作を求める| Decision["状態から動作を選ぶ<br/>policy/reconcile"]
    Scheduling -->|実行を予約する| Execution["起動・停止と中断<br/>starting・stopping"]
    Execution -->|完了を記録する関数を渡す| Queue
    Queue -->|完了を記録する関数を呼ぶ| Transitions["結果を状態へ反映<br/>transitions・failures"]
    Scheduling -->|要求の結果を確定する| Operations["完了結果と待機<br/>operations"]
```

図中の名前は`.mbt`ファイルに対応する。何を読むかは、変更したい振る舞いから選べる。

| 変更したいこと | 実装を読む入口 | 確かめるテスト |
| --- | --- | --- |
| 登録と設定の検証 | [runtime.mbt](../internal/engine/runtime.mbt)、[registration.mbt](../internal/engine/registration.mbt) | [install_test.mbt](../tests/integration/install_test.mbt)、[型の検査](../tests/compile_fail/) |
| 変更要求の受付と引き継ぎ | [commands.mbt](../internal/engine/commands.mbt) | [recovery_overlap_test.mbt](../tests/integration/recovery_overlap_test.mbt) |
| 状態の更新と通知の順序 | [command_queue.mbt](../internal/engine/command_queue.mbt) | [command_queue_wbtest.mbt](../internal/engine/command_queue_wbtest.mbt) |
| 現在の状態から次の動作を選ぶ | [policy/reconcile.mbt](../internal/policy/reconcile.mbt) | [reconcile_wbtest.mbt](../internal/policy/reconcile_wbtest.mbt)、[動作の事後条件](../internal/policy/reconcile.mbtp) |
| 複数の変更の進行と、影響する対象の算出 | [scheduling.mbt](../internal/engine/scheduling.mbt)、[change_targets.mbt](../internal/engine/change_targets.mbt) | [concurrency_test.mbt](../tests/integration/concurrency_test.mbt)、[queued_provider_changes_test.mbt](../tests/integration/queued_provider_changes_test.mbt) |
| 起動・中断・終了の実行 | [starting.mbt](../internal/engine/starting.mbt)、[stopping.mbt](../internal/engine/stopping.mbt) | [shutdown_test.mbt](../tests/integration/shutdown_test.mbt)、[execution_boundaries_test.mbt](../tests/integration/execution_boundaries_test.mbt) |
| 完了通知の受け付けと、失敗後の停止 | [transitions.mbt](../internal/engine/transitions.mbt)、[failures.mbt](../internal/engine/failures.mbt) | [transitions_wbtest.mbt](../internal/engine/transitions_wbtest.mbt)、[failures_test.mbt](../tests/integration/failures_test.mbt) |
| 要求の結果と、外から取得する情報 | [operations.mbt](../internal/engine/operations.mbt)、[diagnostics.mbt](../internal/engine/diagnostics.mbt) | [operation_results_test.mbt](../tests/integration/operation_results_test.mbt)、[diagnostics_test.mbt](../tests/integration/diagnostics_test.mbt) |

共有する`Instance`と`Activation`は`state.mbt`、要求の進行を記録する`Change`は`operations.mbt`に定義する。どの記録を誰が更新するかは[状態を変更する場所](#状態を変更する場所)と[記録と変更の担当](#記録と変更の担当)に示す。

### パッケージ間の分担

登録や変更を受け付ける公開入口は`crystarium/`に置き、内部の進行は`internal/engine/`が担当する。内部エンジンは、依存関係、サービスの保持、タスクの終了、イベントの呼び出しを担当するパッケージを使う。各パッケージは、自分が保持する記録を操作する関数を公開する。

| パッケージ | 担当する処理 | 主な型 |
| --- | --- | --- |
| `crystarium/` | 公開APIを提供し、アプリケーションとプラグインの入口になる | `Runtime`、`Plugin[C]`、`Context`、`Scope`、`Handle` |
| `loader/` | 宣言IDごとの構成を比較し、変更と失敗時の復元を進める | `Loader`、`Entry`、`ModuleEntry`、`Resolver` |
| `extensions/commands/` | 呼び出し元が所有するコマンドの登録と解除を実装する | `CommandRegistry`、`Commands` |
| `internal/engine/` | 要求を受け付け、起動・停止を進め、結果を返す | `Engine`、`ActivationPort`、`BoundPlugin`、`Operation` |
| `internal/policy/` | 起動、停止、待機、何もしない、のいずれかを選ぶ | `NextAction` |
| `core/dependency/` | サービスの提供元を探し、停止する順序を求める | `ScopeTree`、`ProviderIndex`、`DependencyGraph` |
| `core/service/` | 型を保って値を公開し、終了処理が使い終わるまで保持する | `ServiceKey[T]`、`ServiceBindings`、`Binding` |
| `core/lifecycle/` | タスクの中断と終了を区別し、登録された終了関数を実行する | `TaskSet`、`EffectScope`、`Driver` |
| `core/event/` | 登録された関数を、イベントの方式に従って呼ぶ | `EventDispatcher`、方式ごとのキー、`Invocation` |
| `core/identity/` | 対象ごとに異なる型の識別子を発行する | `InstanceId`、`ActivationId`など |
| `adapters/async_driver/` | `Driver`契約をMoonBitのタスクグループで実装する | `Driver` |

次の矢印は、パッケージが参照してよい方向を示す。`core/`の四つの担当は、互いを参照しない。`internal/engine/`は`core/`の各ドメインと`internal/policy/`を参照する。`internal/policy/`は他のパッケージを参照しない。`crystarium/`は`internal/engine/`と契約型を参照する。`loader/`と`extensions/commands/`は`crystarium/`だけを参照する。`adapters/async_driver/`は`core/lifecycle/`の`Driver`契約を実装する。非同期処理には標準ライブラリの`moonbitlang/core/async`を使う。

```mermaid
%%{init: {"flowchart": {"wrappingWidth": 360}}}%%
flowchart TD
    Public["crystarium<br/>公開API"] --> Engine["internal/engine<br/>要求と全体の進行"]
    Engine --> Policy["internal/policy<br/>次の動作の判断"]
    Engine --> Dependency["dependency<br/>探索と停止する順序"]
    Engine --> Service["service<br/>値と参照の保持"]
    Engine --> Lifecycle["lifecycle<br/>タスクと終了関数"]
    Engine --> Event["event<br/>受信関数の呼び出し"]
    Engine --> Identity["identity<br/>識別子"]
    Dependency --> Identity
    Service --> Identity
    Lifecycle --> Identity
    Event --> Identity
```

他のパッケージの内部フィールドは`priv`で隠す。公開する配列やマップを通じて内部を書き換えられないよう、状態の取得ではコピーを返す。各パッケージの`moon.pkg`が参照先を定め、[依存方向の検査](../tools/architecture.mbt)が`moon tree`の出力を照合する。

### ファイル配置

以下はCrystariumリポジトリからの相対パスである。公開APIはモジュール直下の`crystarium/`、内部エンジンは`internal/engine/`に置く。内部エンジンでは、受付、判断、状態の変更、非同期関数の実行を別のファイルへ置く。テストは、対象パッケージ内の`*_test.mbt`と`*_wbtest.mbt`、公開APIを組み合わせる`tests/integration/`に置く。操作順序を生成するテストは`tests/sequences/`に分ける。

```text
crystarium/
├ context.mbt                Contextの公開API
├ exports.mbt                契約型の再公開
├ handle.mbt                 Handleの公開API
├ plugin.mbt                 Plugin[C]と設定・宣言の検証
├ runtime.mbt                Runtimeの公開API
└ scope.mbt                  Scopeの公開API
internal/
├ policy/
│ ├ reconcile.mbt            次の動作を選ぶ純粋関数
│ └ reconcile.mbtp           動作ごとの必要十分条件
└ engine/
  ├ runtime.mbt              Engine、Scope、Handleと登録の入口
  ├ registration.mbt         BoundPluginと設定・宣言の検証
  ├ commands.mbt             更新、交換、再試行、解除、閉鎖の受付
  ├ state.mbt                Instance、Activation、状態とエラー
  ├ operations.mbt           ChangeとOperationの結果・完了待ち
  ├ command_queue.mbt        状態の変更と、その後に呼ぶ関数の実行
  ├ reconcile.mbt            公開中のサービスから依存先を解決する
  ├ scheduling.mbt           複数の変更、起動、停止を進める
  ├ change_targets.mbt       サービスの解決先が変わる対象を求める
  ├ change_application.mbt   提供キーの確保と定義の交換
  ├ starting.mbt             参照を確保し、起動処理を開始する
  ├ stopping.mbt             中断を求め、終了処理を開始する
  ├ transitions.mbt          起動・終了の結果を反映する
  ├ failures.mbt             失敗を記録し、必要な停止を求める
  ├ context_factory.mbt      ActivationPort、CleanupContext、ServiceRef
  ├ service_context.mbt      呼び出しごとの依存先の取得とサービスの提供
  ├ service_calls.mbt        サービスの呼び出し、完了待ち、参照の無効化
  ├ context.mbt              サービス・イベント・タスクの操作
  ├ effects.mbt              入れ子の操作、購読と子プラグインの所有
  ├ scopes.mbt               キーの隔離、利用条件、通知先の派生
  └ diagnostics.mbt          状態の取得と変更の通知
core/
├ dependency/
│ ├ scope_tree.mbt           寿命の親、キーの領域、利用条件、通知先
│ ├ providers.mbt            提供予定のキーと提供元
│ ├ graph.mbt                依存先と提供元ごとの利用先
│ ├ resolve.mbt              キーの領域から公開中の提供元を探す
│ ├ cycles.mbt               循環の検出と順序の計算
│ └ stop_order.mbt           間接的な依存と所有を含む停止対象
├ service/
│ ├ key.mbt                  型付きキーと利用条件の合成
│ ├ realm.mbt                キーごとの共有可能な領域
│ ├ bindings.mbt             値の準備、公開、参照の確保と解除
│ └ slots.mbt                提供元の情報と型付き参照
├ lifecycle/
│ ├ driver.mbt               非同期関数の開始・中断・完了通知
│ ├ tasks.mbt                実行中のタスクと終了待ち
│ ├ effects.mbt              終了関数の登録、個別の実行、入れ子の所有
│ ├ cleanup.mbt              逆順の実行と失敗した箇所からの再開
│ └ acquire.mbt              取得と終了関数の登録
├ event/
│ ├ key.mbt                  方式ごとの型付きキー
│ ├ registry.mbt             受信関数の登録、公開、解除
│ ├ dispatch.mbt             結果と非同期関数の実行方法
│ ├ emit.mbt                 同期で全関数を呼ぶ
│ ├ parallel.mbt             並行して呼び、すべての結果を集める
│ ├ serial.mbt               同期・非同期で順に呼び、途中で止める
│ └ waterfall.mbt            nextによる前後の処理と中断の伝達
└ identity/
  ├ identifiers.mbt          再利用しない識別子の発行
  ├ identifiers.mbtp         次の番号と上限の事後条件
  ├ realm.mbt                サービスの領域の識別子
  └ extends.mbt              識別子の比較と表示
```

各パッケージには`moon.pkg`がある。`pkg.generated.mbti`はMoonBitが生成する公開APIの一覧であり、直接編集しない。`extends.mbt`は、ほかのパッケージでも型の比較と表示を公開するために使う。

### 状態を変更する場所

[ControlQueue](../internal/engine/command_queue.mbt)は、ランタイムの状態を変更する同期関数と、その後に実行する関数を別々の配列で保持する。登録の受付、起動・終了の結果、依存する対象の再評価は`Engine.commit`から進める。キューの中で非同期処理の完了を待たない。

`next_action`は渡された状態から次の動作を返し、記録を書き換えない。`Engine.refresh`はその結果を使い、`begin_start`や`begin_stop`を呼ぶ。プラグインのコードと観測関数は、記録の変更を終えてから呼ぶ。観測関数が新しい要求を出した場合も、受付の検証と記録を済ませてから戻り、その要求が起こす通知や起動は後で実行する。

下位パッケージのタスク、終了関数、イベント登録は、各パッケージの同期メソッドで追加・更新する。これらの操作の途中では非同期に待たない。タスクの完了がインスタンスの状態を変える場合は、渡されたコールバックから`Engine.commit`へ戻す。下位パッケージの台帳まで、すべてランタイムのキューで変更する設計ではない。

コアは、MoonBitの非同期処理が同じ実行スレッド上で進む前提で構成する。複数のOSスレッドから同じランタイムへ同時にアクセスするAPIは提供しない。

### 機能をまたぐ処理の組み合わせ方

`internal/engine/`は、アクティベーションを作るときに`EffectScope`と`TaskSet`を用意する。`ActivationPort`には、それらを使う操作を持たせる。`lifecycle/`は`ActivationPort`や`Engine`を参照せず、実行する関数と完了を知らせる関数を受け取る。

イベントの非同期関数にも、実行方法を表す`Invocation`を渡す。ランタイムは、受信関数を登録元のタスクとして記録する実装を渡す。このため、イベントの部品は、タスク管理のパッケージを参照せずに、受信元の停止と連動できる。

`ActivationPort.effects`は、その操作を所有する`EffectScope`を保持する。ルートではアクティベーションのスコープ、`with_effect`では子のスコープを渡す。`ActivationPort`からの取得、タスク、購読、子プラグインの終了処理をここへ登録する。`ActivationPort.publish`は提供専用の子プラグインを作り、依存する実行が終了するまでサービスの解放を待たせる。

`ServiceContext.effect`が受け取る取り消しは、`CallAccess.own`を通じて呼び出し元の`EffectScope`へ登録する。サービスが別のサービスを呼ぶ場合は、元の`CallAccess.own`へ委譲する。提供元の依存関係を使う処理と、副作用を呼び出し元に所有させる処理を分け、`service/`から`internal/engine/`や`lifecycle/`への依存を作らない。

## 保持するデータと状態

### 記録と変更の担当

| 記録 | 保持する場所 | 更新する操作 | 取り除く条件 |
| --- | --- | --- | --- |
| インスタンス | `Engine.instances` | 登録、交換、起動・終了の結果 | 登録解除の完了 |
| 一回の実行 | `Instance.activation` | `begin_start`、`request_stop`、`finish_stop` | 終了処理がすべて完了 |
| 変更中の要求 | `Engine.changes` | 受付、進行、失敗、再試行 | 要求の進行が終わる |
| スコープ | `ScopeTree` | 追加、閉鎖、削除 | 含まれる対象の終了が完了 |
| サービスの値または生成する関数 | キー内のスロットと`ServiceBindings` | 準備、公開、参照の確保と解除 | 提供元が終了し、参照もなくなる |
| イベントの受信関数 | キー内の一覧と`EventDispatcher` | 登録、公開、解除 | 個別解除または登録元の終了 |
| 実行中のタスク | `TaskSet` | 開始前の登録、中断要求、完了通知 | 実際の終了を受信 |
| 終了関数 | `EffectScope` | 登録、実行、成功の記録 | 個別解除または実行の成功 |

`InstanceId`は同じ登録の間変わらない。`ActivationId`は起動するたびに新しくする。完了通知の`ActivationId`を現在の実行と照合する。識別子が異なれば、その通知では状態を変更しない。

### 状態を判断するための情報

状態名に加え、実行の有無、エラーが起きた処理、未完了の終了関数、進行中の変更を保持する。

| 用語 | 意味 | 対応する識別子 |
| --- | --- | --- |
| 起動待ち | 登録は済んでいるが、必要なサービスが揃わず起動を待っている | <code>Waiting</code> |
| 起動中 | 起動時の処理を実行している。提供するサービスはまだ公開していない | <code>Starting</code> |
| 実行中 | 起動が完了し、サービスの提供とイベントの受け取りが有効になっている | <code>Active</code> |
| 停止中 | 新しい呼び出しを受け付けず、実行中の処理と終了処理が完了するのを待っている | <code>Stopping</code> |
| エラー発生 | 起動・実行・停止のいずれかでエラーが起きた。発生した処理と、終了処理が済んだかも返す | <code>Failed</code> |
| 登録解除済み | 登録の解除と終了処理が完了した。再登録すると別のハンドルが返る | <code>Removed</code> |

`Snapshot`は、呼び出した時点のインスタンスの状態をまとめた値である。依存先、不足するキー、エラー、残っている終了関数、実行中のタスク数を含む。配列はコピーを返す。呼び出し元が変更しても内部や完了済みの結果は変わらない。

### 要求の結果と停止対象を分ける

[Change](../internal/engine/operations.mbt)は、一件の変更を進めるための内部記録である。`affected`には、その要求で結果を待つインスタンスを入れる。`stop_targets`には、その変更で終了を求め、適用前に終了を待つインスタンスを入れる。起動した一つが失敗しても、同じ要求に含まれるだけの別のインスタンスを停止させない。新規登録は受付時に自分の`Change`へ関連付け、キューで順番を待つ間に起動を始めない。

停止が必要かは`Activation.normal_valid`、終了処理を開始したかは`Activation.stopping`で判断する。`Engine.refresh`は、通常のコンテキストが無効になった実行をすべて調べる。要求が中止されて`Change.stop_targets`から外れても、開始済みの停止を続ける。終了の順序を決める依存関係は、`finish_stop`まで保持する。

```mermaid
%%{init: {"flowchart": {"wrappingWidth": 360}}}%%
flowchart LR
    Request["変更や解除の要求"] --> Stop["実行へ停止を要求する"]
    Stop --> Activation["Activationに停止の進行と<br/>依存先を記録する"]
    Request --> Change["Changeに変更内容と<br/>待つ対象を記録する"]
    Activation --> Finish["依存する実行の終了後に<br/>自身の終了処理を進める"]
    Finish --> Result["Changeが変更を進め<br/>完了を判定する"]
    Change --> Result
```

`Operation`は、ホストへ返す識別子、再試行の元となった要求、完了結果を持つ。完了した結果は変更しない。終了処理の再試行では新しいオペレーションを作り、同じ`Change`で残る処理を進める。

ランタイムは、進行中または再試行を待つ変更を保持する。各インスタンスが保持する直近の要求は識別子だけであり、その要求に含まれた全インスタンスの結果を保持し続けることはない。すべての過去の操作を履歴として保存することはない。ホストが返された値を保持する場合、その値はホストが使い終わるまで残る。

### 所有と参照先の索引

`ScopeTree`の`parent`と`owner`は寿命の関係に使う。各レコードの`isolation`は`KeyId`から`RealmId`への指定、`intercepts`はキーごとのJSON、`event_scope`は継承した通知先を保持する。`ProviderIndex`は`(RealmId, KeyId)`で予約を管理する。

`ScopeTree.realms(scope, key)`は指定したキーの領域を求める。明示した隔離に達したら探索を打ち切り、未指定ならルートの領域へ到達する。`shadow`を指定したレコードでは固有の領域を候補へ追加し、その外側の候補へ進む。通常の`child`は領域を追加しない。

`resolve`は候補の領域から公開中の提供元を選ぶ。`DependencyGraph.affected_by`も候補の領域を照合するため、寿命の階層が離れた兄弟の利用側を含められる。停止順は選択済みの依存関係と所有関係から求める。利用条件はプラグイン宣言、外側から内側のスコープの順に集め、キーの合成関数へ渡す。

### サービスの型と参照

`ServiceKey[T]`は、型`T`の値を保持するスロットを持つ。`StoredValue[T]`は、提供済みの値か、呼び出しごとに値を作る関数かを区別する。`ServiceBindings`は、それらを公開・非公開にする関数と参照数を管理する関数を保持する。型の異なる値を共通の値型へ変換して、後から型を推測する方法は使わない。

スロットは、`ServiceBindings`ごとの非公開の識別子と、提供した実行の識別子を組にして識別する。同じランタイムの公開IDを渡して別の`ServiceBindings`を作っても、元の管理元が保持する値には触れられない。イベントの登録も、`EventDispatcher`ごとの非公開の識別子で分ける。キーとスコープのIDを共有しただけでは、別の管理元の受信関数を呼べない。

起動時には、宣言した依存先を`Binding`として確保する。終了処理の間も、その参照がある提供元を保持する。`ServiceRef.call`は、呼び出しを利用元と提供元の両方のタスクとして記録する。`CleanupContext`からの呼び出しは、停止する通常のタスクとは分けて待つ。

`ActivationPort.provide_with`は、サービスを作る関数を`ServiceBindings.stage_with`へ登録する。[service_calls.mbt](../internal/engine/service_calls.mbt)は、呼び出すたびに`CallAccess`を作る。この値は、通常の呼び出しか終了時の呼び出しかの区別、有効性、合成済みの利用条件を保持する。呼び出し元へ取り消しを登録する関数も渡す。[service_context.mbt](../internal/engine/service_context.mbt)は、それを提供元のコンテキストと組み合わせ、依存先を取得する`ServiceContext`を作る。

依存するサービスも同じ種類の呼び出しとして追跡する。終了処理からの連鎖では`cleanup_calls`を使い、通常のタスクを再び有効にしない。呼び出しから戻ると`CallAccess`を無効にし、保存されたコンテキストや参照からの新しい操作を拒否する。MoonBitの非同期処理の内部情報に頼って、呼び出し元を自動推測する設計にはしない。

## 処理の流れ

### 登録と起動

次の図は、受付と非同期の起動処理、起動の完了を確定する場所を示す。

```mermaid
sequenceDiagram
    participant H as ホスト
    participant R as Engine
    participant Q as ControlQueue
    participant P as プラグイン
    H->>R: scope.install(plugin, config)
    R->>R: 設定、キーの重複、循環を検証
    R->>Q: 登録と変更対象を記録
    Q->>Q: 依存先を確保し、Startingにする
    Q->>P: キューの外で起動処理を開始
    R-->>H: HandleとOperation
    P-->>Q: 起動の結果を通知
    Q->>Q: 実行の識別子と停止要求を確認
    Q->>Q: サービスとイベントを公開し、Activeにする
    H->>R: operation.wait()
    R-->>H: 対象ごとの状態と結果
```

設定は`Plugin[C]`の検証関数へ渡す。必要なサービスが揃わなければ`Waiting`で結果を返す。起動時に用意すると宣言したサービスが足りなければ、起動の失敗として終了処理へ進む。

### 依存先の変化と交換

`planned_providers`は、変更後の提供キーを反映した索引を作る。キーを他の登録に取られないための予約には、交換前と交換後のキーを含める。一方、循環する依存関係の検証には変更後のキーだけを使い、交換前の提供キーと交換後の依存先を混ぜない。

`future_available`は、必要なサービスが揃う提供元を繰り返し追加し、変更が成功した後に使える提供元を求める。必須のサービスが不足したままの提供元は加えない。`prepare_change`は、その情報でサービスを探し、現在の実行が使う提供元と比較する。提供元が変わる対象を追加したら、それが提供するサービスについても同じ確認を続ける。

提供元が変わるインスタンスを求めたら、それを使うプラグインと、所有する子スコープ内のプラグインをたどる。間接的に影響する対象も、同じ変更の結果を待つ対象へ含める。ただし、すべてをすぐ停止させることはしない。新たな提供元を登録する場合は、公開されて実際に参照先が変わるまで、それまでのプラグインを動かし続ける。

`Engine.refresh`は、変更の途中で公開されたサービスによって参照先が変わると、その対象の停止を同じ`Change`へ追加する。追加した停止と再起動も、元のオペレーションの完了条件に含める。

交換を開始する直前に、定義と提供キーを再検証する。`update`では受付時の定義の識別子を`Change.expected_definition`に保存し、適用直前の定義と照合する。不一致なら停止を始めず、要求の失敗を返す。交換先のキーを確保してから、変更前の実行を停止させる。旧サービスの参照がなくなり、終了処理が済んでから、定義を更新して次の起動を試す。

### 停止の受付と終了処理

停止を受け付けることと、終了関数を呼び始めることを分ける。所有する子や依存する相手の終了待ちで、新しい処理の受付まで遅れないようにする。

| 処理 | 担当 | 起こすこと |
| --- | --- | --- |
| 停止を受け付ける | `request_stop` | 通常のコンテキストを無効にし、サービスとイベントの公開を止める。通常のタスクに中断を求める |
| 終了の順序を調べる | `Engine.refresh` | そのサービスを使う実行と、所有する子の終了を待つ |
| 終了処理を始める | `begin_stop` | 実行中の呼び出しを待ち、登録された終了関数を呼ぶ |
| 終了を確定する | `finish_stop` | 依存先の参照、サービスの値、イベントの登録を解除する |

`EffectScope.cleanup`は通常のタスクが実際に終了するまで待つ。その後、終了関数を登録順と逆に一つずつ呼ぶ。最初に失敗した関数で止め、それより前に登録した関数はまだ呼ばない。成功した関数を一覧から外すため、再試行では残る関数だけを実行できる。

`EffectHandle.dispose`と親の終了は同じ`CleanupEntry`を使う。進行中の`CleanupAttempt`を共有し、後から来た要求はその試行の結果を待つ。再試行では別のレコードを作る。既に待っていた呼び出しには、元の結果を返す。成功すると実行関数を外し、失敗時は残す。

子の`EffectScope`も一つの終了登録として親が所有する。停止要求は子へ先に伝達し、購読の公開停止とタスクの中断を進める。子のタスク数は`pending_tasks`へ再帰的に集計する。子スコープの個別回収では`Scope.close`をホスト用のオペレーションとして待つ。アクティベーション全体の停止時は、ランタイムが所有関係から先に子を停止するため、終了登録から再び閉鎖を要求しない。

`remove`や`close`が先行する変更の一部を取り消す場合、先行オペレーションの結果を中止で確定する。`supersede`は、新しい要求が引き継ぐ対象を古い変更から取り除く。停止の進行はアクティベーションに残るため、この移動によって終了処理が失われることはない。`report_failed_stops`は、実際に終了を待つ対象の既存の終了エラーを新しい`Change`へ記録し、再試行待ちの`Stalled`にする。結果を報告するだけの対象を停止させたり、記録済みのエラーを重複して追加したりはしない。まだ適用していない交換を中止した場合は、その交換内容を終了の要求へ引き継がない。通常の依存先変更や起動の失敗では、順番を待つ後続の要求を残す。一方、閉鎖の範囲外で続けられる実行は、その変更の記録に残して進める。要求の結果が中止になったことだけで、その要求に含まれるすべての実行を止めない。スコープは、含まれるすべてのインスタンスが登録解除されてから削除する。別の要求が終了を引き継いだ場合も、この条件を変えない。

### ファイルや接続の取得中の停止

`EffectScope.acquire`は、取得する非同期関数を実行する前にタスクへ登録する。取得が完了したら、終了関数を登録してから値を返す。呼び出し元が待機を中断した場合も、取得処理の終了まで待ち、通常の例外が返ればその原因を保持して呼び出し元へ返す。停止の要求が届いていた場合は値を返さず、登録した終了関数で閉じる。

取得する関数が値を返す前に失敗した場合、取得途中のファイルや接続を閉じる責任はその関数にある。Crystariumは、まだ受け取っていない値を閉じることはできない。

### イベントの呼び出し

イベントを送ると、キー内の公開中の受信関数から、同じ`event_scope`に属するものを、優先度、安定した`InstanceId`、同じ実行内の登録順で並べる。`begin_start`が`ActivationId`と`InstanceId`の対応を渡すため、再起動で公開時刻が変わっても順番は変わらない。下位の`EventDispatcher`を単独で使い、`set_owner`を登録前に呼んで安定した所有者を指定しない場合は、同じ優先度内で公開順を使う。指定のある登録と混在させた場合は、指定のある登録を先に並べる。非同期の送信では、各キーの`prepare`でこの一覧を確定してから、実行する関数を送信元の`TaskSet.run`へ渡す。タスクの開始を待った後に一覧を取り直さない。送信開始後の追加は次の送信から使う。呼ぶ前に解除された関数は呼ばず、結果の配列を返す方式では`Skipped`を残す。非同期の受信関数は、タスクに登録した後も、実際に関数を呼ぶ直前に登録の有無を確かめる。

非同期の送信は送信元のタスクとして扱い、各受信関数は登録元のタスクとしても扱う。`waterfall`で受信元の停止を求められたら、その受信関数の終了を待つ前に、同じ送信の後続と終端にも中断を求める。中断を求めただけで完了にはせず、実際の終了を待つ。

`next`は一度だけ呼べる。受信関数が戻った後の呼び出しと、`next`の完了を待たないまま戻る使い方を検出する。後続がすでに実行した書き込みなどを元に戻す処理は行わない。

### 宣言した構成の差分適用

`loader/entries.mbt`の`Entry`は宣言ID、`Plugin[Json]`、設定、有効状態を保持する。`loader.mbt`は最後に成功した宣言と、実際のハンドルを別に保持する。IDの検査と全設定の検証後、不要な登録の解除、変更した定義の交換、新規登録を順に行う。変更のないIDはハンドルと実行を維持する。

同じローダーへの要求は`Mutex`で直列化する。適用と復元はキャンセルから保護する。失敗した適用の後は成功済みの宣言を同じ差分処理で適用し直す。終了失敗は`retry_stop`で再開し、成功済みの終了処理を繰り返さない。復元も失敗すると`dirty`を残し、次回は復元を先に行う。復元は実行を作り直すため、停止中の状態や外部への出力は観測できる。

`modules.mbt`は`source`と`revision`をキーに定義を解決する。全件の準備ができるまで実行中の構成を変更しない。成功した`reload`で使う定義だけをキャッシュへ残す。Resolverはホストの実装を受け取るため、JSとWasmで差分適用の規則を共有する。

## 失敗と再実行

| エラーが起きる場所 | 記録する場所 | 続ける処理 |
| --- | --- | --- |
| 設定・登録の検証 | 呼び出し元へ返すエラー | 検証を通った後に再度要求できる |
| 起動・所有タスク | インスタンスと今回の変更 | 依存・所有関係をたどった対象を停止する |
| 終了関数 | アクティベーションと今回の変更 | その失敗を待つ必要のない対象は終了を続ける |
| イベントの受信関数 | `DispatchFailed`内の`EventFailure` | 方式に従って集約または呼び出し元へ返す |
| 観測関数 | ランタイムの直近の観測エラー | 別の観測関数とプラグインの制御を続ける |

終了に失敗すると、`Change`は残る定義や停止対象を保持する。`retry_stop`はその記録へ新しいオペレーションを割り当てる。同じ変更の別のハンドルから再試行を求めても、すでに進行中なら同じオペレーションを返す。

起動・実行のエラーと、終了関数のエラーは別々に保持する。`begin_stop`は再試行でもインスタンスを`Stopping`へ戻し、状態の変化を通知する。変更の適用が済んで停止対象の一覧が空になった場合も、関係する実行の終了前に要求の成功を返さない。

終了関数の再試行だけが成功した場合、インスタンスには元のエラーを残し、今回のオペレーションは成功を返す。再び起動するには、`retry`、`update`、`replace`のいずれかを求める。

`EventFailure`は、エラーを起こした登録元、実行、スコープ、キーと元の例外を含む。送信前にスコープが閉じていた場合の拒否と、受信関数の中で発生したエラーを区別できる。内側の受信関数が返した`DispatchFailed`は、その発生元を保持する。`waterfall`の`next`を二度呼ぶなどの誤りも、受信元を特定できる形に包んで返す。

`TaskSet.spawn`は、中断を要求したタスクが中断を表す例外を返した場合、結果を`Cancelled`にする。例外の判定関数は`ActivationPort.spawn`が渡し、`ExecutionCancelled`、`AcquisitionCancelled`、`DispatchCancelled`を対象にする。中断要求がない場合と、それ以外の例外は失敗として残す。

`TaskSet.run`は、待機側の中断後に内部の処理が終了したら`Cancelled`を返す。イベントの送信元の中断を優先するため、この動作を使う。`EffectScope.acquire`は、取得関数の通常の例外を保持するため、待ち直した結果を直接判定する。

## 実行環境との接続

外部の非同期ライブラリには依存せず、各パッケージが標準ライブラリの`moonbitlang/core/async`を読み込む。`Driver`は、非同期関数と完了通知を受け取り、中断を求めるハンドルを返す。`adapters/async_driver/`は、MoonBitのタスクグループを使ってこの操作を実装する。

起動処理が戻った後も、`EffectScope`が常駐タスクを保持する。個々のタスクのエラーは完了通知へ変換する。タスクグループの一つのエラーを理由に、無関係なプラグインを一律に中断しない。開始前に中断されたタスクは、プラグインの関数を呼び始めない。

| ターゲット | 検証に使う環境 | 検証する範囲 |
| --- | --- | --- |
| `js` | Node.js | コア、実際の非同期ドライバー、公開APIを組み合わせた処理 |
| `wasm` | MoonBit付属の`moonrun` | 同じテストと、同じ完了件数の照合 |

`wasm-gc`、native、ブラウザー固有のI/Oは、この検証に含めない。コードを読み込むホストとの境界は、次の設計に従う。

`Operation.wait`の制限は、プラグインのコンテキストから作られたスコープ・ハンドル・オペレーションに付けた印で判断する。ホストは`Engine.observe_operation`で待機用の参照を得られる。`OperationCell`に記録した生成元のランタイムの識別子を照合し、別のランタイムでは待機制限を解除させない。ホストの参照をプラグインへ直接持ち込む経路まで、実行中のコルーチンから自動検出する仕組みではない。

### コードを読み込むホストの設計

実装済みの境界は`Resolver(ModuleRef) -> Plugin[Json]`である。ファイルの監視と実行形式への読み込みは、ホスト側で実装する。以下はその接続設計であり、ファイルを直接読み込むアダプターを実装・検証済みとするものではない。

| 項目 | JavaScriptホスト | WebAssemblyホスト |
| --- | --- | --- |
| 新しいリビジョンの準備 | リビジョンごとのES moduleを読み込み、公開記述を検証する | ホストが新しいモジュールをコンパイル・生成し、exportとABIを検証する |
| Crystariumへ渡す値 | ホストと同じCrystariumの型・キーを使う`Plugin[Json]`へ変換する | 呼び出しをホストへ転送する`Plugin[Json]`をホスト側で組み立てる |
| モジュール間の識別 | ホストが発行したサービスキーを共有する | 文字列等のプロトコルIDをホストが型付きキーへ対応付ける |
| 古いリビジョンの解放 | 旧実行の終了まで参照を保持し、完了後にホストの参照を外す | 旧実行の終了までモジュールと資源を保持し、完了後に解放する |

[MoonBitのFFI](https://docs.moonbitlang.com/en/latest/language/ffi.html)はバックエンドごとに接続方法を定め、Wasmでは外部とのやり取りをホストが実装する。この条件から、Crystariumの型付きオブジェクトやキーを独立したWasmインスタンスへそのまま渡す方式を採らない。ホスト側で対応を作る設計とする。

HMRのホストは変更を検知したら新しいリビジョンを作り、ビルドとABI検査を終えてから`reload`する。Resolver内の評価ではアプリケーションの登録や通信を開始しない。旧リビジョンの依存先を使う終了処理が終わるまで、旧リビジョンのコードを破棄しない。新しいリビジョンが起動に失敗したときは、ローダーが保持する旧定義で復元する。OSやJavaScriptエンジンがコードの領域を直ちに解放することまでは契約に含めない。

## 性能

`benchmarks/lifecycle/`は、依存を一列につないだ10、50、100個のプラグインを測定する。登録、同期イベント、先頭を別の定義へ交換する操作、全体の閉鎖を分ける。定義の作成時間は登録の測定に含めない。プラグイン内で測った処理時間と、操作全体の経過時間をそれぞれ出力する。差分には、Crystariumの制御だけでなく、非同期ライブラリの待ち時間と計測自体の負荷も含む。

[計測ツール](../tools/measure.mbt)は、両ターゲットで各22件の測定が重複や欠落なく揃い、メモリの測定値が正であることを確認する。ソースのハッシュ、コンパイラー、実行環境、測定日時とともにJSONへ保存する。イベント全体の時間に加えて、送信から最初の受信関数を呼ぶまでの時間を取得する。次のコマンドはCrystariumリポジトリのルートから実行する。

```sh
mise run measure _build/measurement.json
```

上のコマンドは結果を`_build/measurement.json`に保存する。比較用に記録した[測定結果と条件](../benchmarks/results/reference.json)は上書きしない。最適化を有効にしたビルドを各一回測るため、性能の上限や反復測定の平均を示す値ではない。

20ミリ秒の待機を含むプラグインも測り、プラグイン内の経過時間と操作全体の経過時間を分ける。並行した複数の処理を測る場合は、計測した区間に重なりがある。その合計を全体の経過時間から引かない。

各測定は操作の成功と期待する状態を確かめる。全体の閉鎖では、登録した件数すべてが`Removed`になったことも検査する。イベントも全件の成功を確かめ、失敗した場合は測定を中止する。

登録・設定の更新・解除を600回繰り返し、100回ごとにメモリ量を取得する。JavaScriptではGC後のプロセスのヒープ使用量を取得する。WebAssemblyでは、確保した線形メモリの容量を取得する。後者は確保済みの空き領域を含み、生きているオブジェクトだけの使用量ではない。終了した値や登録が台帳に残らないことは、別のテストで検査する。

`Engine.refresh`は、進行のたびにインスタンスと依存関係を調べる。提供元ごとの索引は持つが、再評価全体が変更箇所だけに比例する実装ではない。大きな構成で時間が増える場合は、まずこの探索とグラフの複写を計測する。数値目標は未決である。

## 設定と権限

設定は`Plugin[C]`の型`C`で受け取る。JSON、環境変数、秘密情報の保存方法は、ホストが決める。コアは設定や診断情報を外部へ自動送信しない。

ランタイムやハンドルを持つコードは、その対象へ変更を要求できる。通常のコンテキストでは、一回の実行が使うサービスやイベントを操作する。`CleanupContext`は終了処理用のサービス参照だけを公開し、タスクの追加やサービスの提供はできない。同じプロセスのコードを隔離する仕組みではない。

ライセンスはMITである。対応環境の最低バージョン、配布方式、公開APIの互換性方針は未決である。

## テスト

### 部品の振る舞いと公開範囲

| 場所 | 検証すること |
| --- | --- |
| `core/dependency/*_test.mbt` | キーの領域から提供元を探す。循環する依存関係を拒否する。サービスと所有する子の終了順序を守る |
| `core/service/*_test.mbt` | 型を保って値を扱う。提供元を保持する。別の管理元から参照させない |
| `core/lifecycle/*_test.mbt` | 中断要求と実際の終了、取得中の停止、終了関数の逆順と再試行 |
| `core/event/*_test.mbt` | 五方式の結果、登録後の追加・解除、`next`の制限、中断の伝達 |
| `core/identity/identifiers_wbtest.mbt` | 最後の番号まで発行でき、上限の次は発行しない |
| `internal/policy/reconcile_wbtest.mbt` | 必須サービスの不足、利用側の終了待ち、失敗後の起動抑止 |
| `internal/engine/*_wbtest.mbt` | キューの順序、古い完了通知の無視 |
| `core/*/retention_wbtest.mbt` | 値、登録、インスタンス、変更の記録を繰り返し使った後の保持量 |
| `tests/compile_fail/` | 型を取り違えたコードを拒否する。内部フィールドを隠す。終了処理やサービスの呼び出し用のコンテキストからタスクを追加させない |

`*_test.mbt`は公開操作から、`*_wbtest.mbt`はパッケージ内の記録も使って検証する。コンパイル失敗の検査では、正しい対照コードを先にコンパイルする。失敗コードでは診断の種類・ファイル・行を照合し、別の原因による失敗を成功に数えない。

### 合成の契約と拡張

| テスト | 検証する契約 |
| --- | --- |
| `core/lifecycle/cleanup_test.mbt` | 個別の取り消し、親との競合、失敗の保持、子タスクの終了待ち |
| `core/service/metadata_test.mbt` | 既定の結合則と、サービスが指定する単位元・合成 |
| `tests/integration/realms_test.mbt` | 兄弟間の共有、キーごとの隔離、フォールバックの遮断、利用条件の優先順位 |
| `tests/integration/composition_test.mbt` | 入れ子の回収、失敗時の取り消し、停止時の購読解除、再起動後の順番 |
| `extensions/commands/composition_test.mbt` | 呼び出し元ごとの解除、異なる名前の登録順の交換、重複の拒否、再登録後の古い解除 |
| `loader/reconcile_test.mbt`、`modules_test.mbt` | 変更なしの再適用、部分更新、直列化、復元と再試行、準備失敗時の維持 |

[コマンドのテスト](../extensions/commands/composition_test.mbt)では、同じサービスに`help`と`echo`をどちらから登録しても、`help`の提供元を止めた後に`echo`を実行できることを確かめる。名前が同じ場合は、後の登録が失敗しても先に登録した処理を実行できることを確かめる。

外部コードの読み込みはResolverを差し替えた検査であり、実際のES moduleや別Wasmインスタンスとの接続検証とは区別する。

### コア全体の連携

[tests/integration](../tests/integration/)では、公開APIから登録・交換・停止を行う。処理が通過した箇所と終了してよい時点を`Gate`で制御し、キャンセルの通知と実際の終了を分けて確かめる。完了待ちの時間切れは、`Operation.wait`自体のテストでも扱う。

| テストファイル | 主な条件 |
| --- | --- |
| `install_test.mbt` | 提供元を後から登録する。起動完了後も常駐タスクを保持する |
| `failed_stop_transfer_test.mbt`、`retry_pending_stop_test.mbt` | 終了の失敗を引き継ぎ、再試行した終了関数が戻るまで待つ |
| `cancelled_task_errors_test.mbt` | 中断を表す例外と通常の例外を区別する。取得処理の失敗を保持し、イベント送信の中断を優先する |
| `stop_ownership_test.mbt` | 別の要求が対象を引き継いでも、開始済みの停止を完了する |
| `queued_update_test.mbt` | 待機中に定義が交換された設定更新を適用しない |
| `cleanup_services_test.mbt` | 終了処理からサービスを連鎖して呼ぶ。呼び出し後の参照と通常の参照を無効に保つ |
| `replace_test.mbt` | 終了処理が旧サービスを使う。失敗した交換全体を再開する |
| `provider_changes_test.mbt` | 間接的な依存先まで待つ。近い提供元を優先する。交換先のキーを確保する |
| `scopes_test.mbt` | スコープごとの提供元、任意依存の追加・解除、所有する子の終了順序 |
| `overlapping_stop_test.mbt` | 起動中の解除、部分的な閉鎖、同じ要求内での失敗の分離 |
| `recovery_overlap_test.mbt` | 複数の変更を引き継ぐ。再試行中の更新を拒否する。部分的な解除後に続行する |
| `execution_boundaries_test.mbt` | 開始前の中断、管理元の分離、受信関数を呼ぶ直前の解除、サービス呼び出しの終了待ち |
| `queued_provider_changes_test.mbt` | 登録順を待つ。起動できない提供元で再起動させない。間接的に切り替わる参照先まで待つ |
| `closing_scope_test.mbt` | 閉鎖中に個別解除しても、残る終了処理を待つ |
| `operation_origin_test.mbt` | 別のランタイムで待機制限を解除させない |
| `concurrency_test.mbt` | 独立した要求の進行、重なる要求の順序、適用前の再検証 |
| `shutdown_test.mbt` | 起動中断、終了処理だけの再試行、不正な完了待ちの拒否 |
| `event_*_test.mbt`、`nested_events_test.mbt` | 送信元と受信元の停止、公開の時点、発生元を保つエラー |
| `diagnostics_test.mbt`、`operation_results_test.mbt` | 通知からの要求、結果のコピー、時間切れ、観測エラーの分離 |

### 操作順序の生成

[tests/sequences](../tests/sequences/)は、サービスを使うプラグインの終了処理を待たせ、その間に届く要求の順序を変える。次の5操作を並べ替えた120通りを生成する。同じ順序が重複せず、すべての操作を一度ずつ含むことも検査する。

| 操作 | 対象と動作 |
| --- | --- |
| 更新 | サービスを提供するプラグインの設定を変更する |
| 登録解除 | サービスを提供するプラグインを解除する |
| 再試行 | サービスを使うプラグインの終了処理を再試行する |
| 閉鎖 | 両方のプラグインを含むスコープを閉じる |
| 続行 | 待たせていた終了関数を先へ進める |

最初に要求する変更は、設定の更新と定義の交換の2通りとする。さらに、終了処理が失敗する回数を0回・1回・2回に分け、合計720ケースを実行する。各ケースで指定した回数だけ失敗を起こし、再試行して終了まで進める。すべての操作や非同期処理の順序を網羅するものではなく、この5操作と構成を対象にする。

| ファイル | 担当 |
| --- | --- |
| `orders_test.mbt` | 操作順序の生成と、重複・欠落の検査 |
| `fixture_test.mbt` | サービスの提供元、そのサービスを使うプラグイン、独立したプラグインの登録と検証 |
| `lifecycle_test.mbt` | 変更と失敗の条件を組み合わせ、予定したケース数の完了を確認する |

期待する動作は、外から見える状態とサービスの呼び出しで検査する。終了関数が戻る前に成功を返さず、依存するプラグインが終了するまで提供元を保持する。終了処理では以前と同じ値を取得でき、独立したプラグインは同じ実行を継続する。最後に、解除した対象の終了処理が残っていないことを確かめる。

時間待ちで順序を推測せず、`Gate`で終了関数が進む時点を制御する。失敗時には、最初の変更、失敗回数、操作順序を表示する。同じ入力を同じ順に生成するため、乱数の種を記録せずに再現できる。

### ミューテーションテスト

変異の生成とテストにはMoonBit製の[turtles](https://github.com/gpui-mbt/turtles.mbt)を使う。[mise.toml](../mise.toml)でバージョンを固定し、[turtles.toml](../turtles.toml)で実行例、ベンチマーク、試作コード、検証ツール、テストとその補助コードを変異の対象から外す。テストの実行範囲はモジュール全体のままとする。

CIでは実行時間を抑えるため、JSとWasmで次の2組だけを検査する。候補は実装から生成する。次のコマンドではテストを実行せずに候補を確認できる。

```sh
mise exec -- turtles --target js --file core/identity/identifiers.mbt --operators boundary --list
mise exec -- turtles --target js --file loader/entries.mbt --operators boolean --list
```

| 実装 | 変異 | テストで検出する違い |
| --- | --- | --- |
| [識別子の上限判定](../core/identity/identifiers.mbt) | `boundary`：`<`を`<=`に変える | 上限に達しても次の番号を発行してしまう |
| [ローダーの差分判定](../loader/entries.mbt) | `boolean`：`&&`を一か所ずつ`\|\|`に変える | 設定や有効状態が変わったエントリーを変更なしと扱ってしまう |

[検査ツール](../tools/mutations.mbt)は、毎回新しい出力先でJSONを受け取る。各組で候補が1件以上あり、選択した全件について今回のテストの失敗による`KILLED`が記録された場合だけ成功とする。未完了、時間切れ、ビルドできない変異、結果の再利用はいずれも成功に数えない。調査用のレポートは`_build/turtles-<target>/<operator>/report.json`に残す。

検出率は選んだ範囲だけの値である。特定の関数呼び出しや配列のコピーを削除する変異は生成しない。終了待ちやロールバックなどの動作は通常の回帰テストで検査する。別の箇所を調べるときは、`--file`と`--operators`を変更して`--list`で候補を確認した後、`--list`を外して実行する。`SURVIVED`はテストが通った変異を示す。動作の違いが現れる入力を探し、必要ならテストを追加する。

### 形式証明

[MoonBitの形式検証機能](https://docs.moonbitlang.com/en/stable/language/verification.html)を使い、`moon prove`で本番関数の契約と、操作の取り消しに関する性質を検査する。

#### 本番関数の契約

次の2関数は実装に直接`proof_ensure`を付け、入力に事前条件を置かずに証明する。

| 本番関数 | 証明する性質 |
| --- | --- |
| [next_action](../internal/policy/reconcile.mbt) | [動作の条件](../internal/policy/reconcile.mbtp)を9個の真偽値の全組み合わせで満たす。実行があり、停止要求があり、停止中でも利用側の終了待ちでもない場合に限り停止を選ぶ。実行がなく、登録済みで失敗がなく起動が許可されている場合、必須サービスが揃えば起動を選び、不足していてまだ待機中でなければ待機を選ぶ。それ以外は何もしない。 |
| [successor](../core/identity/identifiers.mbt) | [番号の条件](../core/identity/identifiers.mbtp)をすべての`Int64`入力で満たす。上限未満では元より大きい次の整数を返し、上限では`None`を返す。 |

`Engine.refresh`が引数を正しく組み立てること、非同期処理が必ず終了すること、共有カウンターへの書き戻しは証明の対象外である。実行時の連携は部品テスト、結合テスト、操作順序のテストで確認する。

#### 操作の取り消し

[Context Paradigm](https://arxiv.org/pdf/2608.25512v1)のうち、操作を記録して後から取り消す部分を[履歴のモデル](../tests/context_paradigm/history.mbt)で扱う。1件の記録は操作`f`と、そのときに得た取り消し`g`の組である。状態の型も操作の件数も固定しない。

| 対応箇所 | 証明すること |
| --- | --- |
| [定理7、11ページ](https://arxiv.org/pdf/2608.25512v1#page=11) | [track](../tests/context_paradigm/recovery.mbtp)：操作直前の状態を`x`とする。`g(f(x)) == x`なら、新しく1件を記録しても、全部取り消したときの戻り先は変わらない。ほかの状態で同じ`g`が使える必要はない。 |
| [定理16、15ページ](https://arxiv.org/pdf/2608.25512v1#page=15) | [recover](../tests/context_paradigm/recovery.mbtp)：各記録がこの条件を満たせば、最後の1件を取り消すとその直前の状態に戻る。残った履歴に同じ手順を繰り返せば、最初の状態に戻る。 |
| [定理43、28ページ](https://arxiv.org/pdf/2608.25512v1#page=28) | [undo_only_selectedとrecover_in_any_order](../tests/context_paradigm/independence.mbtp)：先の取り消しと、後の操作やその取り消しを入れ替えても結果が変わらないなら、どの1件を取り消しても、その1件だけを省いた状態になる。残りも同じ条件を満たすので、任意の順序で最初の状態に戻せる。 |

最後の証明では、残っている履歴の末尾から数えて何件目を取り消すかを`Pick`で指定する。範囲外なら何もせず、`Finish`なら残りを逆順に取り消す。すでに記録した取り消しを使うので、別の順序でプラグインを起動し直しても同じ処理が登録されるとは仮定しない。

[コマンドのモデル](../tests/context_paradigm/commands.mbtp)では、同じサービスの登録表を任意の名前で引いた結果を、空きか登録番号で表す。名前は接頭辞を付けた後のものとし、登録番号は操作ごとに固定する。空きへの登録は解除で元に戻る。名前が違えば登録と解除を入れ替えても結果は変わらない。同じ名前なら先の登録が残り、再登録で番号が変われば古い解除は効かない。

本体では[終了処理を末尾に追加](../core/lifecycle/effects.mbt)し、[停止時に末尾から実行](../core/lifecycle/cleanup.mbt)する。[コマンドの解除](../extensions/commands/commands.mbt)は名前と登録番号が一致したときだけエントリーを削除する。モデルは非同期処理の競合や失敗、登録番号の採番、ハンドラーの動作、任意のプラグイン同士の独立性までは証明しない。

#### 証明の実行漏れの検出

[証明結果の検査](../tools/proofs.mbt)では、毎回空の出力先で証明を実行する。証明設定が外れてパッケージが省略されてもコマンドが成功することがあるため、`core/identity`、`internal/policy`、`tests/context_paradigm`の結果を個別に読む。結果がない場合、証明が0件の場合、未証明の条件が残る場合はいずれも失敗とする。

### 検査の実行

Crystariumリポジトリのルートから実行する。次の手順はCIと同じApple Silicon搭載のmacOS用である。初回はmiseでMoonBit、Node.js、actionlint、turtles、Z3を導入し、依存パッケージを取得する。Z3は公式の配布物から導入し、`moon prove`だけで使う。

```sh
mise install
mise exec -- moon update
```

変異と証明だけを確認する場合は、次のコマンドを使う。

```sh
mise run mutate js
mise run mutate wasm
mise run prove
```

CIと同じ検査をすべて実行するには、次のコマンドを使う。

```sh
mise run ci js
mise run ci wasm
```

[miseの`ci`タスク](../mise.toml)は、次の検査を上から順に実行し、失敗した時点で停止する。[検証ツール](../tools/)は本体と別のMoonBitモジュールとし、JSターゲットでNode.jsの標準ライブラリを使ってコマンドの実行とファイルの読み書きを行う。

| 検査 | 実行するコマンドまたはファイル |
| --- | --- |
| MoonBitの整形 | `moon fmt --check`、`moon -C tools fmt --check` |
| ワークフローの構文 | `actionlint` |
| 検証ツールのテスト | `moon -C tools test --deny-warn`、`node --test tools/build_docs.test.js` |
| パッケージ間の依存方向 | [architecture.mbt](../tools/architecture.mbt) |
| 実装と型宣言の一致 | [interfaces.mbt](../tools/interfaces.mbt)が一時コピーで両モジュールの`moon info --frozen`を実行し、`pkg.generated.mbti`の一覧と内容を照合する |
| 公開API・実行例と外部仕様書の一致、生成ページの差分 | `node tools/build_docs.js --check` |
| 形式証明 | [proofs.mbt](../tools/proofs.mbt)。ターゲットに依存しないためJSジョブで一度だけ実行する |
| 指定したターゲットのテスト | [test_counts.mbt](../tools/test_counts.mbt) |
| 型の誤用を拒否すること | [compile_fail.mbt](../tools/compile_fail.mbt) |
| 指定したターゲットのミューテーションテスト | [mutations.mbt](../tools/mutations.mbt) |
| 時計とリビジョン更新の例 | `moon run examples/clock`、`moon run examples/reload` |

通常のテストでは`moon test --outline`で予定件数を取得し、完了件数と成功件数を照合する。操作順序のテストは、各テスト内でもケース数を照合する。

[.github/workflows/ci.yml](../.github/workflows/ci.yml)は、Crystariumリポジトリへのpush、プルリクエスト、手動実行で動く。macOSのApple Silicon環境でJS・Wasmを別々のジョブにし、一方の失敗でも他方の結果を取得する。ジョブの上限時間は15分とする。

実行環境はCrystariumの`mise.toml`で管理する。Crystal Harness直下の同名ファイルは、そのシンボリックリンクである。依存パッケージを`moon update`で取得した後、ローカルと同じ`mise run ci`にターゲットを渡す。

依存方向の検査では、`moon tree --package --json --target <target>`で得たグラフから、本体のモジュール内で`source`を含む依存を取り出す。テスト専用の依存は除き、製品コードとテストの両方が使う依存は検査する。[検査のテスト](../tools/architecture_wbtest.mbt)で依存先の制約と対象の選び方を確かめる。

外部の通信先、ファイルシステム固有の制限、ブラウザーや別の非同期ドライバーは、組み込む環境ごとに追加で検証する。

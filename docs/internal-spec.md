# 内部仕様書

## 位置づけ

Crystariumを実装・保守する開発者に向けて、コードの分割、各部品が保持するデータ、部品間の呼び出しを定める。Crystariumは、アプリケーションからプラグインの登録や変更を受け付け、必要なサービスに応じて起動と停止を進める。

公開境界は WIT で、MoonBit の実装 API は `internal/core/` に置き、内部エンジンは `internal/engine/` に分ける。実装 API の `Runtime`、`Plugin`、`Context`、`Scope`、`Handle` は、内部エンジンの `Engine` と `ActivationPort` を包み、WIT アダプタから使う操作と結果を提供する。以下の内部の説明では、特に断らない限りエンジンの型を中心に記す。

Wasm Component と WIT の境界への移行を進めている。Crystarium のコアを Wasm Component として公開し、ホストランタイムとプラグインの境界、およびコアとホストランタイムの境界を WIT で定める。MoonBit の実装パッケージは internal の下に置き、コアのターゲットは wasm だけにした。sdk/、poc/wasm-plugins/、examples/、旧 MoonBit テストと旧検証ツールは削除した。以下の現在の実装の説明と、後述の「Wasm Component と WIT」を区別して読む。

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

### Wasm Component と WIT

| 用語 | 意味 | 例 | 対応する識別子 |
| --- | --- | --- | --- |
| WIT | WebAssembly Component のインターフェイス定義。サービス、イベント、ライフサイクルの契約をパッケージとバージョン付きで書く | `crystarium:clock@0.1.0` |  |
| Wasm Component | WIT の interface を実装した Wasm のバイナリ | 時計プラグインの `plugin.wasm` |  |
| コア | Crystarium のうち、依存解決、起動・停止、サービスの対応、イベントの配信順序、取り消しの順序と契機を持つ Wasm Component |  |  |
| ホストランタイム | ホストのうち、Component の instantiate、import のリンク、OS 機能の提供、サンドボックス、コアが指定した呼び出しの実行を担当する部分。Crystarium の判断を決めない |  |  |
| プラグイン定義 | ホストランタイムが WIT のリソースとして作り、所有するプラグインの定義。コアは借用して読む。安定した同一性、提供・利用するサービス、ライフサイクル、イベントの import と export を持つ |  |  |
| プラグイン向けコンテキスト | コアが WIT で export し、ホストランタイムがプラグインの import にリンクする interface |  |  |
| service resource | サービス操作を持つ WIT のリソース。provider が consumer の service 取得ごとに作る |  |  |
| service context | コアが service resource ごとに作る、利用条件の層を持つ WIT のリソース |  |  |
| event contract | emitter interface、handler interface、subscribe interface をまとめたイベントの WIT 契約 |  |  |
| subscription | イベントの購読を表すホスト実装の WIT リソース。プラグインが所有し、drop で解除する |  |  |

## コードの構成

### 内部エンジンの分担

`internal/core/`は実装APIを提供し、`internal/engine/`がWITアダプタからの要求とプラグインの起動・停止をつなぐ。次の図は、内部エンジンの部品と呼び出し方向を示す。プラグインの非同期処理が終わると、完了を記録する関数をキューへ渡し、再び次の動作を判断する。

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

| 変更したいこと | 実装を読む入口 |
| --- | --- |
| 登録と設定の検証 | [runtime.mbt](../internal/engine/runtime.mbt)、[registration.mbt](../internal/engine/registration.mbt) |
| 変更要求の受付と引き継ぎ | [commands.mbt](../internal/engine/commands.mbt) |
| 状態の更新と通知の順序 | [command_queue.mbt](../internal/engine/command_queue.mbt) |
| 現在の状態から次の動作を選ぶ | [policy/reconcile.mbt](../internal/policy/reconcile.mbt) |
| 複数の変更の進行と、影響する対象の算出 | [scheduling.mbt](../internal/engine/scheduling.mbt)、[change_targets.mbt](../internal/engine/change_targets.mbt) |
| 起動・中断・終了の実行 | [starting.mbt](../internal/engine/starting.mbt)、[stopping.mbt](../internal/engine/stopping.mbt) |
| 完了通知の受け付けと、失敗後の停止 | [transitions.mbt](../internal/engine/transitions.mbt)、[failures.mbt](../internal/engine/failures.mbt) |
| 要求の結果と、外から取得する情報 | [operations.mbt](../internal/engine/operations.mbt)、[diagnostics.mbt](../internal/engine/diagnostics.mbt) |

共有する`Instance`と`Activation`は`state.mbt`、要求の進行を記録する`Change`は`operations.mbt`に定義する。どの記録を誰が更新するかは[状態を変更する場所](#状態を変更する場所)と[記録と変更の担当](#記録と変更の担当)に示す。

### パッケージ間の分担

登録や変更を受け付ける公開入口は`crystarium/`に置き、内部の進行は`internal/engine/`が担当する。内部エンジンは、依存関係、サービスの保持、タスクの終了、イベントの呼び出しを担当するパッケージを使う。各パッケージは、自分が保持する記録を操作する関数を公開する。

| パッケージ | 担当する処理 | 主な型 |
| --- | --- | --- |
| `internal/core/` | MoonBit の実装 API を提供し、WIT のアダプタとローダーが使う | `Runtime`、`Plugin[C]`、`Context`、`Scope`、`Handle` |
| `internal/loader/` | 宣言IDごとの構成を比較し、変更と失敗時の復元を進める | `Loader`、`Entry`、`ModuleEntry`、`Resolver` |
| `internal/engine/` | 要求を受け付け、起動・停止を進め、結果を返す | `Engine`、`ActivationPort`、`BoundPlugin`、`Operation` |
| `internal/policy/` | 起動、停止、待機、何もしない、のいずれかを選ぶ | `NextAction` |
| `core/dependency/` | サービスの提供元を探し、停止する順序を求める | `ScopeTree`、`ProviderIndex`、`DependencyGraph` |
| `core/service/` | 型を保って値を公開し、終了処理が使い終わるまで保持する | `ServiceKey[T]`、`ServiceBindings`、`Binding` |
| `core/lifecycle/` | タスクの中断と終了を区別し、登録された終了関数を実行する | `TaskSet`、`EffectScope`、`Driver` |
| `core/event/` | 登録された関数を、イベントの方式に従って呼ぶ | `EventDispatcher`、方式ごとのキー、`Invocation` |
| `core/identity/` | 対象ごとに異なる型の識別子を発行する | `InstanceId`、`ActivationId`など |

次の矢印は、パッケージが参照してよい方向を示す。`core/`の四つの担当は、互いを参照しない。`internal/engine/`は`core/`の各ドメインと`internal/policy/`を参照する。`internal/policy/`は他のパッケージを参照しない。`internal/core/`は`internal/engine/`と契約型を参照する。`internal/loader/`は`internal/core/`だけを参照する。WIT のアダプタは`internal/core/`、`internal/loader/`、`internal/engine/`を参照する。非同期処理には WIT から生成した`component/async-core`を使う。

```mermaid
%%{init: {"flowchart": {"wrappingWidth": 360}}}%%
flowchart TD
    WIT["Wasm Component / WIT<br/>公開境界"] --> Adapter["component/gen<br/>WITアダプタ"]
    Adapter --> Core["internal/core<br/>実装API"]
    Adapter --> Loader["internal/loader<br/>構成の適用"]
    Adapter --> Engine["internal/engine<br/>要求と全体の進行"]
    Core --> Engine
    Loader --> Core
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

他のパッケージの内部フィールドは`priv`で隠す。公開する配列やマップを通じて内部を書き換えられないよう、状態の取得ではコピーを返す。各パッケージの`moon.pkg`が参照先を定める。

### ファイル配置

以下はCrystariumリポジトリからの相対パスである。公開境界は WIT とコアの Wasm Component であり、MoonBit の実装パッケージは `internal/` に置く。WIT アダプタは `component/gen/`、内部エンジンは `internal/engine/` に置く。内部エンジンでは、受付、判断、状態の変更、非同期関数の実行を別のファイルへ置く。WIT 境界のテストは `tests/host/` と `tests/plugins/` に置く。参照ホストは `host/` に置く。

```text
internal/
├ core/
│ ├ context.mbt             Contextの実装API
│ ├ exports.mbt             契約型の再公開
│ ├ handle.mbt              Handleの実装API
│ ├ plugin.mbt              Plugin[C]と設定・宣言の検証
│ ├ runtime.mbt             Runtimeの実装API
│ └ scope.mbt               Scopeの実装API
├ loader/
│ ├ entries.mbt             宣言の型とスナップショット
│ ├ loader.mbt              構成の適用、変更、復元
│ └ modules.mbt             モジュール参照と解決
├ policy/
│ └ reconcile.mbt            次の動作を選ぶ純粋関数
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

`internal/loader/entries.mbt`の`Entry`は宣言ID、`Plugin[Json]`、設定、有効状態を保持する。`internal/loader/loader.mbt`は最後に成功した宣言と、実際のハンドルを別に保持する。IDの検査と全設定の検証後、不要な登録の解除、変更した定義の交換、新規登録を順に行う。変更のないIDはハンドルと実行を維持する。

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

コアの非同期処理は、WIT から生成した `component/async-core` のタスクグループと待機条件を使う。`Driver`は、非同期関数と完了通知を受け取り、中断を求めるハンドルを返す。WIT のアダプタは生成 async-core のタスクグループでドライバーを作る。MoonBit 公開 API 向けのドライバーは削除した。

起動処理が戻った後も、`EffectScope`が常駐タスクを保持する。個々のタスクのエラーは完了通知へ変換する。タスクグループの一つのエラーを理由に、無関係なプラグインを一律に中断しない。開始前に中断されたタスクは、プラグインの関数を呼び始めない。

| ターゲット | 検証に使う環境 | 検証する範囲 |
| --- | --- | --- |
| `wasm` | Rust と Wasmtime の参照ホストとテスト用プラグイン | コアの Wasm Component、WIT 境界、ホストとプラグインの接続。参照ホストは `host/`、テストは `tests/` に置く |

`js` と `native` のターゲットは削除した。コアは `wasm` だけを対象にする。`wasm-gc`、native、ブラウザー固有のI/Oは、この検証に含めない。旧 MoonBit API のテストは削除した。テストは WIT 境界の Rust ホストで行う。コードを読み込むホストとの境界は、後述の「Wasm Component と WIT」に従う。

`Operation.wait`の制限は、プラグインのコンテキストから作られたスコープ・ハンドル・オペレーションに付けた印で判断する。ホストは`Engine.observe_operation`で待機用の参照を得られる。`OperationCell`に記録した生成元のランタイムの識別子を照合し、別のランタイムでは待機制限を解除させない。ホストの参照をプラグインへ直接持ち込む経路まで、実行中のコルーチンから自動検出する仕組みではない。

### コードを読み込むホストの設計（移行前）

現行の実装済みの境界は `Resolver(ModuleRef) -> Plugin[Json]` である。ファイルの監視と実行形式への読み込みはホスト側で実装する。移行後は、ホストランタイムが WIT の境界でプラグイン定義を渡し、型付きのサービス呼び出し、イベント、取り消し、設定の変換を担当する。この節の接続は移行前のものであり、Wasm Component と WIT の境界に置き換える。

## Wasm Component と WIT

この節は、Crystarium のコアを Wasm Component として公開し、ホストランタイムとプラグインの境界を WIT で定める設計を記す。コア、WIT、参照ホストとプラグインの一部は実装した。MoonBit の実装パッケージは internal の下に置き、公開 API は WIT の境界だけにした。ここに挙げる部品、名前、配置は実装済みのものと、将来の機能拡張として残るものを含む。

### 部品の分担

Crystarium の判断はコアに置く。ホストランタイムは、コンポーネントを実行するための基盤とリンカであり、Crystarium の判断を持たない。プラグインのビルドは、各言語の既存のツールチェーンに任せる。Crystarium は SDK、公式サンプル、manifest、独自のビルドツール、静的合成の wasm-only、hybrid、native-embedded を提供しない。

| 部品 | 担当 | 担当しないこと |
| --- | --- | --- |
| Crystarium コア | 登録、依存解決、提供元の選択、起動・停止の順序、サービスの対応、イベントの配信順序と方式の適用、取り消しの順序と契機を決める Wasm Component。プラグイン向けコンテキストを export する | プラグインやホストの実装言語、OS 機能、Component の instantiate を知らない |
| ホストランタイム | Component の読み込みと instantiate、import のリンク、OS 機能の提供、サンドボックス、コアが指定した呼び出しの実行、完了と失敗の報告 | 依存解決、提供元の選択、起動・停止の順序、イベント配信、取り消しの契機を決めない |
| プラグイン | WIT のサービス契約とプラグイン向けコンテキストだけを使う Wasm Component。登録ごとに新しいインスタンスを作る | コアとホストランタイムの WIT を直接 import しない。ほかのプラグインの言語や実行方式を知らない |

ホストランタイムは、対応するサービス契約とイベント契約、それらの版をビルド時に固定し、wit-bindgenなどの既存のWITツールでclient interface、emitter interface、subscribe interfaceを実装し、providerのcreateとhandler interfaceの呼び出しを用意する型付きコードを作る。Crystariumはホスト向けの生成ツールを提供しない。ホストは、対応する集合にないサービス契約やイベント契約を使うプラグインを受け付けない。

### WIT パッケージ

WIT は `crystarium:` 名前空間を使い、次のパッケージに分ける。各パッケージは版を持つ。

| パッケージ | 内容 |
| --- | --- |
| `crystarium:core` | コアがホストに提供する操作と、登録、Operation のリソース |
| `crystarium:runtime` | ホストランタイムがコアに提供する、プラグイン定義、アクティベーション、インスタンスの生成と解放、import のリンク、OS 機能、呼び出しと取り消しの実行。プラグイン定義はホストが所有し、コアは借用して読む。アクティベーションはホストが作り、コアは ID で扱う |
| `crystarium:plugin` | プラグインが実装する開始・停止と、コアが export するプラグイン向けコンテキストと service context。設定、非同期、取り消し、ストリーム、共通のエラー型 |
| `crystarium:<service>` | 各サービスの契約。`service` interface の `service` resource、`provider` interface、必須依存用の `client` interface、任意依存用の `optional-client` interface。サービス ID はパッケージ名と `service` interface 名で表す |
| `crystarium:<name>-events` | イベント契約。イベントごとの emitter interface `<event>`、handler interface `<event>-handler`、subscribe interface `<event>-subscribe`。イベント ID はパッケージ名と emitter interface 名で表す |

コア、ホストランタイム、プラグインの WIT の初版を置いた。実行時、スコープ、登録、起動、Operation、設定検証、停止失敗と cleanup 失敗からの再開、構成の差分適用、任意ライフサイクル、ホストランタイムの起動、停止、終了処理、設定検証のコマンドを実装した。サービス契約の WIT と、コアによる提供元の依存解決、provider の更新に伴う consumer の再起動を実装した。テスト用の emit 方式イベント契約 `test:tick-events` を定め、テスト用の送信・受信プラグインと、コア・ホストによる型付き handler の配信、購読 resource の drop、activation 停止時の購読解除、イベント scope の分離を実装した。bail 方式のイベント契約 `tick-bail`、serial 方式のイベント契約 `tick-serial` と、最初の stop までの配送も実装した。parallel 方式のイベント契約 `tick-parallel` と、handler ごとの結果を集める配送も実装した。waterfall 方式のイベント契約 `tick-waterfall` と、ホストの継続 resource を使う配送も実装した。テスト用の echo 契約で client.get、optional-client.get、provider の create、型付きの service 呼び出し、service context の受け渡しを、コアの provider 選択とホストの service resource ラッパーで実装した。プラグイン向けコンテキストに effect、子プラグイン登録、future、stream を追加し、参照ホストと基本プラグインで確かめた。v0.1.0 と v0.2.0 の echo 契約の橋渡しも実装した。スコープの利用条件は WIT の `scope.intercept` で設定でき、service context の層に入る。provider の create が失敗したときは、service resource を作らず service context を破棄することを、参照ホストで確かめた。終了処理中は client interface から service を取得でき、コアは CleanupContext を使う。プラグインの cleanup はプラグイン向けコンテキストを受け取り、ホストは activation ID を持つコンテキストを渡す。参照ホストは provider を起動したまま consumer を削除し、cleanup で service を取得して呼び出すことを確かめた。コアは登録の状態変化を観測して定義の利用数を数え、最後の登録が解除されたときに `definition-unused` でホストに定義の利用終了を通知する。参照ホストは通知を受けて定義とコンポーネントインスタンスを解放し、再利用時に生成し直すことを確かめた。ホストは対応するサービス契約とイベント契約、それらの版を `supported-services` と `supported-events` でコアへ示し、コアは実行時作成で取得することを参照ホストで確かめた。ホストランタイムは、実行環境が service resource の直接渡しを支持する場合は直接渡し、そうでない場合はホスト所有の service resource で包んで転送する。参照ホストは Wasmtime 52 のホストリンカが直接渡しを支持しないため、転送方式を使う。サービス ID とイベント ID は WIT のパッケージ名と interface 名を使い、Crystarium 独自のキーを WIT の境界へ持ち込まない。`crystarium:` 名前空間は Crystarium の契約に予約し、第三者のサービス契約とイベント契約は独自の名前空間を使う。ホストは対応する契約の集合を選ぶ。版は、同じメジャー版を互換、0.x の間は同じマイナー版を互換として照合する。

### WIT の生成と実行の制約

MoonBit の WIT 生成と Wasm Component 化は、wit-bindgen 0.64.1、MoonBit 1.0.0-rc2、wasm-tools 1.264.0、参照ホストの Wasmtime 52.0.1 で行う。参照ホストが使う Wasmtime の版を上げるときは、生成器と Component の検証をやり直す。
生成器は resource、async func、future、stream を扱う。error-context は扱わず、future や stream を返す関数は async にする。固定長リストと future や stream は組み合わせない。エクスポートした resource のメソッドと dtor の `self` は rep なので、`self.rep()` と `self.drop()` を呼ばず、`self.0` を使う。
コアの非同期処理は生成された async-core のタスクグループと待機条件を使う。標準ライブラリの async はコンポーネントの async export から使わない。async export が渡す background-group に、ランタイムの寿命を持つタスクを保持する。
ホストの import 実装から、コアがその import を待っている間に同じコアの別 export を呼べる。プラグイン向けコンテキストの操作をホストからコアへ転送し、コアが作ったコンテキスト資源のハンドルをホストが保持する。
コアの WIT の待機にはタイムアウトを付けない。ホストが待機を打ち切るかどうかを決める。
同期の WIT export から async-core のタスクを spawn すると、コンポーネントのタスクがないため trap する。async export が受け取る TaskGroup を保持し、別の async export から spawn することはできる。そのため、Operation を作るコアの WIT 関数を async にし、ホストが await してハンドルと Operation を受け取る。id や snapshot の参照と scope.child は同期のままにする。
コアは、登録、更新、置換で受け取ったプラグイン定義の借用ハンドルを、呼び出しの終わりに明示的に drop する。借用ハンドルを残したまま export を終えると、コンポーネントのランタイムが失敗する。
コアは `crystarium:runtime/host` の start-activation、stop-activation、cleanup-activation、definition-unused、supported-services、supported-events、dispatch-handler、dispatch-handler-decision、dispatch-handler-parallel、dispatch-handler-waterfall、create-effect、install-child、activation-future、activation-stream を import し、プラグインの起動、停止、終了処理、定義の解放通知、対応契約の取得、プラグイン向けコンテキストの effect、子プラグイン登録、future、stream、イベント handler の呼び出しを行う。起動時には起動トークンとプラグイン向けコンテキストを対応付ける。コアは `crystarium:core/host` の context-for を export し、ホストはトークンから `crystarium:plugin/context` の context resource を取得する。ホストは取得した context resource を保持し、プラグインの context import を実装し、起動と終了処理の呼び出しに activation の context resource を渡し、終了処理後に解放する。

プラグイン向けコンテキストの context resource には activation-id に加えて effect、install、activation-future、activation-stream を置く。effect はホストがプラグインの effect interface の create を呼んで effect resource を保持し、cleanup の前に dispose する。install はホストが名前をプラグイン定義に対応付けてコアの install-child を呼び、コアが親 activation の所有する scope に子プラグインを登録する。activation-future と activation-stream はホストが WIT の future と stream を作って返し、プラグインが消費する。コアの context resource のこれらの操作は、ホストの create-effect、install-child、activation-future、activation-stream を呼ぶ。参照ホストはプラグインの context import を独自の HostContext resource で実装し、同じ操作をホスト側で行う。
コアは、プラグイン定義が提供・要求するサービスを、WIT のパッケージ名と interface 名から内部のサービスキーへ対応付ける。同じサービス ID の提供と要求には同じキーを使う。コアは提供するサービスごとに依存解決用のサービスキーを持ち、provider の起動時に提供を登録する。consumer が要求するサービスは、コアの依存解決が提供元を選び、必須の依存では provider が起動するまで consumer の起動を待たせる。任意の依存では provider がなくても consumer を起動し、provider が追加されると選択が変わった consumer を起動し直す。consumer の service 取得ごとに、コアは provider の activation と service context を返す。参照ホストは必須の client.get でコアの `acquire-service` を、任意の optional-client.get で `acquire-optional-service` を呼ぶ。`acquire-optional-service` は provider が起動していなければ none を返す。選ばれた provider の create にホストの service context を渡し、provider の service resource を包んで consumer に返す。consumer の service 呼び出しはホストが provider の service resource へ転送する。参照ホストは `test:echo@0.1.0` と `test:echo@0.2.0` の双方に対応し、v0.2.0 の consumer が v0.1.0 の provider を取得するときは、v0.2.0 の service resource の呼び出しを v0.1.0 の service resource へ変換して転送する。version の確認はホストの定義作成時に行い、対応する版の集合は supported-services でコアへ示す。service context の layers は `client.get` の利用条件の後に、`scope.intercept` で設定したスコープの利用条件を外側から内側の順に入れる。終了処理中は CleanupContext から service を取得できる。ホストランタイムは、実行環境が直接渡しを支持する場合は直接渡し、そうでない場合は転送する。参照ホストは、Component の型情報の import と export からプラグイン定義のサービス、要求、ライフサイクル、イベントの import と export を読む。対応するサービス契約の版を、同じメジャー版、0.x では同じマイナー版を互換として判定する。対応しないサービス契約、対応しない版、対応しないイベント契約を持つ Component からは定義を作らない。現在は `test:echo@0.1.0`、`test:echo@0.2.0`、`test:tick-events@0.1.0` に対応する。ホストは activation の終了で stop を呼び、成功後に cleanup を呼ぶ。コアは stop の失敗で cleanup を呼ばず、再試行で stop から再開する。ホストの stop と cleanup は冪等で、成功済みの関数を呼び直さない。activation とコアの context resource は、stop と cleanup の両方が成功した後に解放する。コアは、プラグイン定義の lifecycle の validate が真なら、Scope.install、Registration.update、Registration.replace で、エンジンへ定義を適用する前に `validate-config` を呼ぶ。ホストは定義の identity に対応するプラグインの validate を呼び、エラーをそのまま返す。検証に失敗した要求は登録や変更を増やさない。

### リソースの所有

| 作る側 | リソース | 使う側 |
| --- | --- | --- |
| ホストランタイム | プラグイン定義、アクティベーション、インスタンスのハンドル | ホストが所有する。コアは登録・更新の呼び出しでプラグイン定義の借用ハンドルを受け取り、サービス ID、ライフサイクル、安定した同一性を読む。アクティベーションのハンドルは持たず、ID で開始・停止・解放を指示する |
| コア | 登録、Operation、プラグイン向けコンテキスト、service context、エフェクトのハンドル | ホストは登録と Operation と service context を扱い、プラグインはコンテキストを使う |
| provider のプラグイン | consumer の service 取得ごとの service resource、サービスインターフェイスの実装、プラグインの状態 | consumer は service resource のメソッドを呼ぶ。ホストは consumer の service 取得時に provider の create を呼ぶ |

WIT のリソースは、実装した側が破棄処理を担い、own<resource> を受け取った側がハンドルを所有して解放する。service resource は provider が実装し、consumer が所有する。service context はコアが実装し、provider の service resource が所有する。プラグイン定義はホストランタイムが所有し、コアは登録・更新の呼び出しで借用ハンドルを受け取って読む。コアはハンドルを保持せず、定義の生成を指示しない。コアは定義を使う登録がなくなったことを `definition-unused` でホストに伝え、ホストが最後の利用後に破棄する。アクティベーションはホストランタイムが作り、所有する。コアはハンドルを持たず、ホストが発行する ID で開始・停止・解放を指示する。コアとホストは、後始末のためだけに別の owned handle を持たない。

ホストランタイムは、プラグインのコンテキスト import をコアの export にリンクし、service の client interface または optional-client interface を実装する。consumer の service 取得ごとに、ホストはコアの required または optional の取得操作を呼び、provider が選ばれたときだけ provider の create を service context 付きで呼ぶ。

### コマンドと事実

ホストランタイムは、プラグイン定義とアクティベーションを作り、登録・更新時に定義の借用ハンドルをコアに渡す。コアは、登録ごとのインスタンスの生成、提供元サービスの結び付け、開始、停止、解放、イベントハンドラの呼び出し、WIT ハンドルの取り消しをホストランタイムに命令する。ホストは、consumer が client.get を呼ぶたびにコアに service context を求め、コアは consumer の状態と提供元の対応を確かめて作る。ホストは、イベント契約の subscribe interface で受け付けた購読の登録と解除をコアに伝える。コアは購読を順序付ける。ホストランタイムは、インスタンスの生成結果、import の充足可否、開始と停止の完了、失敗した段階、実行中の呼び出しとイベント処理の終了、終了処理の残り、service resource の解放、ハンドルの取り消し結果を返す。

コアは、プラグイン定義の安定した同一性を使って、登録をまたいだ定義の同一性と変更を判断する。定義リソースの identity は、ホストランタイムが読み込んだ最終的な Component のバイト列の SHA-256 とする。ホストランタイムはコアの命令なしに提供元を選ばず、起動と停止の順序を変えない。

### コアが公開する操作

コアは Wasm Component として、実行時の作成、プラグインの登録・更新・解除、宣言した構成の差分適用、状態の参照、閉鎖、起動の再試行、終了処理の再開を WIT で公開する。Operation を作る操作は async 関数で、ホストが await してハンドルと Operation を受け取る。Operation の wait は async 関数で、完了を待つときに呼べる。呼び出し側は、完了を待つか、状態を参照するかを選べる。

差分適用は `operations` interface の `loader` resource で行う。`create-loader` でスコープに結び付け、`reconcile` に宣言 ID、プラグイン定義の借用ハンドル、JSON 設定、有効・無効の一覧を渡す。`reconcile` は各定義をホスト経由で検証してから、登録・交換・解除をコアの操作で適用する。定義の同一性と設定の比較、直前の構成への復元はローダーが受け持ち、`snapshots` でエントリーと登録の状態を返し、`close` で管理する登録を解除する。ローダーはホストから渡されたスコープ自体を閉じない。

イベントでは `operations` interface に `event-subscribe`、`event-dispatch`、`event-dispatch-decision`、`event-dispatch-parallel`、`event-dispatch-waterfall`、`event-waterfall-continue`、`event-unsubscribe` を公開する。購読は activation ID、イベント ID、優先度、イベント scope を持ち、配信は送信元の activation のイベント scope と一致する購読だけを優先度の小さい順、同じ優先度では登録順に並べる。配信はホストの `dispatch-handler` に handler activation、イベント ID、token を渡し、ホストが型付き handler を呼ぶ。bail 方式と serial 方式ではホストの `dispatch-handler-decision` を使い、stop 値を文字列として受け取って最初の stop で打ち切る。bail と serial は WIT の handler がどちらも非同期なので、同じ操作で配送し、イベント定義の方式で区別する。parallel 方式ではホストの `dispatch-handler-parallel` を使い、購読ごとの handler 呼び出しを並行に開始して購読順に結果を集め、成功値は文字列、エラーは failed の結果として受け取る。waterfall 方式では、コアが `event-dispatch-waterfall` で最初の handler を呼び、ホストが継続 resource の呼び出しから `event-waterfall-continue` を呼んで次の handler を選び、終端値または途中の handler の戻り値を返す。テスト用の emit、bail、serial、parallel、waterfall 方式の契約をテスト用の送信・受信プラグインで実装した。購読 resource の drop はホストが保留し、次の `event-dispatch` の前にコアへ反映する。activation の停止時は、コアがその activation の購読を解除する。イベント scope は WIT の `scope.isolate-events` で分け、通常の子スコープは親のイベント scope を継承する。イベント scope の分離は参照ホストで確かめた。

サービス取得では `operations` interface に `acquire-service` と `acquire-optional-service` を公開する。consumer の activation、service ID、`client.get` の利用条件を受け取り、`acquire-service` は必須の取得として選んだ provider のホスト activation ID と service context を返し、`acquire-optional-service` は provider が起動していなければ none、起動していれば provider の activation ID と service context を返す。コアは `context-for` でホスト activation ID と内部の activation context を対応付け、consumer が宣言した service key で provider を選ぶ。service context には `client.get` の利用条件の後に、`scope.intercept` で設定したスコープの利用条件を外側から内側の順に layer として入れる。参照ホストは service context の layers をホストの service context に写し、選ばれた provider の create を呼び、provider の service resource を包んで consumer に返す。provider の create が失敗したときは、ホストがエラーを client.get に返し、service resource を作らず service context を破棄する。参照ホストは、provider の設定で create を失敗させ、service context の作成数と破棄数が一致することを確かめる。終了処理中はコアの CleanupContext を使って service を取得する。参照ホストは現在の activation を保って cleanup の client.get をコアへ届け、provider を起動したまま consumer を削除し、cleanup で service を取得して呼び出すことを確かめる。ホストランタイムは、実行環境が service resource の直接渡しを支持する場合は直接渡し、そうでない場合はホスト所有の service resource で包んで転送する。参照ホストは Wasmtime 52 のホストリンカが直接渡しを支持しないため、転送方式を使う。

スナップショットと失敗の activation は、ホストが start-activation で発行した ID を返す。ホストがまだ発行していない内部 activation は None とする。コアは内部の activation ID とホスト発行 ID を開始時に一度だけ対応付ける。

### プラグインとの境界

プラグインは Wasm Component として、サービス契約、イベント契約、`crystarium:plugin` のコンテキストを使う。ホストランタイムは Component の WIT の import/export から、提供・利用するサービスとイベント、必要な権限を読み、プラグイン定義リソースを作る。manifest は持たない。

- コアはプラグイン向けのコンテキストを export し、ホストランタイムがプラグインの import にリンクする。プラグインは `crystarium:core` と `crystarium:runtime` を直接 import しない。
- プラグイン定義リソースは、identity、provides、requires、lifecycle、event-imports、event-exports を読み取る。identity は Component の最終的なバイト列の SHA-256 で、登録 ID、設定、有効・無効、ファイルパス、インスタンス ID を含めない。provides は提供するサービスの ID と版、requires は利用するサービスの ID、版、必須か任意か、lifecycle は開始・停止・終了処理・設定検証の有無、event-imports と event-exports はイベント ID、版、方式を返す。
- プラグイン定義とアクティベーションはホストランタイムが作り、所有する。コアは登録・更新の呼び出しでプラグイン定義の借用ハンドルを受け取って読み、ハンドルを保持せず、定義の生成を指示しない。コアは定義を使う登録がなくなったことを `definition-unused` でホストに伝え、ホストランタイムは最後の利用後に定義を解放する。コアはアクティベーションのハンドルを持たず、ホストが発行する ID で開始・停止・解放をホストランタイムに指示する。アクティベーションは一回の実行ごとに作り、終了処理の完了後にホストランタイムが解放する。
- プラグイン向けコンテキストには、エフェクト、子プラグイン登録、終了処理、非同期、取り消し、ストリームを含める。context resource は activation-id、effect、install、activation-future、activation-stream を持ち、プラグインは effect interface を export する。サービスの提供は provider interface の export、取得は client interface または optional-client interface の import で表す。イベントの購読はイベント契約の subscribe interface で表す。
- サービス契約には、service resource、provider interface、必須依存用の client interface、任意依存用の optional-client interface を置く。consumer は client interface または optional-client interface を import し、get の引数で利用条件を渡して、service resource または option<service> を受け取る。必須か任意かは consumer の WIT import で分かる。プラグイン定義リソースには利用条件を持たせない。テスト用の echo 契約では、ホストがコアと provider の非同期呼び出しを待てるように、client.get、optional-client.get、service の操作を async にする。
- ホストランタイムは client interface、イベントの emitter interface と subscribe interface を実装し、consumer の service 取得ごとに、コアが選んだ provider の create を service context 付きで呼んで service resource を consumer に渡す。consumer の service 呼び出しは provider へ届き、コアを通らない。ホストランタイムは、実行環境が直接渡しを支持する場合は直接渡し、そうでない場合は consumer 向けの service resource を実装して provider の service resource へ転送する。イベントの型付きの呼び出しもホストランタイムが行う。型の一致は WIT のサービス契約とホストの型付きバインディング、または Component Model のリンカで確かめる。
- ホストランタイムは、対応するサービス契約とイベント契約、それらの版をビルド時に固定する。ホストは対応する契約と版の集合を `crystarium:runtime/host` の `supported-services` と `supported-events` でコアへ示し、プラグイン作者にはホスト製品のドキュメントで示す。対応する集合にない client interface、emitter interface、subscribe interface を使うプラグインは、プラグイン定義を作るときに拒否する。サービス契約やイベント契約を追加するたびに、ホストの生成と再ビルドが必要になる。
- コアは、consumer が get で渡した利用条件とスコープの利用条件を順序付きの層として service context に入れ、provider は service resource に保持する。provider は呼び出し時に層を読み、サービス契約の合成規則で合成する。コアは独自の合成関数を持たない。consumer は service resource のメソッドを呼ぶだけで、呼び出しのたびにコンテキスト引数を渡さない。
- service resource は consumer の終了処理が終わるまで有効で、終了処理中の新しい取得も許す。終了処理が失敗して再開待ちの間も、service resource と provider を残す。provider は、依存する consumer がすべて停止して service resource を解放するまで停止しない。
- service resource は consumer の外へ渡さない。provider は service context を service resource の外へ持ち出さない。
- 設定はコアの WIT では JSON の値として渡す。設定の比較と合成はコアが行い、プラグインとの型付きの変換はホストランタイムが起動時に渡す。
- エラーは種類と詳細を持つ共通の WIT 型で返す。サービス固有のエラーはサービス契約で定義し、呼び出し元へ直接返る。コアはサービス固有のエラーを横取りしない。
- イベント契約は `crystarium:<name>-events` パッケージに置き、イベント `<event>` ごとに、送る側が import する emitter interface `<event>`、受け取る側が export する handler interface `<event>-handler`、ホストランタイムが実装する subscribe interface `<event>-subscribe` を置く。emitter interface の関数は `emit`、handler interface の関数は `handle`、subscribe interface は `subscription` resource と `subscribe` を持つ。受信側のプラグインは `<event>-handler` を export し、`<event>-subscribe` を呼んで購読 resource を受け取る。購読 resource はホストランタイムが実装し、プラグインが drop すると解除される。購読はプラグインの activation とイベント scope に属し、優先度は購読時に決める。
- 一つのプラグインは同じイベントに一つの handler interface を export できる。複数の異なる handler が必要なら、プラグイン内で振り分けるか、同じプラグインを複数登録する。同じ handler に対する複数の購読は許す。イベントの方式はイベント契約の emitter interface と handler interface の型で定め、配信の順序、優先度、停止はコアが決め、ホストランタイムがコアの指示で型付きのハンドラ呼び出しを行う。waterfall はホストが作る継続 resource を使う。
- future や stream のハンドルの取り消しと完了待ちはホストランタイムが行う。コアは停止の順序と取り消しの契機を決める。
- プラグインは信頼しないコード、コアとホストランタイムは信頼するコードとする。プラグインの WIT import は権限の要求であり、対象には OS 機能、サービス契約、イベント契約の import を含む。ホストランタイムは、登録ごとの Component インスタンスを生成するときに、宣言された import のうち許可したものだけを提供し、許可しない import は満たさない。プラグイン定義を作るときには、ホストが対応しないサービス契約とイベント契約を拒否する。コアは、ホストが許可した契約の範囲でサービスの依存解決と提供元選択を行う。許可の判断と記録、成果物の来歴の確認はホスト製品の責任とし、Crystarium は manifest、署名、検証形式を定めない。Component の成果物の同一性は、プラグイン定義の安定した同一性で扱う。
- ホストランタイムは、future と stream を含む資源上限と背圧を強制する。具体的な上限値と方式は製品ごとに決める。コアは停止、取り消し、完了待ちの順序と契機を扱う。

### 参照ホストの構成

参照ホストは `host/` の独立クレート `crystarium-host` に置く。テスト用バイナリは `tests/host/` から参照ホストの `ReferenceHost` API を使う。`ReferenceHost` はコアの実行時、登録、更新、解除、close の操作を非同期メソッドとして公開し、プラグインの読み込みと定義の作成を行う。`HostConfig` は WASI のポリシー（環境変数、引数、標準入出力、事前に開くディレクトリ）、資源の上限（メモリ、テーブル、インスタンス、メモリ数、テーブル数）、fuel、epoch の間隔とタイムアウト、許可するサービス契約とイベント契約を定める。ホストは WASI の import をコアとプラグインのリンカに追加し、資源の上限をストアに設定し、fuel と epoch を有効にする。診断はホストの状態に記録し、`diagnostics()` で読める。epoch のティッカーはホストの drop で止める。許可リストが空の場合はテスト用の既定の契約を使う。定義の作成時に、許可されたサービス契約とイベント契約のパッケージ、interface の役割、版を照合し、許可されない契約を持つ Component からは定義を作らない。

### 移行と未決事項

コアのターゲットは wasm だけで、sdk/、poc/wasm-plugins/、examples/、旧 MoonBit テストと旧検証ツールは削除した。コア、ホストランタイム、プラグインの WIT と、実行時、スコープ、登録、起動、Operation、設定検証、停止失敗と cleanup 失敗からの再開、宣言した構成の差分適用、ライフサイクルの任意 export（開始専用プラグインと開始処理を持たないプラグイン）、emit 方式、bail 方式、serial 方式、parallel 方式、waterfall 方式のイベント購読・配信と型付きハンドラ呼び出し、購読 resource の drop、コアの provider 選択と service context、ホストの provider create と型付き service 呼び出し、サービス契約の依存解決、provider の更新に伴う consumer の再起動、ホストによる service resource のブリッジ、プラグイン向けコンテキストの effect、子プラグイン登録、future、stream、v0.1.0 と v0.2.0 の echo 契約の橋渡し、参照ホストとプラグインは実装した。MoonBit の実装パッケージは internal の下に移した。テストは WIT 境界の Rust ホストで実行する。次は機能拡張を予定する。


外部仕様書と公開ページは WIT 境界に合わせて書き直した。

未決の事項は、ホストの実装言語と実行環境、対応ホストの最低バージョンである。


## 性能

性能の数値目標は未決である。登録・設定変更・停止・イベントの時間とメモリは、WIT 境界のテストを拡張して測る。`Engine.refresh` は進行のたびにインスタンスと依存関係を調べる。提供元ごとの索引は持つが、再評価全体が変更箇所だけに比例する実装ではない。大きな構成で時間が増える場合は、まずこの探索とグラフの複写を計測する。

## 設定と権限

設定は`Plugin[C]`の型`C`で受け取る。JSON、環境変数、秘密情報の保存方法は、ホストが決める。コアは設定や診断情報を外部へ自動送信しない。

WIT の境界では、コアは設定を JSON の値としてテキストで受け取り、プラグインとの型付きの変換はホストランタイムが行う。

ランタイムやハンドルを持つコードは、その対象へ変更を要求できる。通常のコンテキストでは、一回の実行が使うサービスやイベントを操作する。`CleanupContext`は終了処理用のサービス参照だけを公開し、タスクの追加やサービスの提供はできない。同じプロセスのコードを隔離する仕組みではない。

ライセンスはMITである。対応環境の最低バージョン、配布方式、公開APIの互換性方針は未決である。

## テスト

### Wasm Component と WIT のテスト

WIT と Wasm Component の境界を実装したときは、次の単位を分けて確かめる。

| 調べる単位 | 確かめること |
| --- | --- |
| WIT の生成 | Rust のバインディングが生成でき、Wasm Component にできる |
| コアの WIT | 実行時の作成、登録・更新・解除、構成の差分適用、状態参照、閉鎖、起動の再試行、終了処理の再開、Operation の async の wait、イベントの購読・配信・解除、provider 選択と service context の取得 |
| プラグイン定義 | identity、provides、requires、lifecycle、event-imports、event-exports を読み取る。同じ Component のバイト列は同じ identity、変更は別の identity にする |
| 定義の利用終了 | コアが登録の状態変化から定義の利用数を数え、最後の登録が解除されたときに `definition-unused` でホストに通知する。参照ホストは通知を受けて定義とコンポーネントインスタンスを解放し、再利用時に生成し直す |
| ホストの型付きコード | 対応するサービス契約とイベント契約、それらの版から client interface、emitter interface、subscribe interface と provider の create、handler interface の呼び出しの型付きコードを作る。対応する集合を supported-services と supported-events でコアへ示し、未対応の契約を使うプラグインを拒否する |
| コマンドと事実 | コアの命令でホストランタイムがインスタンスを生成、結び付け、開始、停止、解放し、失敗段階と終了処理の残りを返す。ホストランタイムが提供元や順序を選ばない。service context の生成と受け渡しもコアの判断で行う |
| リソースの所有 | プラグイン定義とアクティベーションをホストランタイムが作り、所有する。コアは登録・更新の呼び出しでプラグイン定義の借用ハンドルを受け取って読み、ハンドルを保持せず、定義の生成を指示しない。コアは定義を使う登録がなくなったことをホストに伝え、ホストが最後の利用後に定義を解放する。コアはアクティベーションのハンドルを持たず、ホストが発行する ID で開始・停止・解放を指示する。アクティベーションは一回の実行ごとに作り、終了処理の完了後にホストが解放する。登録と Operation とプラグイン向けコンテキストと service context をコアが作る。service resource は consumer が、service context は provider の service resource がハンドルを所有し、実装した側の破棄処理と解放の責任が一致する。ホストランタイムは実行環境に応じて service resource を直接渡すか、ホスト所有の service resource で包んで転送する。参照ホストは転送方式を使い、コアの service context の layers をホストの service context に写す |
| プラグイン向けコンテキスト | プラグインのコンテキスト import をコアの export にリンクし、エフェクト、子プラグイン登録、終了処理を使える |
| サービスの取得 | 必須の client interface と任意の optional-client interface を import し、get の引数で利用条件を渡して service resource または option<service> を受け取る。ホストランタイムが client interface を実装し、取得のたびにコアから service context を受け取り、コアが選んだ provider の create を service context 付きで呼ぶ。参照ホストは required と optional の client interface を使い、provider がないときの none と、provider が追加されたときの再起動と取得を確かめる |
| サービス呼び出し | consumer が provider のサービスを呼ぶ。呼び出しはコアを通らない。ホストランタイムは実行環境に応じて直接渡すか転送する。consumer はコンテキスト引数を渡さない。参照ホストは転送用の service resource を使う |
| サービス利用条件 | コアが client.get で渡された利用条件とスコープの利用条件を順序付きの層として service context に入れ、provider が保持して呼び出し時に契約の合成規則で合成する。参照ホストは二段の `scope.intercept` と client.get の利用条件を層にし、その順序を確かめる |
| サービス資源の寿命 | client.get ごとに service resource と service context を作る。consumer の終了処理中も取得と利用ができ、終了処理の完了後に解放する。provider は consumer の解放前に止まらない。provider の create が失敗したときは service resource を作らず service context を破棄する。参照ホストは drop を保留し、次の activation 操作で provider の service resource を解放し、設定で create を失敗させて service context の破棄を確かめる。provider を起動したまま consumer を削除し、cleanup での service 取得を確かめる |
| プラグインの境界 | 登録ごとの Component インスタンス、サービスの提供元の交換、起動失敗からの復元、停止後の解放、start・stop・cleanup・validate を省略したプラグイン |
| 信頼境界と資源 | プラグインを信頼せず、コアとホストを信頼する。ホストは登録ごとの Component インスタンス生成時に、宣言された import のうち許可したものだけを渡す。対象には OS 機能、サービス契約、イベント契約を含む。コアは許可された契約の中で提供元を選ぶ。許可記録と成果物の来歴はホスト製品の責任、future と stream の資源上限と背圧はホストが強制する |
| 設定とエラー | JSON の比較と合成、共通の WIT エラー型、サービス固有のエラーの直接返却、設定の型付き変換 |
| イベント | `crystarium:<name>-events` パッケージの `<event>` emitter interface、`<event>-handler` handler interface、`<event>-subscribe` subscribe interface。イベント契約が方式を定め、コアが配信順序、優先度、停止、イベント scope の分離を決め、ホストランタイムがコアの指示で型付きのハンドラ呼び出しを行う |
| イベントの登録 | プラグインは `<event>-handler` を export し、`<event>-subscribe` で購読 resource を受け取る。購読 resource はホストが実装し、drop で解除する。一つのプラグインは同じイベントに一つの handler interface を export する |
| 非同期と取り消し | future や stream の取り消しと完了待ち、停止の順序 |
| バージョン | ホストが対応する版の集合と互換性のない版を、起動前に拒否する |

参照ホストは Rust と Wasmtime、プラグインは Rust で作り、参照ホストは `host/`、プラグインとテストは `tests/` に置く。参照ホストは、基本プラグインの登録、更新、解除、登録ごとの Component インスタンス、設定検証、停止失敗と cleanup 失敗からの再開、echo サービス契約の provider と consumer の起動順、consumer の `client.get` による provider 選択と service context の取得、任意依存だけを持つ consumer が provider なしで起動して none を受け取り、provider の追加で再起動して service を取得する経路、provider の create、型付き service 呼び出し、二段の `scope.intercept` による利用条件の層と順序、service resource と service context の破棄、provider の create 失敗時の service context 破棄、終了処理中の service 取得、provider の更新に伴う consumer の再起動、ローダーによる宣言した構成の差分適用、設定変更の交換、設定検証と重複 ID の拒否、スナップショットと close、start・stop・cleanup・validate を export しない開始専用プラグインと、開始を export しないプラグインのライフサイクル、イベント契約のテスト用送信・受信プラグインによる型付きハンドラ呼び出し、優先度順、登録順、購読 resource の drop、activation 停止時の購読解除、イベント scope の分離、bail 方式で優先度順に呼び出して最初の stop で打ち切り、stop 値を送り手へ返すこと、serial 方式で stop 値を送り手へ返すこと、parallel 方式で成功と失敗の結果を購読順に集めること、waterfall 方式で継続と終端値を確かめること、プラグイン向けコンテキストの effect と cleanup 前の dispose、子プラグイン登録と親 activation に伴う停止、future と stream の消費と stream の drop、v0.1.0 の provider と v0.2.0 の consumer の橋渡し、コアが定義の利用終了を通知し、ホストが定義とコンポーネントインスタンスを解放して再利用時に生成し直すこと、コアがホストの対応契約集合を取得することを確かめる。製品のサンプルや SDK ではない。CI は mise の ci タスクと GitHub Actions で実行する。

### 検査の実行

Crystariumリポジトリのルートから実行する。次の手順はCIと同じApple Silicon搭載のmacOS用である。初回はmiseでMoonBit、Node.js、actionlintを導入し、依存パッケージを取得する。Rust のツールチェーンと WIT ツールは rustup と cargo で導入する。

```sh
mise install
mise exec -- moon update
rustup toolchain install 1.100.1
rustup toolchain install 1.94.0 --target wasm32-wasip2
cargo +1.100.1 install --locked --version 0.64.1 wit-bindgen-cli
cargo +1.100.1 install --locked --version 1.264.0 wasm-tools
```

CIと同じ検査をすべて実行するには、次のコマンドを使う。

```sh
mise run ci
```

[miseの`ci`タスク](../mise.toml)は、次の検査を上から順に実行し、失敗した時点で停止する。MoonBit の整形は手で保守しているパッケージを対象にし、WIT から生成した `component/gen` と `component/interface`、生成 async-core は除く。Rust の整形は参照ホスト、テスト用バイナリ、テスト用プラグインのクレートを対象にする。

| 検査 | 実行するコマンドまたはファイル |
| --- | --- |
| MoonBitの整形 | 手で保守しているパッケージの `moon fmt --check` |
| Rustの整形 | 参照ホスト、テスト用バイナリ、テスト用プラグインの `cargo fmt --check` |
| ワークフローの構文 | `actionlint` |
| ドキュメントツールのテスト | `node --test tools/build_docs.test.js` |
| 生成ページの差分 | `node tools/build_docs.js --check` |
| WIT バインディングの再生成 | `sh tools/generate_component.sh` |
| MoonBit の型検査 | `moon check --target wasm` |
| WIT 境界のコンポーネントテスト | `sh tools/test_component.sh` |

`tools/test_component.sh` は、MoonBit でコアの Wasm Component を構築し、Rust のテスト用プラグインと Wasmtime の参照ホストをビルドして、登録、更新、解除、登録ごとの Component インスタンス、設定検証、停止・cleanup 失敗からの再開、ローダーによる構成の差分適用、emit 方式、bail 方式、serial 方式、parallel 方式、waterfall 方式のイベント型付き配送と購読解除、イベント scope の分離、プラグイン向けコンテキストの effect、子プラグイン登録、future、stream、v0.1.0 と v0.2.0 の echo 契約の橋渡し、provider 選択と service context の取得、provider create と型付き service 呼び出し、service resource と service context の破棄、provider create 失敗時の service context 破棄、終了処理中の service 取得、サービスの依存解決、provider 更新に伴う consumer の再起動、コアによる定義の利用終了通知とホストによる定義・コンポーネントインスタンスの解放と再生成、コアによる対応契約集合の取得を確かめる。Rust の単体テストでは、Component の WIT から読んだ名前と版の照合、設定した契約の許可リスト、資源の上限の設定も確かめる。参照ホストの API は、テストのシナリオでプラグインの読み込み、登録、解除、close、診断の記録を確かめる。

旧 MoonBit テストと、それに依存していた検証ツールは削除した。WIT 境界のテストは `tests/host` と `tests/plugins` に置く。MoonBit の生成 async-core は Component 用の import を持つため、テストは WIT 境界の Rust ホストで行う。

[.github/workflows/ci.yml](../.github/workflows/ci.yml)は、Crystariumリポジトリへのpush、プルリクエスト、手動実行で動く。macOSのApple Silicon環境の単一ジョブで、Rust のツールチェーンと WIT ツールを用意してから、ローカルと同じ `mise run ci` を実行する。ジョブの上限時間は60分とする。

実行環境はCrystariumの`mise.toml`で管理する。Crystal Harness直下の同名ファイルは、そのシンボリックリンクである。依存パッケージを`moon update`で取得した後、ローカルと同じ`mise run ci`を実行する。

外部の通信先やファイルシステム固有の制限は、組み込む環境ごとに追加で検証する。

# 設計判断まとめ

## Cordisへの準拠を何で判断するか

- 状態: 決定
- 結果: Context Paradigmの構成原理

Cordisの[Context Paradigm](https://arxiv.org/pdf/2608.25512v1)に基づき、操作を取り消せること、依存先の変化に応じて起動・停止すること、コンテキストを通して操作を組み合わせることを基準にする。
MoonBitの型と非同期処理で実現し、API名やTypeScriptの実行互換性は判定条件に含めない。
独自サービスを本体の変更なしで追加し、利用側の停止によってその操作を取り消せることを受入条件にする。

## 寿命の親子関係をサービスの参照先にも使うか

- 状態: 決定
- 結果: 分離する

サービスの提供元は、キーとそのキーに指定した領域で選ぶ。
所有する親を変更しただけで参照先が変わることを避けるため、通常の子スコープはサービスを共有する。
厳密な隔離では外側へ戻らず、共有したい場合は同じ領域を明示する。
親側の提供元へ戻る用途は、別の`shadow`操作として保持する。

## 可逆性と独立性をどこまで保証するか

- 状態: 決定
- 結果: 管理された操作の契約に限定する

Crystariumは操作の所有、取り消しの保持、依存する実行の終了待ちを実施する。
サービス作者は、取り消しが他の登録を壊さないことと、独立した操作の順序を交換できることを保証する。
たとえば、コマンドの登録は名前ごとに取り消せるが、すでに送信したメッセージはプラグインを止めても取り消せない。
`waterfall`のように順序に意味がある処理では、優先度と安定した登録順を維持する。

## サービスの操作を誰の寿命に結び付けるか

- 状態: 決定
- 結果: 呼び出し元

コマンドを利用側が登録した場合、その利用側の停止で登録を取り消す必要がある。
サービスの依存先は提供元が宣言した参照を使い、取り消しの所有は呼び出し元へ伝える。
サービスを連鎖して呼び出しても、所有者を途中の提供元へ移さない。

## 利用条件をどの形式で合成するか

- 状態: 決定
- 結果: キーごとの JSON の層と、サービス提供元による合成

サービスの値は型付きキーで保持し、利用条件は service resource の取得時に渡す。
WITでは、コアが利用側とスコープの利用条件を順序付きの層として service context に置き、サービス提供元が契約に定める合成規則で合成する。
既定では JSON オブジェクトを浅く統合し、コンテキストの指定を利用側の層より優先する。コンテキスト同士は外側から内側へ重ねる。
独自の単位元と結合則を満たす合成関数はサービス提供元が実装し、サービスの初期の利用条件もサービス提供元が持つ。
利用条件のスキーマと合成の正しさは、そのサービスの契約として検証する。

## 宣言した構成の更新をどこで実装するか

- 状態: 決定
- 結果: コアの上のローダー

安定した宣言ID、差分適用、復元は`loader`が受け持つ。
コアの停止順、終了の再試行、参照の保持を利用し、二つ目のライフサイクル管理を作らない。
復元は停止と再起動を伴い、途中の通知や外部への出力が消えるトランザクションではない。
WIT では `crystarium:core/operations` interface の `loader` resource として公開する。`create-loader` でスコープに結び付け、`reconcile` は宣言ID、プラグイン定義の借用ハンドル、設定、有効・無効の一覧を受け取る。定義の同一性と設定の比較、直前の構成への復元はローダーが行い、登録・交換・解除はコアの操作を使う。`snapshots` で状態を返し、`close` で管理する登録を解除する。

## コアとホストの境界を何で定めるか

- 状態: 決定
- 結果: WIT の境界で定める

CrystariumのコアはWasm Componentとして公開し、ホストとの境界をWITで定める。
ホストランタイムがWasm Componentの読み込み、instantiate、importのリンク、OS機能の提供、サンドボックス、コアが指定した呼び出しの実行を担当する。
コアは依存解決、起動・停止の順序、サービスの対応、イベントの配信順序とモード、取り消しの順序と契機を持つ。
JSとnativeのターゲットは提供せず、コアとプラグインのコンパイルターゲットをWasmに限定する。

## ホストは Crystarium の判断を持つか

- 状態: 決定
- 結果: 持たない

ホストランタイムは、Componentの読み込みとinstantiate、importのリンク、OS機能の提供、サンドボックス、コアが指定した呼び出しの実行を担当する。
依存解決、提供元の選択、起動と停止の順序、イベントの配信順序と方式、取り消しの契機は決めない。
ホストに判断を置くと、プラグイン開発者から見た枠組みの境界がホストの実装に漏れる。

## ホストランタイムが作るリソースとコアが作るリソースをどう分けるか

- 状態: 決定
- 結果: ホストランタイムはプラグイン定義とアクティベーションを所有し、コアは登録と Operation とプラグイン向けコンテキストと service context、provider は service resource を作る

ホストランタイムはComponentを読み、プラグイン定義とアクティベーションを作り、所有する。
コアは登録・更新の呼び出しでプラグイン定義の借用ハンドルを受け取り、安定したID、提供・利用するサービス、ライフサイクルを読む。アクティベーションのハンドルは受け取らず、IDで指示する。
コアは登録、Operation、プラグイン向けのコンテキスト、service contextのリソースを作り、WITでホストとプラグインに提供する。
providerはconsumerのservice取得ごとにservice resourceを作る。コアはservice contextを作り、ホストがconsumerのservice取得時にproviderのcreateへ渡す。
ホストはプラグインのコンテキストimportをコアのexportにリンクする。

WITのリソースは、作った側がハンドルを持ち続けるのではない。実装した側が破棄処理を書き、own<resource>を受け取った側がハンドルを所有してdropする。service resourceはproviderが実装し、consumerが所有する。service contextはコアが実装し、providerのservice resourceが所有する。プラグイン定義はホストランタイムが所有し、コアは借用して読む。アクティベーションはホストランタイムが所有し、コアはハンドルを持たず、IDで扱う。コアとホストは、後始末のためだけに別のowned handleを持たない。

## プラグイン定義とアクティベーションのリソース寿命をどうするか

- 状態: 決定
- 結果: ホストが定義とアクティベーションを作り所有する。コアは登録・更新時に定義の借用ハンドルを受け取って読み、アクティベーションはハンドルを持たず ID で指示する。定義は複数登録とアクティベーションで共用する

プラグイン定義はホストランタイムがComponentのWITのimport/exportから作り、所有する。一つの定義リソースを複数の登録とアクティベーションで共有できる。コアは所有権を持たず、登録・更新の呼び出しでホストランタイムから借用ハンドルを受け取って読む。コアはハンドルを保持せず、定義の生成を指示しない。コアは定義を使う登録がなくなったことを `definition-unused` でホストに伝え、ホストランタイムは定義を使う登録とアクティベーションがなくなった後に破棄する。
アクティベーションは、インスタンスの起動処理から終了処理の完了までを含む一回の実行ごとにホストランタイムが作り、所有する。コアは所有権を持たず、ハンドルも持たない。コアはホストが発行するIDで開始・停止・解放をホストランタイムに指示する。停止して起動し直すと新しいアクティベーションになる。ホストランタイムは終了処理の完了後に破棄する。

## プラグインとホストの信頼境界、権限、資源上限をどうするか

- 状態: 決定
- 結果: プラグインを信頼せず、コアとホストを信頼する。WIT import の権限は登録ごとのインスタンス生成時にホストが判定し、コアは許可された契約の中で提供元を選ぶ。許可の記録と来歴はホスト製品の責任、資源上限と背圧はホストが強制する

プラグインのWasm Componentは信頼しないコード、コアとホストランタイムは信頼するコードとする。プラグインのWIT importは権限の要求であり、対象にはOS機能、サービス契約、イベント契約のimportを含む。ホストランタイムは登録ごとのComponentインスタンスを生成するときに、宣言されたimportのうち許可したものだけを渡す。プラグイン定義を作るときには、ホストが対応しないサービス契約とイベント契約を拒否する。コアは、ホストが許可した契約の範囲でサービスの依存解決と提供元選択を行う。許可の判断と記録、成果物の来歴の確認はホスト製品の責任とする。Crystariumはmanifest、署名、成果物の検証形式を定めない。
ホストランタイムは、futureとstreamを含む資源上限と背圧を強制する。具体的な上限値と方式は製品ごとに決める。コアは停止、取り消し、完了待ちの順序と契機を扱う。

## コアとホストランタイムの間で何をやり取りするか

- 状態: 決定
- 結果: コアが命令し、ホストランタイムが事実を返す

コアは、登録ごとのインスタンスの生成、提供元サービスの結び付け、開始、停止、解放、イベントハンドラの呼び出し、WITハンドルの取り消しをホストに命令する。プラグイン定義とアクティベーションの生成はホストが行う。
ホストは、consumerがclient.getを呼ぶたびに、コアにservice contextを求める。コアは、consumerの状態と提供元の対応を確かめてservice contextを作る。
ホストは、イベント契約のsubscribe interfaceで受け付けた購読の登録と解除をコアに伝える。コアは購読を順序付ける。
ホストは、インスタンスの生成結果、importの充足可否、開始と停止の完了、失敗した段階、実行中の呼び出しとイベント処理の終了、終了処理の残り、service resourceの解放、ハンドルの取り消し結果を返す。
ホストはコアの命令なしに提供元を選ばず、起動と停止の順序を変えない。WITの残りのinterfaceの名前とシグネチャは未決である。

## プラグイン向けのコンテキストを誰が実装するか

- 状態: 決定
- 結果: コアが export し、ホストがプラグインの import にリンクする

プラグインは、`crystarium:core` と `crystarium:runtime` のWITを直接importしない。
プラグインは、サービス契約、イベント契約、`crystarium:plugin` のコンテキストを使う。
コアがコンテキストをexportし、ホストがプラグインのimportにリンクする。プラグインはホストとコアの分かれ目を知らない。

## プラグインの manifest を持つか

- 状態: 決定
- 結果: 持たない

プラグインはWITとWasm Componentだけで構成し、ホストランタイムがComponentのimport/exportから提供・利用するサービスと権限を読む。
manifestを別に持つと、WITのimport/exportと重複し、ビルドの失敗や差し替えで食い違う。
実装の版や成果物のdigestを別に記録する必要が出たときは、ビルドの記録としてアプリ側で扱い、プラグインのmanifestには戻さない。

## 静的にまとめる配布プロファイルを持つか

- 状態: 決定
- 結果: 持たない

wasm-onlyの静的合成、hybrid、native-embeddedを提供せず、ホストが複数のWasm Componentを読み込んで実行中の交換を行う形だけを対象にする。
単一のWasmにまとめるには合成の工程と配布形式が要るが、Crystariumの実行中のプラグイン交換と両立しない。
単一ファイル配布が必要になった場合は、この判断を見直す。

## プラグインのビルドを Crystarium が担うか

- 状態: 決定
- 結果: 担わない

プラグインのビルドは、wit-bindgen、wasm-tools、JCO、componentize-pyなど、各言語の既存のツールチェーンに任せる。
CrystariumはSDK、公式サンプル、独自のビルドツールを提供せず、公式の境界をWITに絞る。
ビルドの再現性やパッケージ形式はCrystariumの保証に含めず、言語ツールとホストの責任にする。

## ホストを Crystarium のリポジトリで管理するか

- 状態: 決定
- 結果: 管理しない

ホストは、CrystariumのコアとWITを使う別のリポジトリで実装し、実装言語と実行環境は製品ごとに選ぶ。
CrystariumはWasmランタイムやOSの機能を持たず、ホストランタイムがComponentのinstantiate、importのリンク、OSの機能、サンドボックスを担当する。
Crystariumが特定のホストを持つと、プラグインの契約とホストの実装が結び付き、別の環境で使いにくくなる。

## 公開する WIT にどの機能を最初から含めるか

- 状態: 決定
- 結果: サービス契約、プラグイン向けコンテキスト、ライフサイクル、設定、イベント、非同期、取り消し、ストリーム

最初から要件の範囲をWITに含める。プラグイン向けコンテキストには、エフェクト、子プラグイン登録、終了処理を含める。サービスはservice resourceとprovider interface、client interface、optional-client interfaceで表し、必須と任意の依存はclient interfaceとoptional-client interfaceのimportで表す。イベントはイベント契約のemitter interface、handler interface、subscribe interfaceで表す。後から足すと、イベントや取り消しの意味を途中で変えにくくなるためである。
MoonBitのWIT生成はasync、future、streamをMVPとして扱っており、error-contextなど未対応の範囲がある。固定したツールの版で確かめる。

## WIT の生成と実行に使うツールの版をどう固定するか

- 状態: 決定
- 結果: wit-bindgen 0.64.1、MoonBit 1.0.0-rc2、wasm-tools 1.264.0、Wasmtime 52.0.1 を基準にする

MoonBitのWIT生成でresource、async func、future、streamを生成し、MoonBitでコンパイルしてwasm-toolsでComponentにできることを確認した。Wasmtimeでasyncのexportを呼び出せることも確認した。
生成器の既知の制約は次とする。error-contextは扱わない。futureやstreamを返す関数はasyncにし、同期関数にしない。固定長リストとfutureやstreamを組み合わせない。エクスポートしたresourceのメソッドとdtorのselfはrepなので、self.rep()やself.drop()を呼ばず、self.0を使う。MoonBit生成器には--derive-showがない。
テスト用のRustプラグインはRust 1.94.0とwasm32-wasip2でビルドし、wit-bindgen 0.64.1のゲストバインディングをno_stdで使う。参照ホストはRust 1.100.1とWasmtime 52.0.1を使う。
ツールの版を上げるときは、この確認をやり直す。

## コアの非同期処理にどのランタイムを使うか

- 状態: 決定
- 結果: wit-bindgen が生成する async-core を使う

コンポーネントのasync exportの中で、MoonBitの標準ライブラリのasyncによるタスクグループを直接使うと、Wasmtimeでtrapした。wit-bindgenが生成するasync-coreのタスクグループとCondVarを使うと、exportの完了後も背景タスクが動き、別のexportからの通知で再開できた。
コアの非同期処理はasync-coreに移し、標準ライブラリのasyncを使わない。コンポーネントのexportが受け取るbackground-groupで、ランタイムの寿命を持つタスクを保持する。
コアのホスト境界の非同期処理は、Wasmtimeのrun-concurrentとAccessorで駆動する。
ホストがimportの実装中に、同じコアの別のexportを呼べることもWasmtimeで確認した。プラグイン向けコンテキストの操作をホストからコアへ転送し、コアが作ったコンテキスト資源をホストが保持する形に使う。
コアの WIT の待機にはタイムアウトを付けない。待機を打ち切るかどうかはホストが決め、コアのオペレーションと終了処理はそのまま続ける。

## コアの WIT 操作を async にするか

- 状態: 決定
- 結果: Operation を作る操作を async 関数にし、ホストが await して受け取る

同期の WIT export から async-core のタスクを spawn すると、コンポーネントのタスクがないため trap する。async export が受け取る TaskGroup を保持し、別の async export から spawn することはできる。そのため、Operation を作るコアの WIT 関数を async にし、ホストが await してハンドルと Operation を受け取る。id や snapshot の参照と scope.child は同期のままにする。待機のタイムアウトはホストが待機を打ち切り、コアの wait には付けない。

## プラグイン向けコンテキストをコアとホストの間でどう渡すか

- 状態: 決定
- 結果: コアが起動トークンから context 資源を返し、ホストがプラグインの context import を実装する

コアの起動処理は、ホストへ起動を依頼する前に、起動トークンとプラグイン向けコンテキストの対応を登録する。コアは `crystarium:core/host` の `context-for` で、トークンから `crystarium:plugin/context` の context resource をホストへ渡す。ホストは起動要求ごとに取得して保持し、プラグインの context import の実装に使う。プラグインの終了処理が終わったら、ホストは context resource を解放する。
ホストは起動、停止、終了処理を `crystarium:runtime/host` の async コマンドで受け、プラグインの start、stop、cleanup を呼ぶ。プラグインが export しない start、stop、cleanup、validate は呼ばず、その段階を完了したものとして扱う。プラグインの context import はプラグインごとの Component で型が一致するよう、ホストが実装する。
コアは登録、更新、置換で受け取ったプラグイン定義の借用ハンドルを呼び出しの終わりに明示的に drop する。

## 終了処理に渡すコンテキスト

- 状態: 決定
- 結果: cleanup は activation に対応するプラグイン向けコンテキストを受け取る

WIT の cleanup は context を引数に取る。ホストは activation ID を持つコンテキストを作り、cleanup の呼び出しごとに渡す。プラグインは cleanup の中でもコンテキストを使い、activation-id を読める。終了処理用のコンテキストに追加する操作は、この引数から使えるようにする。start に渡すコンテキストと同じ型を使い、終了処理専用の別型にはしない。

## プラグインの effect をどう扱うか

- 状態: 決定
- 結果: プラグインが effect interface を export し、context.effect でホストが create を呼んで cleanup 前に dispose する

`crystarium:plugin/context` の context resource に `effect: async func() -> result<_, error>` を置き、プラグインは `crystarium:plugin/effect` interface の `effect` resource と `create` を export する。プラグインが context.effect を呼ぶと、ホストはそのプラグインの `create` を呼び、返された effect resource を activation ごとに保持する。ホストは activation の cleanup で、プラグインの cleanup を呼ぶ前に effect を新しい順に `dispose` し、成功した effect を drop する。プラグインの cleanup が失敗して再試行しても、dispose 済みの effect は呼び直さない。コアの context resource の effect はホストの `create-effect` を呼ぶ。ホストがプラグインの start の待機中に同じプラグインの create を呼ぶ形になるが、Wasmtime の async 呼び出しで再入できる。テスト用の基本プラグインは effect を export し、cleanup で dispose 済みかを確かめる。

## 子プラグイン登録をどう WIT で表すか

- 状態: 決定
- 結果: context.install がホストの許可した名前を子プラグインとして親 activation の所有する scope に登録する

context resource に `install: async func(name: string, config: config) -> result<_, error>` を置く。プラグインはプラグイン定義のハンドルを持てないため、名前を渡し、ホストが対応表から許可した定義を選ぶ。ホストはコアの `install-child` を呼ぶ。コアは親 activation の active context から子プラグインを組み立て、activation の所有する scope に install する。子プラグインは親 activation の停止と cleanup に従う。install が返す engine の operation は管理対象でホストから直接 wait できないため、コアは `observe-operation` した操作をホストへ返す。参照ホストは子の開始 operation を待ち、テスト用の基本プラグインは child 設定で基本プラグインの子を登録する。コアの context resource の install はホストの `install-child` を呼ぶ。

## プラグイン向けコンテキストの future と stream をどう扱うか

- 状態: 決定
- 結果: context の非同期操作が WIT の future と stream を返し、drop で取り消す

context resource に `activation-future: async func() -> result<future<u64>, error>` と `activation-stream: async func() -> result<stream<u64>, error>` を置く。ホストは activation ID で解決する future と、activation ID を一度流して終わる stream を作って返す。プラグインは受け取った future を await し、stream を next で消費する。stream を途中で drop すると取り消す。テスト用の基本プラグインは future の値、stream の値と終端、stream の drop を確かめる。コアの context resource はホストの `activation-future` と `activation-stream` を呼ぶ。

## 設定検証を同期にするか非同期にするか

- 状態: 決定
- 結果: WIT の validate を async func にし、コアが定義を適用する前にホスト経由で呼ぶ

WIT のプラグインの `validate` は async func にする。コアは登録、更新、交換をエンジンへ適用する前に、定義の lifecycle の validate が真なら、ホストに設定検証を依頼する。検証に失敗した要求は登録や変更を増やさず、ホストが返したエラーをそのまま返す。同期の validate は async のホスト import から Wasmtime の型付きバインディングで呼べないため、非同期にする。MoonBit 実装内部の validate は同期のままで、WIT の境界では非同期にする。

## プラグインの stop と cleanup の順序と失敗をどう扱うか

- 状態: 決定
- 結果: stop が成功してから cleanup を呼び、失敗した関数から retry_stop で再開する

ホストはactivationの終了でstopを呼び、成功してからcleanupを呼ぶ。stopが失敗した場合はcleanupを呼ばず、終了処理の再開ではstopからやり直す。cleanupが失敗した場合は、成功済みのstopを呼び直さずcleanupから再開する。ホストのstopとcleanupは冪等にし、成功した関数は再試行で呼び直さない。activationとコアのコンテキストリソースは、stopとcleanupの両方が成功した後に解放する。

## WIT パッケージをどう分けるか

- 状態: 決定
- 結果: コア、ホストランタイム、プラグイン、サービス、イベントを別パッケージにする

WITは`crystarium:`名前空間を使い、`crystarium:core`、`crystarium:runtime`、`crystarium:plugin`、`crystarium:<service>`、`crystarium:<name>-events`に分ける。パッケージごとに版を付ける。サービスやイベントを追加しても、コアやホストランタイムの版を上げなくて済む。
各サービスのパッケージには、service resource、provider interface、required用のclient interface、任意用のoptional-client interfaceを置く。
サービスIDはWITのパッケージ名とinterface名で表し、Crystarium独自のキーを持たない。

## サービス契約の WIT interface をどう名付けるか

- 状態: 決定
- 結果: `service`、`provider`、`client`、`optional-client`。サービス ID はパッケージ名と `service` interface 名

各サービスのパッケージでは、`service` interface に `service` resource を置き、その中の `service` resource がサービス操作を持つ。`provider` interface の `create` が service resource を作り、`client` と `optional-client` interface の `get` が service resource または option を返す。サービス ID はパッケージ名と `service` interface 名で表す。例は `crystarium:clock/service` とする。
provider が export する service resource と provider interface、consumer が import する client interface の役割は、これまでの決定から変えない。

## イベント契約の WIT パッケージと interface をどう名付けるか

- 状態: 決定
- 結果: `crystarium:<name>-events` パッケージ、`<event>`、`<event>-handler`、`<event>-subscribe` interface。イベント ID はパッケージ名と `<event>` interface 名

イベント契約はサービス契約とは別の `crystarium:<name>-events` パッケージに置き、複数のイベントを置ける。イベント `<event>` ごとに、emitter interface `<event>`、handler interface `<event>-handler`、subscribe interface `<event>-subscribe` を置く。emitter interface の関数は `emit`、handler interface の関数は `handle`、subscribe interface は `subscription` resource と `subscribe` を持つ。イベント ID はパッケージ名と emitter interface 名で表す。例は `crystarium:clock-events/tick`、`crystarium:clock-events/tick-handler`、`crystarium:clock-events/tick-subscribe` とする。
イベント契約のパッケージに複数のイベントを置いても、イベントごとに三つの interface を持つ。イベントの方式は interface 名ではなく、関数の型で表す。

## 第三者の契約の名前空間をどうするか

- 状態: 決定
- 結果: `crystarium:` 名前空間は Crystarium の契約に予約し、第三者は独自の名前空間を使う

`crystarium:` 名前空間のサービス契約とイベント契約は Crystarium が定める。第三者のサービス契約とイベント契約は独自の WIT 名前空間を使い、ホストが対応する契約の集合を選ぶ。Crystarium は第三者の名前空間を審査しない。ホストが第三者の契約を対応する場合も、サービス契約とイベント契約の interface の役割と名前の形は Crystarium の契約に合わせる。

## WIT パッケージの版の互換性をどう判定するか

- 状態: 決定
- 結果: 同じメジャー版、0.x は同じマイナー版を互換とする

ホストはプラグインを起動する前に、要求された版と提供された版を照合する。
版の範囲を広げすぎると、型の違うサービスを呼び出す危険が増える。ホストが対応するサービス契約とイベント契約、それらの版の集合の中でも、ホストがその版の型付きコードや互換アダプタを持たない場合は、プラグインを起動しない。

## WIT の版が異なる interface をどう橋渡しするか

- 状態: 決定
- 結果: ホストが対応する版の型付きコードと互換アダプタを持ち、参照ホストは 0.1.0 の provider と 0.2.0 の consumer をアダプタで接続する

サービス ID は WIT のパッケージ名と interface 名で表すため、コアの service key は版を含めない。版の照合と変換はホストの責務にする。ホストは対応する版の集合を `supported-services` と `supported-events` でコアへ示し、各版の型付きコードを生成する。要求された版が対応する版の集合にない場合や互換アダプタがない場合は、その定義を作らない。要求側と提供側の型が異なる場合は、ホストの互換アダプタが service resource のメソッドを変換して提供側へ転送する。参照ホストは `test:echo@0.1.0` の provider と `test:echo@0.2.0` の consumer を対応させ、v0.2.0 の `echo(message, suffix)` を v0.1.0 の `echo(message + ":" + suffix)` として呼び出す。

## 参照ホストを参照ホストからどう分けるか

- 状態: 決定
- 結果: 参照ホストを独立クレートにし、テストのシナリオはそれを利用する

参照ホストは `host/` の独立クレート `crystarium-host` に置く。参照ホストは `tests/host/` のバイナリにし、参照ホストの公開 API と、テストのためのシナリオを使う。参照ホストはコアの実行時、登録、更新、解除、close の操作を非同期メソッドとして公開し、プラグインの読み込みと定義の作成を行う。`HostConfig` は WASI のポリシー、資源の上限、fuel、epoch の間隔とタイムアウト、許可するサービス契約とイベント契約を定める。ホストは WASI の import をコアとプラグインのリンカに追加し、資源の上限をストアに設定し、fuel と epoch を有効にする。診断はホストの状態に記録する。許可リストが空の場合はテスト用の既定の契約を使う。これにより、製品ホストの実行環境を決める前に、参照ホストの API と設定をコンポーネントテストで確かめられる。

## 同じプラグインを複数登録したときの Component インスタンス

- 状態: 決定
- 結果: 登録ごとに新しいインスタンスを作る

Crystariumは登録ごとに設定と状態を持つため、Componentのインスタンスも登録ごとに分ける。
1つのインスタンスを共有すると、ゲスト側で登録IDごとに状態を分け、停止と再起動の扱いが複雑になる。
インスタンス数が増えることは引き受ける。

## コアがホストに公開する操作

- 状態: 決定
- 結果: 実行時の作成、登録・更新・解除、構成の差分適用、状態参照、閉鎖

コアはWasm Componentとして、これらの操作をWITで提供する。
登録・更新・解除・閉鎖を含め、Operation を作る操作は async で、ホストが await してハンドルと Operation を受け取る。待つときは Operation の wait を async で呼ぶ。途中の状態を見たり、別の操作と並行させたりできる。

## プラグイン定義をどの形でコアに渡すか

- 状態: 決定
- 結果: ホストランタイムが所有する WIT のリソースを、コアが借用して読む

ホストランタイムがComponentのWITのimport/exportからプラグイン定義を作り、所有する。ホストは登録・更新の呼び出しで定義の借用ハンドルをコアに渡し、コアは借用して読む。定義のリソースは`crystarium:runtime`に置く。
WITは借用ハンドルを戻り値にできず、呼び出しをまたいで保持できないため、コアは定義を保持せず、生成も指示しない。コアは登録の生成・解除をホストに伝え、定義の解放をホストに任せる。
コアは型付きの詳細を持たず、提供・利用するサービスID、ライフサイクル、安定した同一性だけを読む。
データのレコードで渡すより、コピーと型の同期を減らせる。

## プラグイン定義リソースのメソッドと同一性をどうするか

- 状態: 決定
- 結果: identity、provides、requires、lifecycle、event-imports、event-exports を読み取る。同一性は Component の SHA-256

プラグイン定義リソースは、identity、provides、requires、lifecycle、event-imports、event-exportsの6つを読み取るメソッドを持つ。
identityは、ホストランタイムが読み込んだ最終的なWasm Componentのバイト列のSHA-256とする。登録ID、設定、有効・無効、ファイルパス、インスタンスIDは含めない。同じバイト列なら同じ定義、コードが変われば別の定義になる。コアは値の中身を解釈せず、同じ定義かどうかの比較にだけ使う。manifestは要らず、来歴の証明ではない。
providesは提供するサービスのIDと版、requiresは利用するサービスのID、版、必須か任意か、lifecycleは開始、停止、終了処理、設定検証のうちプラグインがexportしているものを返す。event-importsとevent-exportsは、イベントのIDと版、方式を返す。必須と任意の区別は、client interfaceとoptional-client interfaceのimportからホストが判断する。

## サービスをプラグインにどう渡すか

- 状態: 決定
- 結果: ホストランタイムが client interface を実装し、service resource を渡す

サービスはWITのresourceにし、providerがconsumerのservice取得ごとにservice resourceを作る。
consumerはrequiredのclient interfaceまたは任意のoptional-client interfaceをimportし、getでservice resourceを受け取る。getの引数で利用条件を渡す。
ホストランタイムがclient interfaceを実装し、コアが選んだproviderのcreateを呼んでservice resourceをconsumerに渡す。
consumerのservice呼び出しはproviderへ届き、コアを通らない。ホストランタイムは、実行環境がproviderのservice resourceをconsumerに直接渡せる場合は直接渡し、そうでない場合はconsumer向けのservice resourceを実装してproviderのservice resourceへ転送する。
型の一致はWITのサービス契約とホストの型付きバインディング、またはComponent Modelのリンカで確かめる。プラグインのコンテキストimportは、コアのexportにリンクする。

## サービス呼び出しの利用条件をどう結び付けるか

- 状態: 決定
- 結果: service の取得ごとに作る service resource に、コアが作る service context を結び付ける

Crystariumのサービス呼び出しは、利用側がservice resourceを取得するときに渡す利用条件と、スコープのinterceptsを、順序付きの層として渡す。
現行コードを読む限り、利用条件の層はプラグイン定義とスコープのinterceptsから決まり、スコープは作った後に変わらない。呼び出し時の条件はactivationごとに固定と見なせる。WITでは、プラグイン定義のinterceptsをclient.getの引数に移し、スコープのinterceptsを`scope.intercept`で設定する。
コアがservice contextを作り、providerがservice resourceに保持する。providerは呼び出し時にservice contextから利用条件の層を読み、契約の合成規則で合成する。
consumerはservice resourceのメソッドを呼ぶだけで、コンテキスト引数を渡さない。

## 任意依存を WIT でどう表すか

- 状態: 決定
- 結果: optional-client interface の option<service> で受ける

WITのimportは必須なので、任意依存は直接importしない。
サービス契約にrequired用のclient interfaceと任意用のoptional-client interfaceを置き、consumerはoptional-clientをimportしてgetでoption<service>を受ける。
必須か任意かはプラグインのWIT importで分かり、manifestは要らない。

## service resource と service context の寿命をどうするか

- 状態: 決定
- 結果: client.get ごとに service resource と service context を作り、consumer の終了処理が終わるまで有効にする

service resourceはproviderが実装し、consumerがハンドルを所有する。consumerのservice取得ごとに新しいservice resourceとservice contextを作る。consumerは取得したservice resourceを保持して使う。service contextはコアが実装し、providerのservice resourceがハンドルを所有する。
service resourceはconsumerの終了処理が終わるまで有効で、終了処理中の新しい取得も許す。終了処理が失敗して再開待ちの間も有効にする。consumerが停止するとservice contextを無効化し、ハンドルをdropする。
providerは、依存するconsumerがすべて停止してservice resourceを解放するまで停止しない。providerを交換するときも、consumerを止めて解放してから古いproviderを止める。providerのcreateが失敗した場合は、service resourceを作らず、service contextを解放し、エラーをclient.getの呼び出し元へ返す。consumerの起動は失敗する。
service resourceはconsumerの外へ渡さない。providerはservice contextをservice resourceの外へ持ち出さない。

## service 取得をコアとホストの間でどう表すか

- 状態: 決定（参照ホストは転送方式）
- 結果: コアが provider と service context を返し、ホストが provider の create を呼んで service resource を包む

コアは `crystarium:core/operations` に `acquire-service` と `acquire-optional-service` を公開する。`acquire-service` は consumer の activation、service ID、`client.get` の利用条件を受け取り、選んだ provider のホスト activation ID と service context を返す。`acquire-optional-service` は provider が起動していなければ none、起動していれば provider のホスト activation ID と service context を返す。コアは `context-for` でホスト activation ID と内部の activation context を対応付け、consumer が宣言した service key で provider を選ぶ。任意の依存だけを持つ consumer は provider がなくても起動し、provider が追加されるとコアが consumer を起動し直す。テスト用の契約では、ホストがコアの非同期操作と provider の呼び出しを待てるように、`client.get`、`optional-client.get`、service の操作を async にする。

コアは service context を WIT リソースとして作り、ホストはその layers を読んでホスト所有の service context に写す。ホストは provider の create にホストの service context を渡し、provider の service resource がそれを所有する。テスト用の echo 契約では、service context の layers は `client.get` の利用条件の後に、`scope.intercept` で設定したスコープの利用条件を外側から内側の順に入れる。任意の依存では、provider がいなければホストがコアから none を受け取り、provider の create を呼ばずに consumer へ none を返す。

ホストは provider の create が返した service resource をホスト所有の service resource で包み、consumer に返す。consumer の service 呼び出しはホストが provider の service resource へ転送する。Wasmtime 52 のホストリンカは、ある Component の resource の export を別の Component の import に直接結ぶ API を持たず、`with` で resource を `ResourceAny` に直接対応付けることもできない。静的な Component 合成は要件で提供しないため、参照ホストは転送する側を使う。これは参照ホストの実装選択であり、ホストランタイムの要件は、実行環境が直接渡しを支持する場合は直接渡し、そうでない場合は転送することである。Rust の時空間合成可能性フレームワークも、[spatiotemporal](https://github.com/curtiseng/spatiotemporal) は能力を文字列へ投影し、[dougong](https://github.com/greatwallisme/dougong) は service-key と method id とバイト列の動的チャネルを使い、[cordis_wasm](https://github.com/wwog/cordis_wasm) は ServiceDispatcher と MessagePack を使う。Crystarium の参照ホストは WIT の型付きサービス契約を保つため、型付きのホスト resource で包んで転送する。consumer が service resource を drop すると、ホストは provider の service resource を解放待ちに積み、次の activation 操作または service 取得で解放する。provider の service resource の破棄で service context も解放する。consumer の終了処理中も client.get で service を取得でき、コアは cleanup 用の context で service を返す。ホストは consumer の終了処理が終わるまで provider を止めない。参照ホストは provider を起動したまま consumer を削除し、cleanup での取得と呼び出しを確かめる。

## ホストランタイムがサービス契約ごとの型付きコードをどう用意するか

- 状態: 決定
- 結果: ホストが対応するサービス契約とイベント契約、それらの版をビルド時に固定し、既存の WIT ツールで型付きコードを作る

ホストのプロジェクトが、対応するサービス契約とイベント契約、それらの版の集合を選び、wit-bindgenなどの既存のWITツールでclient interface、emitter interface、subscribe interfaceを実装し、providerのcreateとhandler interfaceの呼び出しを用意する型付きコードを作る。Crystariumはホスト向けの生成ツールを提供しない。
ホストは対応する契約と版の集合を `supported-services` と `supported-events` でコアへ示し、プラグイン作者にはホスト製品のドキュメントなどで示す。Crystariumはmanifestを提供しない。
ホストは、対応する集合にないサービス契約やイベント契約を使うプラグインを受け付けない。プラグインの定義を作るときに、必要な契約を実装できるかを確かめる。
サービス契約やイベント契約を追加するたびに、ホストの生成と再ビルドが必要になる。実行時に任意のWITを扱うホストは、製品ごとの拡張として別に設計する。

## サービスごとの利用条件の合成規則を WIT でどう表すか

- 状態: 決定
- 結果: コアは層を渡し、provider が契約の合成規則で合成する

コアは、利用側がclient.getで渡した利用条件とスコープの利用条件を、順序付きの層としてservice contextに入れる。providerは呼び出し時にその層を読み、サービス契約に定める合成規則で合成する。既定のJSONオブジェクトの浅い合成もproviderが行う。コアは独自の合成関数を持たない。
ホストランタイムは合成に関与しない。サービスの初期の利用条件もproviderが持ち、合成規則の正しさはサービス契約のテストで確かめる。

## サービスを識別する名前を何にするか

- 状態: 決定
- 結果: WIT のパッケージ名と interface 名

サービスの提供側と利用側は、WITの同じパッケージとinterfaceを共有する。
ホストとコアはその名前をサービスIDとして扱い、Crystarium独自のサービスキーをWITの境界へ持ち込まない。client interfaceとoptional-client interfaceとprovider interfaceは同じサービス契約に含まれ、サービスIDはservice resourceのinterface名で表す。

## 設定をどう渡すか

- 状態: 決定
- 結果: コアの WIT では JSON、プラグインとの型付き変換はホスト

Crystariumの設定の比較と合成はJSONを前提にしているため、コアのWITでも設定をJSONの値として渡す。
プラグインとの型付きの設定の変換はホストランタイムが行う。
コアは設定の型を知らずに、更新の有無と合成を扱える。

## エラーをどう表すか

- 状態: 決定
- 結果: 共通の WIT のエラー型

コアの操作とホストランタイムの境界で、種類と詳細を持つ共通のエラー型を使う。
サービス固有のエラーはサービス契約で定義し、サービス呼び出しの呼び出し元へ直接返る。コアはそれらのサービス固有のエラーを横取りしない。
失敗の種類で再試行や停止の扱いを分けられる。

## イベントをどう表し、誰が配信を決めるか

- 状態: 決定
- 結果: WIT の interface の関数、配信はコアが決めホストが呼ぶ

イベント契約は、送る側がimportするemitter interfaceと、受け取る側がexportするhandler interfaceを持つ。イベントはWITのinterfaceの関数として型付きで定義する。
配信の順序、優先度、途中で止めるかどうかはコアが決め、ホストランタイムがコアの指示でハンドラを呼ぶ。
Crystariumのイベントの意味をホストの実装に合わせて変えない。

## イベントの登録をどう表すか

- 状態: 決定
- 結果: handler interface を export し、イベント契約の subscribe interface で購読する

WITには第一級の関数型がないため、コールバックを値として登録せず、handler interfaceをexportして購読する。
イベント契約は、送る側がimportするemitter interface、受け取る側がexportするhandler interface、ホストランタイムが実装するsubscribe interfaceを持つ。受信側のプラグインはhandler interfaceをexportし、subscribe interfaceを呼んで購読resourceを受け取る。購読resourceはホストランタイムが実装し、プラグインがdropすると解除される。購読はプラグインのactivationとイベントscopeに属し、優先度は購読時に決める。登録順は購読の登録順とする。
一つのプラグインは同じイベントに一つのhandler interfaceをexportできる。複数の異なるhandlerが必要なら、プラグイン内で振り分けるか、同じプラグインを複数登録する。同じhandlerに対する複数の購読は許す。
イベントの方式はイベント契約のemitter interfaceとhandler interfaceの型で定め、配信の順序、優先度、停止はコアが決め、型付きの呼び出しはホストランタイムが行う。waterfallはホストが作る継続resourceを使う。イベント登録は`crystarium:plugin`のコンテキストではなく、イベント契約のsubscribe interfaceに移す。

## イベントの emit 方式を WIT の関数型でどう表すか

- 状態: 決定
- 結果: 非同期の emit と handle、優先度付き購読、コアが配信順序を決める

テスト用の emit 方式のイベント契約 `test:tick-events` では、emitter interface の `emit` と handler interface の `handle` を `async func(value: u32) -> result<_, error>`、subscribe interface の `subscribe` を `async func(priority: s32) -> result<own<subscription>, error>` とし、購読 resource を返す。コアは `crystarium:core/operations` の `event-subscribe`、`event-dispatch`、`event-unsubscribe` を公開し、購読を優先度の小さい順、同じ優先度では登録順に並べる。コアはホストの `dispatch-handler` に handler activation、イベント ID、token を渡し、ホストが型付き handler を呼ぶ。すべての handler を呼んだ後で最初のエラーを返す。購読 resource の drop はホストが受け取り、次にイベントを送る前にコアの `event-unsubscribe` へ反映する。drop 後に送られたイベントはその購読に届かない。activation の停止時には、コアがその activation の購読をすべて解除する。イベント scope は `scope.isolate-events` で分け、通常の子スコープは親のイベント scope を継承する。コアは送信元の activation と同じイベント scope の購読だけに配信する。bail 方式と serial 方式は、emitter の emit と handler の handle が continue か stop(u32) を返し、コアが `event-dispatch-decision` で最初の stop まで呼ぶ契約にした。ホストは handler の stop 値を文字列にしてコアへ返し、コアは最初の stop 値を送り手へ返す。エラーはその場で送り手へ返す。bail と serial は WIT では handler がどちらも非同期であり、型は同じ decision なので、同じ操作で配送し、イベント定義の方式で区別する。

## イベントの bail と serial 方式を WIT の関数型でどう表すか

- 状態: 決定
- 結果: 非同期の emit と handle が decision を返し、コアが最初の stop で打ち切る

テスト用の bail イベント `test:tick-events` の `tick-bail` と serial イベント `tick-serial` では、emitter の `emit` と handler の `handle` を `async func(value: u32) -> result<decision, error>` とし、`decision` を `continue` または `stop(u32)` の variant にする。コアは `operations` の `event-dispatch-decision` を公開し、購読を優先度と登録順に並べて handler を順に呼び、最初の `stop` までを配送する。コアはホストの `dispatch-handler-decision` に handler activation、イベント ID、token を渡し、ホストは stop 値を文字列にして返すか、続行なら none を返す。コアは最初の stop 値をそのまま送り手に返し、エラーはその場で返す。stop 値の型はイベント契約ごとにホストが変換する。bail と serial は WIT の handler がどちらも非同期なので、同じ操作を使い、イベント定義の方式で区別する。

## イベントの parallel 方式を WIT の関数型でどう表すか

- 状態: 決定
- 結果: 各購読を並行に呼び、成功値とエラーの一覧を購読順に返す

テスト用の parallel イベント `test:tick-events` の `tick-parallel` では、handler の `handle` を `async func(value: u32) -> result<u32, error>` とし、emitter の `emit` は handler ごとの結果を `success(u32)`、`failed(error)`、`cancelled`、`skipped` の variant の一覧として返す。コアは `operations` の `event-dispatch-parallel` を公開し、購読ごとの handler 呼び出しを background のタスクグループで並行に開始し、購読順に結果を待つ。コアはホストの `dispatch-handler-parallel` に handler activation、イベント ID、token を渡し、ホストは成功値を文字列で返すか、handler のエラーを返す。コアはホストの呼び出し結果を `event-outcome` の success または failed に変換する。参照ホストは、エラーを返す receiver と値を返す receiver を登録し、送る側が購読順に failed と success を受け取ることを確かめる。

## イベントの waterfall 方式を WIT の関数型でどう表すか

- 状態: 決定
- 結果: handler がホストの継続 resource を呼び、コアが次の handler を選んで連鎖する

WIT には関数型がないため、waterfall の継続は handler interface が受け取る `next` resource で表す。テスト用の `test:tick-events` では、`tick-waterfall-next` が `call` を持つ `next` resource を定義し、`tick-waterfall-handler` の `handle` は入力値と `own<next>` を受け取る。emitter の `emit` は入力値と、handler がすべて次へ渡したときに返す終端値を受け取る。コアは `operations` の `event-dispatch-waterfall` で最初の handler を呼び、ホストに継続 ID を渡す。ホストは `next` resource を実装し、handler が `next.call` を呼ぶとコアの `event-waterfall-continue` を呼ぶ。コアは継続 ID から次の購読を選び、ホストの `dispatch-handler-waterfall` で次の handler を呼ぶ。handler が次へ渡さずに値を返したときは、その値を結果として返す。後続の handler がなくなったときは終端値を返す。参照ホストは、二つの handler が連続して次へ渡す場合と、途中で次へ渡さずに返す場合を確かめる。

## 非同期と取り消しを誰が扱うか

- 状態: 決定
- 結果: 停止の順序と契機はコア、WIT のハンドルの取り消しはホスト

コアはライフサイクルと所有者を管理し、停止の順序と取り消しの契機を決める。
ホストランタイムはfutureやstreamのハンドルの取り消しと完了待ちを行い、結果をコアに返す。
コアがWITのハンドルを持たなくても、停止と取り消しの整合を保てる。

## Wasm 以外のコンパイルターゲットを残すか

- 状態: 決定
- 結果: Wasm だけに絞る

CrystariumのコアのコンパイルターゲットはWasmだけにし、jsとnativeのターゲット、examplesを削除する。
コアをWasm Componentとして公開し、ホストのWasmランタイム上で動かす。
JSやネイティブの実行環境はホストの実装側で選ぶ。

## 参照ホストとプラグインをどう置くか

- 状態: 決定
- 結果: tests/ に Rust と Wasmtime のホストと Rust のプラグインを置く

公式サンプルを置かないため、テストに必要な最小のホストとプラグインをtests/に置く。
ホストランタイムはRustとWasmtime、プラグインはRustで作り、WITの生成、コアとホストランタイムの境界、Wasm Componentの接続を確かめる。
参照ホストは、ComponentのWITからプラグイン定義のサービス、要求、ライフサイクル、イベントを読み、基本プラグインの登録、更新、解除と登録ごとのComponentインスタンス、設定検証、停止失敗とcleanup失敗からの再開、echoサービス契約のproviderとconsumerの起動順、必須・任意のconsumer、scope利用条件、provider create失敗、終了処理中のservice取得、provider更新に伴うconsumerの再起動、ローダーによる構成の差分適用、start・stop・cleanup・validateをexportしない開始専用プラグインと開始をexportしないプラグインのライフサイクル、イベント配送、定義の利用終了通知を受けた定義とコンポーネントインスタンスの解放と再利用時の再生成を確かめる。直接のservice resourceの受け渡しはまだ確かめない。
コアは生成async-coreのComponent用importを持つため、MoonBitのテストランナーでは起動できない。テストはWIT境界のRustホストで実行し、旧MoonBitテストは削除する。
製品のSDKやサンプルとしては扱わない。

## 既存の sdk/ と poc/ を残すか

- 状態: 決定
- 結果: 削除する

sdk/のNode.jsホスト、言語別サンプル、ビルドスクリプトと、poc/wasm-plugins/の試作を削除する。
関連する文書とCI手順も取り除き、コアとWITに集中する。
試作の履歴はgitに残る。

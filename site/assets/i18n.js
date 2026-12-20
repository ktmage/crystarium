window.CRYSTARIUM_I18N = {
  en: {
    "meta.title": "Crystarium — Compose plugins by dependency",
    "meta.description":
      "Crystarium is a plugin framework that implements Cordis's Context Paradigm in MoonBit. Reversible effects, typed services, and reactive dependencies let plugins start and stop safely.",

    "a11y.skip": "Skip to content",
    "a11y.menu": "Toggle navigation",
    "a11y.copyCode": "Copy code",
    "a11y.newTab": "(opens in a new tab)",
    "a11y.primaryNav": "Primary",
    "a11y.footerNav": "Footer",
    "a11y.home": "Crystarium home",

    "lang.toggleLabel": "日本語",
    "lang.toggleAria": "Switch language to Japanese",

    "nav.features": "Features",
    "nav.how": "How it works",
    "nav.start": "Get started",
    "nav.docs": "Docs",
    "nav.github": "GitHub",

    "hero.eyebrow": "MoonBit plugin framework",
    "hero.title": 'Compose plugins <br><span class="accent">by dependency.</span>',
    "hero.lead":
      "Crystarium is a plugin framework that implements Cordis's Context Paradigm in MoonBit. Plugins wait for the typed services they need, restart when a provider changes, and wait for async work and cleanup to finish before they stop.",
    "hero.ctaStart": "Get started",
    "hero.ctaGitHub": "View on GitHub",
    "hero.facetsLabel": "Three colors, three ideas",
    "hero.facet1": "Reversible effects",
    "hero.facet2": "Reactive dependencies",
    "hero.facet3": "Composition through contexts",
    "hero.readmeLink": "Read the README",

    "code.copy": "Copy",
    "code.copied": "Copied",
    "code.output": "Output",
    "code.tabPlugin": "Plugin",
    "code.tabHost": "Host",
    "code.fullExample": "Full example",
    "code.tabsAria": "Example code tabs",

    "spec.aria": "Project facts",
    "spec.targets.label": "TARGETS",
    "spec.targets.value": "JavaScript + WebAssembly",
    "spec.core.label": "CORE",
    "spec.core.value": "core/runtime",
    "spec.license.label": "LICENSE",
    "spec.license.value": "MIT",
    "spec.status.label": "STATUS",
    "spec.status.value": "Experimental",

    "features.title": "Three ideas. One runtime.",
    "features.lead":
      "A small core coordinates plugin lifetimes through three ideas borrowed from Cordis: reversible effects, reactive dependencies, and composition through contexts.",

    "features.pillar1.title": "Reversible effects",
    "features.pillar1.lead":
      "Group work with ctx.with_effect and undo just that group with EffectHandle.dispose().",
    "features.pillar1.item1.title": "Clean up together",
    "features.pillar1.item1.desc":
      "Tasks, resources, subscriptions, and child plugins are cleaned up together.",
    "features.pillar1.item2.title": "Wait for shutdown",
    "features.pillar1.item2.desc":
      "Stopping cancels async work, waits for cleanup, and retries from the point of failure.",

    "features.pillar2.title": "Reactive dependencies",
    "features.pillar2.lead":
      "Typed services and explicit requirements tell the runtime when a plugin can start.",
    "features.pillar2.item1.title": "Typed services",
    "features.pillar2.item1.desc":
      "Identify functions and values with ServiceKey<T>; required services must be available before startup.",
    "features.pillar2.item2.title": "Restart on change",
    "features.pillar2.item2.desc":
      "When a provider's configuration or implementation changes, consumers stop and restart with it.",
    "features.pillar2.item3.title": "Flexible events",
    "features.pillar2.item3.desc":
      "Dispatch sequentially or in parallel, stop early, or pass control to the next handler. Priorities survive restarts.",

    "features.pillar3.title": "Composition through contexts",
    "features.pillar3.lead":
      "Scopes, realms, and declarative loading make plugin lifetimes composable.",
    "features.pillar3.item1.title": "Scopes and realms",
    "features.pillar3.item1.desc":
      "Group lifetimes with scope.child() and isolate resolution per key with scope.isolate(key.realm()). Sibling scopes can share a provider through the same realm.",
    "features.pillar3.item2.title": "Declarative loading",
    "features.pillar3.item2.desc":
      "Loader.reload applies stable-ID diffs, keeps unchanged instances running, and restores the previous configuration on failure.",
    "features.pillar3.item3.title": "Observable state",
    "features.pillar3.item3.desc":
      "Inspect plugin state, selected providers, errors, and configuration results while the application runs.",

    "quote.text":
      '<span class="q1">Revertible effects. </span><span class="q2">Reactive dependencies. </span><span class="q3">Composition through contexts.</span>',
    "quote.source": "From the Cordis Context Paradigm paper",
    "quote.link": "Read the paper",

    "how.title": "Three pieces, composed.",
    "how.lead":
      "A plugin defines its contract with keys, declares what it provides and requires, and leaves the rest to the runtime. Crystarium starts plugins as their services become available and recomposes them when they change.",
    "how.step1.title": "Define the contract",
    "how.step1.desc":
      "Service and event keys carry both the identifier and the type that plugins share.",
    "how.step2.title": "Declare providers and consumers",
    "how.step2.desc":
      "Pass provides and requires to Plugin::new. The startup function receives a Context for providing services and registering cleanup.",
    "how.step3.title": "Let the runtime compose",
    "how.step3.desc":
      "install, update, replace, and remove return an Operation. The runtime waits for required services and orders every stop by dependency.",

    "start.title": "Run the clock example.",
    "start.lead":
      "Clone the repository, fetch dependencies, and run the example on JavaScript or WebAssembly. Both targets print the same two lines.",
    "start.requirements":
      "Current setup and CI target macOS on Apple Silicon with mise installed.",
    "start.setup": "Prepare the environment",
    "start.run": "Run it",
    "start.output": "Output",
    "start.tabsAria": "Run target tabs",
    "start.guideLink": "Read the full setup guide",

    "resources.title": "Read, run, and inspect.",
    "resources.lead":
      "From the overview and examples to tests and the Wasm plugin PoC.",

    "resources.readmeEn.title": "README",
    "resources.readmeEn.desc":
      "Features, development setup, examples, tests, and source layout.",

    "resources.readmeJa.title": "README (Japanese)",
    "resources.readmeJa.desc": "The overview and setup guide in Japanese.",

    "resources.clock.title": "Clock service",
    "resources.clock.desc":
      "A plugin that provides a time value and another that waits for it.",

    "resources.reload.title": "Revision updates",
    "resources.reload.desc":
      "Keeps instances running when the same configuration is reapplied, and updates only when the revision changes.",

    "resources.wasm.title": "Wasm plugins in other languages",
    "resources.wasm.desc":
      "An experiment connecting Rust, TypeScript, and Python components to Crystarium on a Node.js host.",

    "resources.github.title": "GitHub",
    "resources.github.desc": "Source code, issues, and contribution guidance.",

    "status.kicker": "Status",
    "status.title": "Experimental software",
    "status.desc":
      "Crystarium is under active development. Features and documentation may be incomplete, and API stability, security, and continued maintenance are not guaranteed.",
    "status.link": "Read the full notice in the README",

    "footer.tagline": "Cordis's Context Paradigm, in MoonBit.",
    "footer.explore": "Explore",
    "footer.project": "Project",
    "footer.features": "Features",
    "footer.how": "How it works",
    "footer.start": "Get started",
    "footer.docs": "Docs",
    "footer.github": "GitHub",
    "footer.readme": "README",
    "footer.license": "MIT License",
    "footer.paper": "Paper",
    "footer.rights": "© 2026 ktmage · MIT License",
    "footer.built": "A MoonBit project. Hosted on GitHub Pages."
  },

  ja: {
    "meta.title": "Crystarium — Cordis の Context Paradigm を実装した MoonBit プラグイン基盤",
    "meta.description":
      "Crystarium は、Cordis の Context Paradigm を MoonBit で実装したプラグイン基盤です。取り消せる操作、型付きサービス、依存関係に応じた再構成で、プラグインを起動・停止します。",

    "a11y.skip": "本文へスキップ",
    "a11y.menu": "メニューを開閉",
    "a11y.copyCode": "コードをコピー",
    "a11y.newTab": "（新しいタブで開く）",
    "a11y.primaryNav": "メインナビゲーション",
    "a11y.footerNav": "フッターナビゲーション",
    "a11y.home": "Crystarium ホーム",

    "lang.toggleLabel": "English",
    "lang.toggleAria": "英語に切り替える",

    "nav.features": "機能",
    "nav.how": "仕組み",
    "nav.start": "はじめる",
    "nav.docs": "ドキュメント",
    "nav.github": "GitHub",

    "hero.eyebrow": "MoonBit プラグイン基盤",
    "hero.title":
      'Cordis の <span class="accent">Context Paradigm</span> を<br>MoonBit で実装したプラグイン基盤',
    "hero.lead":
      "プラグインは必要な型付きサービスが揃ってから起動し、提供元が変われば起動し直します。停止時は非同期処理の中断と後始末の完了を待ちます。",
    "hero.ctaStart": "はじめる",
    "hero.ctaGitHub": "GitHub で見る",
    "hero.facetsLabel": "Context Paradigm の三つの機能",
    "hero.facet1": "取り消せる操作",
    "hero.facet2": "依存関係に応じた再構成",
    "hero.facet3": "コンテキストによる合成",
    "hero.readmeLink": "README を読む",

    "code.copy": "コピー",
    "code.copied": "コピーしました",
    "code.output": "出力",
    "code.tabPlugin": "プラグイン",
    "code.tabHost": "ホスト",
    "code.fullExample": "サンプルの全文",
    "code.tabsAria": "サンプルコードのタブ",

    "spec.aria": "プロジェクトの基本情報",
    "spec.targets.label": "ターゲット",
    "spec.targets.value": "JavaScript + WebAssembly",
    "spec.core.label": "コア",
    "spec.core.value": "core/runtime",
    "spec.license.label": "ライセンス",
    "spec.license.value": "MIT",
    "spec.status.label": "状態",
    "spec.status.value": "実験段階",

    "features.title": "Crystarium の三つの機能",
    "features.lead":
      "小さなコアが、Cordis から受け継いだ三つの機能（取り消せる操作、依存関係に応じた再構成、コンテキストによる合成）でプラグインのライフサイクルを管理します。",

    "features.pillar1.title": "取り消せる操作",
    "features.pillar1.lead":
      "ctx.with_effect で処理をひとまとめにし、EffectHandle.dispose() でその単位だけを取り消せます。",
    "features.pillar1.item1.title": "まとめて後始末する",
    "features.pillar1.item1.desc":
      "タスク、リソース、購読、子プラグインをまとめて解放します。",
    "features.pillar1.item2.title": "停止完了まで待つ",
    "features.pillar1.item2.desc":
      "停止時は非同期処理を中断し、後始末が終わるまで待ちます。途中で失敗しても、その箇所から再試行できます。",

    "features.pillar2.title": "依存関係に応じた再構成",
    "features.pillar2.lead":
      "サービスの型と必要な依存を明示することで、いつ起動できるかをランタイムが判断します。",
    "features.pillar2.item1.title": "型付きサービス",
    "features.pillar2.item1.desc":
      "ServiceKey<T> で関数や値を識別し、必須のサービスが揃ってから起動します。",
    "features.pillar2.item2.title": "変更に合わせて再起動",
    "features.pillar2.item2.desc":
      "提供元の設定や実装が変わると、利用側のプラグインもいったん停止して起動し直します。",
    "features.pillar2.item3.title": "柔軟なイベント配信",
    "features.pillar2.item3.desc":
      "順次実行や並列実行、途中での打ち切り、次のハンドラへの委譲に対応します。優先度と登録順は再起動後も保たれます。",

    "features.pillar3.title": "コンテキストによる合成",
    "features.pillar3.lead":
      "スコープと領域の分離、宣言的なロードで、プラグインのライフサイクルを組み合わせます。",
    "features.pillar3.item1.title": "スコープと領域の分離",
    "features.pillar3.item1.desc":
      "scope.child() でライフサイクルを束ね、scope.isolate(key.realm()) でキーごとに参照先を分離できます。同じ領域を渡せば、兄弟スコープ間で提供元を共有できます。",
    "features.pillar3.item2.title": "宣言的なロードと差分反映",
    "features.pillar3.item2.desc":
      "Loader.reload は安定した ID に基づく差分だけを適用します。変更のないインスタンスは止めずに維持し、失敗時は前の構成へ戻します。",
    "features.pillar3.item3.title": "実行状態の検査",
    "features.pillar3.item3.desc":
      "プラグインの状態、選択された提供元、エラー、設定の反映結果を実行中に確認できます。",

    "quote.text":
      '<span class="q1">取り消せる操作。</span><span class="q2">依存関係に応じた再構成。</span><span class="q3">コンテキストによる合成。</span>',
    "quote.source": "Cordis の Context Paradigm 論文より",
    "quote.link": "論文を読む",

    "how.title": "プラグインの仕組み",
    "how.lead":
      "キーで契約を定義し、提供するサービスと必要なサービスを宣言すれば、あとはランタイムが引き受けます。必要なサービスが揃ったプラグインから起動し、変更があれば組み直します。",
    "how.step1.title": "契約を定義する",
    "how.step1.desc":
      "サービスとイベントのキーに、プラグイン間で共有する識別子と型を持たせます。",
    "how.step2.title": "提供と要求を宣言する",
    "how.step2.desc":
      "Plugin::new に provides と requires を渡します。起動関数は Context を受け取り、サービスの公開や後始末の登録を行います。",
    "how.step3.title": "ランタイムに組み立てを任せる",
    "how.step3.desc":
      "install、update、replace、remove は Operation を返します。ランタイムは必須サービスが揃うのを待ち、依存関係に沿って停止順を決めます。",

    "start.title": "時計のサンプルコード",
    "start.lead":
      "リポジトリをクローンして依存関係を取得し、JavaScript または WebAssembly でサンプルを実行します。どちらのターゲットでも同じ 2 行が出力されます。",
    "start.requirements":
      "現在の開発環境と CI は、mise を導入した Apple Silicon の macOS を対象としています。",
    "start.setup": "環境を準備する",
    "start.run": "実行する",
    "start.output": "出力",
    "start.tabsAria": "実行ターゲットのタブ",
    "start.guideLink": "セットアップ手順の全文を読む",

    "resources.title": "ドキュメントとサンプル",
    "resources.lead":
      "README、サンプルコード、他言語の Wasm プラグイン PoC、リポジトリへのリンク。",

    "resources.readmeEn.title": "README",
    "resources.readmeEn.desc":
      "機能、開発環境の準備、サンプル、テスト、ディレクトリ構成。",

    "resources.readmeJa.title": "README（日本語）",
    "resources.readmeJa.desc": "日本語で読む概要とセットアップ手順。",

    "resources.clock.title": "時計サービス",
    "resources.clock.desc":
      "時刻を提供するプラグインと、それを待って表示するプラグイン。",

    "resources.reload.title": "リビジョン更新",
    "resources.reload.desc":
      "同じ構成の再適用ではインスタンスを維持し、リビジョンが変わったときだけ更新するサンプル。",

    "resources.wasm.title": "他言語の Wasm プラグイン",
    "resources.wasm.desc":
      "Rust・TypeScript・Python のコンポーネントを、Node.js ホスト上の Crystarium に接続する実験。",

    "resources.github.title": "GitHub",
    "resources.github.desc":
      "ソースコード、Issue、コントリビューションの案内。",

    "status.kicker": "ステータス",
    "status.title": "実験段階のソフトウェアです",
    "status.desc":
      "Crystarium は現在開発中です。機能やドキュメントが未整備な部分があり、API の安定性、セキュリティ、継続的なメンテナンスは保証していません。",
    "status.link": "README の注意事項を読む",

    "footer.tagline": "Cordis の Context Paradigm を実装した MoonBit プラグイン基盤。",
    "footer.explore": "目次",
    "footer.project": "プロジェクト",
    "footer.features": "機能",
    "footer.how": "仕組み",
    "footer.start": "はじめる",
    "footer.docs": "ドキュメント",
    "footer.github": "GitHub",
    "footer.readme": "README",
    "footer.license": "MIT ライセンス",
    "footer.paper": "論文",
    "footer.rights": "© 2026 ktmage · MIT ライセンス",
    "footer.built": "MoonBit で開発。GitHub Pages で公開。"
  }
};

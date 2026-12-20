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
    "hero.facetsLabel": "Three facets, three ideas",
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

    "features.eyebrow": "Features",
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

    "quote.kicker": "The Cordis Context Paradigm",
    "quote.text":
      '<span class="q1">Revertible effects. </span><span class="q2">Reactive dependencies. </span><span class="q3">Composition through contexts.</span>',
    "quote.source": "From the Cordis Context Paradigm paper",
    "quote.link": "Read the paper",

    "how.eyebrow": "How it works",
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

    "start.eyebrow": "Get started",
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

    "resources.eyebrow": "Resources",
    "resources.title": "Read, run, and inspect.",
    "resources.lead":
      "From the overview and examples to tests and the Wasm plugin PoC.",

    "resources.readmeEn.kicker": "Guide · English",
    "resources.readmeEn.title": "README",
    "resources.readmeEn.desc":
      "Features, development setup, examples, tests, and source layout.",

    "resources.readmeJa.kicker": "Guide · Japanese",
    "resources.readmeJa.title": "README (Japanese)",
    "resources.readmeJa.desc": "The overview and setup guide in Japanese.",

    "resources.clock.kicker": "Example",
    "resources.clock.title": "Clock service",
    "resources.clock.desc":
      "A plugin that provides a time value and another that waits for it.",

    "resources.reload.kicker": "Example",
    "resources.reload.title": "Revision updates",
    "resources.reload.desc":
      "Keeps instances running when the same configuration is reapplied, and updates only when the revision changes.",

    "resources.wasm.kicker": "PoC",
    "resources.wasm.title": "Wasm plugins in other languages",
    "resources.wasm.desc":
      "An experiment connecting Rust, TypeScript, and Python components to Crystarium on a Node.js host.",

    "resources.github.kicker": "Repository",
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
    "meta.title": "Crystarium — プラグインを、依存関係で組み立てる",
    "meta.description":
      "Crystarium は、Cordis の Context Paradigm を MoonBit で実装したプラグイン基盤です。取り消せる操作と型付きサービスで、依存関係に従ってプラグインを起動・停止します。",

    "a11y.skip": "本文へスキップ",
    "a11y.menu": "ナビゲーションを切り替える",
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
      'プラグインを、<br><span class="accent">依存関係で組み立てる。</span>',
    "hero.lead":
      "Crystarium は、Cordis の Context Paradigm を MoonBit で実装したプラグイン基盤です。型付きのサービスを待ち、提供元が変われば利用側を組み直し、停止時には実行中の処理と終了処理の完了を待ちます。",
    "hero.ctaStart": "はじめる",
    "hero.ctaGitHub": "GitHub で見る",
    "hero.facetsLabel": "三つの面が表す、三つの考え",
    "hero.facet1": "取り消せる操作",
    "hero.facet2": "反応的な依存関係",
    "hero.facet3": "コンテキストを通した合成",
    "hero.readmeLink": "README を読む",

    "code.copy": "コピー",
    "code.copied": "コピーしました",
    "code.output": "出力",
    "code.tabPlugin": "プラグイン",
    "code.tabHost": "ホスト",
    "code.fullExample": "完全なサンプル",
    "code.tabsAria": "サンプルコードのタブ",

    "spec.aria": "プロジェクトの基本情報",
    "spec.targets.label": "対象",
    "spec.targets.value": "JavaScript + WebAssembly",
    "spec.core.label": "コア",
    "spec.core.value": "core/runtime",
    "spec.license.label": "ライセンス",
    "spec.license.value": "MIT",
    "spec.status.label": "状態",
    "spec.status.value": "実験段階",

    "features.eyebrow": "特徴",
    "features.title": "三つの考えを、ひとつの基盤へ。",
    "features.lead":
      "Cordis から受け継いだ三つの考え — 取り消せる操作、反応的な依存関係、コンテキストを通した合成 — で、プラグインの寿命を組み立てます。",

    "features.pillar1.title": "取り消しできる操作",
    "features.pillar1.lead":
      "ctx.with_effect で操作をまとめ、EffectHandle.dispose() でその操作だけを取り消せます。",
    "features.pillar1.item1.title": "まとめて回収する",
    "features.pillar1.item1.desc":
      "タスク、資源、購読、子プラグインをまとめて回収します。",
    "features.pillar1.item2.title": "止まるまで待つ",
    "features.pillar1.item2.desc":
      "停止時は非同期処理へ中断を求め、終了処理が完了するまで待ちます。失敗した箇所から再試行できます。",

    "features.pillar2.title": "依存関係に反応する",
    "features.pillar2.lead":
      "型付きサービスと明示した要求が、プラグインを起動できる時をランタイムに伝えます。",
    "features.pillar2.item1.title": "型付きのサービス",
    "features.pillar2.item1.desc":
      "ServiceKey<T> で関数や値を識別し、必須のサービスが揃ってから起動します。",
    "features.pillar2.item2.title": "変更で組み直す",
    "features.pillar2.item2.desc":
      "提供元の設定や実装が変われば、利用するプラグインを止めてから起動し直します。",
    "features.pillar2.item3.title": "柔軟なイベント配信",
    "features.pillar2.item3.desc":
      "順番に、並行に、途中で打ち切る、次の処理へ渡す。優先度と登録順は再起動後も維持されます。",

    "features.pillar3.title": "コンテキストを通した合成",
    "features.pillar3.lead":
      "スコープ、領域、宣言的な構成の適用で、プラグインの寿命を組み合わせます。",
    "features.pillar3.item1.title": "スコープと領域",
    "features.pillar3.item1.desc":
      "scope.child() で寿命をまとめ、scope.isolate(key.realm()) でキーごとの参照先を分けられます。同じ領域を渡せば、兄弟スコープでも提供元を共有できます。",
    "features.pillar3.item2.title": "宣言的な構成の適用",
    "features.pillar3.item2.desc":
      "Loader.reload は安定した ID で差分を適用します。変更のない実行は維持し、失敗した場合は前の構成の復元を試みます。",
    "features.pillar3.item3.title": "状態を観察できる",
    "features.pillar3.item3.desc":
      "プラグインの状態、参照しているサービス、エラー、設定変更の結果を実行中に調べられます。",

    "quote.kicker": "Cordis の構成原理",
    "quote.text":
      '<span class="q1">取り消せる操作。</span><span class="q2">反応的な依存関係。</span><span class="q3">コンテキストを通した合成。</span>',
    "quote.source": "Cordis の Context Paradigm の論文より",
    "quote.link": "論文を読む",

    "how.eyebrow": "仕組み",
    "how.title": "三つの部品で、組み立てる。",
    "how.lead":
      "プラグインは、キーで契約を定義し、提供と要求を宣言します。あとはランタイムに任せれば、必要なサービスが揃った順に起動し、変更に合わせて組み直します。",
    "how.step1.title": "キーで契約を定義する",
    "how.step1.desc":
      "ServiceKey とイベントのキーが、プラグイン間で共有する型と識別子になります。",
    "how.step2.title": "提供と要求を宣言する",
    "how.step2.desc":
      "Plugin::new に provides と requires を渡します。起動処理は Context を受け取り、サービスを提供し、後始末を登録します。",
    "how.step3.title": "ランタイムに寿命を任せる",
    "how.step3.desc":
      "install、update、replace、remove は Operation を返します。必要なサービスを待ち、依存関係に沿って停止の順序を決めます。",

    "start.eyebrow": "はじめる",
    "start.title": "時計のサンプルを、動かす。",
    "start.lead":
      "クローンして依存関係を取得し、JavaScript または WebAssembly 向けに実行します。どちらでも、同じ 2 行が出力されます。",
    "start.requirements":
      "現在の mise 設定と CI は、mise を導入した macOS（Apple Silicon）を対象にしています。",
    "start.setup": "環境を準備する",
    "start.run": "実行する",
    "start.output": "出力",
    "start.tabsAria": "実行対象のタブ",
    "start.guideLink": "詳しい準備手順を読む",

    "resources.eyebrow": "ドキュメント",
    "resources.title": "読む、動かす、確かめる。",
    "resources.lead":
      "概要からサンプル、テスト、他言語の Wasm プラグイン PoC まで。",

    "resources.readmeEn.kicker": "ガイド · 英語",
    "resources.readmeEn.title": "README",
    "resources.readmeEn.desc":
      "機能、開発環境、サンプル、テスト、ソース構成の概要。",

    "resources.readmeJa.kicker": "ガイド · 日本語",
    "resources.readmeJa.title": "README（日本語）",
    "resources.readmeJa.desc": "日本語での概要と使い方。",

    "resources.clock.kicker": "サンプル",
    "resources.clock.title": "時計サービス",
    "resources.clock.desc":
      "時刻を提供するプラグインと、それを待って表示するプラグイン。",

    "resources.reload.kicker": "サンプル",
    "resources.reload.title": "リビジョン更新",
    "resources.reload.desc":
      "同じ構成の再適用では再起動せず、リビジョンが変わったときだけ更新する例。",

    "resources.wasm.kicker": "PoC",
    "resources.wasm.title": "他言語の Wasm プラグイン",
    "resources.wasm.desc":
      "Rust・TypeScript・Python で作った Component を、Node.js ホストで Crystarium に接続する実験。",

    "resources.github.kicker": "リポジトリ",
    "resources.github.title": "GitHub",
    "resources.github.desc":
      "ソースコード、Issue、コントリビューションの案内。",

    "status.kicker": "ステータス",
    "status.title": "実験段階のソフトウェアです",
    "status.desc":
      "Crystarium は開発中のライブラリです。機能やドキュメントが未整備な場合があり、API の安定性、セキュリティ上の安全性、継続的な保守は保証していません。",
    "status.link": "README の注意事項を読む",

    "footer.tagline": "Cordis の Context Paradigm を MoonBit で。",
    "footer.explore": "探す",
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
    "footer.built": "MoonBit のプロジェクト。GitHub Pages で公開。"
  }
};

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
    "hero.title": 'Compose plugins<br><span class="gradient">by dependency.</span>',
    "hero.lead":
      "Crystarium is a plugin framework that implements Cordis's Context Paradigm in MoonBit. Plugins wait for the typed services they need, restart when a provider changes, and wait for async work and cleanup to finish before they stop.",
    "hero.ctaStart": "Get started",
    "hero.ctaGitHub": "View on GitHub",
    "hero.metaLicense": "MIT License",
    "hero.metaTargets": "JavaScript + WebAssembly",
    "hero.metaStatus": "Experimental",

    "code.copy": "Copy",
    "code.copied": "Copied",
    "code.output": "Output",
    "code.tabPlugin": "Plugin",
    "code.tabHost": "Host",
    "code.fullExample": "Full example",
    "code.exampleAria": "View the full clock example on GitHub",
    "code.tabsAria": "Example code tabs",

    "features.eyebrow": "Features",
    "features.title": "Let dependencies decide how plugins live.",
    "features.lead":
      "Cordis's composition ideas, expressed in MoonBit's type system and async model. A small core coordinates plugin lifetimes through reversible effects and typed services.",

    "features.effect.title": "Reversible effects",
    "features.effect.desc":
      "Group work with ctx.with_effect and undo just that group with EffectHandle.dispose(). Tasks, resources, subscriptions, and child plugins are cleaned up together.",
    "features.effect.tag": "ctx.with_effect",

    "features.service.title": "Typed services",
    "features.service.desc":
      "Identify services with typed ServiceKey values and resolve the functions or values other plugins expose with their types intact.",
    "features.service.tag": "ServiceKey<T>",

    "features.reactive.title": "Reactive dependencies",
    "features.reactive.desc":
      "Plugins wait until their required services are available. When a provider's configuration or implementation changes, consumers stop and restart with it.",
    "features.reactive.tag": "requires / provides",

    "features.scope.title": "Scopes and realms",
    "features.scope.desc":
      "Group lifetimes with scope.child() and isolate resolution per key with scope.isolate(key.realm()). Sibling scopes can share a provider when they use the same realm.",
    "features.scope.tag": "scope.child()",

    "features.events.title": "Flexible events",
    "features.events.desc":
      "Dispatch events sequentially or in parallel, stop early, or pass control to the next handler. Priorities and registration order survive restarts.",
    "features.events.tag": "on_serial / on_parallel",

    "features.lifecycle.title": "Safe shutdown",
    "features.lifecycle.desc":
      "Stopping requests cancellation, waits for async work to finish, and then runs cleanup. If cleanup fails, Crystarium can retry from the point of failure.",
    "features.lifecycle.tag": "Operation.wait()",

    "features.loader.title": "Declarative loading",
    "features.loader.desc":
      "Apply declarative configuration as a diff keyed by stable IDs. Unchanged instances keep running, and a failed update attempts to restore the previous configuration.",
    "features.loader.tag": "Loader.reload",

    "features.observe.title": "Observable state",
    "features.observe.desc":
      "Inspect plugin state, selected service providers, errors, and configuration results while the application runs.",
    "features.observe.tag": "observe",

    "quote.label": "Design principle",
    "quote.text":
      '<span class="gradient">Revertible effects.</span> Reactive dependencies. Composition through contexts.',
    "quote.source": "The Cordis Context Paradigm, as adopted by Crystarium",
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
    "how.exampleAria": "View the full clock example on GitHub",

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
    "resources.github.desc":
      "Source code, issues, and contribution guidance.",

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
      'プラグインを、<br><span class="gradient">依存関係で組み立てる。</span>',
    "hero.lead":
      "Crystarium は、Cordis の Context Paradigm を MoonBit で実装したプラグイン基盤です。型付きのサービスを待ち、提供元が変われば利用側を組み直し、停止時には実行中の処理と終了処理の完了を待ちます。",
    "hero.ctaStart": "はじめる",
    "hero.ctaGitHub": "GitHub で見る",
    "hero.metaLicense": "MIT ライセンス",
    "hero.metaTargets": "JavaScript + WebAssembly",
    "hero.metaStatus": "実験段階",

    "code.copy": "コピー",
    "code.copied": "コピーしました",
    "code.output": "出力",
    "code.tabPlugin": "プラグイン",
    "code.tabHost": "ホスト",
    "code.fullExample": "完全なサンプル",
    "code.exampleAria": "GitHub で時計のサンプル全体を見る",
    "code.tabsAria": "サンプルコードのタブ",

    "features.eyebrow": "特徴",
    "features.title": "プラグインの寿命を、依存関係から決める。",
    "features.lead":
      "Cordis の構成原理を、MoonBit の型と非同期処理で。小さなコアが、取り消し可能な操作と型付きサービスをもとに、プラグインの起動と停止を調整します。",

    "features.effect.title": "取り消しできる操作",
    "features.effect.desc":
      "ctx.with_effect で操作をまとめ、EffectHandle.dispose() でその操作だけを取り消せます。タスク、資源、購読、子プラグインをまとめて回収します。",
    "features.effect.tag": "ctx.with_effect",

    "features.service.title": "型付きのサービス",
    "features.service.desc":
      "サービスを型付きの ServiceKey で識別し、ほかのプラグインが公開する関数や値を型に合った形で取得できます。",
    "features.service.tag": "ServiceKey<T>",

    "features.reactive.title": "依存関係に反応する",
    "features.reactive.desc":
      "必須のサービスが揃うまで起動を待ち、提供元の設定や実装が変われば、利用するプラグインを止めてから起動し直します。",
    "features.reactive.tag": "requires / provides",

    "features.scope.title": "スコープと領域",
    "features.scope.desc":
      "scope.child() で寿命をまとめ、scope.isolate(key.realm()) でキーごとの参照先を分けられます。同じ領域を渡せば、兄弟スコープでも提供元を共有できます。",
    "features.scope.tag": "scope.child()",

    "features.events.title": "柔軟なイベント配信",
    "features.events.desc":
      "順番に、並行に、途中で打ち切る、次の処理へ渡す。イベントの配信方式を選べ、優先度と登録順は再起動後も維持されます。",
    "features.events.tag": "on_serial / on_parallel",

    "features.lifecycle.title": "安全な停止",
    "features.lifecycle.desc":
      "停止時は非同期処理へ中断を求め、実際に終わり、終了処理が完了するまで待ちます。終了処理に失敗した場合は、失敗した箇所から再試行できます。",
    "features.lifecycle.tag": "Operation.wait()",

    "features.loader.title": "宣言的な構成の適用",
    "features.loader.desc":
      "宣言した構成を安定した ID で差分適用します。変更のない実行は維持し、適用に失敗した場合は前の構成の復元を試みます。",
    "features.loader.tag": "Loader.reload",

    "features.observe.title": "状態を観察できる",
    "features.observe.desc":
      "プラグインの状態、参照しているサービス、エラー、設定変更の結果を実行中に調べられます。",
    "features.observe.tag": "observe",

    "quote.label": "設計の原理",
    "quote.text":
      '<span class="gradient">取り消せる操作。</span>反応的な依存関係。コンテキストを通した合成。',
    "quote.source": "Crystarium が採用する Cordis の構成原理",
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
    "how.exampleAria": "GitHub で時計のサンプル全体を見る",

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

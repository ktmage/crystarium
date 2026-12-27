window.CRYSTARIUM_I18N = {
  en: {
    "meta.title": "Crystarium — WIT and Wasm Component plugin framework",
    "meta.description":
      "Crystarium is a plugin framework for Wasm components connected by WIT contracts. The core manages dependencies and lifecycle; the host runs the components.",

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

    "hero.eyebrow": "Wasm Component plugin framework",
    "hero.title":
      '<span class="accent">WIT</span> contracts for<br>Wasm components',
    "hero.lead":
      "The Crystarium core is a Wasm component. Connect services and events with WIT contracts, and let the core start, stop, and replace plugins as their dependencies change.",
    "hero.ctaStart": "Get started",
    "hero.ctaGitHub": "View on GitHub",
    "hero.facetsLabel": "Three parts of the WIT boundary",
    "hero.facet1": "WIT contracts",
    "hero.facet2": "Component lifecycle",
    "hero.facet3": "Host and core split",
    "hero.readmeLink": "Read the docs",

    "code.copy": "Copy",
    "code.copied": "Copied",
    "code.output": "Output",
    "code.tabPlugin": "Service contract",
    "code.tabHost": "Event contract",
    "code.fullExample": "Run a WIT example",
    "code.tabsAria": "WIT code tabs",

    "spec.aria": "Project facts",
    "spec.targets.label": "TARGETS",
    "spec.targets.value": "Wasm Component",
    "spec.core.label": "API",
    "spec.core.value": "WIT",
    "spec.license.label": "LICENSE",
    "spec.license.value": "MIT",
    "spec.status.label": "STATUS",
    "spec.status.value": "Experimental",

    "features.title": "Three parts of the WIT boundary",
    "features.lead":
      "Crystarium combines plugins through WIT contracts, component lifecycle, and the split between host and core.",

    "features.pillar1.title": "WIT contracts",
    "features.pillar1.lead":
      "Define services and events as WIT interfaces so the host and plugins connect through typed code.",
    "features.pillar1.item1.title": "Service contract",
    "features.pillar1.item1.desc":
      "Put the service resource, provider, client, and optional-client in a package and resolve them by service ID and version.",
    "features.pillar1.item2.title": "Event contract",
    "features.pillar1.item2.desc":
      "Define emitter, handler, and subscribe interfaces, and remove a subscription when its resource is dropped.",

    "features.pillar2.title": "Component lifecycle",
    "features.pillar2.lead":
      "The host creates a component instance per registration and an activation per run. All lifecycle exports are optional.",
    "features.pillar2.item1.title": "Optional lifecycle",
    "features.pillar2.item1.desc":
      "Missing start, stop, cleanup, or validate stages are treated as complete; only existing exports are called.",
    "features.pillar2.item2.title": "Stop and resume",
    "features.pillar2.item2.desc":
      "Call cleanup after stop succeeds, and resume from the failed stage without repeating successful stages.",
    "features.pillar2.item3.title": "Ordered shutdown",
    "features.pillar2.item3.desc":
      "A provider stops only after its consumers release their service resources.",

    "features.pillar3.title": "Host and core split",
    "features.pillar3.lead":
      "The host owns components, definitions, instances, and permissions; the core resolves dependencies and orders the lifecycle.",
    "features.pillar3.item1.title": "Host-owned definitions and instances",
    "features.pillar3.item1.desc":
      "A plugin definition is identified by the SHA-256 of the component bytes. Each registration gets a new instance.",
    "features.pillar3.item2.title": "Declarative configuration",
    "features.pillar3.item2.desc":
      "The loader compares declared registrations, validates them, and applies differences through core operations; a failure restores the previous configuration.",
    "features.pillar3.item3.title": "Trust boundary",
    "features.pillar3.item3.desc":
      "Treat plugin Wasm components as untrusted; the host passes only permitted imports.",

    "how.title": "How the WIT boundary works",
    "how.lead":
      "Define services and events in WIT, let the host read the component and create a definition, and let the core manage registrations and dependencies.",
    "how.step1.title": "Define contracts in WIT",
    "how.step1.desc":
      "A service contract has a service resource, provider, client, and optional-client; an event contract has emitter, handler, and subscribe.",
    "how.step2.title": "The host registers a component",
    "how.step2.desc":
      "The host reads imports and exports from the component WIT, creates a definition resource, and creates a component instance for each registration with only permitted imports.",
    "how.step3.title": "The core drives the lifecycle",
    "how.step3.desc":
      "The core resolves dependencies and starts providers; the host calls the plugin's start, stop, cleanup, and validate.",

    "start.title": "Run the test host",
    "start.lead":
      "Clone the repository, prepare MoonBit, Rust, and the WIT tools, then run the core and plugins with the test host.",
    "start.requirements":
      "Development and CI target macOS on Apple Silicon. Install MoonBit with mise, and Rust and the WIT tools with rustup and cargo.",
    "start.setup": "Prepare the environment",
    "start.run": "Run it",
    "start.output": "Output",
    "start.tabsAria": "Run method tabs",
    "start.tabHost": "Test host",
    "start.tabCI": "CI",
    "start.guideLink": "Read the WIT example and its output",

    "resources.title": "Documentation",
    "resources.lead":
      "Explore WIT contracts, the test host, and plugin development by task.",

    "resources.guide.title": "From registration to shutdown",
    "resources.guide.desc": "Follow the WIT flow to see what the host and plugins do at each step.",
    "resources.api.title": "API reference",
    "resources.api.desc": "Look up packages, resources, functions, contracts, and versions.",
    "resources.services.title": "Services and dependencies",
    "resources.services.desc": "Learn about service contracts, provider selection, and service context acquisition.",
    "resources.events.title": "Events",
    "resources.events.desc": "Learn about event contracts, emit delivery, and subscription removal.",
    "resources.lifecycle.title": "Startup and shutdown",
    "resources.lifecycle.desc": "See optional lifecycle exports and the stop and cleanup resume order.",
    "resources.errors.title": "Errors and recovery",
    "resources.errors.desc": "Identify the failed phase and choose how to retry.",

    "status.kicker": "Status",
    "status.title": "Experimental software",
    "status.desc":
      "Crystarium is migrating to the WIT boundary. The main contracts for the core, host, and plugins are implemented; some operations and open questions remain.",
    "status.link": "Check runtime support and compatibility",

    "footer.tagline": "A WIT and Wasm Component plugin framework.",
    "footer.explore": "Explore",
    "footer.project": "Project",
    "footer.features": "Features",
    "footer.how": "How it works",
    "footer.start": "Get started",
    "footer.docs": "Docs",
    "footer.github": "GitHub",
    "footer.readme": "README",
    "footer.license": "MIT License",
    "footer.rights": "© 2026 ktmage · MIT License",
    "footer.built": "Core built as a Wasm Component from MoonBit. Hosted on GitHub Pages."
  },

  ja: {
    "meta.title": "Crystarium — WIT と Wasm Component のプラグイン基盤",
    "meta.description":
      "Crystarium は、WIT の契約でつないだ Wasm Component のプラグインを組み合わせるプラグイン基盤です。コアが依存関係とライフサイクルを管理し、ホストが Component を動かします。",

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

    "hero.eyebrow": "Wasm Component プラグイン基盤",
    "hero.title":
      '<span class="accent">WIT</span> でつなぐ<br>プラグイン基盤',
    "hero.lead":
      "Crystarium のコアは Wasm Component です。サービスとイベントを WIT の契約でつなぎ、依存関係に応じてプラグインを起動・停止・交換します。",
    "hero.ctaStart": "はじめる",
    "hero.ctaGitHub": "GitHub で見る",
    "hero.facetsLabel": "WIT 境界の三つの役割",
    "hero.facet1": "WIT の契約",
    "hero.facet2": "コンポーネントのライフサイクル",
    "hero.facet3": "ホストとコアの分担",
    "hero.readmeLink": "ドキュメントを読む",

    "code.copy": "コピー",
    "code.copied": "コピーしました",
    "code.output": "出力",
    "code.tabPlugin": "サービスの契約",
    "code.tabHost": "イベントの契約",
    "code.fullExample": "WIT の例を動かす",
    "code.tabsAria": "WIT コードのタブ",

    "spec.aria": "プロジェクトの基本情報",
    "spec.targets.label": "ターゲット",
    "spec.targets.value": "Wasm Component",
    "spec.core.label": "公開API",
    "spec.core.value": "WIT",
    "spec.license.label": "ライセンス",
    "spec.license.value": "MIT",
    "spec.status.label": "状態",
    "spec.status.value": "実験段階",

    "features.title": "WIT 境界の三つの役割",
    "features.lead":
      "Crystarium は、WIT の契約、コンポーネントのライフサイクル、ホストとコアの分担でプラグインを組み合わせます。",

    "features.pillar1.title": "WIT の契約",
    "features.pillar1.lead":
      "サービスとイベントを WIT の interface で定義し、ホストとプラグインが型付きのコードでつながります。",
    "features.pillar1.item1.title": "サービス契約",
    "features.pillar1.item1.desc":
      "service resource、provider、client、optional-client をパッケージに置き、service ID と版で解決します。",
    "features.pillar1.item2.title": "イベント契約",
    "features.pillar1.item2.desc":
      "emitter、handler、subscribe を interface として定め、購読 resource の drop で解除します。",

    "features.pillar2.title": "コンポーネントのライフサイクル",
    "features.pillar2.lead":
      "登録ごとに Component インスタンスを作り、起動ごとにアクティベーションを作ります。ライフサイクル export はすべて任意です。",
    "features.pillar2.item1.title": "任意のライフサイクル",
    "features.pillar2.item1.desc":
      "start、stop、cleanup、validate がない段階は完了として扱い、存在する export だけを呼びます。",
    "features.pillar2.item2.title": "停止と再開",
    "features.pillar2.item2.desc":
      "stop が成功したら cleanup を呼び、失敗した段階から再開します。成功した段階は呼び直しません。",
    "features.pillar2.item3.title": "依存関係に沿った停止",
    "features.pillar2.item3.desc":
      "consumer が service resource を解放してから provider を止めます。",

    "features.pillar3.title": "ホストとコアの分担",
    "features.pillar3.lead":
      "ホストは Component、定義、インスタンス、権限を所有し、コアは依存解決とライフサイクルの順序を決めます。",
    "features.pillar3.item1.title": "定義とインスタンスはホストが所有",
    "features.pillar3.item1.desc":
      "プラグイン定義の同一性は Component のバイト列の SHA-256 です。登録ごとに新しいインスタンスを作ります。",
    "features.pillar3.item2.title": "構成の差分適用",
    "features.pillar3.item2.desc":
      "ローダーは宣言した登録を比較し、検証してからコアの操作で差分を適用します。失敗時は前の構成へ戻します。",
    "features.pillar3.item3.title": "信頼境界",
    "features.pillar3.item3.desc":
      "プラグインの Wasm Component は信頼せず、ホストは許可した import だけを渡します。",

    "how.title": "WIT でつなぐ仕組み",
    "how.lead":
      "サービスとイベントを WIT で定義し、ホストが Component を読み込んで定義を作り、コアが登録と依存関係を管理します。",
    "how.step1.title": "契約を WIT で定義する",
    "how.step1.desc":
      "サービス契約は service resource と provider、client、optional-client を持ち、イベント契約は emitter、handler、subscribe を持ちます。",
    "how.step2.title": "ホストが Component を登録する",
    "how.step2.desc":
      "ホストは Component の WIT から import と export を読み、定義のリソースを作り、許可した import だけを渡して登録ごとのインスタンスを作ります。",
    "how.step3.title": "コアがライフサイクルを進める",
    "how.step3.desc":
      "コアは依存関係を解決して provider を起動し、ホストはプラグインの start、stop、cleanup、validate を呼びます。",

    "start.title": "テスト用ホストを動かす",
    "start.lead":
      "リポジトリをクローンし、MoonBit、Rust、WIT ツールを準備して、テスト用ホストでコアとプラグインを動かします。",
    "start.requirements":
      "開発環境と CI は Apple Silicon の macOS です。MoonBit は mise、Rust と WIT ツールは rustup と cargo で導入します。",
    "start.setup": "環境を準備する",
    "start.run": "実行する",
    "start.output": "出力",
    "start.tabsAria": "実行方法のタブ",
    "start.tabHost": "テスト用ホスト",
    "start.tabCI": "CI",
    "start.guideLink": "WIT の例と出力の読み方",

    "resources.title": "ドキュメント",
    "resources.lead":
      "WIT の契約、テスト用ホスト、プラグインの書き方を目的別に調べられます。",

    "resources.guide.title": "登録から終了までの流れ",
    "resources.guide.desc": "ホストとプラグインの役割を、WIT の流れで確認します。",
    "resources.api.title": "API リファレンス",
    "resources.api.desc": "WIT のパッケージ、リソース、関数から、契約と版を探します。",
    "resources.services.title": "サービスと依存関係",
    "resources.services.desc": "service 契約と provider の選択、service context の取得を調べます。",
    "resources.events.title": "イベント",
    "resources.events.desc": "イベント契約、emit の配送、購読の解除を調べます。",
    "resources.lifecycle.title": "起動と停止の規則",
    "resources.lifecycle.desc": "任意のライフサイクルと、停止・cleanup の再開順を確認します。",
    "resources.errors.title": "エラーと回復",
    "resources.errors.desc": "失敗した段階と、再試行の方法を選びます。",

    "status.kicker": "ステータス",
    "status.title": "実験段階のソフトウェアです",
    "status.desc":
      "Crystarium は WIT 境界への移行を進めています。コア、ホスト、プラグインの主要な契約は実装済みですが、残りの操作と未決事項があります。",
    "status.link": "実行環境と互換性を確認する",

    "footer.tagline": "WIT と Wasm Component のプラグイン基盤。",
    "footer.explore": "目次",
    "footer.project": "プロジェクト",
    "footer.features": "機能",
    "footer.how": "仕組み",
    "footer.start": "はじめる",
    "footer.docs": "ドキュメント",
    "footer.github": "GitHub",
    "footer.readme": "README",
    "footer.license": "MIT ライセンス",
    "footer.rights": "© 2026 ktmage · MIT ライセンス",
    "footer.built": "MoonBit のコアを Wasm Component としてビルド。GitHub Pages で公開。"
  }
};

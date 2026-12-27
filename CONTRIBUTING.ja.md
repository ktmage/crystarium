# Crystariumの開発に参加する

[English](CONTRIBUTING.md) | 日本語

Issueとプルリクエストは日本語・英語のどちらでも歓迎します。小さな修正や翻訳、回帰テストの追加は、Issueを立てずに直接プルリクエストを送ってもかまいません。参加の際は[行動規範](CODE_OF_CONDUCT.md#日本語)を守ってください。

## 不具合を報告する・変更を提案する

まず[既存のIssue](https://github.com/ktmage/crystarium/issues)を検索し、同じ報告があれば新たに分かった再現条件を追記してください。見つからなければ[Issueを作成](https://github.com/ktmage/crystarium/issues/new/choose)します。

- **不具合**：Crystariumのコミット、`mise exec -- moon version --all`の出力、実行したコマンド、最小の再現例を添えてください。起動・停止の問題なら、登録・更新・停止の順序と、期待した出力と実際の出力を書きます。ログから秘密情報や個人を特定できるパスを取り除いてください。
- **ドキュメント**：ページと該当箇所へのリンク、言語、迷った手順や説明と結果が異なった箇所を教えてください。
- **機能やAPIの変更**：プラグインやホストで何を実現したいかを教えてください。書きたいコードの短い例があると、実装前に利点や制約を検討できます。

**脆弱性の詳細は公開しないでください。** [セキュリティ上の問題の報告方法](SECURITY.md#日本語)を参照してください。

## コードを変更する

1. [リポジトリをフォーク](https://github.com/ktmage/crystarium/fork)し、[開発環境の準備](README.ja.md#開発環境の準備)に沿って作業します。`git clone`には自分のフォークのURLを使います。ツールの設定とCIはApple Siliconを搭載したmacOS向けです。
2. `main`から作業ブランチを作ります。リポジトリのルートで`sh tools/test_component.sh`を実行し、コアの WIT コンポーネントと Rust のテスト用プラグインをビルドして、Rust と Wasmtime のテスト用ホストでテストが通ることを確認します。
3. 不具合を直すときは、修正前に失敗するテストを追加します。WIT 境界のテストは[tests/host](tests/host/)に、テスト用のプラグインは[tests/plugins](tests/plugins/)に置きます。

手で保守している MoonBit パッケージは、CI と同じパスを指定して整形します。

```sh
mise exec -- moon fmt . core internal loader component/async
```

`component/gen`、`component/interface`、`component/async-core`の生成済みバインディングは手で編集せず、`sh tools/generate_component.sh`で作り直します。手書きの interface を変えたときは、`pkg.generated.mbti`を手で編集せず、`mise exec -- moon info --target wasm`で更新して差分を確認します。

コードを提出する前に、[CIと同じ検査](README.ja.md#テストと静的検査)を実行します。

```sh
mise run ci
```

## ドキュメントを更新する

READMEを変更するときは[英語版](README.md)と[日本語版](README.ja.md)の内容をそろえます。READMEや参加ガイドだけの変更なら、サイトの再生成は不要です。

ドキュメントサイトの生成に必要なのはNode.jsだけです。ローカル資料があるワークスペースでは、[日本語の原本](.docs/crystarium/local/外部仕様書_Crystarium.md)と[英訳](docs/external-spec.en.md)を編集し、見出し、コード、表、箇条書き、リンクをそろえます。ページを追加・移動するときは[ページ構成](docs/manifest.json)も更新します。リポジトリのルートで次を実行してください。

```sh
node tools/build_docs.js --from-local
node tools/build_docs.js --check
node --test tools/build_docs.test.js
```

クローン直後などローカル資料がない環境では、[docs/external-spec.md](docs/external-spec.md)と[docs/external-spec.en.md](docs/external-spec.en.md)を編集し、`node tools/build_docs.js`で生成します。

[生成したページ](site/docs/)は原稿と一緒にコミットします。生成済みのHTMLは直接編集しないでください。ローカル資料もある環境では[生成手順](docs/README.md)を参照してください。

## プルリクエストを送る

マージ先は`main`です。変更前後の動作、関連するIssue、実行した検査と結果を書いてください。実行できなかった検査は、名前と理由を添えてください。公開APIの変更では呼び出し側の移行例を、見た目の変更では必要に応じてスクリーンショットを添えると、差分を確認しやすくなります。

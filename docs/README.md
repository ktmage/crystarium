# Crystarium ドキュメントの生成手順

[外部仕様書](external-spec.md)の `##` 一つが[日本語サイト](https://ktmage.github.io/crystarium/docs/)の1ページになる。[英訳](external-spec.en.md)の同じ節から[英語サイト](https://ktmage.github.io/crystarium/docs/en/)を生成する。入門、API、図、使用例、エラーの説明はすべて外部仕様書に書く。HTMLを直接編集したり、サイト側に説明を補ったりしない。

## 外部仕様書を更新する

日本語の変更は、ローカル資料があるワークスペースでは `.docs/crystarium/local/外部仕様書_Crystarium.md` に書く。用語表は隣の選択ファイルとプロジェクトの用語集で管理する。原本の本文は全節が公開対象なので、要件との対応や作業メモは別の資料に置く。

生成前に、変更した節を [external-spec.en.md](external-spec.en.md) にも反映する。小見出しとアンカーの並び、段落、表、リストをそろえる。コードは共通とし、コメントと Mermaid の表示文は訳す。生成時に構造とコードを照合するが、説明の意味が一致するかは差分を見て確認する。

```sh
# 原本とリポジトリの差分を確認してから、原本を反映する
diff -u docs/external-spec.md .docs/crystarium/local/外部仕様書_Crystarium.md
mise exec -- node tools/build_docs.js --from-local
mise exec -- node tools/build_docs.js --check
```

`--from-local` は原本を検証し、全文を `docs/external-spec.md` に複写して [site/docs/](../site/docs/) を生成する。リポジトリ側に未反映の変更があれば先に原本へ取り込む。通常生成と `--check` は両者の不一致を検出したら停止し、どちらも上書きしない。

クローン直後などローカル資料がない環境では、[external-spec.md](external-spec.md) と [external-spec.en.md](external-spec.en.md) を編集して再生成できる。英訳だけを直したときも次のコマンドを使う。

```sh
mise exec -- node tools/build_docs.js
mise exec -- node tools/build_docs.js --check
```

## 節を追加・移動する

1. 両言語の外部仕様書に `## 見出し` と導入文を置く。小見出しは `###` 以下とする。節を直接開いた人に対象と前提が分かるようにする。
2. [manifest.json](manifest.json) に同じ順序で `section.ja` と `section.en`（見出し）、共通の `slug`（出力ファイル名から `.html` を除いたもの）、`group`（ナビゲーションの分類）を指定する。先頭は `index`。本文・説明文・別のMarkdownファイルは指定しない。見出しを直す場合も、既存のURLはなるべく保つ。
3. 本文からの参照は、各言語の見出しを使って `[表示名](#見出しのid)` と書く。見出しの英字は小文字、空白はハイフンにする。見出し・明示したIDは文書全体で一意にする。[生成ツール](../tools/build_docs.js)はページをまたぐ参照を同じ言語の相対リンクに変換し、日英の見出しとアンカーを出現順に対応付ける。
4. [トップページ](../site/index.html)からのリンクには `href` に日本語版、`data-href-en` に英語版のURLを指定する。
5. [日本語版](../site/docs/)と[英語版](../site/docs/en/)を再生成して、削除・改名した節の古いHTMLだけを取り除く。`--check` は節の漏れ・重複、リンク切れ、生成結果の差分と余分なファイルを検出する。CIとPagesも同じ検査を行う。

公開関数の宣言は `mbti` ブロックに記載する。`pkg.generated.mbti` の公開宣言（型のパッケージ修飾を除く）と照合する。モジュール直下と再公開型、ローダー、コマンド、非同期アダプターが対象で、派生トレイトと非公開のディスパッチャーを必要とする操作は除く。時計とリビジョン更新の実行例もリポジトリのサンプルと照合する。検査用の宣言やサンプルからサイトだけに本文を足すことはない。

## サイトには展開しない資料

[要件定義書](requirements.md)、[内部仕様書](internal-spec.md)、[設計判断まとめ](design-decisions.md) とこの手順書は開発用で、ドキュメントページとして生成しない。公開リポジトリ内のファイルなので、非公開情報は置かない。

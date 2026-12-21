# Security policy

English | [日本語](#日本語)

**[Report a vulnerability privately on GitHub](https://github.com/ktmage/crystarium/security/advisories/new)**. Sign in to GitHub to submit the report. Do not put the details in a public issue, pull request, or comment.

Include what you can safely share:

- The affected commit, MoonBit version, and target (`js` or `wasm`). For the Wasm plugin experiment, include the host and guest languages.
- What access the plugin or caller already has, what it should be able to do, and what it can actually do.
- The smallest example that shows the problem, using dummy data. Remove tokens, credentials, and personal information.

Crystarium is experimental. Please indicate whether the issue affects `main` if you know. There are no designated long-term support or security backport branches. For non-sensitive bugs, use [GitHub Issues](https://github.com/ktmage/crystarium/issues/new/choose).

## 日本語

**脆弱性は[非公開の報告フォーム](https://github.com/ktmage/crystarium/security/advisories/new)から報告してください。** フォームの利用にはGitHubへのログインが必要です。公開のIssue、プルリクエスト、コメントには詳細を書かないでください。

安全に共有できる範囲で、次の情報を添えてください。

- 影響を受けるコミット、MoonBitのバージョン、ターゲット（`js`または`wasm`）。Wasmプラグインの実験に関する場合は、ホストとゲストの言語も記載してください。
- プラグインや呼び出し元がもともと持つ権限、本来できるはずの操作、実際にできた操作。
- ダミーデータを使った最小の再現例。トークン、認証情報、個人情報は取り除いてください。

Crystariumは実験段階です。`main`でも発生するか分かれば、その結果を添えてください。長期サポートやセキュリティ修正のバックポートを行うブランチは定めていません。機密性のない通常の不具合には[GitHub Issues](https://github.com/ktmage/crystarium/issues/new/choose)を使ってください。

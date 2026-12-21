# Contributing to Crystarium

English | [日本語](CONTRIBUTING.ja.md)

Issues and pull requests are welcome in English or Japanese. You can send a small fix, a translation, or a regression test without opening an issue first. Please follow the [code of conduct](CODE_OF_CONDUCT.md).

## Report a problem or suggest a change

Search [existing issues](https://github.com/ktmage/crystarium/issues) first. If you find a match, add any new reproduction steps there. Otherwise, [open an issue](https://github.com/ktmage/crystarium/issues/new/choose).

- **Bug:** Include the Crystarium commit, `mise exec -- moon version --all`, the target (`js` or `wasm`), and a minimal example. For lifecycle bugs, show the order of registration, updates, and stops, then compare the expected and actual output. Remove secrets and personal paths from logs.
- **Documentation:** Link to the page and section, name the language, and tell us which step was unclear or gave a different result.
- **Feature or API change:** Start with the plugin or host behavior you need. A short example of the code you want to write helps us discuss tradeoffs before you implement it.

**Do not post vulnerability details in public.** Follow the [security reporting instructions](SECURITY.md).

## Make a code change

1. [Fork the repository](https://github.com/ktmage/crystarium/fork). Follow the [development setup](README.md#development-setup), cloning your fork instead of the upstream repository. The pinned tools and CI run on macOS on Apple silicon.
2. Create a branch from `main`. From the repository root, run `mise exec -- moon run examples/clock --target js`. You should see `12:00` and then `13:00`, each on its own line.
3. For a bug fix, add a test that fails before the fix. Put package-specific tests beside the code and tests that combine public APIs in [tests/integration](tests/integration/).

To run just the integration tests, use the target that reproduces the problem:

```sh
mise exec -- moon test tests/integration --target js
mise exec -- moon test tests/integration --target wasm
```

Format the code with `mise exec -- moon fmt`. If an interface changed, run `mise exec -- moon info` and review the `pkg.generated.mbti` diffs rather than editing those files by hand. For the separate [tools module](tools/), use `mise exec -- moon -C tools fmt` and `mise exec -- moon -C tools info`.

Before submitting code, run the [same checks as CI](README.md#tests-and-static-checks):

```sh
mise run ci js
mise run ci wasm
```

## Update the documentation

For README edits, keep the [English](README.md) and [Japanese](README.ja.md) versions in sync. No site build is needed for changes to the README or community guides.

For the documentation site, you only need Node.js. In a fresh clone, edit the [Japanese source](docs/external-spec.md) and [English translation](docs/external-spec.en.md). Keep headings, examples, and API signatures aligned. If you add or move a page, update the [manifest](docs/manifest.json). From the repository root, run:

```sh
node tools/build_docs.js
node tools/build_docs.js --check
node --test tools/build_docs.test.js
```

Commit the generated [pages](site/docs/) with the source changes. Do not edit the generated HTML directly. See the [build instructions](docs/README.md) if your workspace also has local source documents.

## Open a pull request

Target `main`. Describe the behavior before and after your change, link any related issue, and list the checks you ran and their results. If you could not run a check, say which one and why. For public API changes, show how an existing caller would update its code. For visual changes, include a screenshot if it helps the reviewer.

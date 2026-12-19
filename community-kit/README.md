# Community kit

Everything the community ecosystem shares between the app, the community repository and the website. This folder is the **source of truth**; `tools/sync.mjs` copies it into the community repository and into the website.

| Path | What it is |
|---|---|
| `features.json` | The feature registry: every extensible part of Peripheral Studio with its package kind, schema, docs, AI prompt and example. |
| `schemas/` | JSON Schemas of the package formats (manifest, device, layout, effect, profiles). |
| `docs/` | Contributor documentation (copied to the community repository's `docs/`). |
| `prompts/` | The AI development prompt library, with editable `{{FIELDS}}`. |
| `prompt-generator.mjs` | Fills prompts (the app's and the website's prompt generator use it). |
| `psfx.mjs` | The JavaScript implementation of PSFX, the community effect language, for previews and validation. The engine is `crates/ps-fx/src/lib.rs`. |
| `psfx-conformance.json` | Cases the Rust and JavaScript implementations must agree on. |
| `tools/check-kit.mjs` | Consistency check (CI): features, schemas, docs, prompts and code agree. |
| `tools/validate.mjs` | Repository-level package checks (also run in the community repository). |
| `tools/build-registry.mjs` | Builds the registry index the app and the website read. |
| `tools/sync.mjs` | Copies the kit into a community repository checkout and into `site/kit/`. |
| `tests/` | Node tests: PSFX conformance, prompts, validator, registry. |

## Checks

```
node community-kit/tools/check-kit.mjs
node --test community-kit/tests/
cargo test -p ps-fx -p ps-extensions
```

## When you change a community-extensible feature

1. Update the Rust side (`crates/ps-extensions`, `crates/ps-fx`, …) with tests.
2. Update `features.json`, the schema, the docs and the prompt here.
3. Run the checks above; `check-kit.mjs` fails until code, schemas, docs and prompts agree.
4. After merging, run `node community-kit/tools/sync.mjs <path to the community repository>` and open a pull request there, and copy `site/` to the `gh-pages` branch.

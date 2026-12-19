# Extensions → community packages

The extension foundation described here earlier has become the **community package system**. Its current documentation lives in [`community-kit/`](../../community-kit/README.md):

- package format: [`community-kit/schemas/manifest.schema.json`](../../community-kit/schemas/manifest.schema.json) (this folder's `manifest.schema.json` is a copy kept for old links);
- what packages can contain: device definitions, layouts, PSFX effects, lighting and desk profiles ([`community-kit/docs/`](../../community-kit/docs/));
- security model: [`community-kit/docs/security.md`](../../community-kit/docs/security.md);
- the registry and the community repository: <https://github.com/beeters2345-cloud/Peripheral-Studio-Community>.

The old zip-based `RegistryIndex` type in `crates/ps-extensions/src/lib.rs` is superseded by the registry built by `community-kit/tools/build-registry.mjs` (files pinned to a reviewed commit, each verified by SHA-256). Packages never run native code.

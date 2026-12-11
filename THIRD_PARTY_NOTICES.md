# Third-party notices

Peripheral Studio is licensed under Apache-2.0 only (see `LICENSE` and `NOTICE`).

No third-party source code or data is incorporated yet. When some is, it is listed here with its origin, commit, licence and copyright line. MIT code keeps its MIT notice. Apache-2.0 code keeps its NOTICE content.

## Rules for adding entries

| Source licence | May be incorporated? | What to do |
|---|---|---|
| MIT, BSD-2/3-Clause, ISC, Zlib | Yes | Keep the original copyright and licence text here |
| Apache-2.0 (or a dual licence that includes it) | Yes | Keep the copyright and carry over its NOTICE content. Mark modified files |
| GPL / LGPL / AGPL (OpenRGB, OpenRazer, AulaToolkit) | **No** | Protocol reference only: facts are re-derived and verified on our hardware, never copied as code |
| No licence (TrueIG, FaizAsta, trenbolone) | **No** | Study only |
| Vendor software (AULA app, Synapse, Chroma) | **No** | Observed behaviour only (USB captures, UI structure). No code, assets or images |

Dependencies (Rust crates, npm packages) are checked with `cargo-deny` and `cargo-about` once the workspace exists. The generated attribution file will be bundled with releases.

## Protocol facts and their sources

Interoperability facts (command numbers, report layouts) learned from references are recorded with their source in `research/`. Every fact our code relies on is verified against the official vendor app's own USB traffic on the owner's hardware (`research/aula-f75.md`, `research/razer-naga-pro.md`).

### Ideas credited (no code copied)

- **Keylux** (SibteProf/keylux, Apache-2.0, commit f2411f9). Our F75 live-output design follows three findings it documents: a minimum gap of about 46 ms between live frames on the cable, switching to per-key mode once before streaming, and re-sending an unchanged frame as a keepalive. The code in `crates/adapters/aula-f75/src/device.rs` was written independently and checked against our own captures of the official AULA app.

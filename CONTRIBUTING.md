# Contributing to dcmproof

Thank you for helping. dcmproof tells an archive, a hospital or a migration team that a conversion did not change the pixels. A wrong verdict is worse than no verdict: a lossy conversion presented as lossless can go unnoticed for years. The conventions below exist to keep every verdict traceable to the standards, tested, and readable.

## Before you start

- **Open an issue first** for anything beyond a typo, so that we agree on the change before you spend time on it.
- **Work from the standards**: DICOM ([PS3.3](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/ps3.3.html), [PS3.5](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/ps3.5.html)) and, for the codecs, the ITU-T recommendations (T.81, T.800, T.814…). Other implementations (OpenJPEG, OpenJPH, DCMTK, GDCM, pydicom) are witnesses to compare results with, not sources to translate.
- **Never use real patient data**: not in the repository, not in an issue, not in a pull request, not in a screenshot. Use the public test sets listed in [docs/architecture.md](docs/architecture.md#test-files), or synthetic files. `*.dcm` files are ignored by git for this reason.
- **Security issues** must not be reported in a public issue: see [SECURITY.md](SECURITY.md).

## Setup

A recent stable Rust toolchain (`rustup update stable`).

| Command | What it does |
|---|---|
| `cargo test` | Runs the unit tests, the comparisons of real file pairs, the README checks and the doctests. Test files are downloaded on first use. |
| `cargo fmt` | Formats the code (`cargo fmt --check` only checks) |
| `cargo clippy --all-targets -- -D warnings` | Lints the code and the tests |
| `cargo doc --no-deps --open` | Builds and opens the API documentation |
| `cargo llvm-cov --summary-only` | Runs the tests and prints their line coverage. Needs [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) and `rustup component add llvm-tools-preview` |
| `cargo run -p dcmproof-cli -- compare a.dcm b.dcm` | Runs the command line |

The CI runs `fmt --check`, `clippy -D warnings`, the tests with their line coverage, which must stay at 95 % or more, and `doc` with warnings denied. Run them before opening a pull request. A new rule comes with the tests that cover it.

## Workflow

1. **Issue.** Every change starts from an issue.
2. **Branch** from `main`, named after the kind of change: `feat/<slug>`, `fix/<slug>`, `docs/<slug>`, `test/<slug>`, `refactor/<slug>` or `chore/<slug>`. Nothing is committed directly to `main`.
3. **Commits** in English, short, in the [Conventional Commits](https://www.conventionalcommits.org) form, referencing the issue: `fix: compare samples above Bits Stored (#12)`. Sign them off (`git commit -s`): the `Signed-off-by` line certifies the [Developer Certificate of Origin](https://developercertificate.org).
4. **Pull request** into `main`, linked to the issue, with the CI green. It is merged with "Squash and merge": one commit per pull request on `main`, titled like a commit message.

### Versions

The crates `dcmproof` and `dcmproof-cli` share one version, in the workspace `Cargo.toml`, following [semantic versioning](https://semver.org).

| Kind of change | Before 1.0.0 | From 1.0.0 |
|---|---|---|
| Bug fix, no change to the API or the report | patch | patch |
| New function, new transfer syntax, new finding | minor | minor |
| Removed or renamed item, changed verdict rule, changed report field or exit code | minor | major |

A change of verdict rule is always called out in the release notes: a report produced by an older version must stay interpretable.

Releases are published from a tag by a workflow that a maintainer approves: see [docs/releasing.md](docs/releasing.md).

## Code conventions

### Where the code goes

| Crate | Folder | Role |
|---|---|---|
| `dcmproof` | `core/` | The library: reading, decoding, comparing, reporting |
| `dcmproof-cli` | `cli/` | The `dcmproof` command: arguments, text output, exit codes. It holds no rule |

Inside `core/src`, one module per concept, named after it: `image` (reading and decoding a file), `pixels` (sample values and their comparison), `declaration` (what a file declares about lossy compression), `fingerprint` (the pixel fingerprint), `report` (the verdict and the findings), `error`. When a concept grows, it becomes a folder of the same name. The table is kept up to date in [docs/architecture.md](docs/architecture.md#source-layout).

### Rules

- **No `unsafe` code** in dcmproof (`unsafe_code = "forbid"` for the whole workspace). A dependency that needs `unsafe` is discussed in an issue first; see the decoders section of [docs/architecture.md](docs/architecture.md#decoders).
- **No panic on input.** A file that cannot be read or decoded returns an `Error`; a difference returns a `Verdict`. `unwrap`, `expect` and indexing are only allowed where the code before guarantees them, with a comment.
- **Every rule of a standard has a test**, and the code and the test cite the part and section: `// DICOM PS3.3, section C.7.6.1.1.5`.
- **Verdicts, findings, report fields and exit codes are a public contract**: scripts and audits depend on them. Changing one is a breaking change.
- **Expected values in tests come from running the code** on the files, never from memory, and agree with what the files are documented to be.

### Documentation

- Every module starts with a comment that says what it holds.
- Every public item has a comment: what it does, its errors, the section of the standard it follows.
- The Rust examples of the README are compiled as doctests, and its command-line examples are run by `cli/tests/readme.rs`: run the command to get the output, never write it by hand.
- Code, comments and documentation are in English, wrapped at 120 columns. In Markdown, one line per paragraph or list item.

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).

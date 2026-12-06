# restyle

[![CI](https://github.com/trckpxl/ass-restyle/actions/workflows/ci.yml/badge.svg)](https://github.com/trckpxl/ass-restyle/actions/workflows/ci.yml)

A standalone, cross-platform CLI that ports the subtitle styling
functionality of the Python library
[muxtools](https://github.com/JustaPenguin/autosub) to pure Rust:
`restyle()`, the unfuck routine, `clean_styles()`, style presets,
resolution resizing, and ASS/SSA parsing and writing.

No Python, no FFmpeg, no external executables, no network access at
runtime — just a single binary and two TOML files.

## Features

- **Faithful port** of the reference behaviour, guarded by regression
  tests that compare against the upstream fixtures (see
  [docs/compatibility.md](docs/compatibility.md)).
- **Fully configurable**: every rule and every preset lives in
  `config/restyle.toml` and `config/styles.toml`
  (see [docs/configuration.md](docs/configuration.md)).
- **Compact style presets**: styles share their values through
  `extends = "<Parent>"` inheritance, so a preset spells each
  complementary style out once instead of four times.
- **Strict output policy**: every text file this tool writes is UTF-8
  without a BOM and uses Unix `LF` line endings only — on every
  platform. Tests enforce this.
- **Safe by default**: an existing output file (or the input file) is
  never overwritten unless you ask for it with `--force` or
  `--in-place`.
- **Lossless**: event order, `;` comments, Comment events, unknown
  sections and unknown fields are preserved. Dialogue text is never
  rewritten except for prepending override tags.

## Build

```sh
cargo build --release
```

The release profile uses `opt-level = "z"`, LTO, `codegen-units = 1`,
`strip = true` and `panic = "abort"` for a small, dependency-free
binary.

Prebuilt binaries for Linux (x86-64, arm64), macOS (x86-64, Apple
silicon) and Windows (x86-64, x86) are attached to every
[release](https://github.com/trckpxl/ass-restyle/releases) and uploaded
as the `restyle-binaries` artifact of the release workflow:

| Target | Package |
| --- | --- |
| `x86_64-unknown-linux-gnu` | `.tar.gz` |
| `aarch64-unknown-linux-gnu` | `.tar.gz` |
| `x86_64-apple-darwin` | `.tar.gz` |
| `aarch64-apple-darwin` | `.tar.gz` |
| `x86_64-pc-windows-msvc` | `.zip` |
| `i686-pc-windows-msvc` | `.zip` |

Each package contains the `restyle` binary plus `README.md` and
`LICENSE`; `SHA256SUMS` lists every archive.

## Quick start

```sh
# See what presets are available
restyle presets

# Restyle a file (writes <input>_restyled.ass)
restyle episode01.ass

# The explicit form does exactly the same
restyle process episode01.ass

# Use a specific preset, write somewhere specific
restyle episode01.ass --preset lato -o out/episode01.ass

# Modify the input file in place, keeping a backup
restyle episode01.ass --in-place --backup

# Create the configuration files so you can edit them
restyle config init
restyle config validate
```

## Commands

| Command | Purpose |
| --- | --- |
| `restyle <INPUT>` | Run the configured operations on a subtitle file. Same as `restyle process <INPUT>`. |
| `restyle process <INPUT>` | The explicit form of the same thing. |
| `restyle presets` | List the available style presets (`-v` / `--list` for details). |
| `restyle config init` | Write the default `config/restyle.toml` and `config/styles.toml`. |
| `restyle config validate` | Validate the configuration files. |
| `restyle config path` | Print where the configuration files are looked up. |
| `restyle info <INPUT>` | Show the resolution, sections, styles and events of a file. |
| `restyle --help` / `--version` | Usage and version information. |

Management commands (`presets`, `config`, `info`, `process`) always win
over an input path, so `restyle presets` runs the command even when a
file named `presets` exists. An input file cannot be combined with a
subcommand; running `restyle` without any input is an error.

### `process` options

The same options apply to `restyle <INPUT>` and `restyle process <INPUT>`.

| Option | Meaning |
| --- | --- |
| `-o, --output <FILE>` | Output path. Default: `<input>_restyled<ext>` next to the input. |
| `--preset <NAME>` | Style preset to apply. Default: the preset from the configuration. |
| `--operation <A,B>` | Comma-separated operations to run, **in order**. Valid names: `unfuck`, `restyle`, `clean`. Replaces the configured list. |
| `--unfuck` | Ensure the `unfuck` operation runs (prepended if `--operation` did not include it). |
| `--config <FILE>` / `--styles <FILE>` | Explicit paths to the configuration files. |
| `--in-place` | Rewrite the input file instead of creating a new one. |
| `--backup` | Copy the input to `<input>.bak` before writing. |
| `--force` | Allow overwriting an existing output (and an existing backup). |
| `-q, --quiet` / `-v, --verbose` | Suppress / detail progress output. |

### Operation order

By default the operations run as **`unfuck` then `restyle`**
(configured in `[process].operations`). `--operation` replaces that
list, so `--operation restyle,clean` runs `restyle` first and then
`clean`. `--unfuck` puts `unfuck` at the front of whatever list is in
effect. The whole unfuck operation can be switched off with
`[unfuck].enabled = false`.

`restyle` itself ends with `clean_styles` when
`[restyle].clean_after` is `true` (the default), exactly like the
reference implementation.

## Configuration

```sh
restyle config init      # writes config/restyle.toml and config/styles.toml
restyle config validate  # parses, checks versions, unknown keys and semantics
restyle config path      # shows the paths in use
```

Both files are optional: when they are absent the built-in defaults
(the ones that reproduce the reference behaviour) are used. A key that
is *missing* falls back to the reference default; a rule category that
is present with an empty `names` list means **matches nothing**. That
distinction is deliberate and documented in
[docs/configuration.md](docs/configuration.md).

`config/restyle.toml` holds the behaviour (`[general]`, `[process]`,
`[unfuck]`, `[restyle]`); `config/styles.toml` holds the style presets
as `[presets.<name>.<Style>]` tables that inherit through
`extends = "<Parent>"`.

Unknown keys are rejected, and both files carry a `version` field so
future schema changes can be detected.

## Output policy

Every text file produced by this project — ASS/SSA output, generated
TOML, documentation, logs, and the stdout/stderr streams — is:

- UTF-8 encoded,
- without a byte order mark (BOM),
- with Unix `LF` line endings only,
- ending with exactly one trailing newline.

This holds on every platform and is enforced by
`tests/output_policy.rs`.

Input files are read tolerantly: a leading BOM and `CRLF` line endings
are accepted and normalised on write.

## Development

```sh
cargo fmt --all
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets
cargo build --release
```

The test suite contains:

- unit tests for parsing, writing, formatting, colors, timestamps,
  presets, resizing, style inheritance and every operation;
- `tests/compat.rs` — regression tests mirroring
  `muxtools/tests/test_sub_restyling.py`, comparing style names and
  event text/style against the upstream fixtures;
- `tests/cli.rs` — end-to-end tests of the binary, including the
  implicit/explicit process forms, the overwrite guards and reference
  parity;
- `tests/config.rs` — the shipped configuration files must match the
  generated defaults;
- `tests/output_policy.rs` — the LF/no-BOM enforcement.

## Documentation

- [docs/architecture.md](docs/architecture.md) — module layout and data flow.
- [docs/compatibility.md](docs/compatibility.md) — what matches the reference and where it deliberately differs.
- [docs/configuration.md](docs/configuration.md) — every configuration key.

## License

MIT — see [LICENSE](LICENSE). The test fixtures come from the
`muxtools` test data (WTFPL); see `tests/fixtures/`.

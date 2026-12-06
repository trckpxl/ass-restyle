# Architecture

`restyle` is a single crate producing one library (`restyle`) and one
binary (`restyle`). The binary is a thin wrapper; everything else is
reachable from the library so that tests can drive it directly.

```
restyle/
├── Cargo.toml            # clap, serde, toml (preserve_order), thiserror only
├── src/
│   ├── main.rs           # std::process::exit(restyle::cli::run())
│   ├── lib.rs            # module tree
│   ├── error.rs          # thiserror-based Error enum + Result alias
│   ├── cli/
│   │   ├── mod.rs        # clap definitions (Cli, Command, ConfigAction) + run()
│   │   └── commands.rs   # process / presets / config / info implementations
│   ├── ass/              # the ASS/SSA document model
│   │   ├── mod.rs        # parse() re-export
│   │   ├── document.rs   # Document, Section, SectionKind, accessors, stats
│   │   ├── parser.rs     # text -> Document (strict arity, section rules)
│   │   ├── writer.rs     # Document -> text, write_file()
│   │   ├── style.rs      # Style + field get/set
│   │   ├── event.rs      # Event, EventKind, TimeCode, timestamps
│   │   ├── color.rs      # Color parse/format (&HAABBGGRR, #RRGGBB)
│   │   ├── tags.rs       # override-tag prepending
│   │   └── fmt.rs        # Python-compatible number formatting
│   ├── operations/
│   │   ├── mod.rs        # shared name matching
│   │   ├── unfuck_cr.rs  # unfuck_cr()
│   │   ├── restyle.rs    # restyle()
│   │   ├── cleanup.rs    # clean_styles()
│   │   └── replacements.rs # the default CCC replacement table
│   ├── presets/
│   │   ├── mod.rs        # Preset, edit_style, get_complimenting_styles, resize_preset
│   │   └── defaults.rs   # the 8 built-in presets
│   └── config/
│       ├── mod.rs
│       ├── schema.rs     # serde structs + reference defaults
│       ├── loader.rs     # path resolution, parsing, default TOML generation, preset merge
│       └── validation.rs # semantic validation + KNOWN_OPERATIONS
└── tests/
    ├── fixtures/         # upstream input/output pairs (WTFPL)
    ├── compat.rs         # mirrors muxtools/tests/test_sub_restyling.py
    ├── cli.rs            # end-to-end binary tests
    └── output_policy.rs  # LF / no-BOM enforcement
```

## Data flow

```
CLI args ──► cli::run()
                 │
                 ├─► config::loader::load()          restyle.toml + styles.toml
                 │        └─► effective_presets()    built-ins merged with config
                 │
                 ├─► ass::parse(text)                Document
                 │
                 ├─► for op in operations:           unfuck-cr | restyle | clean
                 │        └─► operations::*
                 │
                 └─► ass::writer::write_file(doc)    UTF-8, no BOM, LF
```

`process` resolves, in this order:

1. the configuration files (explicit `--config`/`--styles`, else
   `./config/*.toml`, else the built-in defaults),
2. the preset (`--preset`, else `[process].preset`),
3. the operation list (`--operation`, else `[process].operations`,
   with `--unfuck-cr` prepended if needed),
4. the output path (`-o`, else `--in-place`, else
   `<stem>_restyled<ext>`),

and only then performs the overwrite guards, the optional backup, and
the write.

## The document model

`Document` owns an ordered `Vec<Section>`. A `Section` is a name plus a
`SectionKind`:

| `SectionKind` | Meaning |
| --- | --- |
| `Fields(Vec<FieldLine>)` | `[Script Info]`-style key/value pairs (a dictionary: a repeated key replaces the value in place, first position wins). |
| `Styles { format, lines }` | Style definitions; `lines` mixes `StyleLine::Style` and preserved `StyleLine::Raw` (comments). |
| `Events { format, lines }` | Events; `lines` mixes `EventLine::Event` and preserved `EventLine::Raw`. |
| `Lines { lines }` | Unknown sections: every line is preserved verbatim as text. |

Because raw/comment lines are stored next to the typed lines, a
round-trip (parse → write → parse) preserves everything, including the
relative position of `;` comments inside the style and event sections.

### Parser rules (matching the reference)

- The `Format:` line decides the field order of the section. Field
  names are canonicalised to the reference's casing, so a file that
  writes `primarycolour` still produces the right `Style`.
- Splitting a `Style:`/`Dialogue:` line is **strict**: the number of
  parts after splitting must equal the number of format fields, and a
  mismatch is a parse error that reports the line number. Text fields
  (the last one) may contain commas.
- Missing default sections (`Script Info`, `V4+ Styles`, `Events`) are
  appended after parsing in canonical order.
- `;` lines, lines without a colon, and content before the first
  section header are **preserved** (the reference drops or rejects
  them — see [compatibility.md](compatibility.md)).
- `PlayResX`, `PlayResY` and `WrapStyle` are parsed as integers; every
  other Script Info value stays a verbatim string.

### Writer rules

- Sections are separated by exactly one blank line; every line ends
  with `\n`; the file ends with a single `\n`.
- Booleans are written `-1`/`0`, floats through the Python-`g`
  formatter, colors as `&HAABBGGRR`, timestamps as `H:MM:SS.CC`
  (unpadded hours).
- No BOM, no CR, ever — see `tests/output_policy.rs`.

## Operations

All three operations take `&mut Document` plus configuration, and
return small statistics structs for `--verbose` output.

### `unfuck_cr` (`operations/unfuck_cr.rs`)

Runs over **every** event, Comment events included (matching the
reference). Per event, in order:

1. **Custom replacement** — the first entry of `[unfuck_cr].replacements`
   whose `name` matches the style wins, short-circuits everything else:
   style → `get_default(allow_default=True)`, tags prepended, optional
   margin overrides applied.
2. **Italics / top conversion** — if the style matches
   `italics_styles` and/or `top_styles`, the style becomes
   `get_default(allow_default=True)` and `{\i1}` (first) then `{\an8}`
   are prepended.
3. **`get_default(allow_default=False)`** — keeps unknown styles
   untouched, converts recognised ones.
4. **Dialogue styles** — a style matching `dialogue_styles` becomes
   `default_style`.

`get_default` implements the reference's inner helper: an `alt_styles`
match routes to `alt_style` and marks the style non-default; a style
whose name contains `flashback` (case-insensitive) becomes the literal
`Flashback` when `keep_flashback`, otherwise the placeholder; a
non-default style always converts, a default style only converts when
`allow_default` is true.

Tag prepending is a **blind prepend** — `{\i1\an8}` + text with no
deduplication, exactly like the reference.

### `restyle` (`operations/restyle.rs`)

1. `PlayResY` is read from `[Script Info]` (missing/garbage → `360`).
2. If `PlayResY != 1080` and `adjust_styles`, the preset is resized
   with `presets::resize_preset`.
3. If `delete_existing`, all existing styles are dropped.
4. The preset styles go **first**; surviving existing styles are
   appended, skipping any whose name case-insensitively matches a
   preset style (that is how duplicates are replaced, not duplicated).
5. If `clean_after`, `clean_styles` runs.

`resize_preset` reproduces the reference arithmetic: font size and
margins use Python `int()` (truncation toward zero), outline and
shadow are rounded to one decimal. `presets::resize_preset` on the
`gandhi` preset at 360p gives fontsize `25`, outline `1.2`, shadow
`0.5`, margins `60/60/18`.

### `clean_styles` (`operations/cleanup.rs`)

- Collects the styles used by **`Dialogue` events only**: the `Style`
  field plus the target of the *last* `\r` in every `{...}` override
  block.
- The `\r` target scan mirrors the reference regex `\\[ \t]*r([^\\()]*)`:
  optional spaces/tabs after the backslash, the name ends at a
  backslash or a parenthesis, trailing spaces/tabs are stripped, and an
  empty last reset (`{\rA\r}`) clears the result.
- Style matching is **case-sensitive**, exactly like the reference.
- Only `Style:` lines are removed; comments and other raw lines stay.

## Configuration

`config/schema.rs` defines the serde structs; `config/loader.rs`
resolves paths, parses, checks `version`, merges configured presets
over the built-ins (case-insensitive by name) and generates the
default TOML texts; `config/validation.rs` performs the semantic
checks (known operations, non-empty names, parseable colours,
duplicate detection).

The default TOML texts are written out as literal strings with
comments rather than serialised, so they double as documentation. A
test parses them back and compares against `Default::default()`, so
the two can never drift apart.

`Option<Vec<_>>` is used for every list that has a meaningful
"missing" state, which is what makes **missing ≠ empty** work:

| | Meaning |
| --- | --- |
| key absent | use the reference default |
| `key = []` | the feature is disabled |

## Error handling

`error.rs` defines one `thiserror` enum covering I/O, UTF-8, parse
(with line numbers), configuration, missing preset and unknown
operation. The binary converts it into `error: …` on stderr and exit
code `1`; clap handles usage errors itself.

## Testing strategy

1. **Unit tests** live next to the code they cover (fmt, color, time,
   parse/write round-trips, tag prepending, resize arithmetic, preset
   values, complimenting colours, each operation's precedence rules).
2. **`tests/compat.rs`** replicates the upstream
   `test_sub_restyling.py` methodology: process the input fixture with
   `unfuck_cr()` + `restyle(gandhi)`, then compare style names and
   event `(style, text)` pairs against the stored output fixture —
   in order, with a strict length check. Byte equality is deliberately
   not used because the fixtures carry a BOM and CRLF.
3. **`tests/cli.rs`** runs the real binary in an isolated temp working
   directory: help/version, presets, config init/validate/path,
   overwrite guards, `--in-place`/`--backup`, operation selection,
   quiet mode, and reference parity of `process`.
4. **`tests/output_policy.rs`** asserts UTF-8/no-BOM/LF/single-trailing
   newline on every produced text file, including the docs and the
   `.gitattributes` rule itself.

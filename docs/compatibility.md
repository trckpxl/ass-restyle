# Compatibility with the reference implementation

`restyle` ports the subtitle styling functionality of `muxtools`
(`restyle()`, the unfuck routine, `clean_styles()`, `edit_style()`,
`get_complimenting_styles()`, `resize_preset()` and the eight built-in
presets) plus the `ass` package's parsing and serialisation rules.

The regression tests in `tests/compat.rs` mirror
`muxtools/tests/test_sub_restyling.py`: they process the upstream
input fixtures with the unfuck routine + `restyle(gandhi)` and compare the
**style names in order** and every **event's `(style, text)` pair in
order** against the stored output fixtures, with a strict length check
— the same comparison methodology the reference test uses.

Byte-for-byte equality is deliberately *not* asserted, because the
fixtures were produced with a different output policy (see below).

## Behaviour reproduced exactly

### Parsing (`ass`)

- **Strict field arity.** A `Style:`/`Dialogue:` line must split into
  exactly as many parts as the `Format:` line declares (the last field
  may contain commas); anything else is a parse error, reported with a
  1-based line number.
- **Format field casing** is canonicalised the way the reference's
  `__fix_style_definition` does it, so `primarycolour` and
  `PrimaryColour` are the same field.
- **`[Script Info]` typing.** `PlayResX`, `PlayResY` and `WrapStyle`
  are parsed as integers; every other value stays a verbatim string.
- **Field sections are dictionaries.** A repeated key replaces the
  value *in place* (first position wins), and key matching is
  case-sensitive.
- **Missing default sections** (`Script Info`, `V4+ Styles`,
  `Events`) are appended after parsing, in canonical order.
- **Timedelta quirk.** The fractional part of a timestamp is read as a
  whole number of centiseconds (`int("567") * 1e-2` seconds), so
  `0:00:01.567` is 6.67 s, not 1.567 s. This port reproduces it
  exactly (`0:00:01.567` → 667 centiseconds).

### Writing

- Sections separated by exactly one blank line, every line terminated
  with `\n`, file ending with a single `\n`.
- Booleans as `-1`/`0`, floats through Python's `"{0:g}"` formatting
  (6 significant digits, `fmt_g` in `ass/fmt.rs`), colors as
  `&HAABBGGRR`, timestamps as `H:MM:SS.CC` with unpadded hours.
- Font size and margins are formatted as integers, outline and shadow
  as floats — matching the reference's per-field formatting.

### `unfuck`

- Runs over **all** events, `Comment` events included.
- Per-event precedence: custom replacement (first matching entry,
  case-insensitive substring, insertion order, short-circuits) →
  italics/top conversion → `get_default(allow_default=False)` →
  `dialogue_styles` conversion.
- Tag order is fixed: `{\i1}` before `{\an8}` (`{\i1\an8}`).
- Tag insertion is a **blind prepend** — `f"{{{tags}}}{text}"` with no
  deduplication of existing tags.
- `get_default`: `alt_styles` match → `alt_style` and
  `is_default = false`; a style containing `flashback`
  (case-insensitive) → the literal `Flashback` when `keep_flashback`,
  otherwise the placeholder; a default style only converts when
  `allow_default` is true, a non-default style always converts.
- The `flashback` check and the literal `Flashback` name are hardcoded
  strings, exactly like the reference.
- `name_matches` semantics: exact mode compares whole names
  case-insensitively, otherwise the pattern must be a substring of the
  style name, case-insensitively.

### `clean_styles`

- Only `Dialogue` events contribute their `Style` field (Comments do
  not keep styles alive).
- The target of the **last** `\r` in every `{...}` block contributes a
  used style, following the reference regex `\\[ \t]*r([^\\()]*)`:
  optional spaces/tabs after the backslash, the name ends at a
  backslash or a parenthesis, trailing spaces/tabs are stripped, and an
  empty last reset (`{\rA\r}`) clears the result.
- Name matching is **case-sensitive**.
- The parametrised cases from `test_sub_restyling.py` are copied
  verbatim into `operations/cleanup.rs`:

  | Text | Kept styles besides `Default` |
  | --- | --- |
  | `{\i1\rA\b1}text` | `A` |
  | `{\rA\b1\rB}text` | `B` |
  | `{\rA\r}text` | — |
  | `{\rA}x{\rB}y` | `A`, `B` |
  | `{\rA  }text` | `A` |
  | `{\rSign (top)}text` | `Sign` |
  | `{\t(\rA)}text` | `A` |
  | `C:\rB {\i1}text` | — |

### `restyle`

- `script_res = int(PlayResY)`, defaulting to `360` when unset.
- The preset is resized only when `script_res != 1080 && adjust_styles`;
  at 1080p resizing is skipped entirely.
- `delete_existing` clears the style list first.
- New (preset) styles are written **first**, then the surviving
  existing styles, with case-insensitive name matching used to drop
  duplicates — so a preset style *replaces* an existing style of the
  same name instead of being appended next to it.
- `clean_after` (default `true`) runs `clean_styles` last.

### Resizing (`resize_preset`)

- Reference arithmetic on the 1080p preset values:
  `int()` (truncation toward zero) for font size and margins,
  one-decimal rounding for outline and shadow.
- `resize_preset(360)` on the `gandhi` preset yields fontsize `25`,
  outline `1.2`, shadow `0.5`, margins `60/60/18` — asserted in
  `presets/mod.rs` and again in `operations/restyle.rs`.

### Presets

All eight built-in presets (`gandhi`, `cabin`, `cabin_f`, `lato`,
`merriweather`, `amazon_ember`, `ltf`, `fira`) and their complementary
styles are ported:

- `Overlap` and `Alt` use outline `&H00743E15`,
- `Flashback` uses `&H00013E12`,
- a preset that defines only `Default` gets `Overlap`/`Alt`/`Flashback`
  generated by `get_complimenting_styles`,
- `edit_style` changes only the style name.

The default `config/styles.toml` written by `restyle config init`
expresses all four styles of all eight presets compactly: the
`Default` style holds the values that differ from the preset base
style and `Overlap`/`Alt`/`Flashback` declare `extends = "Default"`
plus only their differing `outline_color`. A test parses it back,
resolves the inheritance and compares the result to the built-ins, so
the two can never drift.

### Custom replacements

The default replacement table reproduces
`CCC_REPLACEMENTS_REDUCED_MARGINS` exactly — seven positional styles,
each mapped to an `\anX` tag with margins `25/25`, in the reference
order:

| Style | Tags | Margins |
| --- | --- | --- |
| `TopLeft` | `\an7` | 25 / 25 |
| `TopRight` | `\an9` | 25 / 25 |
| `CenterLeft` | `\an4` | 25 / 25 |
| `CenterCenter` | `\an5` | 25 / 25 |
| `CenterRight` | `\an6` | 25 / 25 |
| `BottomLeft` | `\an1` | 25 / 25 |
| `BottomRight` | `\an3` | 25 / 25 |

## Deliberate deviations

These are intentional and, where they change behaviour, documented
here so the difference is never a surprise.

| # | Area | Reference | This port | Why |
| --- | --- | --- | --- | --- |
| 1 | **Output encoding** | The stored fixtures start with a UTF-8 BOM and use CRLF. | Always BOM-less UTF-8 with `LF`, single trailing newline. | Required output policy; enforced by `tests/output_policy.rs`. |
| 2 | **`;` comment lines** | Dropped by the parser. | Preserved as raw lines inside their section. | Never destroy user content. |
| 3 | **Lines without a colon** (outside styles/events) | Dropped. | Preserved as raw lines. | Never destroy user content. |
| 4 | **Content before the first `[Section]`** | Raises an error. | Kept as a preamble and re-emitted. | Leniency; the reference's hard failure is not useful for a filter tool. |
| 5 | **Duplicate *unknown* sections** | The last one wins (earlier ones discarded). | Lines of same-named unknown sections are merged. | Never destroy user content. |
| 6 | **Color syntax** | `&H` prefix required (strict). | Also accepts `&h`, a trailing `&`, and `#RRGGBB` / `#AARRGGBB`. | Leniency on input; output is always canonical `&HAABBGGRR`. |
| 7 | **Legacy `[V4 Styles]` without `Format:`** | Uses the 23-field V4+ order and fails on a real 16-field SSA style. | Uses the 16-field SSA order, which is what such files actually contain. | Documented leniency so old SSA files work. |
| 8 | **`PlayResY` that is not an integer** | `_parse_int_header` yields `0`, so resizing is applied against height 0. | Falls back to `360`, the documented default. | The reference's `0` produces absurd sizes; the fallback matches `restyle()`'s own documented default. |
| 9 | **Style name matching in `restyle`** | Python `str.casefold()`. | `to_lowercase()`. | Equivalent for the ASCII style names used in subtitle files. |
| 10 | **Input line endings** | Handled by the `ass` reader. | `CRLF`/`CR` on input are normalised to `LF` on write (output policy). | Output policy. |
| 11 | **`CaseFold` in the unfuck routine** | `style.lower()` / `name.casefold()`. | `to_lowercase()`. | Same reasoning as #9. |

## Not ported (out of scope)

The reference library does much more than styling — timing shifts,
extraction, muxing, encoding wrappers, `jisho` lookups, and the rest of
the `muxtools` surface. `restyle` covers only the subtitle **styling**
subset listed above. The fixture files under `tests/fixtures/` are used
purely as parse/compare inputs.

## Fixtures

| File | Origin |
| --- | --- |
| `tests/fixtures/vigilantes_in.ass` | `muxtools/tests/test-data/input/vigilantes_s01e01_en.ass` |
| `tests/fixtures/vigilantes_out.ass` | `muxtools/tests/test-data/output/` — the vigilantes fixture produced by the unfuck + restyle test |
| `tests/fixtures/lastboss_in.ass` | `muxtools/tests/test-data/input/A.Wild.Last.Boss…track3.eng.ass` |
| `tests/fixtures/lastboss_out.ass` | `muxtools/tests/test-data/output/` — the last-boss fixture produced by the unfuck + restyle test |

They are distributed under the WTFPL, as in the upstream repository.

# Configuration

`restyle` is driven by two TOML files, both optional:

| File | Purpose |
| --- | --- |
| `config/restyle.toml` | Behaviour: general rules, preset selection, operation order, unfuck rules, `restyle` options. |
| `config/styles.toml` | The style presets themselves, written compactly with inheritance. |

```sh
restyle config init       # write both files with the defaults + comments
restyle config validate   # parse, check version, unknown keys and semantics
restyle config path       # show the paths that are looked up
```

Both files are looked up **relative to the current working
directory**. Use `--config` / `--styles` to point at other locations.

When a file is absent, its built-in defaults are used — the exact
values that reproduce the reference implementation. `restyle config
validate` reports "built-in defaults are in use" in that case.

## Rules

1. **Unknown keys are rejected.** A typo is an error, not a silently
   ignored line.
2. **`version` must match.** Both files carry `version = 1`. A
   different value fails validation with a clear message; omitting the
   key is accepted and treated as the current version.
3. **Missing ≠ empty.**
   - A **missing** key (or table) falls back to the reference default.
   - An **explicitly empty list** (`names = []`) disables the matching.

   For example, omitting `[unfuck.dialogue_styles]` keeps the five
   reference defaults, while a present table with `names = []`
   converts nothing.

   ```toml
   [unfuck.dialogue_styles]
   # names is missing -> ["main", "default", "narrator", "narration", "bottomcenter"]
   names = []        # -> no styles are converted
   ```
4. **Validation covers semantics too**, not just syntax: unknown
   operations, duplicate preset/style names, empty names, unparseable
   colors, unknown `extends` parents, circular inheritance, and a
   `process.preset` that matches no preset.

---

## `config/restyle.toml`

### Top level

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `version` | integer | `1` | Schema version. Must be `1`. |

### `[general]`

Style names and matching rules shared by the unfuck categories.

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `default_style` | string | `"Default"` | The style most conversions land on. Must not be empty. |
| `alt_style` | string | `"Alt"` | Target style for `alt_styles` matches. Must not be empty when `unfuck.alt_styles` has names. |
| `keep_flashback` | boolean | `true` | Keep styles whose name contains `flashback` named `Flashback`; `false` converts them like any other style. |
| `exact_names` | boolean | `false` | `false` = case-insensitive substring match; `true` = case-insensitive whole-name match. |

### `[process]`

Defaults for the processing run (`restyle <input>` and
`restyle process <input>`).

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `preset` | string | `"gandhi"` | Preset used when `--preset` is not passed. Must match a preset name (case-insensitive). |
| `operations` | array of strings | `["unfuck", "restyle"]` | The operations to run and their order. Valid names: `unfuck`, `restyle`, `clean`. At least one; unknown names are rejected. |

Command-line precedence:

- `--operation a,b` **replaces** this list;
- `--unfuck` inserts `unfuck` at the front if the resulting list
  does not already contain it;
- `--preset` overrides `preset`.

### `[unfuck]`

Port of muxtools' unfuck routine (`SubFile`). Rules are evaluated per
event in this order: **custom replacement → italics/top tags → default
conversion → dialogue conversion**. A matching custom replacement
short-circuits everything after it.

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `enabled` | boolean | `true` | Master switch: `false` makes the whole `unfuck` operation a no-op (a verbose run reports the skip). |
| `replacements` | array of tables | the CCC table below | Custom replacements, matched **first** and short-circuiting. `[]` disables. |
| `dialogue_styles` | table | see below | Styles converted to `general.default_style`. |
| `top_styles` | table | see below | Styles converted to `general.default_style` with `\an8` prepended. |
| `italics_styles` | table | see below | Styles converted to `general.default_style` with `\i1` prepended. |
| `alt_styles` | table | `enabled = true`, `names = []` | Identifiers for alt/overlap styles (none by default). |

#### Rule categories

Each of the four categories is a table:

```toml
[unfuck.dialogue_styles]
enabled = true                       # false turns the category off
names = ["main", "default"]          # [] matches nothing
```

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `enabled` | boolean | `true` | `false` skips the category entirely. |
| `names` | array of strings | reference defaults (see the generated file) | Identifiers to match. An **omitted table** restores the reference defaults; a present table with an omitted `names` matches nothing. |

Matching is case-insensitive for every list unless `general.exact_names`
is set. An empty entry in a list is rejected during validation because
it would match every style.

#### Replacement entries

```toml
[[unfuck.replacements]]
name = "TopLeft"     # style name (substring) to match
tags = "\\an7"       # override tags prepended to the text, WITHOUT braces
margin_l = 25        # optional MarginL override
margin_r = 25        # optional MarginR override
```

The first entry whose `name` matches wins; the line's style becomes
`general.default_style` (or `general.alt_style` on an `alt_styles`
match), `tags` are blindly prepended to the text as `{tags}`, and the
margins are applied when present.

#### Default replacements (the Crunchyroll positional styles)

Reproduces `CCC_REPLACEMENTS_REDUCED_MARGINS`:

| `name` | `tags` | `margin_l` | `margin_r` |
| --- | --- | --- | --- |
| `TopLeft` | `\an7` | 25 | 25 |
| `TopRight` | `\an9` | 25 | 25 |
| `CenterLeft` | `\an4` | 25 | 25 |
| `CenterCenter` | `\an5` | 25 | 25 |
| `CenterRight` | `\an6` | 25 | 25 |
| `BottomLeft` | `\an1` | 25 | 25 |
| `BottomRight` | `\an3` | 25 | 25 |

### `[restyle]`

Port of `muxtools.SubFile.restyle()`.

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `clean_after` | boolean | `true` | Run `clean_styles` after restyling. |
| `delete_existing` | boolean | `false` | Delete all existing styles before adding the preset styles. |
| `adjust_styles` | boolean | `true` | Resize the preset when `PlayResY` is not `1080`. |

Preset styles are written first; surviving existing styles follow,
skipping any whose name case-insensitively matches a preset style (so
a preset style *replaces* an existing one rather than being
duplicated).

---

## `config/styles.toml`

### Top level

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `version` | integer | `1` | Schema version. Must be `1`. |
| `shared` | table | *empty* | Reusable `[shared.<Style>]` definitions any preset style may inherit. |
| `presets` | table | *empty* | The configured presets, as `[presets.<name>]` tables. |

A configured preset **overrides** a built-in preset with the same name
(case-insensitive); built-ins that are not listed stay available. A
configured preset with a new name simply adds a new preset. Table order
is preserved (the `toml` crate runs with `preserve_order`), so styles
are written out in declaration order.

### `[presets.<name>]`

| Key | Type | Required | Meaning |
| --- | --- | --- | --- |
| *(table key)* | string | — | Identifier used by `--preset` (case-insensitive). Non-empty, unique. |
| `description` | string | no | Shown by `restyle presets`. |
| *(style tables)* | `[presets.<name>.<Style>]` | yes (≥ 1) | The styles of the preset. |

`description` is a sibling key of the style tables — in TOML it must
appear before them (before the first `[presets.<name>.<Style>]`
heading).

### `[presets.<name>.<Style>]` — style definitions and inheritance

Every field is optional. A style may declare:

| Key | Type | Meaning |
| --- | --- | --- |
| `extends` | string | Name of the parent style to inherit from: another style of the same preset, or a `[shared]` definition. |

Resolution rules:

1. A style **without** `extends` starts from the **preset base style**
   — the reference's `default_style_args` on top of the `ass`
   package's `Style` defaults (table below).
2. A style **with** `extends` starts from its parent's fully resolved
   style, then overrides only the properties it declares itself.
3. The parent is looked up among the other styles of the same preset
   first and in `[shared]` afterwards (a `[shared]` style's `extends`
   only ever resolves inside `[shared]`). Lookups are
   case-insensitive; a preset style shadows a `[shared]` style of the
   same name.
4. The style's own name always comes from its table key, never from
   the parent.
5. Chains can be any depth: `Leaf -> Middle -> Root -> base`.
6. **Unknown parents** and **circular chains** are configuration
   errors reported by `restyle config validate` (and by any run that
   resolves the preset), with the full chain in the message.

The result of resolution is always a complete, valid ASS style: every
field is filled in before the style is written out.

Preset base style (used for every field a style does not declare and
does not inherit):

| Field | Default |
| --- | --- |
| `fontname` | `Arial` |
| `fontsize` | `20` |
| `primary_color` | `&H00FFFFFF` |
| `secondary_color` | `&H000000FF` |
| `outline_color` | `&H00000000` |
| `back_color` | `&HA0000000` |
| `bold` | `true` (the reference's `default_style_args`) |
| `italic` / `underline` / `strike_out` | `false` |
| `scale_x` / `scale_y` | `100` |
| `spacing` / `angle` | `0` |
| `border_style` | `1` |
| `outline` / `shadow` | `2` |
| `alignment` | `2` |
| `margin_l` / `margin_r` / `margin_v` | `10` |
| `encoding` | `1` |

Each built-in preset overrides a subset of these (for example `gandhi`
sets `fontname = "Gandhi Sans"`, `fontsize = 75`, `outline = 3.6`,
`shadow = 1.5`, margins `180/180/55`). The generated
`config/styles.toml` spells each preset out exactly this way: the
`Default` style holds the values that differ from the base style, and
`Overlap` / `Alt` / `Flashback` declare `extends = "Default"` plus the
single `outline_color` that differs.

#### Style fields

| Field | Type | Notes |
| --- | --- | --- |
| `fontname` | string | |
| `fontsize` | float | |
| `primary_color`, `secondary_color`, `outline_color`, `back_color` | string | `&HAABBGGRR` (also `&h…`, trailing `&`) or `#RRGGBB` / `#AARRGGBB`. Invalid values fail validation. |
| `bold`, `italic`, `underline`, `strike_out` | boolean | Written as `-1` / `0`. |
| `scale_x`, `scale_y`, `spacing`, `angle`, `outline`, `shadow` | float | |
| `border_style`, `alignment`, `margin_l`, `margin_r`, `margin_v`, `encoding` | integer | |

Style names must be non-empty and unique within a preset (checked
case-insensitively).

### `[shared.<Style>]`

Optional reusable definitions. They resolve against the same preset
base style, may `extends` each other (no cycles), and are never
written out on their own — they only matter when a preset style
inherits from them:

```toml
[shared.Comic]
fontname = "Comic Sans"
fontsize = 40.0

[presets.mine.Default]
extends = "Comic"
margin_v = 20        # only this differs from [shared.Comic]
```

### Resizing

When `PlayResY != 1080` and `[restyle].adjust_styles` is `true`, the
preset is resized from its 1080p values:

- `fontsize`, `margin_l`, `margin_r`, `margin_v` → truncated to an
  integer (`int()` semantics),
- `outline`, `shadow` → rounded to one decimal place,
- everything else unchanged.

Example: the `gandhi` preset (fontsize `75`, outline `3.6`, shadow
`1.5`, margins `180/180/55`) at `PlayResY = 360` becomes fontsize
`25`, outline `1.2`, shadow `0.5`, margins `60/60/18`.

---

## Example

```toml
# config/restyle.toml
version = 1

[general]
default_style = "Default"
alt_style = "Alt"
keep_flashback = true
exact_names = false

[process]
preset = "gandhi"
operations = ["unfuck", "restyle"]

[unfuck]
enabled = true
replacements = [
  { name = "TopLeft", tags = "\\an7", margin_l = 25, margin_r = 25 },
  { name = "TopRight", tags = "\\an9", margin_l = 25, margin_r = 25 },
]

[unfuck.dialogue_styles]
names = ["main", "default"]

[unfuck.top_styles]
names = ["top"]

[unfuck.italics_styles]
names = ["italics", "internal"]

[unfuck.alt_styles]
enabled = false

[restyle]
clean_after = true
delete_existing = false
adjust_styles = true
```

```toml
# config/styles.toml
version = 1

[shared.Signs]
fontname = "Inter"
outline = 3.0

[presets.mine]
description = "A custom preset built from a shared base."

[presets.mine.Default]
fontname = "Inter"
fontsize = 64.0
outline = 2.0
shadow = 1.0
alignment = 2
margin_l = 60
margin_r = 60
margin_v = 30

[presets.mine.Overlap]
extends = "Default"
outline_color = "&H00743E15"

[presets.mine.Alt]
extends = "Default"
outline_color = "&H00743E15"

[presets.mine.Flashback]
extends = "Default"
outline_color = "&H00013E12"

[presets.mine.Signs]
extends = "Default"
fontsize = 32.0
```

```sh
restyle config validate
restyle episode.ass --preset mine
```

## Validation output

```
$ restyle config validate
configuration is valid
  restyle: config/restyle.toml
  styles:  config/styles.toml
```

Failures list every problem at once:

```
$ restyle config validate
configuration is invalid:
  - process.operations: unknown operation 'nope' (valid: unfuck, restyle, clean)
  - preset 'x': duplicate preset name (names are case-insensitive)
  - preset 'x': style 'Default' primary_color: 'nope' is not a valid color (expected &HAABBGGRR or #RRGGBB)
  - preset 'x': style 'Signs': unknown parent style 'Nope'
  - preset 'x': style 'A': circular inheritance: A -> B -> A
```

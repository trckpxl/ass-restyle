# Configuration

`restyle` is driven by two TOML files, both optional:

| File | Purpose |
| --- | --- |
| `config/restyle.toml` | Behaviour: preset selection, operation order, `unfuck_cr` rules, `restyle` options. |
| `config/styles.toml` | The style presets themselves. |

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
   - A **missing** key falls back to the reference default.
   - An **explicitly empty list** (`[]`) disables the behaviour.

   For example, omitting `dialogue_styles` keeps the five reference
   defaults, while `dialogue_styles = []` converts nothing.

   ```toml
   [unfuck_cr]
   # dialogue_styles is missing -> ["main", "default", "narrator", "narration", "bottomcenter"]
   dialogue_styles = []        # -> no styles are converted
   ```
4. **Validation covers semantics too**, not just syntax: unknown
   operations, duplicate preset/style names, empty names, unparseable
   colors, a `process.preset` that matches no preset.

---

## `config/restyle.toml`

### Top level

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `version` | integer | `1` | Schema version. Must be `1`. |

### `[process]`

Defaults for the `process` command.

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `preset` | string | `"gandhi"` | Preset used when `--preset` is not passed. Must match a preset name (case-insensitive). |
| `operations` | array of strings | `["unfuck-cr", "restyle"]` | The operations to run and their order. Valid names: `unfuck-cr`, `restyle`, `clean`. At least one; unknown names are rejected. |

Command-line precedence:

- `--operation a,b` **replaces** this list;
- `--unfuck-cr` inserts `unfuck-cr` at the front if the resulting list
  does not already contain it;
- `--preset` overrides `preset`.

### `[unfuck_cr]`

Port of `muxtools.SubFile.unfuck_cr()`. Rules are evaluated per event
in this order: **custom replacement → italics/top tags → default
conversion → dialogue conversion**. A matching custom replacement
short-circuits everything after it.

| Key | Type | Default | Meaning |
| --- | --- | --- | --- |
| `default_style` | string | `"Default"` | The style most conversions land on. Must not be empty. |
| `keep_flashback` | boolean | `true` | Keep styles whose name contains `flashback` named `Flashback`; `false` converts them like any other style. |
| `dialogue_styles` | array of strings | `["main", "default", "narrator", "narration", "bottomcenter"]` | Styles converted to `default_style`. `[]` disables. |
| `top_styles` | array of strings | `["top"]` | Styles converted to `default_style` with `\an8` prepended. `[]` disables. |
| `italics_styles` | array of strings | `["italics", "internal"]` | Styles converted to `default_style` with `\i1` prepended. `[]` disables. |
| `alt_style` | string | `"Alt"` | Target style for `alt_styles` matches. |
| `alt_styles` | array of strings | *none* | Identifiers for alt/overlap styles. Missing: no alt routing. `[]`: also none. |
| `exact_names` | boolean | `false` | `false` = case-insensitive substring match; `true` = case-insensitive whole-name match. |
| `replacements` | array of tables | the CCC table below | Custom replacements, matched **first** and short-circuiting. `[]` disables. |

Matching is case-insensitive for every list unless `exact_names` is
set. An empty entry in a list is rejected during validation because it
would match every style.

#### Replacement entries

```toml
[[unfuck_cr.replacements]]
name = "TopLeft"     # style name (substring) to match
tags = "\\an7"       # override tags prepended to the text, WITHOUT braces
margin_l = 25        # optional MarginL override
margin_r = 25        # optional MarginR override
```

The first entry whose `name` matches wins; the line's style becomes
`default_style` (or `alt_style` on an `alt_styles` match), `tags` are
blindly prepended to the text as `{tags}`, and the margins are applied
when present.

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
| `preset` | array of tables | *empty* | Configured presets. |

A configured preset **overrides** a built-in preset with the same name
(case-insensitive); built-ins that are not listed stay available. A
configured preset with a new name simply adds a new preset.

### `[[preset]]`

| Key | Type | Required | Meaning |
| --- | --- | --- | --- |
| `name` | string | yes | Identifier used by `--preset` (case-insensitive). Non-empty, unique. |
| `description` | string | no | Shown by `restyle presets`. |
| `style` | array of tables | yes (≥ 1) | The styles of the preset. |

If a preset defines **only** a `Default` style, the complementary
`Overlap`, `Alt` and `Flashback` styles are generated with
`get_complimenting_styles` — `Overlap`/`Alt` get outline `&H00743E15`
and `Flashback` gets `&H00013E12`. Listing all four styles explicitly
suppresses the generation (which is what the generated `styles.toml`
does).

### `[[preset.style]]`

Every field is optional; unset fields fall back to the preset base
style — the reference's `default_style_args` on top of the `ass`
package's `Style` defaults:

| Field | Default |
| --- | --- |
| `name` | `"Default"` |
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
`shadow = 1.5`, margins `180/180/55`), which is exactly what the
generated `config/styles.toml` spells out.

| Field | Type | Notes |
| --- | --- | --- |
| `name` | string | Defaults to `"Default"`. Non-empty, unique within the preset. |
| `fontname` | string | |
| `fontsize` | float | |
| `primary_color`, `secondary_color`, `outline_color`, `back_color` | string | `&HAABBGGRR` (also `&h…`, trailing `&`) or `#RRGGBB` / `#AARRGGBB`. Invalid values fail validation. |
| `bold`, `italic`, `underline`, `strike_out` | boolean | Written as `-1` / `0`. |
| `scale_x`, `scale_y`, `spacing`, `angle`, `outline`, `shadow` | float | |
| `border_style`, `alignment`, `margin_l`, `margin_r`, `margin_v`, `encoding` | integer | |

Style names must be non-empty and unique within a preset (checked
case-insensitively).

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

[process]
preset = "gandhi"
operations = ["unfuck-cr", "restyle"]

[unfuck_cr]
default_style = "Default"
keep_flashback = true
dialogue_styles = ["main", "default"]
top_styles = ["top"]
italics_styles = ["italics", "internal"]
alt_style = "Alt"
# alt_styles = ["overlap"]
exact_names = false

replacements = [
  { name = "TopLeft", tags = "\\an7", margin_l = 25, margin_r = 25 },
  { name = "TopRight", tags = "\\an9", margin_l = 25, margin_r = 25 },
]

[restyle]
clean_after = true
delete_existing = false
adjust_styles = true
```

```toml
# config/styles.toml
version = 1

[[preset]]
name = "mine"
description = "A custom preset with only a default style."

[[preset.style]]
name = "Default"
fontname = "Inter"
fontsize = 64.0
primary_color = "&H00FFFFFF"
outline_color = "&H00000000"
outline = 2.0
shadow = 1.0
alignment = 2
margin_l = 60
margin_r = 60
margin_v = 30
```

```sh
restyle config validate
restyle process episode.ass --preset mine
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
  - process.operations: unknown operation 'nope' (valid: unfuck-cr, restyle, clean)
  - preset 'x': duplicate preset name (names are case-insensitive)
  - preset 'x': style 'Default' primary_color: 'nope' is not a valid color (expected &HAABBGGRR or #RRGGBB)
```

# silmaril-settings

Knows nothing of the GPU, the panel or the command line. `lib.rs` is the public API and the only path another crate uses.

## A new setting

- It takes its field in `domain/settings/mod.rs` (or the group it belongs to) and one entry in `domain/catalog/mod.rs`: the command line, its section, the search, the reset, the tooltip and the tests follow. Its proof goes in the app, in `infrastructure/overlay/setting_proofs.rs`: nothing compiles without it.
- What few people need gets a `fold`: hidden under a title, still found by the search.
- The words of an option live in `domain/catalog/choice.rs`, those of a setting in the catalog, those of a section in `domain/catalog/section.rs`: the command line and the panel both read them there.
- A step that can move is a `Step`. A new one takes its variant, its `Section`, its place in `Step::ALL`, which is the default order, and its warning, if any, in `domain/chain/advice.rs`.
- A name is also a key of the user's files: renaming one breaks what was saved.

## Presets

- What belongs to the moment or to the computer (`graphics-card`, `shortcuts.*`, the comparison) stays out of presets and undo: `with_moment_of` and `picture_changes` each hold a part of that list.
- `domain/chain/cost.rs` holds the one cost rule of DLSS 5, fitted on measured times. An option or a preset whose cost depends on other settings asks it, and writes no cost of its own.
- The built-in presets were tuned on frames of films and streams enlarged to 4K: do not round or tidy their numbers.

## Changing them

- `LiveSettings` is the one way to change the settings: it saves, then publishes `SettingsChanged`, which the app shows on the running overlay. `preview` publishes `SettingsPreviewed` and saves nothing.
- A preset saved, renamed or deleted publishes nothing: nobody reacts to it.
- One bad value never refuses a whole file where it can be repaired (order, curve, range). `settings.toml` refused all the same is kept aside before a save, and no change of the presets replaces a refused `presets.toml`.

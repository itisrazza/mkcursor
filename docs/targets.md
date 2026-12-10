# Targets

A target is a format mkcursor writes, named after the format rather than the operating system, so a second format for one system (say Mousecape alongside MaCursor) can be added without renaming anything.

| Key | Format | Roles | Encode | Decode |
| --- | --- | --- | --- | --- |
| `windows` | `.cur` / `.ani` files and an `install.inf` scheme | `windows::Role` | `cur`, `ani`, `install_inf` | `cur`, `ani`, `install_inf` |
| `macursor` | A MaCursor `.cursor` theme (XML property list) | `macursor::Role` | `theme` | `theme` |
| `xcursor` | An Xcursor theme folder | `xcursor::Role` | `cursor`, `index_theme` | `cursor`, `index_theme` |
| `web` | PNGs and a stylesheet | `Assignment` directly | in `lib/mkcursor` | — |

## Layout

Each target is laid out the same way in `lib/mkcursor-core/src/`:

- `<target>.rs`: the target's roles (`Role`, implementing `Slot`) and its data model, such as `windows::Animation` or `macursor::Theme`.
- `<target>/encode.rs`: model to bytes, one function per file type.
- `<target>/decode.rs`: bytes to the same model. A decoder returns exactly what its encoder takes, so tests round-trip through both.

Shared decoding pieces live in `decode.rs`: the `decode::Error` type, and bounds-checked reads so malformed files return errors rather than panicking.

The exporter that renders artwork and calls the encoders is in `lib/mkcursor/src/export/<target>.rs`.

## Adding a target

1. Add `lib/mkcursor-core/src/<target>.rs` with a `Role` enum implementing `Slot`, listing each role's sources (direct match first). Test it with `assert_slot_names` and a table of `TryFrom<Assignment>` cases.
2. Add `<target>/encode.rs`, tested at the byte level against the format's documentation. Add `<target>/decode.rs` with round-trip tests through the encoder, plus tests for malformed input.
3. Add a `Target` variant in `lib/mkcursor/src/target.rs` with its key, name, description and aliases. The compiler then points at every `match` to extend: `Build::export`, `roles::plan` and `Target::role_names`.
4. Add the exporter in `lib/mkcursor/src/export/<target>.rs`, consuming only `roles::fill`.
5. Add `lib/mkcursor/src/import/<target>.rs`, reading a pack into an `import::Pack` with the decoders, and recognise it in `import::import`.
6. Cover the target in `lib/mkcursor/tests/example.rs`, and document its output and install steps in the main README.
7. Record your sources below. These formats are thinly documented, so cite where each detail came from.

## Format references

### Windows

- `.cur` is an ICO directory of type 2, with the hotspot where an icon has planes and bit count. Images are 32-bit BGRA DIBs with an AND mask, which every Windows since XP reads; older cursors are 1, 4, 8 or 24-bit with a palette and rely on the mask for transparency. Vista and later also allow PNG images inside the directory; `windows::Image` keeps those encoded so `mkcursor-core` needs no image library, and `mkcursor` decodes them (`import::windows::frame`).
- `.ani` is RIFF `ACON`: an `anih` header, optional `rate` (per-step durations in 1/60 s "jiffies") and `seq ` (per-step frame indices), and a `fram` list of `icon` chunks, each a whole `.cur`. Title and author go in an `INFO` list (`INAM`, `IART`).
- Scheme value order follows `HKCU\Control Panel\Cursors\Schemes`. Packs from before Windows 10 list 15 files, without `pin` and `person`. Hand-written `.inf` files usually name each file through a `[Strings]` key; Setup matches those keys without regard to case, as it does file names.
- Sources: [About cursors](https://learn.microsoft.com/en-us/windows/win32/menurc/about-cursors), [ICO/CUR layout notes](https://gist.github.com/david-ly/687922256a5c6a7b7b98a52980a984a1).

### MaCursor

- MaCursor's `.cursor` is an XML property list. Its keys were taken from themes MaCursor itself saves (`~/Library/Application Support/MaCursor`), and cursor identifiers from [Mousecape's `MCDefs.m`](https://github.com/alexzielenski/Mousecape/blob/master/Mousecape/mousecloak/MCDefs.m).
- Each cursor holds PNG representations at increasing scales, with animation frames stacked vertically.
- `ArrowS` and `IBeamS` are among the "S-variant" identifiers macOS 26 Tahoe added (per MaCursor's README). How they differ from `Arrow` and `IBeam` is undocumented, so they get the same cursor.
- Decoding reads the property list with the [`plist`](https://crates.io/crates/plist) crate rather than a hand-written parser: it is pure, so it fits `mkcursor-core`, and the format has more edge cases (binary plists, entities, dates) than are worth owning. Encoding is still hand-written. Representations stay encoded PNGs in `mkcursor-core`; `mkcursor` decodes them and splits the frames (`import::macursor`).
- A cursor has one hotspot, in points, for every representation, so per-scale hotspots don't survive a MaCursor build.

### Xcursor

- Layout from [Xcursor(3)](https://www.x.org/releases/current/doc/man/man3/Xcursor.3.xhtml). Pixels are premultiplied ARGB; images of one nominal size are animation frames in file order.
- The standard names are the [FreeDesktop cursor spec](https://www.freedesktop.org/specifications/cursor-spec/)'s, which match CSS. Legacy X11 aliases come from the [Bibata theme's build config](https://github.com/ful1e5/Bibata_Cursor/blob/main/configs/normal/x.build.toml).
- Aliases are written as copies, not symlinks, so themes survive zipping.

### Web

- Browsers reject cursor images over 128 px, and often over 32 px near the viewport edge.
- [MDN: `cursor`](https://developer.mozilla.org/en-US/docs/Web/CSS/cursor), [CSS UI 4: the `cursor` property](https://drafts.csswg.org/css-ui/#cursor).

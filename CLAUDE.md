# mkcursor

A cursor pack compiler: cursors drawn in any graphics tool and exported as SVG or PNG become installable packs for Windows, macOS (MaCursor), FreeDesktop (Xcursor) and the web. The project file format and user-facing behaviour are documented in [README.md](README.md).

A future goal is importing a pack built for one target and porting it to another, so keep the target modules symmetrical enough to decode as well as encode.

## Layout

| Path | Role |
| --- | --- |
| `lib/mkcursor-core` | Pure logic with no I/O: the cursor model, project file schema, target role mappings and byte-level encoders. |
| `lib/mkcursor` | The library the frontends use: project loading through a `ProjectStore`, rendering and export orchestration. |
| `app/cli` | Command-line frontend, built as the `mkcursor` binary. |
| `app/desktop` | Desktop frontend (stub), built as `mkcursor-desktop`. |
| `app/web` | Web frontend (planned, empty). |
| `example` | A small project used as the test fixture and for trying builds by hand. |

Frontends call into `mkcursor` (`Project::open`, `Build::new`, `Build::export`) and shouldn't reach past it into file formats.

Keep `mkcursor-core` free of I/O and heavy dependencies. Encoders take decoded `Bitmap`s or already-encoded PNG bytes and return bytes; anything that touches files, images or SVG belongs in `mkcursor`. All file access in `mkcursor` goes through `ProjectStore` (`DirectoryStore`, `MemoryStore`), so builds can run in memory, in tests or a browser.

## Cursor model

- `mkcursor_core::Assignment` is the target-neutral cursor role, named after CSS `cursor` values. FreeDesktop's standard names are the same.
- Targets are formats, not operating systems: `windows`, `macursor`, `xcursor` and `web`, listed in `mkcursor::target::Target` with their key, name and aliases. Each target with its own roles has a `Role` enum implementing `Slot`: `windows::Role`, `macursor::Role` and `xcursor::Role`. `Slot::name` is the role's project-file name; `Slot::sources` lists the assignments that can fill it, a direct match first and then fallbacks, and is empty for target-only roles. `TryFrom<Assignment>` is derived from that table through `resolve`, so the mapping lives in one place.
- `mkcursor::roles` decides which cursor fills each role: an explicit `target.<key>` claim, then a direct `assign`, then fallbacks in order. Duplicate claims and duplicate assignments are errors from `roles::validate`, never settled by file order. Exporters only consume `roles::fill`, and `mkcursor map` prints `roles::plan`.
- To add a target, add its role enum and encoders to `mkcursor-core`, its exporter under `lib/mkcursor/src/export/`, and a `Target` variant; the compiler then points at every `match` to extend.
- Project files keep their key order (`toml`'s `preserve_order`), so output follows the order authors wrote.

## Rendering

- One source unit is one pixel (one point on macOS) at 1x. Sources are drawn at their real size; SVGs give HiDPI versions from one file.
- `Artwork` crops to the visible pixels plus the hotspot, then pads to the smallest of `STANDARD_SIZES` that fits. The whole set shares one extent (the largest cropped cursor) so cursors stay in proportion and share a size.
- Hotspots in the project file are in source canvas coordinates; the crop offset is applied when rendering.
- Images drawn for other scales (`<file>@<scale>x`, or the `scales` table) are used at their scale; other scales resample the next larger image, else the largest. The crop covers every scale's art. Finding them needs `ProjectStore::list`.
- Targets with fixed image sizes (Windows from 32 px, Xcursor from 24 px) render with `render_nominal`, scaling relative to their 1x size.

## Target references

Most of these formats are thinly documented, so note sources when changing them.

- **Windows**: `.cur` is an ICO directory of type 2 with the hotspot in place of planes and bit count; images are 32-bit BGRA DIBs with an AND mask. `.ani` is RIFF `ACON` with `anih`, `rate` and a `fram` list of `.cur` files. Scheme value order follows `HKCU\Control Panel\Cursors\Schemes`.
- **MaCursor**: MaCursor's `.cursor` is an XML plist. Its keys were taken from themes MaCursor itself saves (`~/Library/Application Support/MaCursor`), and cursor identifiers from [Mousecape's `MCDefs.m`](https://github.com/alexzielenski/Mousecape/blob/master/Mousecape/mousecloak/MCDefs.m). `ArrowS` and `IBeamS` are among the "S-variant" identifiers macOS 26 Tahoe added (per MaCursor's README); how they differ from `Arrow` and `IBeam` is undocumented, so they get the same cursor.
- **Xcursor**: Xcursor layout from [Xcursor(3)](https://www.x.org/releases/current/doc/man/man3/Xcursor.3.xhtml); pixels are premultiplied ARGB. Legacy X11 aliases come from the [Bibata theme's build config](https://github.com/ful1e5/Bibata_Cursor/blob/main/configs/normal/x.build.toml). Aliases are written as copies, not symlinks, so themes survive zipping.
- **Web**: browsers reject cursor images over 128 px, and often over 32 px near the viewport edge.

## Working here

- Run `cargo fmt --all`, `cargo clippy --workspace --all-targets` and `cargo test --workspace` before handing work back. CI treats warnings as errors and uses the latest stable toolchain, which can carry newer Clippy lints than a local install.
- Tests are table-driven where it fits. Encoders are tested at the byte level; `lib/mkcursor/tests/example.rs` builds `example/` for every target end to end.
- Prose and docs use New Zealand English; code identifiers use US English.
- Commits follow Conventional Commits.

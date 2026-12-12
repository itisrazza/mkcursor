# Architecture

mkcursor compiles a folder of drawings and a `mkcursor.toml` into cursor packs. It is planned to also read packs back, so one target's pack can be ported to another.

## Crates

| Path | Crate | Role |
| --- | --- | --- |
| `lib/mkcursor-core` | `mkcursor-core` | Pure logic with no I/O: the cursor model, project file schema, target roles, and byte-level encoders and decoders. |
| `lib/mkcursor` | `mkcursor` | The library frontends use: loading projects through a `ProjectStore`, rendering, deciding roles and exporting. |
| `app/cli` | `mkcursor-cli` | The command-line frontend, installed as `mkcursor`. |
| `app/web` | `mkcursor-web` | The app, in Rust with [Leptos](https://leptos.dev), compiled to WebAssembly. Unpublished; served as a website and inside the desktop app. |
| `app/desktop` | `mkcursor-desktop` | A [Tauri](https://tauri.app) window around `app/web`, adding folder access. Unpublished, and outside the workspace (see [development](development.md#apps)). |
| `example` | — | A small project: the end-to-end test fixture, and something to try builds on. |

Dependencies only point down the table: frontends call `mkcursor` (`Project::open`, `Build::new`, `Build::export`, `roles::plan`, `target::Target`) and never reach past it into file formats.

`mkcursor-core` stays free of I/O and heavy dependencies so it can go anywhere. Its encoders take decoded `Bitmap`s or already-encoded PNG bytes and return bytes, and its decoders do the reverse. Anything that touches files, images or SVG belongs in `mkcursor`.

All file access in `mkcursor` goes through `ProjectStore` (`DirectoryStore`, `MemoryStore`), so builds run the same on disk, in memory for tests, and in a browser. CI checks the library still builds for `wasm32-unknown-unknown`.

## From project to pack

1. **Load.** `Project::open` reads `mkcursor.toml` (`core::project::ProjectFile`) and turns each cursor definition into a `cursor::Cursor`, finding default images and `@<scale>x` variants through the store. The `[build]` table becomes `project::BuildSettings`, the targets and output folder frontends build by default.
2. **Validate.** `roles::validate` rejects target claims that name unknown targets or roles, and cursors that share an `assign` or a claim. Ambiguity is an error, never settled by file order.
3. **Render.** `Build::new` decodes every cursor's images into `render::Artwork`. Each is cropped to its visible pixels plus the hotspot, then the whole set is padded to one shared extent so cursors keep their relative sizes.
4. **Fill roles.** For each target, `roles::fill` picks the cursor for every role: an explicit `target.<key>` claim, then a direct `assign`, then fallbacks in the order the target lists them. `mkcursor map` prints the same decision through `roles::plan`.
5. **Encode.** `Build::export` hands the fills and artwork to the target's exporter in `lib/mkcursor/src/export/`, which renders the sizes the target needs and calls the target's `encode` module in `mkcursor-core`. Anything a target can't represent comes back as an `export::Warning`, not an error. `export::renditions` lists the image sizes a target writes for a cursor and the display scaling each serves; the exporters render through it, so the app's previews show exactly what they write. `Build::warnings` returns the same warnings without rendering, so the apps can show them as the project changes; each exporter's `warnings` function serves both.

Importing runs this backwards: a target's `decode` module reads the files into frames, and `import::write` turns them into an ordinary project (PNGs and a `mkcursor.toml`) through a `ProjectStore`. That project then builds for any other target. `import::import` recognises which target a folder holds, reads it with that target's `import::<target>` module, and writes the project.

- Images at the target's nominal size (24 px for Xcursor, 32 px for Windows) become 1x; other sizes become `<file>@<scale>x.png`, with a `scales` entry when their hotspot isn't the 1x one times the scale.
- Roles with identical images share one cursor. It takes the direct assignment most of its roles accept, and claims with `target.<key>` the roles that assignment wouldn't give it. An assignment already taken, or a role with no assignment, becomes a claim, never a second `assign`.
- Anything a project can't hold exactly, such as uneven frame durations, comes back as an `import::Warning`.

## Editing projects

A `Project` stays editable once open. `Project::edit_cursor`, `add_cursor`, `remove_cursor`, `rename_cursor` and `set_build` change the model in place, resolving only the cursor they touch; a change that doesn't resolve is refused and leaves the project as it was. Each `Cursor` keeps the `core::project::CursorDef` it was resolved from (`Cursor::definition`).

Nothing is written until `Project::commit`, which puts `mkcursor.toml` back through the store. `Project::to_toml` gives the same text without writing. Both go through `edit::Document`, which edits the file as text with `toml_edit`: only the keys that changed since the last commit are written, so the author's comments, key order and formatting stay. Art is never edited: the apps read the images people export from their own tools.

`render::Images` caches decoded images by path and content, so an app can reload artwork after an edit with `Artwork::load_with` and decode only the files that changed. `Build::from_artwork` builds from artwork loaded that way; it exports exactly what `Build::new` does from scratch.

## The apps

The web and desktop apps are one app. `app/web` runs mkcursor itself in WebAssembly: it keeps one `Project` open (`model::Live`) and applies each edit to it, re-rendering only the cursors an edit touched, so the problems, role maps and rendered previews always match what `mkcursor build` would do. Undo and the TOML tab work on the project file's text, which is reopened when edited directly. Saving commits the project to the folder. Builds run in the page too, exporting into a `MemoryStore` before the files are written or zipped.

Only moving bytes is left to the host, in `app/web/src/host.js`:

| | Browser | Desktop |
| --- | --- | --- |
| Opening a folder | The File System Access API where the browser has it (Chromium); elsewhere, a one-off upload, saved back as a zip | A native folder picker |
| Reading and writing files | Through the folder's handle | `app/desktop`'s `list_files`, `read_file` and `write_file` commands, which refuse paths outside the folder |
| Recent projects | Folder handles in IndexedDB | Paths in IndexedDB |
| Showing and opening files | — | `reveal` and `open_file`, through the system's file manager and default apps |

The apps re-read the folder when their window regains focus, so art saved in another tool shows up without a reload.

## Vocabulary

| Term | Meaning | In code |
| --- | --- | --- |
| Target | A format mkcursor writes (and will read), named after the format rather than the operating system: `windows`, `macursor`, `xcursor`, `web`. | `mkcursor::target::Target` |
| Assignment | A target-neutral cursor purpose, named after CSS `cursor` values (`default`, `pointer`, `ns-resize`, …). FreeDesktop's standard names are the same. | `mkcursor_core::Assignment` |
| Role | One cursor a target has a place for, such as Windows' `pin` or Xcursor's `pencil`. | Each target's `Role` enum, implementing `Slot` |
| Claim | A cursor taking a role explicitly with `target.<key>` in the project file. | `cursor::Cursor::claims` |
| Fill | The cursor chosen for a role, and why. | `roles::Fill`, `roles::Reason` |

`Slot::sources` lists the assignments that can fill a role: the direct match first, then fallbacks. Roles only a target has (Windows' `pin`) have none and can only be claimed. `TryFrom<Assignment>` for each `Role` is derived from that same table through `resolve`, so each mapping lives in one place.

## Rendering

- One source unit is one pixel at 1x, or one point on macOS. Sources are drawn at their real size; an SVG yields every HiDPI size from one file.
- `Artwork` crops to the visible pixels plus the hotspot, rounded out to whole units so art drawn on whole units stays on the pixel grid rather than blurring, then pads to the smallest of `STANDARD_SIZES` that fits. SVGs are measured on a grid of a whole number of pixels per unit, so edges on whole or half units are found exactly and no size is left with an empty row or column. The set shares one extent, the largest cropped cursor's, so cursors stay in proportion and share a size.
- Hotspots in the project file are in source canvas coordinates; the crop offset is applied when rendering.
- Images drawn for other scales (`<file>@<scale>x`, or the `scales` table) are used at their scale. Other scales resample the next larger image, else the largest. The crop covers every scale's art.
- Targets with fixed image sizes (Windows from 32 px, Xcursor from 24 px) render with `render_nominal`, scaling relative to their 1x size.

## Project files

- `version` is the project file format's version. It stays `0` until mkcursor 1.0, when the format is pinned to `1`. Files with any other version are rejected with the version this build reads.
- Unknown keys are errors (`deny_unknown_fields`), so typos never pass silently.
- Key order is kept (`toml`'s `preserve_order`), so output follows the order authors wrote.

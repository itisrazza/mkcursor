<h1 align="center">mkcursor</h1>
<div align="center">
  <img alt="CI" src="https://github.com/itisrazza/mkcursor/actions/workflows/ci.yml/badge.svg">
  <img alt="Licence: MIT OR Apache-2.0" src="https://img.shields.io/badge/licence-MIT%20OR%20Apache--2.0-blue">
</div>

mkcursor turns cursors drawn in any graphics tool into installable cursor packs.

Draw your cursors, export them as SVG or PNG, describe them in a `mkcursor.toml`, and build packs for:

| Target | For | Output |
| --- | --- | --- |
| `windows` | Windows | `.cur` / `.ani` files and an `install.inf` that registers a cursor scheme |
| `macursor` | macOS | A `.cursor` theme for [MaCursor](https://writronic.com/macursor/) |
| `xcursor` | Linux and BSDs | An Xcursor theme for X11 and Wayland desktops (GNOME, KDE, XFCE, …) |
| `web` | Websites | PNGs and a stylesheet with a `.cursor-<name>` class per cursor |

## Usage

Install the `mkcursor` command from a checkout:

```sh
cargo install --path app/cli
```

Then create a project and build it:

```sh
mkcursor --project path/to/project init --author "Your Name"
mkcursor --project path/to/project build
```

`--project` defaults to the current folder. `mkcursor map` shows which cursor each target will use for each role. `build` writes one folder per target into `<project>/output`, named after the target. The project's [`[build]` table](#build-settings) can change both; `--output` and `--target` override it for one run.

The [`example`](example) folder is a small project to try it on.

### Installing the output

- **Windows**: right-click `install.inf` and choose **Install**, then pick the scheme in **Mouse Properties → Pointers**.
- **macOS**: open the `.cursor` file in MaCursor.
- **Linux**: copy the theme folder to `~/.local/share/icons` (or `~/.icons`) and select it in your desktop's settings.
- **Web**: serve the folder's files, link `cursors.css`, and add the classes to elements.

### Importing a pack

`mkcursor import` turns a cursor pack someone already built into a new project, so it can be built for other targets:

```sh
mkcursor import ~/.local/share/icons/Some-Theme --into some-theme
mkcursor --project some-theme build
```

It reads:

- **An Xcursor theme folder**, one with `index.theme` and `cursors/`. Files in `cursors/` that aren't Xcursor cursors, or whose names mkcursor doesn't know, are skipped with a warning.
- **A Windows cursor scheme**: a folder with an `.inf` file (such as the `install.inf` mkcursor builds) and the `.cur` and `.ani` files it lists. Each cursor's role comes from the scheme the `.inf` registers, never from file names, so a folder of cursors without one can't be imported. If there are several `.inf` files, the one named `install.inf` is used.

- **A MaCursor theme**: a `.cursor` file, or a folder holding one. One point becomes one pixel at 1x, and each of the cursor's images is kept at its own scale (`default@2x.png`, `default@5x.png`, …), with animation frames split apart.

It writes the images as PNGs, with a `mkcursor.toml` that gives each cursor the same roles. The project is named after the pack. `--into` must not already hold a project.

## Apps

The same compiler comes as an app, for the web and the desktop, for when a window is easier than a terminal. It opens a project folder and shows each cursor's art with its hotspot and crop, what every target will render, which cursor fills each role and why, and every problem as you change things. Changes are saved into `mkcursor.toml`, keeping your comments, so the command line and CI build exactly what you see.

It never edits art: keep drawing in your own tools, and the app picks up saved changes when its window comes back into focus.

- **Web**: build it with `just web` and serve `app/web/dist`, or run `just web-serve`. Everything runs in your browser and files stay on your device. Chromium-based browsers open folders in place; others work on uploads and save zips.
- **Desktop**: `just desktop` runs it, `just desktop-bundle` makes an installer for your system. It's the web app in a native window, reading and writing folders directly.

Both can also import packs, and build packs as downloads. See [docs/development.md](docs/development.md#apps) for what building them needs.

## Drawing cursors

Draw each cursor at its real size: one unit of the source canvas becomes one pixel at 100% scale (one point on macOS). SVGs are re-rendered for each size, so they stay sharp on high-DPI displays; PNGs are upscaled.

Leave as much empty canvas as you like. mkcursor crops each cursor to its visible pixels (shadows included), rounded out to whole pixels so nothing is resampled at a fraction, then pads the set up to the smallest standard size that fits its largest cursor (16, 24, 32, 48, 64, 96, 128 or 256).

## Project file

```toml
version = 0               # the project file format; 1 from mkcursor 1.0
name = "My Cursors"
author = "Your Name"
license = "MIT License"   # optional

# Uses default.svg (or default.png), and is the `default` cursor.
[cursors.default]
hotspot = [23, 23]

# Picks its image with `file`.
[cursors.pointer]
file = "hand.svg"
hotspot = [20, 18]

# A name that isn't a cursor role needs `assign`.
[cursors.busy]
assign = "progress"
hotspot = [23, 23]
frames = ["busy-1.svg", "busy-2.svg", "busy-3.svg"]
frame-duration = 80       # milliseconds

# Optional: what `mkcursor build` builds, and where.
[build]
targets = ["windows", "xcursor"]
output = "dist"
```

Each cursor accepts:

| Key | Meaning |
| --- | --- |
| `hotspot` | `[x, y]` of the click point, in source canvas coordinates. Defaults to `[0, 0]`. |
| `assign` | The cursor role, using [CSS cursor names](https://developer.mozilla.org/en-US/docs/Web/CSS/cursor) such as `default`, `pointer`, `text`, `wait`, `progress` or `ns-resize`. Defaults to the cursor's name. |
| `file` | The image for a static cursor. Defaults to `<name>.svg`, then `<name>.png`. |
| `frames` | Images for an animated cursor, in order. |
| `frame-duration` | How long each frame shows, in milliseconds. Defaults to 100. |
| `target.<target>` | Roles on one target this cursor claims, as a name or a list. Targets with their own roles are `windows`, `macursor` and `xcursor`. |
| `scales."<scale>"` | An image drawn for another scale: `file` or `frames`, and `hotspot` in that image's pixels. See below. |

### Build settings

The `[build]` table keeps build settings with the project, so the command line, the apps and CI build the same thing:

| Key | Meaning |
| --- | --- |
| `targets` | Keys of the targets to build: `windows`, `macursor`, `xcursor` and `web`. Defaults to every target. |
| `output` | The folder to write the packs into, relative to the project. Defaults to `output`. |

`mkcursor build --target` and `--output` override them for one run.

### Images drawn for other scales

Pixel art often needs redrawing rather than resizing. Save a version for another scale next to the original, named `<file>@<scale>x`: `default@2x.png` or `default@1.5x.png` beside `default.png`, or `busy-1@2x.png` beside each frame of an animation. mkcursor uses it at that scale, scales down the next larger image for scales in between, and scales up the largest beyond them.

Its hotspot is the cursor's `hotspot` times the scale. Where that's off, or the image is named differently, give the scale its own entry, quoting the scale:

```toml
[cursors.default]
hotspot = [0, 0]

[cursors.default.scales."1.5"]
hotspot = [0, 1]              # in the 1.5x image's pixels

[cursors.default.scales."2"]
file = "large/default.png"
```

### Target-specific roles

Some targets have cursors the web doesn't, like Windows' location pin or X11's pencil, and sometimes one target needs its own art for a role. Claim those roles with `target`:

```toml
[cursors.location]
target.windows = "pin"

[cursors.mac-arrow]
target.macursor = ["arrow", "arrow-s"]
```

A cursor with no `assign` that only claims target roles is only built for those targets.

### Which cursor fills a role

For each target role, mkcursor picks, in order:

1. the cursor claiming it with `target`;
2. the cursor whose `assign` matches it;
3. a cursor whose `assign` is a close match, such as `wait` for `progress`, or `ns-resize` for `n-resize`.

Two cursors claiming the same target role, or sharing an `assign`, is an error rather than a guess. A cursor that loses all its roles to `target` claims, or that a target can't use, is reported as a warning.

`mkcursor map` shows the result for every target:

```console
$ mkcursor map --target windows
Windows
  arrow         default   assign
  app-starting  wait      fallback from `wait`
  wait          wait      assign
  hand          pointer   assign
  pin           location  explicit
```

Pass `--all` to list the roles nothing fills too, which is also how to find each target's role names.

## Licence

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option.

The apps bundle [Nunito Sans](https://github.com/Fonthausen/NunitoSans) and [Ioskeley Mono](https://github.com/ahatem/IoskeleyMono), both under the SIL Open Font License 1.1; their licences are in [app/web/assets/fonts](app/web/assets/fonts).

# mkcursor

A cursor pack compiler: cursors drawn in any graphics tool and exported as SVG or PNG become installable packs for Windows, macOS (MaCursor), Linux and BSD desktops (Xcursor) and the web. Packs will also be importable, so one target's pack can be ported to another.

Read before working here:

- [README.md](README.md): what users see, including the project file format.
- [docs/architecture.md](docs/architecture.md): the crates, how a project becomes a pack, and the vocabulary (target, assignment, role, claim).
- [docs/targets.md](docs/targets.md): each format's layout and sources, and the steps for adding a target.
- [docs/development.md](docs/development.md): recipes, CI, tests and releasing.

## Rules

- Keep `mkcursor-core` free of I/O and heavy dependencies. Files, images and SVG belong in `mkcursor`, and all file access there goes through `ProjectStore`.
- Frontends only use `mkcursor`, never file formats directly.
- Keep every target symmetrical: roles and model in `<target>.rs`, and an `encode` and a `decode` module that round-trip.
- Targets are formats, not operating systems; name new ones after the format.
- Ambiguity in a project is an error, never settled by file order.
- When changing a format, cite your sources in [docs/targets.md](docs/targets.md).
- Changing the project file format or user-facing behaviour means updating the README, `example/` and mkcursor-contrib's manifests.
- Run `just check` before handing work back; see [docs/development.md](docs/development.md) for the other checks CI runs.
- Prose and docs use New Zealand English; code identifiers use US English.
- Commits follow Conventional Commits. Mark breaking changes with `!` and a `BREAKING CHANGE:` footer, since the crates are published.

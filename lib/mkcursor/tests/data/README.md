# Test data

Files built by hand for formats mkcursor reads but never writes this way.

- `png-and-bitmap.cur`: a `.cur` with two images. The first is a 4×4 PNG (hotspot 1, 2): its left half is red and its right half blue, with a half-transparent green pixel at (0, 3) and a transparent one at (3, 3). The second is a 2×2 32-bit bitmap (hotspot 0, 1) with an AND mask: white and black on top, then half-transparent grey (alpha 64) and a transparent pixel. It was written with Python's `struct` and `zlib`, following the layout in [docs/targets.md](../../../../docs/targets.md#windows).

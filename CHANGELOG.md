# Changelog

## v0.1.0 — 2026-12-26

First public release.

- Parametric electronics enclosure generator: base box + lid with locating
  lip, screw posts/holes, optional vent slots and cable opening.
- Each part is exported as a single closed manifold STL shell
  (0 boundary edges, 0 non-manifold edges), verified across a
  230-combination parameter sweep; 26 invalid combinations are rejected
  with exit code 2 and no files written.
- JSON parameter input, JSON/text acceptance report, exit codes 0/1/2.
- `SKILL.md` agent interface and a single-file offline demo page.
- Sliced successfully with PrusaSlicer 2.8.1 (all parts `manifold=yes`,
  `number_of_parts=1`); see `docs/slicing.md`.
- Not yet physically printed or device-verified; not claimed print-ready.

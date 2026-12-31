# Dependency checks

Use the Node version in `.nvmrc` with NVM. Keep npm and Cargo lockfiles checked in.
Resolve updates with the package managers, check the new versions against advisories,
then exercise the renderer and schematic export before accepting the update.

- Run `npm audit` after installing from the lockfile.
- Run `uvx pip-audit -r requirements.txt` for the development tools.
- Check `Cargo.lock` against RustSec or the OSV batch API, including transitive crates.

## Dioxus 0.7.10

The Dioxus server crate includes its incremental static page cache even for a
headless server. This application only registers server functions and serves
local files. It does not create an incremental renderer or use that cache.

- [RUSTSEC-2026-0253](https://rustsec.org/advisories/RUSTSEC-2026-0253.html)
  affects the cache's transitive `lru` 0.16.4 dependency.
- [RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543.html)
  marks its transitive `chrono` dependency unmaintained.

Recheck both advisories when updating Dioxus or changing the server configuration.

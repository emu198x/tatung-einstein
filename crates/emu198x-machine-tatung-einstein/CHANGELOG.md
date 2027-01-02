# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.49.7](https://github.com/emu198x/tatung-einstein/compare/emu198x-machine-tatung-einstein-v0.49.6...emu198x-machine-tatung-einstein-v0.49.7) - 2027-01-02

### Added

- give the Einstein its printer and RS-232 ports

## [0.49.6](https://github.com/emu198x/tatung-einstein/compare/emu198x-machine-tatung-einstein-v0.49.5...emu198x-machine-tatung-einstein-v0.49.6) - 2027-01-02

### Added

- give the Einstein all four of its disk drives

### Fixed

- read the right track when the Einstein comes back to a drive

## [0.49.5](https://github.com/emu198x/tatung-einstein/compare/emu198x-machine-tatung-einstein-v0.49.4...emu198x-machine-tatung-einstein-v0.49.5) - 2027-01-02

### Added

- export an Einstein disk with what was written to it

## [0.49.4](https://github.com/emu198x/tatung-einstein/compare/emu198x-machine-tatung-einstein-v0.49.3...emu198x-machine-tatung-einstein-v0.49.4) - 2026-12-31

### Added

- play Einstein disks whose sectors do not fit a grid

## [0.49.3](https://github.com/emu198x/tatung-einstein/compare/emu198x-machine-tatung-einstein-v0.49.2...emu198x-machine-tatung-einstein-v0.49.3) - 2026-12-31

### Added

- run the timer chip that times games' music

## [0.49.2](https://github.com/emu198x/tatung-einstein/compare/emu198x-machine-tatung-einstein-v0.49.1...emu198x-machine-tatung-einstein-v0.49.2) - 2026-12-30

### Performance

- run the Tatung Einstein with 57% less processor time

## [0.49.1](https://github.com/emu198x/tatung-einstein/compare/emu198x-machine-tatung-einstein-v0.49.0...emu198x-machine-tatung-einstein-v0.49.1) - 2026-12-30

### Fixed

- load an Einstein saved state without overflowing the stack
- load disks on the Tatung Einstein

### Performance

- run the Einstein with 34% less processor time

## [0.49.0](https://github.com/emu198x/tatung-einstein/compare/emu198x-machine-tatung-einstein-v0.48.9...emu198x-machine-tatung-einstein-v0.49.0) - 2026-12-22

### Added

- [**breaking**] recognise ROMs by checksum and move to shell 0.45

## [0.48.9](https://github.com/emu198x/tatung-einstein/compare/emu198x-machine-tatung-einstein-v0.48.8...emu198x-machine-tatung-einstein-v0.48.9) - 2026-12-04

### Fixed

- *(einstein)* reset the PSG and FDC through SFTRST

### Changed

- First release under the `emu198x-machine-tatung-einstein` name. Until now the crate was
  `machine-tatung-einstein`, versioned with the Emu198x suite and unpublished.

### Fixed

- Remove the fictional NTSC machine configuration; the Einstein TC-01 is a
  PAL-only TMS9129A system.
- End `run_frame` at the TMS9918A raster wrap instead of its earlier VBlank
  interrupt, eliminating the short power-on frame.

## [0.2.0](https://github.com/emu198x/emu198x/releases/tag/machine-tatung-einstein-v0.2.0) - 2026-06-04

### Added

- Z80 group on the shared debug tools (9 machines + Sord M5)
- *(einstein)* operational parity — runtime crate, MCP server, shell-backed script
- *(tatung-einstein)* port machine + binary + gated VDP-init smoke

### Fixed

- *(z80)* reliable single-instruction stepping via a retirement counter

### Other

- *(release)* independent per-machine versioning, baseline 0.2.0
- *(z80)* collapse per-machine stepping into a shared Z80Stepper trait

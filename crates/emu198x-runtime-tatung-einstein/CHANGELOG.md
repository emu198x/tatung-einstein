# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.49.7](https://github.com/emu198x/tatung-einstein/compare/emu198x-runtime-tatung-einstein-v0.49.6...emu198x-runtime-tatung-einstein-v0.49.7) - 2027-01-02

### Added

- send what the Einstein prints and transmits to the host
- give the Einstein its printer and RS-232 ports

## [0.49.6](https://github.com/emu198x/tatung-einstein/compare/emu198x-runtime-tatung-einstein-v0.49.5...emu198x-runtime-tatung-einstein-v0.49.6) - 2027-01-02

### Added

- give the Einstein all four of its disk drives

## [0.49.5](https://github.com/emu198x/tatung-einstein/compare/emu198x-runtime-tatung-einstein-v0.49.4...emu198x-runtime-tatung-einstein-v0.49.5) - 2027-01-02

### Added

- save an Einstein disk to a new file
- export an Einstein disk with what was written to it

## [0.49.4](https://github.com/emu198x/tatung-einstein/compare/emu198x-runtime-tatung-einstein-v0.49.3...emu198x-runtime-tatung-einstein-v0.49.4) - 2026-12-31

### Added

- play Einstein disks whose sectors do not fit a grid

## [0.49.3](https://github.com/emu198x/tatung-einstein/compare/emu198x-runtime-tatung-einstein-v0.49.2...emu198x-runtime-tatung-einstein-v0.49.3) - 2026-12-31

### Added

- run the timer chip that times games' music

## [0.49.2](https://github.com/emu198x/tatung-einstein/compare/emu198x-runtime-tatung-einstein-v0.49.1...emu198x-runtime-tatung-einstein-v0.49.2) - 2026-12-30

### Performance

- run the Tatung Einstein with 57% less processor time

## [0.49.1](https://github.com/emu198x/tatung-einstein/compare/emu198x-runtime-tatung-einstein-v0.49.0...emu198x-runtime-tatung-einstein-v0.49.1) - 2026-12-30

### Fixed

- load disks on the Tatung Einstein

### Performance

- run the Einstein with 34% less processor time

## [0.49.0](https://github.com/emu198x/tatung-einstein/compare/emu198x-runtime-tatung-einstein-v0.48.9...emu198x-runtime-tatung-einstein-v0.49.0) - 2026-12-22

### Added

- [**breaking**] recognise ROMs by checksum and move to shell 0.45

## [0.48.9] - 2026-12-04

### Fixed

- Use the Einstein board that resets the sound chip and floppy controller when the MOS accesses the software-reset ports.

## [0.48.8] - 2026-12-01

### Changed

- First release under the `emu198x-runtime-tatung-einstein` name. Until now the crate was
  `runtime-tatung-einstein`, versioned with the Emu198x suite and unpublished.
- Remove the fictional public `EinsteinRegion` selector and advance live-machine
  snapshots to version 5 for the resulting serialised-layout change.
- Advance live-machine snapshots to version 3 and rehydrate the Z80 walker sequence before resumed execution; version 2 cannot preserve accepted interrupt response identity

## [0.2.0](https://github.com/emu198x/emu198x/releases/tag/runtime-tatung-einstein-v0.2.0) - 2026-06-04

### Added

- Z80 group on the shared debug tools (9 machines + Sord M5)
- *(einstein)* operational parity — runtime crate, MCP server, shell-backed script

### Other

- *(release)* independent per-machine versioning, baseline 0.2.0
- rustfmt the workspace clean
- workspace clippy autofix sweep

# x3d documentation

This directory holds the project decisions and implementation roadmap for
`x3d`, a Linux-first command-line controller for AMD dual-CCD X3D processors.

The initial supported operation is changing the AMD 3D V-Cache scheduler
preference between `cache` and `frequency`. It is intentionally not a CPU
overclocking tool. The project provides a CLI only.

## CLI

```sh
make release
./target/release/x3dctl status
./target/release/x3dctl info
./target/release/x3dctl info --json > x3d-report.json
./target/release/x3dctl doctor
sudo ./target/release/x3dctl set cache
sudo ./target/release/x3dctl set frequency
./target/release/x3dctl watch
./target/release/x3dctl explain
./target/release/x3dctl completions zsh > _x3dctl
./target/release/x3dctl config print cache
```

`status` reads the mode reported by the kernel. `info` produces a read-only
snapshot of X3D support and mode, kernel and CPU identity, CPU/die/core
topology, L3-cache domains, and available AMD P-State policy data. `set` writes
directly to the kernel sysfs attribute and verifies the reported value
afterwards.

For scripts and AI agents, append `--json` to any operational command. Each
response has a `schema_version`; `watch --json` emits one JSON object per line.
`config print` only prints the module and kernel-command-line settings for a
boot-time default—it never writes a configuration file.

| Document | Purpose |
| --- | --- |
| [Roadmap](roadmap.md) | Scope, phases, acceptance criteria, and technical decisions. |
| [JSON contract](json-schema.md) | Stable machine-readable output and error semantics. |

## Arch package

`PKGBUILD` builds the `v0.1.0` GitHub release tarball with locked dependencies,
runs the test suite, and packages `x3dctl` in `/usr/bin`. Before publishing it,
replace the placeholder source checksum with the SHA-256 of the tagged release.

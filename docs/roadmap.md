# x3d roadmap

## Product statement

`x3d` is a Linux-first command-line tool for AMD dual-CCD X3D processors. It
makes AMD's kernel-supported CCD scheduler preference easy to inspect and
change:

- **Cache mode** prioritizes the CCD with the larger L3 cache.
- **Frequency mode** prioritizes the CCD with the higher clock potential.

This is a *scheduler preference*, not CPU affinity, core parking, or a
guarantee of better performance. The CLI must say that plainly and never claim
that a selected mode optimizes every workload.

## Scope and non-goals

### Initial scope

- AMD Ryzen dual-CCD X3D desktops supported by the upstream
  `amd_3d_vcache` kernel driver.
- CachyOS/Arch Linux first.
- Manual `cache`/`frequency` switching and safe status reporting through one
  CLI.

### Explicit non-goals for v1

- A kernel driver or direct SMU/MSR programming.
- PBO, Curve Optimizer, voltage, memory, fan, or GPU tuning.
- Process pinning masquerading as scheduler mode selection.
- A GUI, daemon, D-Bus API, polkit integration, telemetry, or profiles.
- Unattended automatic tuning or benchmark-driven configuration changes.

Those capabilities are intentionally outside this project's scope.

## Design principles

1. **Use the kernel ABI, not private firmware interfaces.** The source of
   truth is the `amd_x3d_vcache` sysfs attribute supplied by the installed
   kernel.
2. **Simple privilege model.** Status works as an ordinary user; changing the
   mode requires running the CLI with the permissions required by sysfs.
3. **No shell execution.** The implementation opens the discovered sysfs
   attribute directly; it never constructs a `sudo`, `tee`, or shell command.
4. **Truthful state.** After every write, read the kernel value back and print
   the verified result. Report unsupported or misconfigured systems rather
   than guessing.
5. **Hardware safety.** Changes beyond the supported scheduler ABI are out of
   scope.

## Target design

```text
 x3dctl
        │
        │ validated direct sysfs I/O
        ▼
amd_x3d_vcache / amd_x3d_mode
        │
        ▼
AMD firmware + CPPC / Linux scheduler rankings
```

The initial Rust workspace has two members:

```text
crates/x3d-core      Hardware discovery, typed domain model, sysfs adapter
crates/x3dctl        Command-line interface
```

The core library must be independent of CLI parsing and root privileges. This
makes its system-facing behaviour testable with a temporary fake sysfs tree.

## Phased delivery plan

### Phase 1 — working CLI

**Goal:** provide the complete useful product: inspect and change the mode.

- Create the two-crate Rust workspace above.
- Define typed models: `X3dMode { Cache, Frequency }`, `Capability`,
  `Topology`, `Status`, and structured errors.
- Implement driver discovery by enumerating the platform-driver directory and
  locating an `amd_x3d_mode` attribute. Do not hard-code an ACPI device name
  such as `AMDI0101:00`.
- Read CPU identity and topology from sysfs. Treat CCD mapping as observed
  data, not a fixed list of logical CPU numbers.
- Implement `x3dctl status`, `x3dctl set cache`, and
  `x3dctl set frequency`.
- Add `x3dctl info` for a read-only X3D, CPU topology, L3-cache, and AMD
  P-State snapshot; add `doctor`, `watch`, `explain`, shell completions, and a
  configuration-snippet printer. These commands are read-only.
- Support stable JSON output and JSON Lines for `watch` so scripts and AI
  agents can consume results without parsing human text.
- Explain that `set` must be run with sufficient permissions (normally via
  `sudo`) and return a clear error when the sysfs write is denied.
- Add fixtures for: supported hardware, missing driver, missing attribute,
  invalid attribute content, read-only attribute, and failed readback.

**Exit criteria**

- `x3dctl status` reports supported/unsupported state without elevated
  privileges.
- It accepts only the two exact mode values and verifies every successful
  write by reading it back.
- `doctor` clearly distinguishes unsupported hardware from insufficient write
  permissions.
- JSON output contains a versioned schema and structured error code.
- Unit tests cover all discovery and error paths without using host `/sys`.

### Phase 2 — packaging and release

**Goal:** ship a maintainable, trustworthy public package.

- Provide an Arch PKGBUILD first; expand to other distributions only when
  there is demand.
- Add CI for formatting, Clippy, and tests.
- Publish supported hardware/kernel information, known limitations, and
  uninstallation instructions.
- Ship a signed/tagged `0.1.0` release only after manual hardware validation
  on the target 9950X3D system.

**Exit criteria**

- Fresh install, upgrade, CLI use, and uninstall are documented and tested.
- No release depends on an undocumented BIOS path or fixed CPU numbering.

## Safety checklist

- The CLI accepts an enum, never a filesystem path or arbitrary command.
- Write only the discovered X3D sysfs attribute.
- Verify the mode after every write and retain the kernel's reported value as
  the source of truth.
- Keep the permission model visible: users invoke `sudo x3dctl set …` when a
  write requires it.

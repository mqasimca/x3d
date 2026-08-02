# x3d roadmap

## Product statement

`x3d` is a Linux-first desktop application and system service for AMD
dual-CCD X3D processors. It makes AMD's kernel-supported CCD scheduler
preference visible, safe, and convenient to change:

- **Cache mode** prioritizes the CCD with the larger L3 cache.
- **Frequency mode** prioritizes the CCD with the higher clock potential.

This is a *scheduler preference*, not CPU affinity, core parking, or a
guarantee of better performance. The application must communicate that
plainly and never claim that a selected mode optimizes every workload.

## Scope and non-goals

### Initial scope

- AMD Ryzen dual-CCD X3D desktops supported by the upstream
  `amd_3d_vcache` kernel driver.
- CachyOS/Arch Linux first, with distribution-neutral systemd and D-Bus
  interfaces where practical.
- Manual `cache`/`frequency` switching, safe status reporting, and a native
  desktop GUI.
- Opt-in game profiles after the manual workflow is dependable.

### Explicit non-goals for v1

- A kernel driver or direct SMU/MSR programming.
- PBO, Curve Optimizer, voltage, memory, fan, or GPU tuning.
- Process pinning masquerading as scheduler mode selection.
- A Windows Ryzen Master clone.
- Unattended automatic tuning or benchmark-driven configuration changes.

Those capabilities have different hardware interfaces, safety requirements,
and validation burdens. They can be considered only as separately designed
modules once the X3D controller is stable.

## Design principles

1. **Use the kernel ABI, not private firmware interfaces.** The source of
   truth is the `amd_x3d_vcache` sysfs attribute supplied by the installed
   kernel.
2. **Least privilege.** The GUI never runs as root. A small system daemon has
   one privileged responsibility: validate and write the selected mode.
3. **No shell execution.** The implementation opens the discovered sysfs
   attribute directly; it never constructs a `sudo`, `tee`, or shell command.
4. **Truthful state.** After every write, read the kernel value back and show
   the verified result. Report unsupported or misconfigured systems rather
   than guessing.
5. **Reversible behaviour.** Automations are opt-in, logged, and restore the
   user's selected baseline when they finish.
6. **Hardware safety.** Changes beyond the supported scheduler ABI require an
   explicit design, review, test matrix, and risk acknowledgement.

## Target architecture

```text
GUI / CLI (unprivileged)
        │
        │ D-Bus: status, capability, set-mode, events
        ▼
x3d daemon (root; constrained systemd service)
        │
        │ validated direct sysfs I/O
        ▼
amd_x3d_vcache / amd_x3d_mode
        │
        ▼
AMD firmware + CPPC / Linux scheduler rankings
```

Rust workspace members:

```text
crates/x3d-core      Hardware discovery, typed domain model, sysfs adapter
crates/x3d-daemon    Root D-Bus service, authorization, journal logging
crates/x3dctl        Unprivileged command-line D-Bus client
crates/x3d-gui       GTK4/libadwaita desktop client
```

The core library must be independent of GTK, D-Bus, and root privileges. This
makes its system-facing behaviour testable with a temporary fake sysfs tree.

## Phased delivery plan

### Phase 0 — foundation and contract

**Goal:** agree on a small, testable contract before building a UI.

- Create the Rust workspace and the four crate boundaries above; only
  `x3d-core` needs implementation initially.
- Define typed models: `X3dMode { Cache, Frequency }`, `Capability`,
  `Topology`, `Status`, and structured errors.
- Implement driver discovery by enumerating the platform-driver directory and
  locating an `amd_x3d_mode` attribute. Do not hard-code an ACPI device name
  such as `AMDI0101:00`.
- Read CPU identity and topology from sysfs. Treat CCD mapping as observed
  data, not a fixed list of logical CPU numbers.
- Document supported-kernel and UEFI prerequisites: driver present, matching
  dual-CCD X3D hardware, and firmware configured to allow OS control.
- Add fixtures for: supported hardware, missing driver, missing attribute,
  invalid attribute content, read-only attribute, and failed readback.

**Exit criteria**

- `x3d-core` can report supported/unsupported state without elevated
  privileges.
- It accepts only the two exact mode values and verifies every successful
  write by reading it back.
- Unit tests cover all discovery and error paths without using host `/sys`.

### Phase 1 — safe CLI and privileged service

**Goal:** provide a reliable command-line product and the security boundary
the GUI will use.

- Build `x3d-daemon` as a systemd system service with a narrow D-Bus API:
  `GetStatus()`, `GetCapabilities()`, `SetMode(mode)`, and a `ModeChanged`
  signal.
- Authenticate `SetMode` with a project-specific polkit action. Use the
  desktop's existing polkit authentication agent; do not implement password
  prompts in x3d.
- Authenticate and validate each request in the daemon; never trust a client
  supplied path, process ID, or mode string.
- Add `x3dctl status`, `x3dctl set cache`, and `x3dctl set frequency` as
  unprivileged D-Bus clients.
- Journal successful changes, failed authorizations, old/new values, and
  daemon startup capability detection. Never log credentials.
- Install a systemd unit, D-Bus policy, and polkit action as package assets.

**Exit criteria**

- A non-root user can inspect status and request a switch through the normal
  desktop authorization flow.
- The daemon remains the only installed component with write access to the
  X3D attribute.
- Restart, missing driver, and a failed kernel write produce actionable
  errors and do not leave a falsely reported mode.

### Phase 2 — native desktop MVP

**Goal:** make the safe manual workflow discoverable and pleasant.

- Implement `x3d-gui` with Rust, GTK4, and libadwaita.
- Show: current verified mode, support state, CPU/CCD summary, and the last
  successful mode change.
- Provide a deliberate Cache/Frequency selector with a short explanation of
  what each mode changes and what it does not change.
- Use the D-Bus service exclusively—no direct sysfs access and no embedded
  privilege escalation in the GUI.
- Add an application menu item for diagnostic information that users can copy
  when reporting issues; redact user-specific paths and process data.
- Design an accessible keyboard flow and clear error states before adding
  visual telemetry.

**Exit criteria**

- The GUI can perform the same verified operation as `x3dctl`.
- It handles an unavailable daemon, cancellation of a polkit prompt, and an
  unsupported machine without crashing or misleading the user.
- Manual smoke testing succeeds under Wayland and X11 on CachyOS.

### Phase 3 — telemetry and evidence

**Goal:** help users evaluate a choice without making unprovable promises.

- Add read-only telemetry adapters for system-exposed CPU frequency,
  utilization, and temperature/power sensors where available.
- Display sampling interval, source, units, and gaps in data; distinguish CPU
  usage from L3 cache-hit rate.
- Add an optional per-CCD utilization view based on the discovered topology.
- Export a lightweight diagnostics bundle containing application version,
  kernel version, detected driver/capabilities, and sanitized recent events.
- Publish a benchmark guide that emphasizes repeated trials, frame times and
  one-percent lows for games, and comparable inputs for productivity work.

**Exit criteria**

- Telemetry failure never prevents mode switching.
- The UI never labels utilization as cache efficiency or a benchmark result.
- Testers can reproduce and share a support report without exposing secrets.

### Phase 4 — profiles and game integration

**Goal:** automate a user's established preference while preserving control.

- Add named profiles with a mode, optional restore policy, and user-visible
  reason for activation.
- Begin with explicit launchers and Steam launch-option documentation. Avoid
  broad process-name detection as the first automation mechanism.
- Track overlapping launches: do not restore frequency while another active
  cache-mode profile still needs cache mode.
- On exit or daemon restart, recompute desired mode from active profiles and
  the user's configured baseline; do not assume the previous mode is still
  correct.
- Require explicit opt-in before a profile changes system state. Provide a
  kill switch and journal each automated change.

**Exit criteria**

- A configured Steam game can request cache mode and reliably restore the
  selected baseline afterwards.
- Concurrent-profile, crash, suspend/resume, and daemon-restart cases are
  integration-tested.
- The UI explains that profiles choose a scheduler preference rather than pin
  a game to a CCD.

### Phase 5 — packaging, compatibility, and release

**Goal:** ship a maintainable, trustworthy public package.

- Provide an Arch PKGBUILD and package assets first; expand to other
  distributions after the systemd/polkit integration has been tested there.
- Version the D-Bus interface and document compatibility rules.
- Add CI for formatting, Clippy, tests, dependency auditing, and package
  installation smoke tests in a clean container/VM where possible.
- Publish supported hardware/kernel/desktop-environment matrix, known
  limitations, uninstallation instructions, and a security policy.
- Ship a signed/tagged `0.1.0` release only after manual hardware validation
  on the target 9950X3D system.

**Exit criteria**

- Fresh install, upgrade, service start, GUI authorization, CLI use, and
  uninstall are documented and tested.
- No release depends on an undocumented BIOS path or fixed CPU numbering.

### Phase 6 — research-only advanced control

**Goal:** decide responsibly whether Ryzen-Master-like tuning belongs in x3d.

This phase does not begin implementation automatically. First produce an
interface inventory for each requested feature—kernel ABI, firmware contract,
supported board/CPU matrix, permission model, rollback behaviour, and failure
mode. Advanced controls are rejected unless they have a documented and
maintainable Linux interface.

If an advanced feature is accepted, isolate it in a separately permissioned
module with conservative defaults, hardware-specific validation, explicit
risk acknowledgement, and a recovery guide. Memory, voltage, PBO, and Curve
Optimizer controls must never share the v1 mode-switching authorization by
default.

## Security checklist

- The daemon accepts an enum, never a filesystem path or arbitrary command.
- The D-Bus caller identity is checked before each state-changing request.
- A polkit action describes the user-visible authorization request.
- systemd sandboxing is applied after confirming it does not block the one
  required sysfs write; start with `NoNewPrivileges`, private temporary files,
  restricted address families, and a minimal filesystem view.
- Rate-limit repeated switch requests and serialize writes with a lock.
- Verify mode after writing, emit an event only after verification, and retain
  the kernel's reported value as the source of truth.
- Treat suspend/resume, driver reload, and daemon restart as potential state
  changes and re-read status.

## Decisions to make before Phase 1

1. D-Bus implementation: `zbus` is the preferred Rust-native choice unless
   GTK integration demonstrates a concrete reason to use GIO D-Bus.
2. GUI style: GTK4/libadwaita is the Linux-first default; retain a clean D-Bus
   boundary so a cross-platform client can be added later.
3. Baseline policy: whether boot default remains firmware/kernel default or a
   user-selected persistent profile. Start with firmware/kernel default.
4. Supported CPU policy: begin with detected upstream-driver capability rather
   than a manually maintained CPU whitelist.
5. Licensing and project governance: choose before accepting external
   contributions or shipping packages.

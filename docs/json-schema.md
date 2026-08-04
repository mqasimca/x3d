# x3dctl JSON contract

Pass `--json` (or `--format json`) to receive machine-readable output. The
default output remains concise text for people.

Every JSON response contains `schema_version`. Version `1` is the initial
contract: future compatible releases may add fields but will not rename or
change the meaning of existing fields. A breaking change requires a new schema
version.

## Successful commands

- `status` returns `supported`, `mode`, and `attribute_path`.
- `info` returns `system`, `cpu`, `x3d`, `topology`, `l3_caches`, and available
  `amd_pstate` state and policies.
- `doctor` returns readiness, driver type, mode, and write access.
- `set` returns `requested_mode`, verified `mode`, and `attribute_path`.
- `explain` and `config print` return their complete read-only content.

`watch --json` emits JSON Lines: one `initial` event followed by a
`mode_changed` event whenever the kernel-reported mode changes.

## Errors

Operational errors return a JSON object with `ok: false` and an `error` object
containing a stable `code` and a human-readable `message`. Current codes are:

- `driver_missing`
- `attribute_missing`
- `ambiguous_attribute`
- `invalid_mode`
- `read_failed`
- `write_failed`
- `verification_failed`

Command-line parsing errors are produced by Clap and use its normal non-zero
exit status and text diagnostics.

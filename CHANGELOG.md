# Changelog

Changes to this project are recorded here.

## [Unreleased]

## [0.2.1] - 2026-12-26
### Fixed
- `port mirror`, `lag create` and the `radio` write commands refuse wrong
  options before the login step, like all other commands. Before, they read
  the saved login first and could report a login error instead.


## [0.2.0] - 2026-12-25
### Changed
- `port set` takes the port profile as `--port-profile`. Replace `--profile` in
  scripts: it now selects only the saved credential profile. The old form is
  not refused when another port option is present, and then it assigns no port
  profile.
- A full-object update (PUT) that changes nothing sends no write. It reports the new outcome
  `unchanged` with `request_attempted: false` and exits 0.
- `port set` takes several ports of one switch, for example `port set Switch
  1,2,5 --enabled false`. Every port must pass every guard before the one write
  that changes them all. The plan and the observed state then have one entry for
  each port, and the target has `ports` and `api_port_numbers`. The result for one
  port does not change.
- The pause between readbacks grows from 0.4 to 5 seconds, so a long wait, for
  example for `device reboot`, sends far fewer requests to the portal. A power
  cycle is still read every 0.4 seconds.

### Fixed
- A write that the portal rejects reports the error after one readback. A write
  that is refused before the request, for example by a port guard, reports the
  error at once with `request_attempted: false`. Both waited for the timeout:
  15 seconds, or 5 minutes for `device reboot`.
- Updates no longer undo a change that someone else made to another setting of
  the same object while the plan waited for confirmation. They build the write
  from a fresh copy, and refuse if a requested setting itself changed.
- `--profile` no longer selects both a saved login and a port profile in
  `port set`, so `--profile work port set ...` changes only the port settings
  that you name.
- `port mirror` with `--destination`, `--sources`, `--network`, or `--direction`
  but without `--enabled` is a usage error. It no longer turns mirroring off and
  reports success.
- `client power-cycle` now refuses uplink, LAG, and saved protected ports, as
  `port power-cycle` does. It checks the port again just before the request.
  It also refuses a client that is powered by a device that is not a switch.
- Port and LAG writes, and `client power-cycle`, now warn on stderr when a
  static token is used, because the saved protected ports are not applied then.
- A network failure before the token request no longer marks the saved login as
  spent, so the next command can refresh it without a new `auth login`.
- Tables and messages escape control characters and bidirectional overrides, so
  the name of a device or client on the network can no longer control the
  terminal. JSON and YAML output do not change.
- `event list --follow` warns once on stderr when new events arrive that it does
  not show, because they have no time or are older than the newest event. With
  `--follow --since`, events with no time stay hidden without a warning.
- `event list --since` without `--follow` now says on stderr how many events it
  leaves out because they have no time.
- Allow list, watchlist, client tag, client IP reservation, shared service, user
  role, and maintenance mode commands send no change when the portal already has
  the requested state. They report `unchanged`, as the settings updates do.
- `port profile set` checks the port guards again on the fresh copy of the
  profile, so it refuses if the profile was assigned to an uplink, LAG, or
  protected port while the plan waited for confirmation.
- A write that stops because the portal gave an ID that cannot be used in a route
  reports `request_attempted: false` at once. It said `true` and read the state
  back until the timeout.


## [0.1.8] - 2026-12-16

Source-only maintenance release.

### Security
- Update `serde_json` to `1.0.157` to address RUSTSEC-2026-0649, RUSTSEC-2026-0650, and RUSTSEC-2026-0659. [#49](https://github.com/avivsinai/instantctl/pull/49)

### Changed
- Update `sha2` to `0.11.3`. [#47](https://github.com/avivsinai/instantctl/pull/47)

## [0.1.7] - 2026-12-06
Source-only maintenance release.

### Changed
- Update Jiff to `1.1.0`, the macOS `apple-native-keyring-store` to `1.0.3`,
  `clap` to `4.6.10`, `clap_complete` to `4.6.12`, and `anyhow` to `1.0.105`.
  [#40](https://github.com/avivsinai/instantctl/pull/40)–[#44](https://github.com/avivsinai/instantctl/pull/44)


## [0.1.6] - 2026-11-26

Source-only maintenance release.

### Changed
- Update Jiff to `1.0.2` and cover repeated fall-back hours: explicit UTC
  offsets for the same local clock time select different event cutoffs.
  [#37](https://github.com/avivsinai/instantctl/pull/37)
- Update the macOS `keyring-core` dependency to `1.1.0` and add a disposable
  Keychain smoke test for existing saved profiles.
  [#38](https://github.com/avivsinai/instantctl/pull/38)
- Update man-page generation to `clap_mangen` `0.3.4`.
  [#36](https://github.com/avivsinai/instantctl/pull/36)

## [0.1.5] - 2026-11-25

Source-only maintenance release.

### Security
- Update `url` to 2.5.9 and `form_urlencoded` to 1.2.3 to address
  [RUSTSEC-2026-0592](https://rustsec.org/advisories/RUSTSEC-2026-0592.html).
  Thanks to Dependabot [#32](https://github.com/avivsinai/instantctl/pull/32).

## [0.1.4] - 2026-11-24

Source-only maintenance release.

### Fixed
- Restore terminal settings when Ctrl-C interrupts a hidden password prompt
  by updating `rpassword` to `7.5.5`.
  [#24](https://github.com/avivsinai/instantctl/pull/24)
- Resolve Cargo 1.100 manifest warnings by removing redundant `homepage`
  metadata and scoping `keyring-core` to macOS.
  [#23](https://github.com/avivsinai/instantctl/pull/23)

### Changed
- Update Jiff from `0.2.38` through `0.2.40` to `0.2.46`, including the required
  `jiff-core` and `jiff-static` updates.
  [0.2.40 update](https://github.com/avivsinai/instantctl/commit/ca55a7ed1e98e793ba1dcb4e900f7f239acd445a)
  · [#27](https://github.com/avivsinai/instantctl/pull/27)
- Update `roxmltree` to `0.21.2` and Tokio to `1.54.1`.
  [#19](https://github.com/avivsinai/instantctl/pull/19)
  · [#20](https://github.com/avivsinai/instantctl/pull/20)
- Update `actions-rust-lang/setup-rust-toolchain` to `2.0.1` in CI and release
  verification.
  [Workflow update](https://github.com/avivsinai/instantctl/commit/1c8dfbf814b8d66fb936170c03522434a7217639)

## [0.1.3] - 2026-10-25
### Fixed
- The release workflow now fetches the freshly created tag before building the source tarball (v0.1.2's run failed there).


## [0.1.2] - 2026-10-25
### Fixed
- Update `rustls`, `webpki` and `quinn-proto` past current RustSec advisories.
- Update `tokio` to 1.53.3, `libc` to 0.2.191, `sha2` to 0.11.1 and
  `keyring-core` to 1.0.1.
- Fix flat capability flags in `instantctl radio`.


## [0.1.1] - 2026-10-20

Maintenance source release. The [GitHub release](https://github.com/avivsinai/instantctl/releases/tag/v0.1.1)
contains a source archive and SHA-256 checksum. Install the CLI from source;
no crate, package-manager, or prebuilt binary release is published yet.

- Update `sha2` to 0.11.0. SSO sign-in uses it to make the PKCE code challenge.
- Update `jiff` to 0.2.38 and `serde_json` to 1.0.154.
- Add a getting-started guide to the `instantctl-api` README. The crate
  documentation now uses this guide, and CI compiles its Rust example.
- Change the library Git dependency example to tag `v0.1.1`.

## [0.1.0] - 2026-10-07

First public source release. The [GitHub release](https://github.com/avivsinai/instantctl/releases/tag/v0.1.0)
contains a source archive and SHA-256 checksum. Install the CLI from source;
no crate, package-manager, or prebuilt binary release is published yet.

- Add the `instantctl` Rust CLI for HPE Instant On portal operations.
- Support saved login profiles on macOS and token input through stdin or the
  environment on macOS and Linux.
- Provide read commands and guarded configuration commands with preview,
  confirmation, single-write behavior, and fresh readback where supported.
- Generate shell completion and man-page output from the CLI definitions.
- Document supported commands, known gaps, output formats, and security
  reporting.

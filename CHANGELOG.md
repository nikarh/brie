# Changelog

All notable changes to this project are documented in this file. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), versions follow [Semantic Versioning](https://semver.org).

## [0.0.17] - 2026-12-06

### Features

- Signed release files, and a latest pre-release of main (#60) by @nikarh in #60

### Fixes

- Find dxvk-gplasync releases past the first page; tests no longer use the network (#63) by @nikarh in #63

## [0.0.16] - 2026-12-04
### Details
#### Changed
- Bump the cargo-minor-patch group with 3 updates (#48) by @dependabot[bot] in #48
- Let Dependabot bump transitive cargo dependencies by @nikarh
- Bump the cargo-minor-patch group with 19 updates (#49) by @dependabot[bot] in #49
- Bump typed-path from 0.12.3 to 0.12.4 (#50) by @dependabot[bot] in #50
- Drop stale webpki clarify and unused BSL-1.0 by @nikarh
- Bump the cargo-minor-patch group with 9 updates (#51) by @dependabot[bot] in #51
- Give create-github-app-token the app's client ID (#52) by @nikarh in #52
- Bump the cargo-minor-patch group with 17 updates (#53) by @dependabot[bot] in #53
- Bump the cargo-minor-patch group across 1 directory with 28 updates (#55) by @dependabot[bot] in #55
- Bump nix from 0.31.3 to 0.32.0 (#57) by @dependabot[bot] in #57
- Notify 9 by @nikarh

#### Fixed
- Update the Rust dependencies, cookie 0.18.3 for RUSTSEC-2026-0594 by @nikarh
- Skip the SteamGridDB autocomplete test by default by @nikarh
- Use aws-lc-rs for rustls's cryptography instead of ring by @nikarh


## [0.0.15] - 2026-10-14
### Details
#### Changed
- Bump actions/checkout from 6 to 7 (#45) by @dependabot[bot] in #45

#### Fixed
- Upload release build artifacts by @nikarh
- Update dependencies, replace serde_yaml by @nikarh


## [0.0.14] - 2026-06-07
### Details
#### Added
- Support newer nvcuda versions by @nikarh
- Support nvidia-libs layout variants by @nikarh

#### Changed
- Bump peter-evans/create-pull-request from 6 to 7 (#32) by @dependabot[bot] in #32
- Bump actions/create-github-app-token from 1 to 2 (#33) by @dependabot[bot] in #33
- Updated deps, added cargo-deny by @nikarh
- Clippy by @nikarh
- Bump actions/checkout from 4 to 5 (#34) by @dependabot[bot] in #34
- Bump actions/upload-artifact from 4 to 5 (#35) by @dependabot[bot] in #35
- Bump actions/checkout from 5 to 6 (#36) by @dependabot[bot] in #36
- Bump actions/upload-artifact from 5 to 6 (#38) by @dependabot[bot] in #38
- Bump peter-evans/create-pull-request from 7 to 8 (#37) by @dependabot[bot] in #37
- Release v0.0.12 (#39) by @nikarh-release-bot[bot] in #39
- Release v0.0.13 (#40) by @nikarh-release-bot[bot] in #40
- Bump actions/upload-artifact from 6 to 7 (#41) by @dependabot[bot] in #41
- Pin rust toolchain by @nikarh
- Install clippy component by @nikarh
- Bump actions/create-github-app-token from 2 to 3 (#42) by @dependabot[bot] in #42

#### Fixed
- Fixed build by @nikarh
- Clippy by @nikarh
- Failing test by @nikarh
- Update rust dependencies by @nikarh
- Restore release workflow trigger by @nikarh


## [0.0.13] - 2025-12-16
### Details
#### Added
- Support newer nvcuda versions by @nikarh

#### Changed
- Bump peter-evans/create-pull-request from 6 to 7 (#32) by @dependabot[bot] in #32
- Bump actions/create-github-app-token from 1 to 2 (#33) by @dependabot[bot] in #33
- Updated deps, added cargo-deny by @nikarh
- Clippy by @nikarh
- Bump actions/checkout from 4 to 5 (#34) by @dependabot[bot] in #34
- Bump actions/upload-artifact from 4 to 5 (#35) by @dependabot[bot] in #35
- Bump actions/checkout from 5 to 6 (#36) by @dependabot[bot] in #36
- Bump actions/upload-artifact from 5 to 6 (#38) by @dependabot[bot] in #38
- Bump peter-evans/create-pull-request from 7 to 8 (#37) by @dependabot[bot] in #37
- Release v0.0.12 (#39) by @nikarh-release-bot[bot] in #39

#### Fixed
- Fixed build by @nikarh
- Clippy by @nikarh
- Failing test by @nikarh


## [0.0.12] - 2025-12-16
### Details
#### Added
- Support newer nvcuda versions by @nikarh

#### Changed
- Bump peter-evans/create-pull-request from 6 to 7 (#32) by @dependabot[bot] in #32
- Bump actions/create-github-app-token from 1 to 2 (#33) by @dependabot[bot] in #33
- Updated deps, added cargo-deny by @nikarh
- Clippy by @nikarh
- Bump actions/checkout from 4 to 5 (#34) by @dependabot[bot] in #34
- Bump actions/upload-artifact from 4 to 5 (#35) by @dependabot[bot] in #35
- Bump actions/checkout from 5 to 6 (#36) by @dependabot[bot] in #36
- Bump actions/upload-artifact from 5 to 6 (#38) by @dependabot[bot] in #38
- Bump peter-evans/create-pull-request from 7 to 8 (#37) by @dependabot[bot] in #37

#### Fixed
- Fixed build by @nikarh
- Clippy by @nikarh
- Failing test by @nikarh


## [0.0.11] - 2024-05-14
### Details
#### Added
- Added wine-tkg support (#28) by @nikarh in #28

#### Changed
- Bump peter-evans/create-pull-request from 5 to 6 (#26) by @dependabot[bot] in #26
- Bump mathieudutour/github-tag-action from 6.1 to 6.2 (#27) by @dependabot[bot] in #27


## [0.0.10] - 2024-01-14
### Details
#### Fixed
- Make all sunshine fields optional in deserialization (#24)


## [0.0.9] - 2024-01-13
### Details
#### Fixed
- Batch override dlls (#21) (#22)


## [0.0.8] - 2024-01-13
### Details
#### Changed
- Append to WINEDLLOVERRIDES instead of overriding (#19)


## [0.0.7] - 2024-01-09
### Details
#### Fixed
- Fixed native unit cd and debug log (#17)


## [0.0.6] - 2024-01-09
### Details
#### Changed
- Set logo and icon in steam shortcut (#15)

#### Fixed
- Native units accept relative commands when cd is defined (#14)


## [0.0.5] - 2024-01-08
### Details
#### Changed
- Replaced intotify crate with a cross-platform notify (#11)

#### Fixed
- Set current dir for native units (#12)


## [0.0.4] - 2024-01-04
### Details
#### Changed
- Replaced rustls with openssl and lazy_static with OnceLock (#9)


## [0.0.3] - 2024-01-02
### Details
#### Fixed
- Header in release message (#6)
- Deserialization of unit enum (#7)


## [0.0.2] - 2023-12-30
### Details
#### Added
- Added empty CHANGELOG.md for the CI (#4)

#### Changed
- Preparation is working
- Better error context
- Working runner
- Added nvidia-libs
- Added watch command
- Added native unit support
- Use workspace for common package fields
- Prepared for public release and added CI
- Bumped checkout action to @4 (#2)

#### Fixed
- Filter closed prs by label for release (#3)



# Releasing

## How a release happens

1. Run the **Create a release PR** workflow (Actions → Create a release PR → patch / minor / major). It bumps the
   workspace version in `Cargo.toml`, adds the release to `CHANGELOG.md` with git-cliff from the conventional
   commits, and opens a pull request titled `Release vX.Y.Z` with the release notes as its body.
2. Review and merge it. The **Release** workflow tags the merge commit and creates the GitHub release with the notes.
   If it didn't run, start it by hand with the merge commit (Actions → Release → Run workflow).
3. The **Publish** workflow builds `brie` and `briectl` for x86_64 Linux with `mise run package` (zig, for glibc 2.28,
   so they run on RHEL/Alma/Rocky 8, Debian 10, Ubuntu 18.10 and newer; it fails if a binary needs a newer glibc or
   any library beyond glibc's; cargo-auditable embeds the list of crates in each binary), packs them in one archive,
   writes the archive's SBOM with Syft, signs GitHub attestations of the archive's provenance and SBOM, writes
   `SHA256SUMS` and its GPG signature, and uploads everything to the release.
   CI builds and checks the same archive on every pull request.

Every push to `main` also updates the `latest` pre-release (the **Latest** workflow): the tag moves to the new
commit, the notes list the unreleased changes, and Publish uploads the same files, signed the same way, with the
version marked as a build of main: `briectl --version` says `0.0.17-dev.205+abc1234`, the number of commits on main
and the commit (from `BRIE_VERSION_SUFFIX`), so a newer build always has a higher version. The pre-release is never
marked as GitHub's latest release, so `releases/latest` keeps pointing at the newest `vX.Y.Z`.

Asset names never change, so `https://github.com/nikarh/brie/releases/latest/download/<name>` always points at the
newest file:

| Asset | Contents |
| --- | --- |
| `brie-x86_64-linux-gnu.tar.gz` | `brie` and `briectl` (mode 0755), the README, the changelog and the licenses, flat (no directory), for glibc 2.28 or newer: `curl -L <url> \| tar xz brie briectl` |
| `brie-x86_64-linux-gnu.tar.gz.spdx.json` | The archive's SBOM (SPDX 2.3 JSON, by Syft): the crates `brie` and `briectl` are built from |
| `SHA256SUMS`, `SHA256SUMS.asc` | Checksums of the above and their detached GPG signature |

Dependabot's pull requests are merged by the **Auto-merge** workflow once every required check is green.

## One-time setup

### Release bot and the `release` environment

The release workflows act as a GitHub App (`nikarh-release-bot`), like the other nikarh repositories: the app needs
*Contents* and *Pull requests* read & write, and to be installed on the repository. The `release` environment
(Settings → Environments) only allows the `main` and `release` branches and `v*` tags, and holds these secrets:

| Secret | Value |
| --- | --- |
| `APP_CLIENT_ID` | The app's client ID (`Iv…`, on the app's settings page) |
| `APP_PRIVATE_KEY` | A private key of the app (PEM) |
| `GPG_PRIVATE_KEY` | ASCII armored private key that signs `SHA256SUMS` |
| `GPG_PASSPHRASE` | Its passphrase |

```sh
gh secret set APP_CLIENT_ID --env release --repo nikarh/brie --body <client id>
gh secret set APP_PRIVATE_KEY --env release --repo nikarh/brie < release-bot.private-key.pem
```

### GPG signing key

"brie releases" (`6719C1E008AC99DBA9F4E2889D7564BBC3144932`, ed25519, until 2029-12-03) is in the maintainer's GPG
keyring, its passphrase in the desktop keyring (`secret-tool lookup service brie-release-gpg`). The public key is
[`signing-key.asc`](signing-key.asc). To set the secrets again:

```sh
secret-tool lookup service brie-release-gpg | gh secret set GPG_PASSPHRASE --env release --repo nikarh/brie
secret-tool lookup service brie-release-gpg \
  | gpg --batch --pinentry-mode loopback --passphrase-fd 0 --armor \
    --export-secret-keys 6719C1E008AC99DBA9F4E2889D7564BBC3144932 \
  | gh secret set GPG_PRIVATE_KEY --env release --repo nikarh/brie
```

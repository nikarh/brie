# Releasing

## How a release happens

1. Run the **Create a release PR** workflow (Actions → Create a release PR → patch / minor / major). It bumps the
   workspace version in `Cargo.toml`, adds the release to `CHANGELOG.md` with git-cliff from the conventional
   commits, and opens a pull request titled `Release vX.Y.Z` with the release notes as its body.
2. Review and merge it. The **Release** workflow tags the merge commit, creates the GitHub release with the notes,
   and runs Publish. If it didn't run, start it by hand with the merge commit (Actions → Release → Run workflow).
3. The **Publish** workflow builds `brie` and `briectl` for x86_64 Linux with `mise run package` (zig, for glibc 2.28,
   so they run on RHEL/Alma/Rocky 8, Debian 10, Ubuntu 18.10 and newer; it fails if a binary needs a newer glibc or
   any library beyond glibc's; cargo-auditable embeds the list of crates in each binary), packs them in one archive,
   writes the archive's SBOM with Syft, signs GitHub attestations of the archive's provenance and SBOM, writes
   `SHA256SUMS` and its GPG signature, and uploads everything to the release. It publishes only a tag whose commit
   is on `main`. CI builds and checks the same archive on every pull request.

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

Dependabot proposes an update only once it is a week old, and its pull requests are merged by the **Auto-merge**
workflow once every required check is green, except updates of GitHub Actions, which are merged by hand.

### Credentials

The workflows act with their own `GITHUB_TOKEN`, which is good for one repository and one run: no credential outlives
a run or reaches another repository. Its events start no workflows, so each workflow starts the next itself: Release
and Latest call Publish, and Create a release PR approves the checks of the pull request it opens (GitHub holds them
for approval, as an outside contributor's).

Publish keeps the tools apart from the credentials, one per job: the build (cargo, zig, syft) runs with a read-only
token and no secrets; the attestations (GitHub's OIDC token, `actions/attest`), the signing (gpg, with no token at
all, [`scripts/sign-release.sh`](../scripts/sign-release.sh)) and the upload (gh, `contents: write`) each get only
what they need, and run nothing else.

## One-time setup

### The `release` environment

The `release` environment (Settings → Environments) only allows the `main` branch and `v*` tags, and holds the signing
key, used by Publish's sign job alone:

| Secret | Value |
| --- | --- |
| `GPG_PRIVATE_KEY` | ASCII armored private key that signs `SHA256SUMS` |
| `GPG_PASSPHRASE` | Its passphrase |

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

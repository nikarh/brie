#!/usr/bin/env bash
# The release archive, out/brie-x86_64-linux-gnu.tar.gz, and its SBOM, out/brie-x86_64-linux-gnu.tar.gz.spdx.json:
# brie and briectl linked against glibc, built with zig for
# glibc 2.28 or later (RHEL/Alma/Rocky 8, Debian 10, Ubuntu 18.10 and newer), whatever the build machine's glibc is.
# Checks that neither binary needs a newer glibc symbol or any library beyond glibc's own, so that one from the build
# machine can't creep in. Each binary carries the list of crates it was built from (cargo-auditable's .dep-v0
# section), which `cargo audit bin`, Syft, Trivy and Grype read; the SBOM is Syft's reading of them.
#
# Needs zig, cargo-zigbuild, cargo-auditable and syft (mise run package installs them), and jq.
set -euo pipefail
cd "$(dirname "$0")/.."
export LC_ALL=C
glibc=2.28
target=x86_64-unknown-linux-gnu
# glibc's own libraries (older glibc keeps libpthread, libdl and librt apart from libc) and its loader.
libraries=(libc.so.6 libm.so.6 libpthread.so.0 libdl.so.2 librt.so.1 ld-linux-x86-64.so.2)

fail() {
  echo "$1: $2" >&2
  exit 1
}

rustup target add "${target}" > /dev/null
# cargo auditable runs `cargo zigbuild` with itself as rustc's wrapper for this workspace's crates, which embeds the
# dependency list in the binaries. The suffix sets the oldest glibc the binaries run with.
cargo auditable zigbuild --locked --release --target "${target}.${glibc}"
bin=target/${target}/release

for binary in "${bin}/brie" "${bin}/briectl"; do
  mapfile -t libs < <(readelf -dW "${binary}" | sed -n 's/.*(NEEDED).*\[\(.*\)\]$/\1/p')
  printf '%s\n' "${libs[@]}" | grep -qxF libc.so.6 || fail "${binary}" "not linked against glibc"
  for lib in "${libs[@]}"; do
    printf '%s\n' "${libraries[@]}" | grep -qxF "${lib}" || fail "${binary}" "needs ${lib}, which isn't glibc's"
  done
  newest=$(objdump -T "${binary}" | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -uV | tail -n 1)
  [[ $(printf '%s\n' "${newest}" "${glibc}" | sort -V | tail -n 1) == "${glibc}" ]] \
    || fail "${binary}" "needs glibc ${newest}, newer than ${glibc}"
  # Its dependency list (stripping keeps the section).
  readelf -S -W "${binary}" | grep -q ' \.dep-v0 ' || fail "${binary}" "has no dependency list"
  echo "${binary}: ${libs[*]}, glibc ${newest}"
done
"${bin}/briectl" --version

# A flat archive (no directory): `curl -L <url> | tar xz brie briectl` takes the two executables alone. Owners, order,
# times and gzip's header are fixed, so the same commit gives the same bytes.
stage=target/archive
rm -rf "${stage}"
mkdir -p "${stage}" out
install -m 0755 "${bin}/brie" "${bin}/briectl" "${stage}/"
install -m 0644 LICENSE-MIT LICENSE-APACHE CHANGELOG.md README.md "${stage}/"
tar --owner=0 --group=0 --numeric-owner --sort=name --mtime="@$(git log -1 --format=%ct)" -C "${stage}" \
  -cf - brie briectl CHANGELOG.md LICENSE-APACHE LICENSE-MIT README.md \
  | gzip -9n > out/brie-x86_64-linux-gnu.tar.gz
tar -tvzf out/brie-x86_64-linux-gnu.tar.gz

# Syft reads the crates of both executables in the archive. The document has a timestamp and a random namespace, so it
# differs from build to build (the archive doesn't).
sbom=out/brie-x86_64-linux-gnu.tar.gz.spdx.json
SYFT_CHECK_FOR_APP_UPDATE=false syft scan -q out/brie-x86_64-linux-gnu.tar.gz -o "spdx-json=${sbom}"
for crate in brie briectl; do
  jq -e --arg crate "${crate}" '[.packages[] | select(.name == $crate)] | length == 1' "${sbom}" > /dev/null \
    || fail "${sbom}" "doesn't list the ${crate} crate"
done

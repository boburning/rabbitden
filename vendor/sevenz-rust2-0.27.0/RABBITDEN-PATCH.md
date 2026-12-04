# RAbbitDen patch to sevenz-rust2 0.27.0

This directory preserves the published `sevenz-rust2` **0.27.0** crate with a
narrow change to `src/reader.rs`. RAbbitDen uses the root Cargo manifest's
`[patch.crates-io]` entry and committed lockfile to select it. The crate is
excluded from the application workspace; application formatting and linting
must not rewrite upstream source.

## Provenance

- Published source: <https://static.crates.io/crates/sevenz-rust2/sevenz-rust2-0.27.0.crate>
- Published archive SHA-256:
  `2e668242e054ba8b7360918104c30c6685bdedf847909a784cf267d002f40a6a`.
  This matches the original Cargo.lock checksum and was verified before copying.
- Upstream commit recorded in the crate's `.cargo_vcs_info.json`:
  `f4f532cc68d720235f2399a70af17e6ff704a682`.
- Upstream project: <https://github.com/hasenbanck/sevenz-rust2>.
- License: Apache-2.0; the original `LICENSE`, README, changelog, manifests, and
  Cargo VCS metadata are retained unchanged.
- Reviewed API: <https://docs.rs/sevenz-rust2/0.27.0/sevenz_rust2/struct.Archive.html>.
  The published reader records packed CRCs privately and exposes no accessor or
  decoded-header callback. Its extraction entry limit runs after file-table
  allocation. The current published API was checked on 2026-12-03.

## Local changes

The production delta is confined to `src/reader.rs`. This provenance file is the
only additional package file.

1. `verify_packed_stream_crc` checks every defined packed CRC for the encoded
   header and the compression block being decoded. It reads the complete
   declared packed byte range with an 8 KiB buffer before decoder setup, using
   the crate's existing `crc32fast` dependency. This also handles a codec that
   stops before consuming its full packed range, and an archive that supplies
   packed CRCs without unpacked CRCs. Truncation, offset overflow, and mismatches
   are errors. Undefined CRCs stay optional. Independent blocks that the caller
   does not decode are not visited.
2. `Archive::read_with_memory_and_entry_limit` adds a caller-supplied file-count
   budget. `read_files_info` checks it after the existing header-length sanity
   check and before allocating the file table or parsing names. It reuses
   `Error::EntryLimitExceeded`. Existing public constructors retain their
   previous entry-count behavior. The decoder/header memory argument retains
   its existing meaning; neither limit claims to bound total process memory.

The application calls the new bounded metadata API. Its separate header guard
still bounds physical and decoded metadata before the upstream reader allocates
it. Format parsing, decompression, and packed/unpacked CRC verification remain
with the maintained reader.

Regression fixtures are in
`crates/rabbitden-core/src/store/ra_identity/archive/tests.rs`. They cover packed
CRCs as the sole content checksums, contradictory declarations, damaged packed
data, encoded-header CRCs, optional CRC bitmaps, selection of an independent
block, and entry refusal before name parsing with successful budget increases.
The existing LZMA/LZMA2 compressed-header, solid-block, and 32 MiB GBA fixtures
also exercise this dependency.

## Update responsibility

Review this delta whenever updating `sevenz-rust2`. Prefer a maintained upstream
release that checks the same packed ranges and offers a file-count limit before
allocation. Remove the root Cargo patch, this directory, and the extra API call
together only after the regression fixtures pass against that release. Preserve
the original checksum and license in change history. Do not overwrite the
vendored directory with a different release while leaving this provenance or
the Cargo version unchanged.

Focused verification command:

```sh
SQLX_OFFLINE=true cargo test --locked -p rabbitden-core --lib store::ra_identity::archive::
```

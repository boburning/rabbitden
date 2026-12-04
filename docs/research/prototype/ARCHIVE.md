# Preserved prototype research

This directory preserves **27 original text files** from the RetroAchievements Hub prototype at source commit **`32cffdea331302570df415fc1fb95d39a089d797`**, captured on **2026-12-02**. [provenance.json](provenance.json) records each original relative path, byte count, and SHA-256. The files were copied without text changes.

Source Site: <https://retroachievements-hub-concept.boburning.chatgpt.site>

## Current reference

This is the historical **version 14** archive. The [version 24 supplement](v24/ARCHIVE.md) and [maintained prototype alignment](../../PROTOTYPE-ALIGNMENT.md) carry forward the later achievement presentation, Home flow and whole-interface refinements. The original files and [provenance](provenance.json) remain unchanged.

## How to use this archive

Start with [the current feature inventory](../../PRODUCT-SCOPE.md) and [decisions](../../DECISIONS.md). Open the historical source when you need the exact workflow rationale, field semantics, research citation, or original prototype boundary. The old product name, earlier open decisions, sample IDs, and reported test counts deliberately remain unchanged. An archived “implemented” or “ship” statement concerns the specific browser prototype revision, not this native application.

The version 14 broad product record is [PRODUCT.md](PRODUCT.md), including iteration 11–14 appendices. [AUDIT-IMPLEMENTATION.md](AUDIT-IMPLEMENTATION.md) maps official findings to the prototype's behavior and limits. [CREATOR-STUDIO-RESEARCH.md](CREATOR-STUDIO-RESEARCH.md) and [RAOFFLINEPROXY-INTEGRATION.md](RAOFFLINEPROXY-INTEGRATION.md) retain detailed primary-source research. The native helper's bounded transport/observation contract is in [native-companion/README.md](native-companion/README.md).

The official-documentation [coverage ledger](docs/RA-DOCUMENTATION-COVERAGE.json) records the previous complete-text review of **132 Markdown documents**—119 main pages and 13 WIP/orphaned pages—at official docs commit **`6baeb57192906fcb18e84c7fae398dbfca0ff86d`**. It does not prove the current RA website has only those pages or that every linked external tool/video/image was reviewed. The bootstrap performs targeted current primary-source checks; it does not relabel the old crawl as a new exhaustive audit.

## Scope and links

This is a documentation snapshot, not another copy of the source application. ROMs, BIOS files, raster artwork, screenshots, bundled binaries, credentials, and prototype Git internals were not copied. Relative links inside unchanged historical documents can point to prototype source code or image/test artifacts outside this text snapshot. They are retained for provenance and should be resolved against the original prototype checkout; they are not missing implementation deliverables in the new repository.

Selected iteration-14 text review records are retained under `.impeccable/review/audit-v14/` as historical final-polish evidence. They are not new visual QA for RAbbitDen. New verification belongs to the current repository status and its own captures/results.

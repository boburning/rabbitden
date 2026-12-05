# Prototype version 28 reference

Captured **December 4, 2026 (America/New_York)** from the [published prototype](https://retroachievements-hub-concept.boburning.chatgpt.site), Site version **28**, source commit **`759f13e9f3e9059671a8dd34a217ef7e76fdbb3b`**. The Sites release record confirms successful publication. [Prototype alignment](../../../PROTOTYPE-ALIGNMENT.md) is the maintained implementation handoff. GitHub Issues and the Project own live delivery status.

The [provenance record](provenance.json) preserves original paths, byte counts and SHA-256 digests for nine selected text reports. Their bytes are unchanged. This supplement includes the version 27 catalog/game rework and the version 28 usability refinement. The version [14](../ARCHIVE.md), [24](../v24/ARCHIVE.md) and [26](../v26/ARCHIVE.md) archives remain intact.

## Reports

| Report | Boundary |
| --- | --- |
| [Catalog API feasibility](docs/RETROACHIEVEMENTS-CATALOG-API.md) | Dated RA website, public API and deployed-source audit. Lists filter semantics, supported reads, local derivations, missing contracts and official web handoffs. |
| [Game-page design](docs/CATALOG-GAME-DESIGN.md) | Canonical numeric game identity, information coverage, shared game sections, sample-data boundaries and artwork provenance. |
| [UX references and decisions](docs/CATALOG-UX-REFERENCES.md) | NN/g, Baymard, Apple, Android and W3C guidance. Separates source guidance, product decisions and acceptance checks. |
| [Completed surface contract](.impeccable/surfaces/catalog-browser.md) | Discover, Library, shared game page, membership, filters, readiness actions and responsive behavior at the recorded source. |
| [Version 27 verdict](docs/reviews/catalog-rework/finish-verdict.md) | Earlier route-recovery and legacy Focus corrections, accepted at that review's stated scope. |
| [Version 28 verification](docs/reviews/catalog-usability/verification.md) | Reported 39 focused prototype tests, browser interactions, desktop/phone observations and the narrow Library toolbar correction. |
| [Initial version 28 review](docs/reviews/catalog-usability/finish-review.md) | Identified the 320px Library toolbar overflow. |
| [Final version 28 verdict](docs/reviews/catalog-usability/finish-verdict.md) | Full review of the requested catalog-usability iteration. Toolbar-overflow finding F1 resolved; disposition ship at the supplied viewport/state scope. |
| [Documentation comparison](docs/reviews/catalog-usability/documentation.md) | Source behavior and preservation of the incumbent visual system. |

## Evidence boundary

The reports describe their named prototype revisions. This backlog reconciliation did not rerun their UI checks or conduct a player study. Test totals from different iterations overlap and must not be added together. The 39 tests validate the prototype, not the new application implementation. Responsive iframe captures do not qualify physical devices, native controls or assistive technology.

The catalog combines dated public metadata with illustrative games, additional sets, profile progress, achievement rows and community results. A fixture count is not a production limit. A prototype review cannot establish live account data, authoritative game taxonomy, native file availability, launch readiness or official achievement credit. The API report records upstream gaps and deliberate RA web handoffs; verify the relevant supported contract when implementing each read or action.

This is a text reference. Original relative links may point to source, screenshots or reports outside this directory; resolve them at the recorded source commit. No artwork, screenshots, games, BIOS files, binaries, credentials, private dialogue or runtime data were copied. [WF-12](../../../WORKFLOW-CONTRACTS.md#wf-12--catalog-browsing-library-membership-and-shared-game-pages) preserves the accepted interactions through the existing application owners.

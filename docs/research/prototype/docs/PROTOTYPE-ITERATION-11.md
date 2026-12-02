# Iteration 11 — connected visual previews

## Scope

A visual extension of the existing browser prototype, centered on returning to play. Sample data and lightweight interactions demonstrate seven experiences; no new native or backend implementation is included. The entry point remains [`dist/index.html`](../dist/index.html).

| Experience | Entry | Preview interaction |
| --- | --- | --- |
| Ready to play | `#play/ready` | Change the sample scenario or mode, review readiness, launch a preview session and recover an illustrative tracking interruption. |
| Device handoff | `#play/handoff` | Choose a destination and checkpoint, compare saves, review the handoff receipt and select the earlier checkpoint again. |
| Run planner | `#play/route` | Compare routes, move between chapters, reveal hints deliberately and check off sample goals. |
| Event goals | `#play/events` | Inspect objectives, filter the list, pin goals and reveal a submission checklist. |
| Changes briefing | `#play/updates` | Expand changes, compare a guide revision and mark items reviewed. |
| Workspace backup/restore | `#play/workspace` | Select collections, create a sample snapshot, compare restore choices and undo the preview restore. |
| Native creator session | Creator Studio → Build → Native session | Follow the selected project's game, name and platform; compare illustrative Victory logic, notes and evidence; accept changes; capture an example report; return to the draft. |

Home and Play hub's Continue view share a Chrono Trigger continuation, next checkpoint and changes briefing. The Play hub has six main tabs: Continue, Run planner, Event goals, Travel packs, Play guides and Play-alongs. Contextual navigation, command results and banners in Settings, Sources & saves, Emulators and Inbox connect the new experiences to the existing shell. The mobile session navigation wraps to keep every label and the selected destination visible. The controller-oriented view adds presentation and keyboard cues; physical-controller support is not established by this iteration.

## Interaction boundary

The new `journey*.js` modules use temporary state within the loaded page. Snapshot, transfer, launch, sync, event and creator actions display example outcomes. They do not modify native files, connect accounts or devices, submit achievements or events, or create persistent backups. Returning to a creator draft does not apply the illustrative session changes to its existing owner. The separate iteration-10 native helper is unchanged.

## Review evidence

The implementation review visually inspected all 16 images in [audit-v11](../.impeccable/review/audit-v11): Home plus the seven experiences, each captured as a desktop full page and a 390 × 844 mobile first viewport. These mobile images do not establish full-page mobile behavior or physical-device support.

The one [detector scan](../.impeccable/review/audit-v11/detector.json) contains zero primary findings and 166 advisories: 107 color, 55 font-size and four radius observations. These counts are not a release verdict. The [fresh review](../.impeccable/review/audit-v11/finish-review.md) identified creator-project context and mobile current-location fixes. The [verdict](../.impeccable/review/audit-v11/verdict.md) scored both resolved and returned **ship** for those fixes. No tests were written or run for this iteration; prior test results remain historical.

## Design continuity

The screens retain charcoal surfaces, gold actions/focus, blue links, written status and contained existing game artwork. Flat panels, restrained borders and responsive task regions continue the incumbent system. `DESIGN.md`, `.impeccable/design.json` and artwork provenance remain unchanged. Local color, type-size and radius variations are recorded as advisories, not promoted into new design rules. See the [documentation record](../.impeccable/review/audit-v11/documentation.md).

# Iteration 10 — Play hub and local companion

This iteration connects four player workflows: a runnable local observation helper, travel preparation, versioned play guides, and shared play-along collections. The existing personal shelves, Play plans, offline scenarios, Creator studio, and source-linked Documentation workspace remain available.

**Status: verified prepared source; independent finish review disposition: ship, with no material fixes.** The [verification record](../.impeccable/review/audit-v10/verification.md) and [fresh finish review](../.impeccable/review/audit-v10/finish-review.md) support this result. Publication remains a separate operation. Full live-browser pairing, physical-emulator validation, platform certification and an Android build are outside the verified scope.

## Delivered scope and authority

| Capability | Delivered behavior | Boundary |
| --- | --- | --- |
| Hosted Play hub | Browser-local packs, guides, collections, participation, revisions, and JSON transfer | No remote community service, membership, cloud synchronization, or authenticated authorship |
| Travel preparation | Compose games, selected-save review, demo cache state, personal notes, pinned guide content, and unresolved sample awards | No ROMs, save bytes, native caches, configuration changes, or award submissions are packaged |
| Local helper | Node service, local HTTP pairing, same-origin status polling, diagnostics, and a separate browser companion window | Requires a separately started local process; the hosted Site does not probe loopback |
| Stock RetroArch adapter | Real read-only UDP requests for `VERSION` and `GET_STATUS`; activity, version, and content basename | Account, mode, achievement initialization, loaded sets, RA hash, and awards remain unknown |
| Instrumented runtime path | Authenticated HTTP protocol, Node transport SDK, and a small C observer for an emulator's existing `rc_client_t` | A cooperating host integration must supply real observations; pairing does not instrument a stock emulator |
| Achievement outcomes | Runtime protocol can retain correlated outcomes supplied by an authorized host | The helper never submits awards or independently verifies the host's external server claim; basic C observer does not claim award acceptance |
| Platform packaging | Portable Node source and bundled frontend for a desktop terminal workflow | Signed installers, automatic updates, OS overlay, Android native binary, and release certification are not shipped |

Live helper observations are displayed separately from the sample library and demonstration award queues. A filename is not an RA identity. A connected helper, signed-in report, runtime reconnect, or personal checklist completion does not establish an official unlock.

## Destinations

| Workspace | Route |
| --- | --- |
| Travel packs | `/#play/travel` or `/#play/travel/<pack-id>` |
| Play guides | `/#play/guides` or `/#play/guides/hub-chrono` |
| Play-alongs | `/#play/together` or `/#play/together/one-good-evening` |
| Local companion bridge | `/#emulators/companion/bridge` |
| Personal game plan | `/#game/chrono/plan` |
| Linked personal shelf | `/#library?shelf=<shelf-id>` |

The sidebar, Home, and command palette expose the Play hub. These URLs retain the selected local destination through refresh and browser history; they do not carry private document contents to another browser. Use the relevant export/import workflow to transfer content. The hosted origin and local helper origin have separate browser storage.

Emulators also retains **Demo session**, **Demo connection** and **Demo diagnostics** at the existing `/session`, `/connection` and `/activity` companion routes. These are the iteration 9 browser simulation. **Native bridge** is the separate real-helper destination; entering it does not make demo observations native.

## Run the local companion

1. Open **Emulators → Session companion → Native bridge** and choose **Download local companion**. Extract the package with `native-companion/` and `dist/` beside each other.
2. Install Node.js 22 or later, open a terminal in the extracted folder, and run:

   ```sh
   node native-companion/server.cjs
   ```

3. Open the exact URL printed by the helper, normally `http://127.0.0.1:3217/#emulators/companion/bridge`. Enter its terminal pairing code. The code expires after ten minutes and is single-use; pressing Enter in the running terminal produces another code. Keep the helper running while using it.
4. For stock RetroArch, enable **Network Commands**, load a game normally, enter its UDP port, and choose **Start observation**. The default port is `55355`. This observes activity and content only; the helper neither launches nor configures the emulator.
5. Use **Open companion window** for a normal browser window beside the game. It has no OS-level overlay or always-on-top guarantee. Review redacted diagnostics before downloading them.

If the HTTP port is occupied, run `node native-companion/server.cjs --port 3218` and use the newly printed address. Use `127.0.0.1`, not another hostname. There is no dependency installation step.

The [native companion README](../native-companion/README.md) documents platform caveats, the C observer, runtime SDK, HTTP contract, credentials, reconnect behavior, and freshness rules. Desktop commands use portable Node APIs; cross-platform release validation remains separate. Android needs its own service and emulator integration.

## From a shared theme to a personal trip

### Join a play-along without losing your own plan

Open **Play hub → Play-alongs**, explore an editorial example, or import a collection JSON file. Credits, source links, optional event dates, shared prompts, and immutable revision history describe the public theme. Examples are clearly identified; imported credit is supplied by the document and is not authenticated.

Choose **Join and create my shelf**. The selected revision becomes your participation baseline, and locally available games form a linked personal shelf. Missing games remain on the shared collection with their official game links. They do not become installed or compatible merely by appearing in a collection.

Set a personal goal and mark each game Planned, Started, Satisfied for now, or Skipping this one. Notes and participation stay private to this browser. **Open play plan** enters the game's existing personal plan; it does not overwrite its goal, checklist, journal, or status. The linked shelf can also be selected in Library and Discover's session chooser.

A new collection revision requires an explicit comparison and acceptance. The update preserves shelf name, notes, personal order, personal additions, manually removed games, participation notes, and Play plans. Removing games that left the shared list is an additional choice. If the shelf was deleted, the participation record remains and can create a new linked shelf. Divergent imported history cannot silently replace published revisions; it can be kept as a separate copy.

### Pin a credited guide to that run

Open **Play hub → Play guides** or the guide panel in a game's Play plan. The three supplied guides are **Hub editorial examples** for Chrono Trigger, Super Metroid, and Sonic the Hedgehog 2. They use official source links and the prototype's six authored goal examples. They are not verified game walkthroughs or a fetched community feed.

Choose **No spoilers**, **Hints included**, or **Full spoilers**. Hidden note titles, bodies, and spoiler goal names stay out of the rendered page until requested. The draft editor separately requires an explicit reveal before rendering spoiler fields.

Choose **Use in my play plan**, review the revision, and optionally apply its goal order and stage assignments. Adoption preserves personal notes, checklists, journal history, plan status, finish goal, focus, and reveal choices. A previous plan is retained as a preserved copy. Changing the plan or selected copy after preview requires a new review.

Make a local edition or create a new guide to write credited notes and HTTPS sources. Saving a draft does not edit a published revision. Publishing appends history; an adopted plan remains pinned until the user compares and accepts another revision. Guide review is bound to the pinned content, RA identity, and selected copy. A changed copy or identity invalidates that review.

### Prepare a travel reference

From a joined play-along, choose **Make a travel pack**, or create a pack directly. Available local members become the selection; missing members are reported and remain in the play-along. A pack uses the existing offline-profile model and explicit Casual mode.

Review each game's demo offline cache and selected save, open the personal plan when needed, and choose how much guide detail to include. The default includes spoiler-free notes; hints and full requirements require a deliberate pack setting. Personal next-step notes can be excluded. The trip note and included personal notes appear in the downloadable reference, so review them before sharing.

**Prepare demo caches** uses the existing offline demonstration owner. It does not cache real RA data through the local helper. Steam Deck remains marked unverified in this preparation model. Resolve active demo sessions and restoration requirements, then review unresolved award records. **Keep these pending and continue** acknowledges them without accepting, uploading, or deleting them.

**Review pack readiness** captures the current preparation. Changing a selected copy, relevant cache inputs, save selection, included notes, pinned guide, or unresolved awards makes that preparation stale. Merely publishing a newer guide leaves the existing pin intact. **Mark departure** preserves the reviewed snapshot. **Record return review** records changed save selections and still-unresolved awards; it performs no filesystem transfer or synchronization.

**Download offline reference** produces a self-contained HTML reading document that works without the Site or a network connection. It includes the selected guide text, credits and sources, selected-save metadata, included notes, and unresolved award snapshot. It contains no game or save files, has no live status, and labels unreviewed exports as drafts.

## Transfer, privacy, and import rules

| Format or export | Included | Import or authority boundary |
| --- | --- | --- |
| `ra-hub-play-guide` v1 | Published revisions, all spoiler levels, contributor credit, sources, and goal references | Creates a separate guide. Drafts, adoptions, review acknowledgements, personal plans, and progress are excluded |
| `ra-hub-play-along` v1 | Public theme, game identities, prompts, credits, dates, and revision history | Preview distinguishes a new collection, a matching history update, a duplicate, or a conflict. Participation and shelf changes are never imported |
| `ra-hub-travel-pack` v1 | Selection, profile, trip settings/note, and a dated descriptive reference | Creates a separate pack from selection/settings. Current caches, save reviews, guide adoptions, personal-plan authority, and departure readiness must be established locally |
| Offline HTML reference | Chosen spoiler detail, optional personal notes, credits, save/cache metadata, and unresolved sample records | Read-only document; it cannot refresh status, restore a save, upload an award, or change the Hub |
| Native diagnostics | Allowlisted capabilities, classifications, freshness, and bounded counts | Excludes account names, game identity/content, paths, secrets, and raw runtime messages; download does not send a report |

Guide and collection source links require HTTPS without embedded credentials. Imported text is rendered as text, and schema/identity validation prevents incompatible or malformed content from becoming an active local plan. Shared exports preserve attribution without proving authorship or rights.

The helper requests no RA password or token. Its browser pairing credential and separate runtime credential authorize only the local helper. Runtime connection files stay private on the local machine and must not be included in shared documents. Exact Host/Origin checks, browser CSRF checks, and runtime authorization are implemented in the service; they do not provide protection against an attacker already running as the same OS user. See the native README for the precise boundary.

**Reset demo** clears the local player plans, shelves, packs, guides, play-along participation, and demonstration state. Creator studio drafts and the native helper connection are retained. Export important content before resetting.

## Freshness has different meanings in each workspace

| Evidence | How it becomes stale |
| --- | --- |
| Live native observations | Runtime snapshots expire after ten seconds by default. Browser status polls every two seconds while paired; connection failures clear cached current state. Reconnect does not manufacture a fresh snapshot or accepted award |
| Guide review | The adopted revision, selected copy, and RA identity bind the acknowledgement. Accepting another revision requires a new review |
| Travel preparation | A signature compares relevant selection, cache, save, notes, guide, and award inputs. Its timestamp is a dated review record, not proof that real offline data remains usable |
| Existing demo companion | Explicit demonstration checks and lifecycle scenarios govern its observations; they remain separate from native evidence |

Runtime events use an ordered, session-bound stream. Unsupported capabilities stay unknown. A game-identity change or Hardcore-to-Casual transition within the same reported session can require a restart. Synchronization reconnect events describe queued runtime updates, not the acceptance of individual awards.

## Implementation map

| Owner | Responsibility |
| --- | --- |
| `dist/play-hub.js` | Play hub navigation and Home entry points |
| `dist/travel-core.js`, `dist/travel-packs.js` | Preparation signatures, save/award review, departure/return records, JSON and offline HTML |
| `dist/play-guides-core.js`, `dist/play-guides.js` | Immutable guide documents, source/spoiler validation, adoption, comparison, authoring and transfer |
| `dist/play-plan.js` | Personal plan ownership, guide preview/application, preserved copies, and embedded pinned guidance |
| `dist/play-alongs-core.js`, `dist/play-alongs.js` | Versioned public themes, private participation, update/import review, and links to plans/travel |
| `dist/collections.js` | Linked personal shelves and conflict-aware, reversible collection application |
| `dist/native-bridge.js`, `native-companion/` | Local UI, HTTP/UDP observation service, runtime SDK/observer, companion window, and diagnostics |

Each workspace keeps its own authority. Travel consumes read-only snapshots from the offline, save, plan, guide, and collection owners. Shared collection updates do not own personal plans. Native observations do not mutate sample progress. The detailed runtime protocol lives in the [native setup documentation](../native-companion/README.md), rather than being duplicated here.

## Verification and finish review

The complete automated run passed **293 top-level Node test entries with zero failures**. The launcher lifecycle entry includes 30 internal assertions; they are not counted a second time. **38 JavaScript modules** across the browser and helper passed syntax checks, **58 local references** in `dist/index.html` resolved, and `git diff --check` passed. See the [full test log](../.impeccable/review/audit-v10/tests.log) and [verification record](../.impeccable/review/audit-v10/verification.md).

The visible browser checks exercised travel cache/save review, an actual offline HTML download, departure and return history, stale preparation after adopting a guide, guide pinning and explicit revision comparison, joining a play-along with a private goal and per-game status, linked shelf/travel-pack creation, and the downloadable companion ZIP. The bounded review of the last 30 console error/warning entries found no application errors after extension-owned entries were excluded.

The final [capture manifest](../.impeccable/review/audit-v10/screenshots.json) contains **five desktop full-page images and five 390 × 844 responsive crops**. All ten were opened and inspected by the root and independent reviewer. The responsive app area is 375px; the guide-reader capture intentionally starts below the first viewport. The first inspection led to one correction batch for horizontal Play hub navigation, semantic page headings, mobile Native bridge access and the distinction between an unverified static server and an actually disconnected helper.

Exactly one [detector run](../.impeccable/review/audit-v10/detector.json) returned **eight advisories and zero primary findings**. Six concern retained shell colors, radius and elevation. The two standalone-export sizes were corrected from 22px/17px to the existing 24px/18px steps; the detector was not rerun. The [fresh independent finish review](../.impeccable/review/audit-v10/finish-review.md) assessed all ten captures and sampled implementation, returned **ship**, and requested **no material fixes**. The [documentation record](../.impeccable/review/audit-v10/documentation.md) records this final handoff. `DESIGN.md`, `.impeccable/design.json` and the artwork provenance manifest remain byte-for-byte unchanged.

### Native transport and archive evidence

Fifteen native tests use actual loopback HTTP and controlled UDP responses for pairing/authentication, observation order, freshness, recovery, capabilities and diagnostics. The C observer compiled against an API-shaped stub; this is not a build against or run inside a physical emulator. The documented CLI started and printed its loopback address and one-use pairing code, then shut down and removed its temporary runtime credential file.

The final deterministic archive contains **82 files**, is **1,733,362 bytes**, and has SHA-256:

`7fb5cfe657871556bfb95f6e27585fdf05bd0e89f83e7ca466e17f9c55e87ef9`

The browser download matched the generated ZIP byte for byte at download time. That check preceded the two offline-export type-size corrections; the final archive was regenerated and verified against current source afterward. A clean extraction started its own helper and returned HTTP 200 for `/bridge/info`, `/`, `/native-bridge.js`, `/play-hub.js` and `/native-companion.html`. The packager verifies required files, path safety, ZIP integrity and every archived byte, excluding downloads, review wrappers, credentials, hidden/cache files and symlinks.

The remote browser could not reach the helper at `127.0.0.1:3217`; retrieval of the browser error page was policy-blocked, and no alternate path was attempted. Accordingly, **complete live-browser pairing remains unverified**, as do physical emulator behavior and cross-platform release support. Physical-device, motion and comprehensive keyboard/accessibility validation were not established by the responsive still captures. No Android executable, signed installer, OS overlay, live community service or official award submission is delivered. The ship disposition concerns prepared source, not deployment.

Run the complete automated suite from the repository root:

```sh
node --test tests/*.test.cjs
```

The recorded checks above are the completed scope. Before a native production release, validate actual browser pairing against the running helper, cooperating emulator integrations, target-device lifecycle behavior and each supported operating system. Controlled transport tests do not establish an accepted RA award or compatibility with every emulator build.

## Sources and retained history

Primary references used by these workflows include the [RetroArch Network Control Interface](https://docs.libretro.com/development/retroarch/network-control-interface/), [rcheevos host integration](https://github.com/RetroAchievements/rcheevos/wiki/rc_client-integration), [RAOfflineProxy caching](https://raofflineproxy.com/caching-games.html), [pending-award recovery](https://raofflineproxy.com/pending-awards.html), the [RetroAchievements FAQ](https://docs.retroachievements.org/general/faq.html), and [Hardcore compliance requirements](https://docs.retroachievements.org/general/hardcore-compliance-requirements.html). The native README links the specific runtime APIs. Guide examples link their official game pages and identify illustrative goal ordering.

The [iteration 9 report](COMPANION-ITERATION-9.md) and [integration proposal](COMPANION-INTEGRATION-9.md) preserve the earlier simulated companion and research boundary. The [iteration 8 report](COMMUNITY-ITERATION-8.md) retains shelf/plan/save research, and the [iteration 6 report](DOCUMENTATION-ITERATION-6.md) retains the 132-document review. Those historical verification records remain specific to their recorded versions.

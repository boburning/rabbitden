# Writing for RAbbitDen

Use clear, direct language for the desktop app, RADen help, and maintained documentation. Explain the current state and the next useful action. Keep the game's personality where it helps; use calm, precise wording for errors, permissions, and recovery.

## Editing reference

The owner requested [STE80 Humanizer](https://github.com/Dodaios/ste80-humanizer) for the prototype and then the implementation repository on **2026-12-03**. This guide applies its **Humanize** mode, using [SKILL.md v4.1.0](https://github.com/Dodaios/ste80-humanizer/blob/dc94757522792c4af70371a81a01465a6079ec28/SKILL.md) and the [STE80 rules](https://github.com/Dodaios/ste80-humanizer/blob/dc94757522792c4af70371a81a01465a6079ec28/references/ste80-rules.md) at commit `dc94757522792c4af70371a81a01465a6079ec28`.

Read that pinned reference when applying the method. These repository rules adapt it to RAbbitDen's product terms and evidence requirements. A future reference update should identify its revision and explain any changed convention in the PR. The method is an editing aid, not an ASD-STE100 certification or a runtime dependency. No installation, automatic updater, model call, or style-checking service is needed.

## Apply two passes

1. Remove stock introductions, inflated claims, repeated conclusions, unnecessary contrasts, and decorative metaphors that obscure the task. Keep specific facts and useful character.
2. Simplify the sentences. Name the actor, use direct verbs and familiar words, and put a condition before the action it controls. Keep one main idea per sentence and one purpose per paragraph.

Use sentence length and vocabulary suggestions as editing prompts. A short label can be a fragment, and a technical term can be the clearest word. Do not enforce word counts, fixed sentence lengths, synonym swaps, or an AI-detection score. Preserve meaning before shortening text.

The relevant reference rules are direct statements and concrete headings (§1–4 and §20), plain words (§12), one idea per sentence and short sentences (S1–2), conditions before actions (S3), explicit actors (S6), direct verbs (S8), consistent terms (S11), and simple punctuation (S15).

## Write for the interaction

| Text                      | Convention                                                                                                                                          |
| ------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| Heading                   | Name the task or state: “Add a folder,” “Scan history,” or “Library could not be loaded.”                                                           |
| Action                    | Name what happens next. Keep the visible label and accessible name aligned. Use the same verb for the same operation.                               |
| Help                      | Explain a requirement or consequence the label does not already cover. Put it beside the relevant choice.                                           |
| Empty state               | Distinguish an empty library, no matches in the current filters, unavailable access, and a failed read. Offer an action the current state supports. |
| Loading                   | Name the operation. Report a count or percentage only when the operation supplies it.                                                               |
| Error                     | State what failed, a known cause when useful, and an available recovery action. Keep usable data visible and describe its freshness accurately.     |
| Success                   | Confirm only the completed operation. A request, preview, connection, or local observation does not establish a later outcome.                      |
| Recovery or replacement   | Name what will change, which copy or workspace is affected, and the actual backup or undo path. Keep required conditions visible.                   |
| Contributor documentation | Lead with the rule or action, then explain its reason and verification boundary. Keep commands exact and examples runnable.                         |

Read the whole interaction before editing a message. Check the branch that displays it and the operation behind its action. If a factual claim is stale, verify the implementation or authoritative source before correcting it; do not infer a new capability from more confident wording.

## Keep product terms consistent

Use [GLOSSARY.md](../GLOSSARY.md) for domain definitions and official RetroAchievements names. The distinctions below guide copy edits.

| Term                                            | Meaning to preserve                                                                                                                                                                                                   |
| ----------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| RAbbitDen / RADen / `raden`                     | Application, CLI name, and command respectively. Keep executable spelling exact.                                                                                                                                      |
| File / copy / game                              | An inventoried file is not automatically an identified game. Use game copy for the tracked identity and local availability for recorded presence. A file fingerprint compares content and does not identify the copy. |
| Folder / workspace                              | A source folder contains inventoried files. A workspace holds application records and preferences. Name interface areas as pages or Studio.                                                                           |
| SHA-256 fingerprint / RetroAchievements hash    | A general file fingerprint does not establish official game identity or compatibility. Describe the actual algorithm and matching evidence when relevant.                                                             |
| Present / Missing                               | Local file observations. Neither label establishes RetroAchievements compatibility or launch readiness.                                                                                                               |
| Casual / Hardcore                               | Player-facing play modes. Preserve technical `softcore` values in external formats. Keep requested mode, observed mode, and the mode used to view progress distinct.                                                  |
| Unlock / achievement / Beat / Complete / Master | Domain terms with specific meanings. Do not replace them merely because a general word list flags them.                                                                                                               |
| Pending / accepted / already recorded / failed  | Different outcomes. Local progress, an empty queue, or a successful connection does not prove server-confirmed credit.                                                                                                |
| Sample / preview / native                       | State which environment supplies the result. Synthetic examples do not establish native access, account data, or real progress.                                                                                       |

Source dates, attribution, uncertainty, and scope belong to the meaning. A captured listing, imported index, current Web API response, and local file check can support different claims. Keep those distinctions in prose.

## Preserve exact material

Edit app-authored display text and maintained explanations. Preserve commands, flags, paths, URLs, identifiers, JSON keys and values, error codes, generated contracts, schemas, and raw third-party diagnostics. An identifier or protocol change requires its own implementation review; it is not a copy edit.

Keep quoted text, source titles, credited game or achievement text, legal notices, and license terms intact. The [prototype archive](research/prototype/ARCHIVE.md) and dated verification records retain their original wording and evidence. Add new guidance or evidence in the maintained owners instead of rewriting history. The [live prototype](https://retroachievements-hub-concept.boburning.chatgpt.site) is a design reference; its features and test results do not establish repository implementation or native qualification.

## Review in proportion to the change

Use the existing [frontend workflow](FRONTEND-GUIDANCE.md), including Impeccable for interface copy. Check the revised text in its surrounding state, with real variables, narrow layouts, and accessible names where affected. Preserve spoiler rules when changing labels. Update existing assertions that depend on changed text, and run the relevant checks. Pure wording changes do not need a new test harness or an exhaustive platform matrix.

Use the existing [independent review contract](DEVELOPMENT.md#independent-agent-review) for consequential changes. This guide does not add a second approval process or alter merge requirements. In the PR, record the affected surfaces, representative before/after wording, the reference rules used, and what was actually checked. Report native or service behavior only when it was exercised.

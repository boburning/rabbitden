# Prototype copy pass

Prepared December 3, 2026 for the existing RAbbitDen prototype. The copy was reviewed against published version 15, commit `61b505476d2c73a66af70c59ebb90b18eab44efc`, then merged onto the published version-16 palette update at `5c50a3723c859c70607a8b3d9bfc34455d09bd29`. Both the palette update and version-15 achievement behavior are retained.

## Editing reference

The user requested [Dodaios/ste80-humanizer](https://github.com/Dodaios/ste80-humanizer). This pass follows [SKILL.md v4.1.0](https://github.com/Dodaios/ste80-humanizer/blob/dc94757522792c4af70371a81a01465a6079ec28/SKILL.md) at commit `dc94757522792c4af70371a81a01465a6079ec28`, with the [STE80 rules](https://github.com/Dodaios/ste80-humanizer/blob/dc94757522792c4af70371a81a01465a6079ec28/references/ste80-rules.md). Its word-swap suggestions were reviewed as context, not applied mechanically.

The two passes remove stock phrasing and then simplify sentence structure. The main rules applied are direct statements and headings (§1–4, §20), plain words (§12), shorter sentences (S1–2), conditions before actions (S3), explicit actors (S6), action verbs (S8), consistent terminology (S11), and simple punctuation (S15).

## Coverage

App-authored display copy changed in 47 JavaScript modules and the HTML description. This includes Home, Library, discovery and comparisons, achievements, goals, session recaps, history, memories, friends, notification previews, compatibility, repair, emulator setup, offline play, travel packs, play guides, play-alongs, saves, workspace transfers, documentation, and Creator Studio. Existing clear labels, fictional game-related voice, source titles, credited material, raw errors, and official terms were retained where appropriate.

The copy pass does not change application logic, route structure, data identifiers, numbers, selectors, component markup, CSS, or artwork. The existing source still defines which prototype actions are simulated and which native companion observations are available. The existing version-15 achievement behavior remains in place.

## Examples

| Previous wording | Revised wording |
| --- | --- |
| Bring your collection together | Add games or a source |
| Let the routine checks happen for you | Automatic checks |
| A little curiosity. A commitment that fits. Something ready for you. | Choose a game that fits your time and setup. |
| A finish worth keeping | Progress and earned history |
| A few good intentions, in your own order. | Your objectives, in the order you choose. |
| Evidence that travels with the draft | Evidence saved with this draft |
| Give this achievement a test story | Add a test scenario |
| Bring the companion to your device | Set up the local companion |
| Correlated outcomes | Matched award outcomes |

## Review decisions

Three agents edited separate areas, then reviewed work they had not authored. All material findings were corrected and checked again. Those corrections preserve filtered-empty-state meaning, reference-only travel packs, archived-document authority, repair-recipe availability, the mode change at launch, and the separate saved copy created by a plan import. A label that promises an actual file transfer was changed to describe planning.

Interface copy keeps pending, accepted, already-recorded, sign-in, failed, and rejected outcomes distinct. It also keeps exact Hardcore/Casual and Beat/Complete/Master meanings. The wording does not promote local observations, sample data, or synthetic Studio checks to official success.

## Verification

- All 210 targeted existing regression checks passed across 17 test files. The run covers achievement criteria and recaps, Home, collections, plans, game state, offline outcomes, travel references, saves, companion UI, guides, play-alongs, Studio, and documentation.
- Existing prose assertions were updated to the new wording. The Home fixture also gained the DOM stubs required by version-15 Home behavior. Its missing-document failure was reproduced on the untouched baseline before repairing the fixture.
- Every changed JavaScript module passed syntax parsing. An AST comparison of all 47 modules found identical code structure after excluding string text. Numbers, operators, state expressions, and function structure are unchanged.
- A comparison of changed string tokens found no changes to markup tags or non-display identifiers. The HTML description was reviewed separately.
- Desktop browser checks covered Home, Library, Discover, Friends & challenges, Play hub, Compatibility, Achievements, Inbox, Emulators, Offline play, Creator Studio, Documentation, Sources & saves, and Settings. All rendered without document-level horizontal overflow. Home and discovery screenshots were inspected.
- The browser console observations contained extension metadata errors; no app-source exception was observed during these checks.
- After integration with the published version-16 palette, all 210 checks passed again and the 47-module AST comparison still found no code-structure changes. The palette metadata, stylesheet, travel-reference styling, and updated design guidance were preserved.
- The integrated Home screen was checked again at desktop width. Home and Discover were also checked in a 390-pixel frame (375-pixel content area with its scrollbar). The revised copy wrapped as expected and neither page had document-level horizontal overflow. This is a browser layout check, not a physical-device test. The temporary review page was removed before packaging.

These checks validate the copy edit and representative browser rendering. They do not establish live RetroAchievements behavior, native emulator operation, or physical-device compatibility.

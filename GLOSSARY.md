# RAbbitDen glossary

RAbbitDen is the application. RADen is its CLI, invoked with `raden`. Official RetroAchievements names take precedence for RA concepts.

RAbbitDen tracks **Game copies** in a **Library** and keeps its records in a **Workspace**. A **Play session** runs a copy of a **Game** and may load its **Achievement sets**.

Definitions cover implemented features and accepted product concepts. [Product scope](docs/PRODUCT-SCOPE.md) and [implementation status](docs/IMPLEMENTATION-STATUS.md) own their requirements and delivery evidence.

## Find a term

- [Core vocabulary](#core-vocabulary)
- [Games and achievement sets](#games-and-achievement-sets)
- [Achievements and progress](#achievements-and-progress)
- [Game files and compatibility](#game-files-and-compatibility)
- [RetroAchievements accounts](#retroachievements-accounts)
- [Emulators and play sessions](#emulators-and-play-sessions)
- [Library and workspace](#library-and-workspace)
- [Saves, travel, and personal plans](#saves-travel-and-personal-plans)
- [Achievement development](#achievement-development)

## Language

### Core vocabulary

**Game**:
A playable title represented in RetroAchievements. Its **Achievement sets** and **Game copies** are separate concepts.
_Avoid_: ROM or copy when referring to the catalog game.

**System**:
The console or other game platform under which RetroAchievements lists a **Game**.
_Distinguish from_: The operating system on which RAbbitDen runs.

**Achievement set**:
A collection of **Achievements** for a **Game**, with any associated **Leaderboards** and **Rich Presence**.
_Also called_: Set, when the context is clear.

**Game file**:
A file containing game content, such as a ROM image or disc image. Its filename alone does not establish file integrity or **Readiness**.

**Game copy**:
A particular instance of game content tracked in a **Workspace**, separate from its catalog **Game**. Its identity can remain recorded when its files are missing or unobserved.
_Also called_: Copy, when the context is clear.
_Avoid_: Local copy as the name of the tracked identity.

**Library**:
The inventory of **Game copies** and **Library roots** tracked in a **Workspace**. It includes unidentified files and copies not currently available locally.

**Library root**:
A registered source under which RAbbitDen tracks **Game copies**, such as a desktop folder or an Android document tree.
_Also called_: Library folder for a desktop source.

**Library entry**:
An inventory record of a file observed under a **Library root**. Pending imported copy identities do not become entries until their files are observed locally.

**Workspace**:
The local collection of RAbbitDen records and preferences used together, including its **Library**, saved metadata, and history. **Game files** and **Saves** are stored separately from these records.

**Play session**:
A particular run of a **Game** in an emulator or standalone integration.

Sources: [How RA Works](https://docs.retroachievements.org/general/how-ra-works.html), [official system names](https://retroachievements.org/), [Game Identification](https://docs.retroachievements.org/developer-docs/game-identification.html), and RAbbitDen's [library scope](docs/PRODUCT-SCOPE.md#local-library-and-collection), [portable library transfer](docs/DEVELOPMENT.md#portable-desktop-library-export-and-binding), and [workspace records](docs/DEVELOPMENT.md#local-workspace-backup).

### Games and achievement sets

**Base set**:
The primary **Achievement set** for a **Game**.
_Also called_: Core set in some official documentation. An **Emulator core** is a different concept.

**Subset**:
An additional **Achievement set** for a **Game**, with challenges beyond its **Base set**. A subset does not necessarily require a patched game.

**Multiset**:
The ability to earn **Achievements** from several **Achievement sets** for one **Game** during the same session.

**Bonus set**:
A **Subset** that adds achievements alongside the **Base set** without requiring its own patched game.

**Challenge set**:
A **Subset** for a particular way of playing that requires the player's opt-in, without requiring its own patched game.

**Specialty set**:
A **Subset** that requires its own patched game and loads with the **Base set** and associated **Bonus sets**.

**Exclusive set**:
An **Achievement set** that loads by itself, without the other sets for the **Game**.

**Achievement Group**:
A named, ordered group of **Achievements** within an official **Achievement set**.
_Distinguish from_: A **Subset** or a player's **Personal plan** chapters.

**Content warning**:
An advisory RetroAchievements associates with a **Game**, such as Mature Content or Photosensitive Epilepsy Warning. It is separate from a player's spoiler preferences.

Sources: [How RA Works](https://docs.retroachievements.org/general/how-ra-works.html), [Multiset and Subset Types](https://docs.retroachievements.org/guidelines/content/subsets.html), [Achievement Groups](https://github.com/RetroAchievements/RAWeb/blob/dc90e4cef79229cb442e015a6a272853cb71b2f8/app/Models/AchievementGroup.php) and [content warnings](https://github.com/RetroAchievements/RAWeb/blob/dc90e4cef79229cb442e015a6a272853cb71b2f8/resources/js/features/games/components/GameContentWarnings/GameContentWarnings.tsx).

### Achievements and progress

**Achievement**:
A defined game challenge with earning conditions, a title, a description, a point value, and an **Achievement badge**.
_Also called_: Cheevo informally. Use Achievement in formal product text.
_Avoid_: Trophy as a replacement for RA's term.

**Achievement unlock**:
The event of a player earning an **Achievement**.
_Also called_: Unlock. Earn and unlock are both valid verbs.

**Achievement badge**:
The image that represents an **Achievement**.
_Distinguish from_: A profile **Game award**.

**Points**:
The point value assigned to an **Achievement**, separate from its rarity-adjusted **RetroPoints**.

**RetroPoints**:
Rarity-adjusted points whose value can change as player activity changes.

**Casual**:
The play mode that permits emulator features restricted in **Hardcore**.
_Former name_: Softcore. Some upstream interfaces retain that name.

**Hardcore**:
The play mode that restricts game-altering emulator features under RetroAchievements rules.

**Progression**:
An **Achievement** type that marks progress required for a **Game**'s **Beaten** milestone.

**Win Condition**:
An **Achievement** type that marks an ending that can satisfy a **Game**'s **Beaten** milestone.

**Missable**:
An **Achievement** type that marks an unlock opportunity a player can miss during a playthrough. [Achievement Set Requirements](https://docs.retroachievements.org/guidelines/content/achievement-set-requirements.html#recommended-but-not-required)

**Beaten**:
The RetroAchievements milestone for satisfying a **Game**'s **Progression** and **Win Condition** requirements.
_Distinguish from_: **Completion**, **Mastery**, or a completed personal checklist.

**Completion**:
Earning every **Achievement** in a set, without requiring every unlock to be in **Hardcore**.
_State label_: Completed.

**Mastery**:
Earning every **Achievement** in a set in **Hardcore**.
_State label_: Mastered.

**Game award**:
A profile award that RetroAchievements grants for game progress, such as **Completion** or **Mastery**.
_Also called_: Badge in the profile-award context.

**User award**:
An award RetroAchievements records for an account. Categories include game milestones, events, playtesting, contributions and other site recognition. Its kind, date and visibility come from the source.

**Event award**:
An award RetroAchievements grants for meeting an event's requirements, sometimes at a specified tier.
_Distinguish from_: A pinned personal goal, an ordinary game unlock or an unsubmitted checklist.

**User game progress**:
Progress reported by RetroAchievements for a **RetroAchievements account** and **Game**, including unlocks and any reported **Game award**. Saved progress describes the source at its retrieval time.

**Leaderboard**:
A ranking of submitted results for a game challenge, such as a score or completion time.

**Leaderboard entry**:
A player's submitted result on a **Leaderboard**.
_Distinguish from_: An **Achievement unlock**.

**Rich Presence**:
A description of the player's current activity in a **Game**, derived from game state.

Sources: [Official glossary](https://docs.retroachievements.org/general/glossary.html), [FAQ](https://docs.retroachievements.org/general/faq.html), [How RA Works](https://docs.retroachievements.org/general/how-ra-works.html), [Progression and Win Condition Guidelines](https://docs.retroachievements.org/guidelines/content/progression-and-win-condition-guidelines.html), [User Game Progress API](https://api-docs.retroachievements.org/v1/get-game-info-and-user-progress.html), [RA award kinds](https://github.com/RetroAchievements/RAWeb/blob/dc90e4cef79229cb442e015a6a272853cb71b2f8/app/Api/V2/UserAwards/UserAwardKind.php), [event awards](https://github.com/RetroAchievements/RAWeb/blob/dc90e4cef79229cb442e015a6a272853cb71b2f8/app/Api/V2/EventAwards/EventAwardResource.php), and [RAbbitDen's progress workflow](docs/DEVELOPMENT.md#read-progress-for-one-retroachievements-game).

### Game files and compatibility

#### Compatibility at a glance

| Term                          | What it describes                                                                                       |
| ----------------------------- | ------------------------------------------------------------------------------------------------------- |
| **Local availability**        | The last recorded presence or absence of a copy at its location.                                        |
| **Listed compatibility**      | A match between observed hash evidence and a captured supported-hash listing.                           |
| **Indexed game**              | The catalog game associated with the hash by the captured game index.                                   |
| **Achievement compatibility** | Evidence connecting the copy to supported content for an achievement set.                               |
| **Readiness**                 | Whether the proposed play session meets its known requirements, including any unresolved prerequisites. |

A listing or game-index match alone does not establish readiness. See the [readiness requirements](docs/PRODUCT-SCOPE.md#compatibility-preparation-and-launch) and [conflict checks](docs/WORKFLOW-CONTRACTS.md#wf-03--player-counts-preferences-and-attributed-context).

**Prepared copy**:
A separate **Game copy** produced by a reviewed preparation or patch operation. Its source copy remains intact.

**File fingerprint**:
A digest of a file's bytes used to compare content and check integrity. It is separate from a **Game copy**'s identity and does not establish **Achievement compatibility**.

**Local availability**:
The last recorded presence or absence of a **Game copy** at its registered location. Imported copy identities have no established availability until their files are observed locally.
_Distinguish from_: **Achievement compatibility** and **Readiness**.

**RA hash**:
The identifier calculated using RetroAchievements' rules for a **System**, which can depend on game data or a filename.
_Also called_: RetroAchievements hash or game hash in RA documentation.
_Distinguish from_: A **File fingerprint**.

**RA hash observation**:
A saved calculation of a **Game copy**'s **RA hash** for a **System**, with evidence of the content and hashing method used. Changes to that content or method can require a fresh observation.

**Source capture**:
Information saved from an external source, together with its origin and capture time. It describes what that source reported then.

**Supported Game Hashes**:
The official game-page listing of supported **RA hashes**. An entry describes hash compatibility, not a downloadable game.

**Supported Game Files**:
The official API documentation name for a game's supported-file records, including **RA hashes** and related metadata.
_Distinguish from_: The website's **Supported Game Hashes** label and the player's **Game copies**.

**Listed compatibility**:
A match between a usable **RA hash observation** and one captured **Supported Game Hashes** listing for the selected **System**.
_Distinguish from_: **Indexed game**, **Achievement compatibility**, and **Readiness**.

**Indexed game**:
The **Game** identified by an **RA hash** match in a captured RetroAchievements game index for the selected **System**.
_Also called_: Owning game in the identification workflow.

**Achievement compatibility**:
Evidence that a **Game copy** matches supported game content for an **Achievement set**.

**Readiness**:
RAbbitDen's assessment of whether a selected **Game copy** meets the known requirements of a requested **Play session**. Unknown prerequisites and unresolved conflicts remain explicit.

Sources: [Game Identification](https://docs.retroachievements.org/developer-docs/game-identification.html), [the Supported Game Hashes page](https://retroachievements.org/game/1/hashes), [Supported Game Files API](https://api-docs.retroachievements.org/v1/get-game-hashes.html), [All System Games and Hashes API](https://api-docs.retroachievements.org/v1/get-game-list.html), and RAbbitDen's [hash-matching workflow](docs/DEVELOPMENT.md#check-a-retroachievements-hash-offline) and [readiness contract](docs/WORKFLOW-CONTRACTS.md#wf-03--player-counts-preferences-and-attributed-context).

### RetroAchievements accounts

**RetroAchievements account**:
A player's identity on RetroAchievements, maintained independently of their current username or display name.
_Also called_: RA account.

**User profile**:
Information RetroAchievements reports for a **RetroAchievements account**, including its display name and **Casual** and **Hardcore** point totals. A saved profile describes that account at its retrieval time.
_Repository wording_: Account profile.

**Selected account**:
The **RetroAchievements account** chosen as a **Workspace**'s default for progress reads and refreshes. Outside a tracked RetroArch session, this selection is separate from emulator sign-in. It is always separate from ownership of the **Web API key**. RAbbitDen starts a tracked session only when the selected account owns the stored token ([ADR 0007](docs/architecture/decisions/0007-tracked-retroarch-sessions.md)).

**Connected account**:
The **RetroAchievements account** that authorized a supported RAbbitDen connection. It can differ from the selected or viewed profile and from the emulator's signed-in account. For a tracked RetroArch session, the connected account is the account whose RetroAchievements token RAbbitDen stores. RAbbitDen requires it to be the selected account.

**OAuth grant**:
Permission an account gives an application to use specified capabilities. The permitted scopes and grant lifetime limit that access; expiry or revocation can end it.

**Web API key**:
A private credential used to request data from the RetroAchievements Web API. Saving the key locally does not establish that it is valid or that an emulator is signed in.

**Set request**:
A request on RetroAchievements for a game to receive an achievement set. A request does not establish a development claim or promise a release.

Sources: [User Profile API](https://api-docs.retroachievements.org/v1/get-user-profile.html), [Web API access](https://api-docs.retroachievements.org/getting-started.html), [Set Requests API](https://api-docs.retroachievements.org/v1/get-user-set-requests.html), and RAbbitDen's [account and session model](docs/INTEGRATIONS.md#account-and-session-model), [access qualification](docs/INTEGRATIONS.md#ra-participation-api-reference--2026-12-05) and [profile workflow](docs/DEVELOPMENT.md#read-a-retroachievements-account-profile).

### Emulators and play sessions

**Emulator core**:
The component in an emulator that runs games for a particular **System**.
_Also called_: Core or libretro core where that interface applies.
_Distinguish from_: A **Base set** and RAbbitDen's shared application core.

**Standalone game**:
A **Game** that runs without an emulator and uses a separate integration to connect to RetroAchievements.
_Distinguish from_: A standalone emulator application.

**Launch mode preference**:
An optional saved **Casual** or **Hardcore** choice for future **Play sessions**, held as a **Workspace** default or a per-**Game** override.
_Distinguish from_: **Requested mode** and **Observed mode** for a particular session.

**Requested sets**:
The **Achievement sets** selected for a **Play session**, using account defaults and any explicit per-game overrides. A local selection does not establish that RetroAchievements saved the preference.

**Loaded sets**:
The **Achievement sets** reported as loaded by the runtime for a **Play session**.
_Distinguish from_: **Requested sets**.

**Requested mode**:
The **Casual** or **Hardcore** mode chosen for a **Play session**.

**Observed mode**:
The mode reported by the running emulator or integration for a **Play session**.
_Distinguish from_: **Requested mode**, which does not establish the running mode.

**Progress view**:
The **Casual** or **Hardcore** progress a player is browsing, independent of the **Requested mode** and **Observed mode**.

**RA-reported playtime**:
The playtime total RetroAchievements reports for an account and **Game**. It is separate from RAbbitDen's measured local **Play sessions**.

**Pending achievement unlock**:
A local record of an achievement event whose acceptance by RetroAchievements remains unresolved.
_Existing wording_: Pending award in RAbbitDen's workflow contracts.

**Confirmed achievement unlock**:
An **Achievement unlock** reported by RetroAchievements for the relevant account and mode.
_Distinguish from_: A local observation, pending record, or personal checklist.

Sources: [Official glossary](https://docs.retroachievements.org/general/glossary.html), [RA player-game data](https://github.com/RetroAchievements/RAWeb/blob/dc90e4cef79229cb442e015a6a272853cb71b2f8/app/Api/V2/PlayerGames/PlayerGameResource.php), [RAbbitDen's account and session model](docs/INTEGRATIONS.md#account-and-session-model), [set preferences](docs/WORKFLOW-CONTRACTS.md#wf-03--player-counts-preferences-and-attributed-context), [the companion observation contract](docs/WORKFLOW-CONTRACTS.md#wf-05--companion-and-native-capability-boundaries), and [saved launch preferences](docs/DEVELOPMENT.md#remember-a-launch-mode).

### Library and workspace

**Storage binding**:
The association between a **Library root** and its location on the current device. A rebind can change that location while preserving root and copy identities.

**Scan attempt**:
One execution of a scan of a **Library root**, with its own outcome and diagnostics.

**Scan report**:
A summary of the observations published by a **Scan attempt**, including whether the traversal was complete. A completed attempt can publish an incomplete report.

**Portable library export**:
A transferable record of desktop **Library root** and **Game copy** identities with relative paths. It excludes game bytes, absolute paths, and local observations.

**Workspace backup**:
A recovery copy of a **Workspace**'s local records, including saved locations and history. It does not contain the game files, saves, or save states those records describe.

**Workspace restore**:
Recovery from a **Workspace backup** into an unused destination.
_Distinguish from_: **Workspace replacement** at an occupied destination.

**Workspace replacement**:
Recovery from a **Workspace backup** into an occupied **Workspace**, replacing its current records.

Sources: RAbbitDen's [scan workflow](docs/DEVELOPMENT.md#durable-scan-attempts), [Android storage boundary](docs/DEVELOPMENT.md#android-retained-storage-feasibility), [portable library transfer](docs/DEVELOPMENT.md#portable-desktop-library-export-and-binding), and [workspace recovery](docs/DEVELOPMENT.md#local-workspace-backup).

### Saves, travel, and personal plans

**Save**:
Progress data written through a **Game**'s own save system.
_Distinguish from_: A **Save state** or **Workspace backup**.

**Save state**:
An emulator's snapshot of a running **Game**.

**Travel pack**:
A group of selected **Games** and their preparation context for travel. Importing that context does not establish local **Readiness**.

**Travel reference export**:
An offline reading copy of a **Travel pack**'s descriptive context. It does not contain game or save bytes.

**Shelf**:
A player's personal organization of **Games**, including their chosen order and notes.
_Distinguish from_: A shared **Play-along collection**.

**Play guide**:
Credited guidance for playing a **Game** or pursuing its **Achievements**, with stated spoiler levels and published revisions.
_Distinguish from_: A player's **Personal plan** and an official **Achievement set**.

**Guide revision**:
A fixed published version of a **Play guide**. A player's selected revision stays fixed until they adopt another one.

**Personal plan**:
A player's local goals, notes, checklists, and play history for a **Game**.
_Distinguish from_: Official achievement progress and a published **Play guide**.

**Blind**:
A player's workspace-wide choice to keep spoilers hidden. Turning it on closes spoilers that are already shown. The player can still open one item deliberately.

**Play-along collection**:
A shared, versioned selection of **Games** that people can pursue together.

**RA checklist**:
A game or achievement list supplied through a RetroAchievements checklist URL, with optional headings and entry order. The named account's sourced progress is separate from that list.

**Collection participation**:
A player's private progress through a selected revision of a **Play-along collection**. It exists independently of its linked personal **Shelf**.

Sources: RAbbitDen's [save continuity](docs/WORKFLOW-CONTRACTS.md#wf-02--optional-remote-library-and-save-continuity), [travel](docs/WORKFLOW-CONTRACTS.md#wf-06--travel-import-departure-and-return), and [guide and collection](docs/WORKFLOW-CONTRACTS.md#wf-07--guide-and-collection-adoption) contracts, plus RA's [game checklist parser](https://github.com/RetroAchievements/RAWeb/blob/dc90e4cef79229cb442e015a6a272853cb71b2f8/app/Community/Actions/BuildGameChecklistAction.php) and [achievement checklist parser](https://github.com/RetroAchievements/RAWeb/blob/dc90e4cef79229cb442e015a6a272853cb71b2f8/app/Community/Actions/BuildAchievementChecklistAction.php).

### Achievement development

**Achievement developer**:
A person who creates **Achievement sets** for RetroAchievements.
_Also called_: Developer in RA's community context.
_Distinguish from_: The original game's developer or a RAbbitDen application developer.

**Achievement logic**:
The memory conditions that define when an **Achievement** is earned.
_Also called_: Achievement code in official documentation.

**Code Notes**:
Descriptions of game-memory locations and values used in achievement development.
_Distinguish from_: Personal play notes or comments in application source code.

**Claim**:
A record in RetroAchievements' Claims System that declares work on an **Achievement set** or set revision.
_Distinguish from_: A local Studio project or a RAbbitDen GitHub issue assignment.

**Want to Develop**:
A RetroAchievements list of games a user is interested in creating achievements for. An entry does not establish a **Claim** or create a local **Studio project**.

**Ticket**:
A RetroAchievements bug report about an **Achievement** or **Leaderboard**.
_Distinguish from_: A RAbbitDen GitHub issue.

**Ticket claim**:
An official assignment to work on a **Ticket**.
_Distinguish from_: A **Claim** for an achievement set or revision.

**Developer Feed**:
RetroAchievements' view of contribution totals and recent player activity for an **Achievement developer**. Its metrics can cover different authored or maintained content and time windows.

**RAbbitDen Studio**:
The part of RAbbitDen used for achievement authoring, validation, evidence, and review handoff.
_Also called_: Creator Studio as a functional label.

**Studio project**:
A local authoring project containing achievement work and its supporting material. It does not itself establish a **Claim** or an official release.

Sources: [Official glossary](https://docs.retroachievements.org/general/glossary.html), [How RA Works](https://docs.retroachievements.org/general/how-ra-works.html), [Code Notes](https://docs.retroachievements.org/guidelines/content/code-notes.html), [Claims System](https://docs.retroachievements.org/guidelines/developers/claims-system.html), [Developer welcome](https://docs.retroachievements.org/developer-docs/developer-welcome.html), [RA ticket resource](https://github.com/RetroAchievements/RAWeb/blob/dc90e4cef79229cb442e015a6a272853cb71b2f8/app/Api/V2/Tickets/TicketResource.php), and RAbbitDen's [creator contract](docs/WORKFLOW-CONTRACTS.md#wf-08--creator-entry-learning-and-evidence) and [participation workflow](docs/WORKFLOW-CONTRACTS.md#wf-13--ra-account-participation-and-support-follow-through).

Sources for ticket claiming and creator feedback: [ticket-claim status](https://github.com/RetroAchievements/RAWeb/blob/dc90e4cef79229cb442e015a6a272853cb71b2f8/app/Platform/Actions/GetTicketClaimStatusAction.php) and [Developer Feed](https://github.com/RetroAchievements/RAWeb/blob/dc90e4cef79229cb442e015a6a272853cb71b2f8/app/Community/Actions/BuildDeveloperFeedDataAction.php).

Official terminology checked on 2026-12-03. Award, account access, set request, Want to Develop and ticket definitions were refined against the dated source review on 2026-12-05. Checklist, group, content warning, ticket-claim, creator-feedback and reported-time definitions follow the December 5 source inventory accepted on December 6.

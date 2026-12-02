# ADR 0006: GPL-3.0-or-later project license

- Date: 2026-12-02
- Status: Accepted by the project owner on 2026-12-02
- Related decisions: D04, D14, D22

## Context

GPL-3.0-or-later was recommended during architecture planning, but the earlier conversation did not finalize the grant. The foundation and conversation audit correctly recorded that choice as pending at the time. During public-repository setup on 2026-12-02, the owner explicitly approved **GPL-3.0-or-later**. This later decision resolves the earlier pending state.

## Decision

Except where a file states otherwise, license RAbbitDen under the GNU General Public License, version 3 or (at the recipient's option) any later version. Use the SPDX identifier **`GPL-3.0-or-later`** in first-party package metadata. The repository's [LICENSE](../../../LICENSE) contains the unmodified GNU GPL version 3 text; the [README grant](../../../README.md#license) specifies the later-version option.

Preserve all existing third-party license notices and provenance. This project choice does not relicense third-party dependencies, copied UI components, tools, or future integrations. Contributions for inclusion use the project license under [CONTRIBUTING.md](../../../CONTRIBUTING.md).

Package publication and release bundling remain disabled until their separate release requirements are met. Review the actual dependency and bundled-artifact graph before distributing releases. RAOfflineProxy and rcheevos must be handled according to their own licenses and the actual integration boundary; do not assume that selecting this project license settles every future distribution question. No spending, store enrollment, signing purchase, or release qualification is implied by this decision.

## Sources

- [RAOfflineProxy license](https://github.com/misantronic/RAOfflineProxy/blob/main/LICENSE)
- [rcheevos license](https://github.com/RetroAchievements/rcheevos/blob/master/LICENSE)

Historical audit records retain the earlier pending state with a pointer to this current decision. The selected distribution and dependency graph still need their own release review.

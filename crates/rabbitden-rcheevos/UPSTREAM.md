# rcheevos source

The `vendor` directory contains selected, unmodified files from the official rcheevos v12.5.0 release. Its source commit is `1433173220a7eaede6a9ed7a18e94117be1821e0`. The SHA-256 of the commit tarball from GitHub is `da635153d2dab228f3a3ef672bae56a7a6e5f57f1aacd420133521c5d3768cec`. The upstream license and notices are in `vendor/LICENSE` and the original source files. [Official release](https://github.com/RetroAchievements/rcheevos/releases/tag/v12.5.0)

RAbbitDen builds the ROM hashing subset with disc, archive, and encrypted formats disabled. The C entry point passes a bounded byte buffer and explicitly selects the upstream NES console ID. The safe Rust entry point bounds the input to the initial conventional iNES cohort. [iNES file format](https://www.nesdev.org/wiki/INES) · [RetroAchievements hashing methods](https://docs.retroachievements.org/developer-docs/game-identification.html)

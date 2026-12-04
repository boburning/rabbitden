# rcheevos source

The `vendor` directory contains selected, unmodified files from the official rcheevos v12.5.0 release. Its source commit is `1433173220a7eaede6a9ed7a18e94117be1821e0`. The SHA-256 of the commit tarball from GitHub is `da635153d2dab228f3a3ef672bae56a7a6e5f57f1aacd420133521c5d3768cec`. The upstream license and notices are in `vendor/LICENSE` and the original source files. [Official release](https://github.com/RetroAchievements/rcheevos/releases/tag/v12.5.0)

RAbbitDen builds the ROM hashing subset with disc, archive, and encrypted formats disabled. The C entry points select the upstream NES, Game Boy, Game Boy Advance, Game Boy Color, Super Nintendo, Mega Drive, and Nintendo 64 console IDs explicitly. Rust checks the input representation before passing the original image to the selected algorithm. A returned hash still needs an authoritative catalog match. It does not establish that an emulator can run the image.

## Representation checks

`VALIDATOR_REVISION` records changes to these checks separately from the upstream `VERSION`.

| Input | Rust checks and upstream behavior |
| --- | --- |
| iNES / NES 2.0 | Require NES magic, a complete recognized header, nonempty declared PRG data, and complete trainer/PRG/CHR areas. NES 2.0 supports extended bank counts and exponent/multiplier lengths. Declared miscellaneous ROMs occupy the remaining bytes. Unrelated header metadata does not block hashing. Upstream skips the 16-byte header and retains trainer and miscellaneous bytes in its input. |
| Game Boy / Game Boy Color | Check the declared ROM length and the selected system's CGB flag. Dual-mode `0x80` images can use either explicit system. Color-only `0xc0` images require Game Boy Color. Length codes `0x00`–`0x08` and the documented legacy `0x52`/`0x53`/`0x54` encodings are accepted. Pan Docs notes that no actual cartridges using the legacy encodings are known. A stale header checksum remains part of the hashed image. |
| Game Boy Advance | Require the `0x96` marker and the complete `0xc0`-byte header. Hash the image without requiring or repairing its complement checksum. A normal 32 MiB image is accepted. |
| Super Nintendo | Require the linear image alignment and a recognized map mode with a plausible reset vector at its corresponding header location. Checks cover LoROM, HiROM, SA-1, S-DD1, SPC7110, ExLoROM and ExHiROM layouts. A mismatched checksum/complement pair does not block hashing. Upstream removes an optional 512-byte copier header. RAbbitDen does not deinterleave or rewrite the image. |
| Mega Drive / Genesis | Require an even-length linear image with a recognized system name and a matching ROM address range. The existing SGDK exception accepts its standard 1 MiB range for smaller images padded to 128 KiB boundaries. Images above 4 MiB, including 5 MiB images, can pass these checks. SMD conversion and other systems such as 32X remain outside this entry point. |
| Nintendo 64 | Require the big-endian `80 37 12 40` signature, four-byte alignment, a complete `0x1000`-byte boot region, and an image no larger than 64 MiB. Archive selection accepts `.z64`. Other byte orders remain unsupported. The pinned Nintendo 64 algorithm receives the unchanged image through its buffer adapter. Rust serializes these calls with a mutex because the upstream adapter uses a shared C input slot. |

Primary format references: [NES 2.0](https://www.nesdev.org/wiki/NES_2.0), [iNES](https://www.nesdev.org/wiki/INES), [Game Boy header](https://github.com/gbdev/pandocs/blob/master/src/The_Cartridge_Header.md), [Game Boy Advance header](https://problemkaputt.de/gbatek.htm#gbacartridgeheader), [SNES header](https://snes.nesdev.org/wiki/ROM_header), [Snes9x mapping checks](https://github.com/snes9xgit/snes9x/blob/master/memmap.cpp), and [Mega Drive header](https://plutiedev.com/rom-header).

## Resource and hash boundaries

The core owns the configurable source and decoded-image budgets. It reports resource failures separately from unsupported or malformed representations. Nintendo 64 retains its existing 64 MiB qualification boundary; raising the core budgets does not broaden that route. The other Rust preflight functions do not impose an upper image-size budget.

Pinned rcheevos limits its generic buffer hash to the first 64 MiB of the algorithm's selected bytes. Its NES and SNES functions first apply their header rules. Preserve those upstream length semantics when recording an RA hash. The source SHA-256 fingerprint covers the complete encoded file independently. [Pinned buffer hash](https://github.com/RetroAchievements/rcheevos/blob/v12.5.0/src/rhash/hash.c) · [Pinned cartridge algorithms](https://github.com/RetroAchievements/rcheevos/blob/v12.5.0/src/rhash/hash_rom.c)

Run `cargo test --locked -p rabbitden-rcheevos` for the synthetic representation and known-digest regressions. Expected digests come from an independent MD5 implementation over the bytes specified by the pinned upstream algorithms. The fixtures contain no game or BIOS data.

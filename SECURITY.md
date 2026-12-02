# Security reporting

RAbbitDen is an early implementation project. It has not published a supported release or established a security-response service-level commitment. The code and dated verification records define the current implementation boundary.

## Report a sensitive finding

Check the repository's [Security page](https://github.com/boburning/rabbitden/security) for a **Report a vulnerability** control. If GitHub private vulnerability reporting is available, use it for sensitive details. This policy does not claim that the feature has been enabled.

If no private reporting route is available, open a [minimal public issue](https://github.com/boburning/rabbitden/issues/new) asking the [repository owner](https://github.com/boburning) to provide a private reporting route. Include only a short, non-sensitive description of the affected area; wait for that route before sending exploit details or private evidence. No separate email address is designated by this policy.

Do not post account tokens, passwords, private keys, user library paths, personal saves, ROMs, or BIOS files in public reports. Use a small synthetic reproduction where possible.

## Useful report information

- Affected commit or build, operating system, and relevant emulator/adapter version.
- The expected boundary and what crossed it.
- Minimal reproduction steps, impact, and any recovery limitation.
- Redacted logs or a synthetic fixture, with no live credentials or copyrighted game files.

Ordinary non-sensitive bugs belong in [Issues](https://github.com/boburning/rabbitden/issues). Security fixes should preserve original files and recovery evidence, avoid exposing private report content, and include meaningful tests for the affected boundary.

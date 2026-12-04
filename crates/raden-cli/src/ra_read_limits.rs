use super::Command;
use clap::Args;
use rabbitden_core::ArchiveReadLimits;

/// Per-command execution budgets. Omitted values use the core's defaults.
#[derive(Args, Default)]
pub(crate) struct RaReadLimitArguments {
    /// Maximum encoded cartridge source size, in MiB.
    #[arg(long, global = true, value_name = "MIB", value_parser = clap::value_parser!(u32).range(1..))]
    ra_source_mib: Option<u32>,
    /// Maximum decoded cartridge size, in MiB.
    #[arg(long, global = true, value_name = "MIB", value_parser = clap::value_parser!(u32).range(1..))]
    ra_decoded_mib: Option<u32>,
    /// Maximum archive metadata size, in KiB (default: 256).
    #[arg(long, global = true, value_name = "KIB", value_parser = clap::value_parser!(u32).range(1..))]
    ra_metadata_kib: Option<u32>,
    /// Maximum archive entry count (default: 4096).
    #[arg(long, global = true, value_name = "COUNT", value_parser = clap::value_parser!(u32).range(1..))]
    ra_archive_entries: Option<u32>,
    /// Maximum 7z decoder dictionary memory, in MiB (default: 64).
    #[arg(long, global = true, value_name = "MIB", value_parser = clap::value_parser!(u32).range(1..))]
    ra_dictionary_mib: Option<u32>,
    /// Maximum expanded 7z solid block size, in MiB.
    #[arg(long, global = true, value_name = "MIB", value_parser = clap::value_parser!(u32).range(1..))]
    ra_block_mib: Option<u32>,
}

impl RaReadLimitArguments {
    pub(crate) fn limits(&self, command: &Command) -> ArchiveReadLimits {
        let defaults = match command {
            Command::ProbeRaHash { system_id, .. } | Command::IdentifyRaCopy { system_id, .. } => {
                ArchiveReadLimits::for_desktop_probe(*system_id)
            }
            _ => ArchiveReadLimits::default(),
        };
        let mib = |value: Option<u32>, default| {
            value.map_or(default, |value| u64::from(value) * 1024 * 1024)
        };
        ArchiveReadLimits {
            source_bytes: mib(self.ra_source_mib, defaults.source_bytes),
            decoded_bytes: mib(self.ra_decoded_mib, defaults.decoded_bytes),
            metadata_bytes: self
                .ra_metadata_kib
                .map_or(defaults.metadata_bytes, |value| u64::from(value) * 1024),
            entries: self.ra_archive_entries.unwrap_or(defaults.entries),
            dictionary_memory_bytes: mib(self.ra_dictionary_mib, defaults.dictionary_memory_bytes),
            expanded_block_bytes: mib(self.ra_block_mib, defaults.expanded_block_bytes),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ds_probe_fills_omitted_limits_from_the_seekable_defaults() {
        let args = RaReadLimitArguments {
            ra_metadata_kib: Some(128),
            ..Default::default()
        };
        let probe = Command::ProbeRaHash {
            copy_id: "copy".into(),
            system_id: 18,
        };
        let identify = Command::IdentifyRaCopy {
            copy_id: "copy".into(),
            system_id: 78,
        };
        let default = ArchiveReadLimits::default();
        for command in [probe, identify] {
            let limits = args.limits(&command);
            assert!(limits.decoded_bytes > default.decoded_bytes);
            assert!(limits.source_bytes > default.source_bytes);
            assert_eq!(limits.metadata_bytes, 128 * 1024);
        }
        assert_eq!(
            args.limits(&Command::Reconcile).decoded_bytes,
            default.decoded_bytes
        );
    }
}

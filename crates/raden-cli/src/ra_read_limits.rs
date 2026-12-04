use clap::Args;
use rabbitden_core::ArchiveReadLimitOverrides;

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
    pub(crate) fn overrides(&self) -> ArchiveReadLimitOverrides {
        let mib = |value: u32| u64::from(value) * 1024 * 1024;
        ArchiveReadLimitOverrides {
            source_bytes: self.ra_source_mib.map(mib),
            decoded_bytes: self.ra_decoded_mib.map(mib),
            metadata_bytes: self.ra_metadata_kib.map(|value| u64::from(value) * 1024),
            entries: self.ra_archive_entries,
            dictionary_memory_bytes: self.ra_dictionary_mib.map(mib),
            expanded_block_bytes: self.ra_block_mib.map(mib),
        }
    }
}

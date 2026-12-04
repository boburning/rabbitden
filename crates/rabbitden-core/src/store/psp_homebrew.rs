use super::ra_identity::probe_source;
use crate::{Error, Library, Result, scanner::read_verified_copy};
use serde::Serialize;
use std::path::Path;

const MAX_PBP_BYTES: usize = 16 * 1024 * 1024;
const PBP_HEADER_BYTES: usize = 40;
const ELF32_HEADER_BYTES: usize = 52;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PspHomebrewInspection {
    pub copy_id: String,
    pub sha256: String,
    pub size_bytes: u64,
}

impl Library {
    /// Verify a local PBP against its latest scan and inspect its executable header.
    pub async fn inspect_psp_homebrew(&self, copy_id: &str) -> Result<PspHomebrewInspection> {
        let (inspection, _) = self.read_psp_homebrew(copy_id).await?;
        Ok(inspection)
    }

    pub(crate) async fn read_psp_homebrew(
        &self,
        copy_id: &str,
    ) -> Result<(PspHomebrewInspection, Vec<u8>)> {
        let mut read = self.pool.acquire().await?;
        let source = probe_source(&mut read, copy_id)
            .await?
            .filter(|source| source.availability == "present")
            .ok_or(Error::InvalidEmulatorContent(
                "Choose a present PSP homebrew copy",
            ))?;
        drop(read);
        let size = u64::try_from(source.size_bytes)
            .map_err(|_| Error::InvalidStoredValue("Negative homebrew size".into()))?;
        if size > MAX_PBP_BYTES as u64
            || !Path::new(&source.relative_path)
                .extension()
                .is_some_and(|value| value.eq_ignore_ascii_case("pbp"))
        {
            return Err(Error::InvalidEmulatorContent(
                "Choose a PSP homebrew PBP of 16 MiB or less",
            ));
        }
        let (source, bytes) = tokio::task::spawn_blocking(move || {
            let bytes = read_verified_copy(
                Path::new(&source.locator),
                Path::new(&source.relative_path),
                size,
                &source.sha256,
                MAX_PBP_BYTES,
            )?
            .ok_or(Error::LibraryChanged)?;
            validate_pbp(&bytes)?;
            Ok::<_, Error>((source, bytes))
        })
        .await??;

        let mut read = self.pool.acquire().await?;
        if probe_source(&mut read, copy_id).await?.as_ref() != Some(&source) {
            return Err(Error::LibraryChanged);
        }
        Ok((
            PspHomebrewInspection {
                copy_id: copy_id.into(),
                sha256: source.sha256,
                size_bytes: size,
            },
            bytes,
        ))
    }
}

fn validate_pbp(bytes: &[u8]) -> Result<()> {
    let invalid = || {
        Error::InvalidEmulatorContent(
            "Choose a PBP with a PSP ELF32 header and an empty data archive",
        )
    };
    let header = bytes.get(..PBP_HEADER_BYTES).ok_or_else(invalid)?;
    if !header.starts_with(b"\0PBP") {
        return Err(invalid());
    }
    let mut previous = PBP_HEADER_BYTES;
    let mut sections = [0; 8];
    for (offset, field) in sections.iter_mut().zip(header[8..].as_chunks::<4>().0) {
        let value = u32::from_le_bytes(*field) as usize;
        if value < previous || value > bytes.len() {
            return Err(invalid());
        }
        *offset = value;
        previous = value;
    }
    // DATA.PSAR can select a different PPSSPP loader, independent of DATA.PSP.
    if sections[7] != bytes.len() {
        return Err(invalid());
    }
    let executable = bytes.get(sections[6]..).ok_or_else(invalid)?;
    if executable.len() < ELF32_HEADER_BYTES
        || !executable.starts_with(b"\x7fELF\x01\x01\x01")
        || executable.get(18..24) != Some(b"\x08\0\x01\0\0\0")
        || executable.get(40..42) != Some(b"\x34\0")
    {
        return Err(invalid());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::validate_pbp;

    #[test]
    fn requires_a_complete_psp_elf_header_and_an_empty_data_archive() {
        let mut bytes = [0_u8; 92];
        bytes[..4].copy_from_slice(b"\0PBP");
        for offset in bytes[8..36].as_chunks_mut::<4>().0 {
            *offset = 40_u32.to_le_bytes();
        }
        bytes[36..40].copy_from_slice(&92_u32.to_le_bytes());
        bytes[40..47].copy_from_slice(b"\x7fELF\x01\x01\x01");
        bytes[58..64].copy_from_slice(b"\x08\0\x01\0\0\0");
        bytes[80..82].copy_from_slice(&52_u16.to_le_bytes());
        assert!(validate_pbp(&bytes).is_ok());

        let mut with_psar = bytes.to_vec();
        with_psar.extend_from_slice(b"NPUM");
        assert!(validate_pbp(&with_psar).is_err());
        let mut short_header = bytes[..60].to_vec();
        short_header[36..40].copy_from_slice(&60_u32.to_le_bytes());
        assert!(validate_pbp(&short_header).is_err());
        bytes[40..44].copy_from_slice(b"~PSP");
        assert!(validate_pbp(&bytes).is_err());
    }
}

pub(super) const PBP_HEADER_BYTES: usize = 40;

/// Read the eight monotonic section offsets from a PBP header.
pub(super) fn pbp_section_offsets(header: &[u8], file_bytes: u64) -> Option<[u64; 8]> {
    let header = header.get(..PBP_HEADER_BYTES)?;
    if !header.starts_with(b"\0PBP") {
        return None;
    }
    let mut previous = PBP_HEADER_BYTES as u64;
    let mut sections = [0; 8];
    for (offset, field) in sections.iter_mut().zip(header[8..].as_chunks::<4>().0) {
        let value = u64::from(u32::from_le_bytes(*field));
        if value < previous || value > file_bytes {
            return None;
        }
        *offset = value;
        previous = value;
    }
    Some(sections)
}

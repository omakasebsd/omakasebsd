use super::{META_BYTES, int, long};

const OPENBSD: [u8; 16] = [
    0xa0, 0xc7, 0x4c, 0x82, 0xa8, 0x36, 0xe3, 0x11, 0x89, 0x0a, 0x95, 0x25, 0x19, 0xad, 0x3f, 0x61,
];
const BAD_GPT: &str = "Invalid OpenBSD GPT";

fn crc32(data: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

pub(super) fn openbsd(
    buffer: &mut [u8; META_BYTES],
    block_size: usize,
    last: u64,
    mut read: impl FnMut(u64, &mut [u8]) -> Result<(), &'static str>,
) -> Result<Option<(u64, u64)>, &'static str> {
    if !matches!(block_size, 512 | 4096) || last < 3 {
        return Ok(None);
    }
    let header = &mut buffer[..block_size];
    read(1, header)?;
    if &header[..8] != b"EFI PART" {
        return Ok(None);
    }
    let size = int(header, 12) as usize;
    let checksum = int(header, 16);
    header[16..20].fill(0);
    let first = long(header, 40);
    let end = long(header, 48);
    let table = long(header, 72);
    let count = int(header, 80) as usize;
    let stride = int(header, 84) as usize;
    let entries_crc = int(header, 88);
    if int(header, 8) != 0x10000
        || !(92..=block_size).contains(&size)
        || crc32(&header[..size]) != checksum
        || long(header, 24) != 1
        || long(header, 32) != last
        || first > end
        || end >= last
        || table < 2
        || stride != 128
        || !(1..=META_BYTES / stride).contains(&count)
    {
        return Err(BAD_GPT);
    }
    let length = count * stride;
    let blocks = length.div_ceil(block_size);
    if table.checked_add(blocks as u64).is_none_or(|limit| limit > first) {
        return Err(BAD_GPT);
    }
    read(table, &mut buffer[..blocks * block_size])?;
    let entries = &buffer[..length];
    if crc32(entries) != entries_crc {
        return Err(BAD_GPT);
    }
    let mut partition = None;
    for entry in entries.chunks_exact(stride) {
        if entry[..16] != OPENBSD {
            continue;
        }
        let base = long(entry, 32);
        let limit = long(entry, 40);
        if base < first || base >= limit || limit > end || partition.is_some() {
            return Err(BAD_GPT);
        }
        partition = Some((base, limit - base + 1));
    }
    Ok(partition)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(block: usize) -> Vec<u8> {
        let mut disk = vec![0; 34 * block];
        let table = &mut disk[2 * block..][..16384];
        let entry = &mut table[128..256];
        entry[..16].copy_from_slice(&OPENBSD);
        entry[32..40].copy_from_slice(&1024u64.to_le_bytes());
        entry[40..48].copy_from_slice(&1048542u64.to_le_bytes());
        let checksum = crc32(table);
        let header = &mut disk[block..][..92];
        header[..8].copy_from_slice(b"EFI PART");
        for (offset, value) in [(8, 65536u32), (12, 92), (24, 1), (32, 1048575), (40, 34),
            (48, 1048542), (72, 2), (80, 128), (84, 128), (88, checksum)] {
            header[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        let sum = crc32(header);
        header[16..20].copy_from_slice(&sum.to_le_bytes());
        disk
    }

    fn scan(disk: &[u8], block: usize) -> Result<Option<(u64, u64)>, &'static str> {
        openbsd(&mut [0; META_BYTES], block, 1048575, |lba, output| {
            let start = lba as usize * block;
            output.copy_from_slice(&disk[start..start + output.len()]);
            Ok(())
        })
    }

    #[test]
    fn whole_disk_without_partition_protocol() {
        assert_eq!(crc32(b"123456789"), 0xcbf43926);
        for block in [512, 4096] {
            let mut disk = image(block);
            assert_eq!(scan(&disk, block), Ok(Some((1024, 1047519))));
            disk[2 * block + 128] ^= 1;
            assert_eq!(scan(&disk, block), Err(BAD_GPT));
            disk[block + 16] ^= 1;
            assert_eq!(scan(&disk, block), Err(BAD_GPT));
            disk[block] = 0;
            assert_eq!(scan(&disk, block), Ok(None));
        }
    }
}

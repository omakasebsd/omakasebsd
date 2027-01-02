use aes::cipher::{BlockCipherDecrypt, KeyInit};
use hmac::{Hmac, Mac};
use md5::{Digest, Md5};
use sha1::Sha1;
use zeroize::{Zeroize, Zeroizing};

mod gpt;

const BAD_LABEL: &str = "Invalid OpenBSD disklabel or RAID bounds";
const BAD_META: &str = "Invalid softraid metadata";
const META_BYTES: usize = 64 * 512;
const DATA_BLOCK: u64 = 528;
const HEADER: usize = 168;
const CHUNK: usize = 92;
const CRYPTO: usize = 2480;
const FS_RAID: u8 = 19;
const BIOC_SCNOAUTOASSEMBLE: u32 = 4;
const BIOC_SCBOOTABLE: u32 = 8;
const BIOC_SDONLINE: u32 = 0;
const BIOC_SDOFFLINE: u32 = 1;
const DISKLABEL_VERSION: u16 = 1;
const INITIAL_CHUNK_CHECKSUM_BYTES: usize = 16;
const REBUILT_CHUNK_CHECKSUM_BYTES: usize = 72;

#[derive(PartialEq, Eq)]
pub struct Volume {
    pub uuid: [u8; 16],
    rounds: u32,
    salt: [u8; 128],
    encrypted: [u8; 2048],
    check: [u8; 20],
}

pub struct Disk {
    pub volume: Volume,
    sectors: [[u8; 512]; 2],
}

impl Disk {
    pub fn unlock(&self, passphrase: &[u8; 64]) -> Result<(), &'static str> {
        let key = self.volume.sector_key(passphrase)?;
        let (first, second) = key.split_first_chunk::<32>().ok_or(BAD_META)?;
        let cipher = xts_mode::Xts128::new(
            aes::Aes256::new(first.into()),
            aes::Aes256::new_from_slice(second).map_err(|_| BAD_META)?,
        );
        let mut sectors = Zeroizing::new(self.sectors);
        for (index, sector) in sectors.iter_mut().enumerate() {
            cipher.decrypt_sector(sector, xts_mode::get_tweak_default(index as u128));
        }
        let label = &sectors[1];
        let count = word(label, 138) as usize;
        let disklabel = int(label, 0) == 0x82564557
            && int(label, 132) == 0x82564557
            && (3..=16).contains(&count)
            && checksum(&label[..148 + count * 16]) == 0;
        let mbr = sectors[0][510..] == [0x55, 0xaa]
            && sectors[0][446..510]
                .as_chunks::<16>()
                .0
                .iter()
                .any(|entry| {
                    matches!(entry[4], 0xa6 | 0xee) && int(entry, 8) != 0 && int(entry, 12) != 0
                });
        if !disklabel && !mbr {
            return Err("Keys valid. Unknown disk layout");
        }
        Ok(())
    }
}

impl Volume {
    fn sector_key(&self, passphrase: &[u8; 64]) -> Result<Zeroizing<[u8; 64]>, &'static str> {
        let mut mask = Zeroizing::new([0u8; 32]);
        let mut scratch = Zeroizing::new([0u8; 32]);
        bcrypt_pbkdf::bcrypt_pbkdf_with_memory(
            passphrase,
            &self.salt,
            self.rounds,
            &mut *mask,
            &mut *scratch,
        )
        .map_err(|_| "Softraid bcrypt failed")?;
        let cipher = aes::Aes256Dec::new((&*mask).into());
        let mut check_key = Sha1::digest(mask.as_slice());
        let mac = <Hmac<Sha1> as KeyInit>::new_from_slice(&check_key);
        check_key[..].zeroize();
        let mut mac = mac.map_err(|_| "Cannot initialize softraid check")?;

        let mut block = Zeroizing::new([0u8; 16]);
        let mut key = Zeroizing::new([0; 64]);
        for (index, encrypted) in self.encrypted.as_chunks::<16>().0.iter().enumerate() {
            block.copy_from_slice(encrypted);
            cipher.decrypt_block((&mut *block).into());
            mac.update(&*block);
            if index < 4 {
                key[index * 16..index * 16 + 16].copy_from_slice(&*block);
            }
        }
        mac.verify_slice(&self.check)
            .map_err(|_| "Softraid disk key check failed")?;
        Ok(key)
    }
}

fn bytes<const N: usize>(data: &[u8], at: usize) -> [u8; N] {
    data[at..at + N].try_into().unwrap()
}
fn word(data: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes(data, at))
}
fn int(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes(data, at))
}
fn long(data: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(bytes(data, at))
}
fn sector(data: &[u8], low: usize, high: usize) -> u64 {
    u64::from(int(data, low)) | (u64::from(word(data, high)) << 32)
}

fn crypto(record: &[u8], uuid: [u8; 16]) -> Result<Volume, &'static str> {
    let rounds = int(record, 2160);
    if int(record, 24) != 2
        || int(record, 28) != 3
        || int(record, 32) != 1
        || int(record, 2408) != 1
        || int(record, 2152) != 140
        || int(record, 2156) != 3
        || !(16..=4096).contains(&rounds)
    {
        return Err("Unsupported softraid encryption or bcrypt parameters");
    }
    Ok(Volume {
        uuid,
        rounds,
        salt: bytes(record, 2164),
        encrypted: bytes(record, 104),
        check: bytes(record, 2416),
    })
}

struct Candidate {
    volume: Volume,
    generation: u64,
    members: u32,
    layout: [u8; 32],
}

fn inspect(
    data: &[u8; META_BYTES],
    expected: &[u8; 16],
    blocks: u64,
    block_size: u32,
    found: &mut Option<Candidate>,
) -> Result<(), &'static str> {
    let uuid = bytes::<16>(data, 16);
    if &uuid != expected {
        return Ok(());
    }
    let count = int(data, 32);
    let id = int(data, 36);
    let options = int(data, 40);
    let size = long(data, 56);
    if long(data, 0) != 0x4d4152436372616d
        || int(data, 8) != 6
        || Md5::digest(&data[..96])[..] != data[96..112]
        || !matches!((int(data, 52), count), (67, 1) | (0x1c, 2..=32))
        || id >= count
        || !(1..=2).contains(&options)
        || int(data, 44) != block_size
        || u64::from(int(data, 148)) != DATA_BLOCK
        || !(u64::from(block_size / 512).max(2)..=32 << 30).contains(&size)
    {
        return Err(BAD_META);
    }
    let flags = int(data, 12);
    if cfg!(feature = "production")
        && (flags & !BIOC_SCNOAUTOASSEMBLE != BIOC_SCBOOTABLE || options != 2)
    {
        return Err("Expected a bootable softraid volume");
    }
    let end = HEADER + count as usize * CHUNK;
    for (index, chunk) in data[HEADER..end].as_chunks::<CHUNK>().0.iter().enumerate() {
        if index as u32 != id && int(chunk, 88) == BIOC_SDOFFLINE && chunk[..88] == [0; 88] {
            continue;
        }
        let capacity = long(chunk, 40);
        let stored = &chunk[72..88];
        let valid = [INITIAL_CHUNK_CHECKSUM_BYTES, REBUILT_CHUNK_CHECKSUM_BYTES]
            .iter()
            .any(|&len| &Md5::digest(&chunk[..len])[..] == stored);
        if !valid
            || int(chunk, 4) != index as u32
            || chunk[56..72] != uuid
            || long(chunk, 48) != size
            || capacity < size
            || (index as u32 == id
                && (capacity > blocks.saturating_sub(DATA_BLOCK)
                    || int(chunk, 88) != BIOC_SDONLINE))
        {
            return Err(BAD_META);
        }
    }
    let mut rest = &data[end..];
    let mut volume = None;
    for _ in 0..options {
        let header = rest.get(..24).ok_or(BAD_META)?;
        let len = int(header, 4) as usize;
        let record = rest.get(..len).filter(|_| len >= 24).ok_or(BAD_META)?;
        let sum = Md5::new()
            .chain_update(&record[..8])
            .chain_update([0; 16])
            .chain_update(&record[24..])
            .finalize();
        if sum[..] != record[8..24] {
            return Err(BAD_META);
        }
        match (int(header, 0), len) {
            (1, CRYPTO) if volume.is_none() => volume = Some(crypto(record, uuid)?),
            (2, 168) => (),
            _ => return Err(BAD_META),
        }
        rest = &rest[len..];
    }
    let volume = volume.ok_or(BAD_META)?;

    let layout = sha2::Sha256::new()
        .chain_update(&data[..36])
        .chain_update(&data[40..96])
        .chain_update(&data[HEADER..end])
        .finalize()
        .into();
    let generation = long(data, 152);
    let bit = 1u32 << id;
    if let Some(prev) = found {
        if prev.members & bit != 0
            || prev.layout != layout
            || prev.generation != generation
            || prev.volume != volume
        {
            return Err("Ambiguous or inconsistent softraid members");
        }
        prev.members |= bit;
    } else {
        *found = Some(Candidate {
            volume,
            generation,
            members: bit,
            layout,
        });
    }
    Ok(())
}

fn checksum(label: &[u8]) -> u16 {
    label
        .as_chunks::<2>()
        .0
        .iter()
        .fold(0, |sum, w| sum ^ word(w, 0))
}

fn raid_partitions(
    label: &[u8; 512],
    base: u64,
    sectors: u64,
    block_size: u32,
    mut visit: impl FnMut(u64, u64) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    let n = word(label, 138) as usize;
    if int(label, 0) != 0x82564557
        || int(label, 132) != 0x82564557
        || word(label, 114) != DISKLABEL_VERSION
        || int(label, 40) != block_size
        || !(3..=16).contains(&n)
        || checksum(&label[..148 + n * 16]) != 0
    {
        return Err(BAD_LABEL);
    }
    let scale = u64::from(block_size / 512);
    for part in label[148..148 + n * 16].as_chunks::<16>().0 {
        if part[12] != FS_RAID {
            continue;
        }
        let start = sector(part, 4, 8).checked_sub(base).ok_or(BAD_LABEL)?;
        let len = sector(part, 0, 10);
        if start.checked_add(len).ok_or(BAD_LABEL)? > sectors
            || len.checked_mul(scale).ok_or(BAD_LABEL)? <= DATA_BLOCK
        {
            return Err(BAD_LABEL);
        }
        let offset = start + 16 / scale;
        let blocks = len * scale;
        visit(offset, blocks)?;
    }
    Ok(())
}

#[cfg(target_os = "uefi")]
pub fn locate(expected: &[u8; 16]) -> Result<Disk, &'static str> {
    use uefi::boot::{self, OpenProtocolAttributes, OpenProtocolParams, SearchType};
    use uefi::proto::media::block::BlockIO;
    #[repr(align(4096))]
    struct Buffer([u8; META_BYTES]);
    let mut buf = Buffer([0; META_BYTES]);
    let mut found = None;
    let mut sectors = [[0; 512]; 2];
    let mut missing = "No readable UEFI disk";
    if *expected == [0; 16] {
        return Err("Invalid softraid UUID");
    }
    let handles = boot::locate_handle_buffer(SearchType::from_proto::<BlockIO>())
        .map_err(|_| "Cannot enumerate UEFI disks")?;
    for &handle in handles.iter() {
        let params = OpenProtocolParams {
            handle,
            agent: boot::image_handle(),
            controller: None,
        };
        let Ok(mut io) = (unsafe {
            boot::open_protocol::<BlockIO>(params, OpenProtocolAttributes::GetProtocol)
        }) else {
            continue;
        };
        let media = io.media();
        let block_size = media.block_size();
        let media_id = media.media_id();
        if !media.is_media_present()
            || media.is_logical_partition()
            || !matches!(block_size, 512 | 4096)
            || media.io_align() > 4096
        {
            continue;
        }
        let last = media.last_block();
        let partition = gpt::openbsd(&mut buf.0, block_size as usize, last, |lba, output| {
            io.read_blocks(media_id, lba, output)
                .map_err(|_| "Cannot read GPT")
        });
        let (base, length) = match partition {
            Ok(Some(bounds)) => bounds,
            Ok(None) => {
                if missing == "No readable UEFI disk" {
                    missing = "No OpenBSD GPT partition";
                }
                continue;
            }
            Err(error) => {
                missing = error;
                continue;
            }
        };
        missing = "No matching softraid volume";
        io.read_blocks(
            media_id,
            base + 512 / u64::from(block_size),
            &mut buf.0[..block_size as usize],
        )
        .map_err(|_| "Cannot read OpenBSD disklabel")?;
        let label = bytes(&buf.0, 512 % block_size as usize);
        raid_partitions(&label, base, length, block_size, |relative, blocks| {
            let lba = base + relative;
            io.read_blocks(media_id, lba, &mut buf.0)
                .map_err(|_| "Cannot read softraid metadata")?;
            let first = found.is_none();
            inspect(&buf.0, expected, blocks, block_size, &mut found)?;
            if first && found.is_some() {
                let data = lba + (DATA_BLOCK - 16) / u64::from(block_size / 512);
                io.read_blocks(media_id, data, &mut buf.0[..1024.max(block_size as usize)])
                    .map_err(|_| "Cannot read encrypted sectors")?;
                sectors[0].copy_from_slice(&buf.0[..512]);
                sectors[1].copy_from_slice(&buf.0[512..1024]);
            }
            Ok(())
        })?;
    }
    found
        .map(|candidate| Disk {
            volume: candidate.volume,
            sectors,
        })
        .ok_or(missing)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(data: &mut [u8], at: usize, value: u32) {
        data[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }

    #[test]
    fn absolute_label_offsets_and_raid_bounds() {
        let mut d = [0u8; 512];
        for at in [0, 132] {
            put(&mut d, at, 0x82564557);
        }
        put(&mut d, 40, 4096);
        put(&mut d, 114, 1);
        put(&mut d, 138, 16);
        put(&mut d, 148, 2000);
        put(&mut d, 152, 110);
        put(&mut d, 156, 1);
        d[160] = 19;
        let sum = checksum(&d[..404]);
        d[136..138].copy_from_slice(&sum.to_le_bytes());
        let base = (1 << 32) + 100;
        let mut reads = vec![];
        raid_partitions(&d, base, 2010, 4096, |lba, len| {
            reads.push((lba, len));
            Ok(())
        })
        .unwrap();
        assert_eq!(reads, [(12, 16000)]);
        assert!(raid_partitions(&d, base, 2009, 4096, |_, _| panic!()).is_err());
        assert!(raid_partitions(&d, base + 11, 2010, 4096, |_, _| panic!()).is_err());
        let mut old = d;
        old[114] = 0;
        old[136] ^= 1;
        assert!(raid_partitions(&old, base, 2010, 4096, |_, _| panic!()).is_err());
        d[136] ^= 1;
        assert!(raid_partitions(&d, base, 2010, 4096, |_, _| panic!()).is_err());
    }

    const UUID: [u8; 16] = [7; 16];
    const OPT: usize = HEADER + 2 * CHUNK;
    fn member(id: u32) -> [u8; META_BYTES] {
        let mut data = [0; META_BYTES];
        data[..8].copy_from_slice(&0x4d4152436372616du64.to_le_bytes());
        data[16..32].copy_from_slice(&UUID);
        for (at, value) in [
            (8, 6),
            (12, BIOC_SCBOOTABLE | BIOC_SCNOAUTOASSEMBLE),
            (32, 2),
            (36, id),
            (40, 2),
            (44, 512),
            (52, 0x1c),
            (56, 1000),
            (148, 528),
            (152, 5),
        ] {
            put(&mut data, at, value);
        }
        let sum = Md5::digest(&data[..96]);
        data[96..112].copy_from_slice(&sum);
        for (index, chunk) in data[HEADER..OPT]
            .as_chunks_mut::<CHUNK>()
            .0
            .iter_mut()
            .enumerate()
        {
            put(chunk, 4, index as u32);
            put(chunk, 40, 1000);
            put(chunk, 48, 1000);
            chunk[56..72].copy_from_slice(&UUID);
            let sum = Md5::digest(&chunk[..16]);
            chunk[72..88].copy_from_slice(&sum);
        }
        let c = &mut data[OPT..OPT + CRYPTO];
        for (at, value) in [
            (0, 1),
            (4, 2480),
            (24, 2),
            (28, 3),
            (32, 1),
            (2152, 140),
            (2156, 3),
            (2160, 16),
            (2408, 1),
        ] {
            put(c, at, value);
        }
        c[2164..2292].fill(b's');
        for (i, byte) in c[104..2152].iter_mut().enumerate() {
            *byte = i as u8;
        }

        c[2416..2436].copy_from_slice(&[
            170, 254, 57, 115, 45, 75, 79, 101, 249, 208, 180, 31, 254, 7, 156, 147, 100, 121, 248,
            50,
        ]);
        let sum = Md5::digest(&*c);
        c[8..24].copy_from_slice(&sum);
        let boot = &mut data[OPT + CRYPTO..OPT + CRYPTO + 168];
        put(boot, 0, 2);
        put(boot, 4, 168);
        let sum = Md5::digest(&*boot);
        boot[8..24].copy_from_slice(&sum);
        data
    }

    #[test]
    fn production_requires_installboot_on_both_sector_sizes() {
        for sector_size in [512, 4096] {
            for flags in [0, 4, 8, 12, 13, 24] {
                let mut data = member(0);
                put(&mut data, 12, flags);
                put(&mut data, 44, sector_size);
                let sum = Md5::digest(&data[..96]);
                data[96..112].copy_from_slice(&sum);
                assert_eq!(
                    inspect(&data, &UUID, 1528, sector_size, &mut None).is_ok(),
                    !cfg!(feature = "production") || matches!(flags, 8 | 12)
                );
                put(&mut data, 40, 1);
                let sum = Md5::digest(&data[..96]);
                data[96..112].copy_from_slice(&sum);
                assert_eq!(
                    inspect(&data, &UUID, 1528, sector_size, &mut None).is_ok(),
                    !cfg!(feature = "production")
                );
            }
        }
    }

    #[test]
    fn verifies_native_key_check_and_rejects_wrong_passphrase() {
        let mut found = None;
        inspect(&member(0), &UUID, 1528, 512, &mut found).unwrap();
        let volume = found.unwrap().volume;
        let key = volume.sector_key(&[b'a'; 64]).unwrap();
        let cipher = xts_mode::Xts128::new(
            aes::Aes256::new_from_slice(&key[..32]).unwrap(),
            aes::Aes256::new_from_slice(&key[32..]).unwrap(),
        );
        let mut disk = Disk {
            volume,
            sectors: [[0; 512]; 2],
        };
        let label = &mut disk.sectors[1];
        put(label, 0, 0x82564557);
        put(label, 132, 0x82564557);
        put(label, 138, 16);
        let sum = checksum(&label[..404]);
        label[136..138].copy_from_slice(&sum.to_le_bytes());
        cipher.encrypt_sector(label, xts_mode::get_tweak_default(1));
        disk.unlock(&[b'a'; 64]).unwrap();
        assert!(disk.unlock(&[b'b'; 64]).is_err());
        disk.sectors[1][0] ^= 1;
        assert_eq!(
            disk.unlock(&[b'a'; 64]),
            Err("Keys valid. Unknown disk layout")
        );
    }

    #[test]
    fn single_crypto_with_boot_option_matches_only_its_array_uuid() {
        let mut data = member(0);
        put(&mut data, 32, 1);
        put(&mut data, 40, 2);
        put(&mut data, 52, u32::from(b'C'));
        let sum = Md5::digest(&data[..96]);
        data[96..112].copy_from_slice(&sum);
        let start = HEADER + CHUNK;
        data.copy_within(OPT..OPT + CRYPTO, start + 168);
        let boot = &mut data[start..start + 168];
        boot.fill(0);
        put(boot, 0, 2);
        put(boot, 4, 168);
        let sum = Md5::digest(&*boot);
        boot[8..24].copy_from_slice(&sum);
        let mut found = None;
        inspect(&data, &[8; 16], 1528, 512, &mut found).unwrap();
        assert!(found.is_none());
        inspect(&data, &UUID, 1528, 512, &mut found).unwrap();
        assert_eq!(found.as_ref().unwrap().volume.uuid, UUID);
        assert!(inspect(&data, &UUID, 1528, 512, &mut found).is_err());
        data[HEADER + 56] ^= 1;
        assert!(inspect(&data, &UUID, 1528, 512, &mut None).is_err());
    }

    #[test]
    fn either_surviving_mirror_member_after_degraded_assembly() {
        for id in [0, 1] {
            let mut data = member(id);
            let missing = HEADER + (1 - id as usize) * CHUNK;
            data[missing..missing + CHUNK].fill(0);
            put(&mut data, missing + 88, BIOC_SDOFFLINE);
            let mut found = None;
            inspect(&data, &UUID, 1528, 512, &mut found).unwrap();
            assert_eq!(found.unwrap().members, 1 << id);
            data[missing] = 1;
            assert!(inspect(&data, &UUID, 1528, 512, &mut None).is_err());
            data[missing] = 0;
            let own = HEADER + id as usize * CHUNK;
            data[own..own + CHUNK].fill(0);
            put(&mut data, own + 88, BIOC_SDOFFLINE);
            assert!(inspect(&data, &UUID, 1528, 512, &mut None).is_err());
        }
    }

    #[test]
    fn unique_matching_mirror_only() {
        let mut found = None;
        inspect(&member(0), &[8; 16], 1528, 512, &mut found).unwrap();
        assert!(found.is_none());
        inspect(&member(0), &UUID, 1528, 512, &mut found).unwrap();
        let mut other = member(1);
        other[152] ^= 1;
        assert!(inspect(&other, &UUID, 1528, 512, &mut found).is_err());
        inspect(&member(1), &UUID, 1528, 512, &mut found).unwrap();
        assert!(inspect(&member(1), &UUID, 1528, 512, &mut found).is_err());
    }

    #[test]
    fn corrupt_checksums_lengths_and_bounds() {
        for at in [96, HEADER + 72, HEADER + 88, OPT + 8, OPT + 5, OPT + 104] {
            let mut bad = member(0);
            bad[at] ^= 0xff;
            assert!(inspect(&bad, &UUID, 1528, 512, &mut None).is_err());
        }
        assert!(inspect(&member(2), &UUID, 1528, 512, &mut None).is_err());
        assert!(inspect(&member(1), &UUID, 1527, 512, &mut None).is_err());
    }
}

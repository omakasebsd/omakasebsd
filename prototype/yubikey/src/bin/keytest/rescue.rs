use super::{Device, DiskSecret, Pair, Result};
use std::ffi::{c_int, c_void};
use std::fs::{File, OpenOptions};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileExt, FileTypeExt, MetadataExt, OpenOptionsExt};
use zeroize::Zeroizing;

const BIOC_SCDEVT: u32 = 2;
const BIOC_SCNOAUTOASSEMBLE: u32 = 4;
const BIOC_SOIN: u32 = 1;
const O_NOFOLLOW: i32 = 0x100;
const META_OFFSET: u64 = 16 * 512;
type Metadata = [u8; 4096];
const CRYPTO: usize = 168 + 92;
const HINT: usize = CRYPTO + 104 + 32 * 64;
const HINT_SIZE: usize = 140;

#[link(name = "util")]
unsafe extern "C" {
    fn bcrypt_pbkdf(
        pass: *const u8,
        len: usize,
        salt: *const u8,
        salt_len: usize,
        key: *mut u8,
        key_len: usize,
        rounds: u32,
    ) -> c_int;
    fn ioctl(fd: c_int, request: usize, ...) -> c_int;
    fn sysctl(
        name: *const c_int,
        count: u32,
        old: *mut u8,
        len: *mut usize,
        new: *mut c_void,
        new_len: usize,
    ) -> c_int;
    fn MD5Init(ctx: *mut [u64; 11]);
    fn MD5Update(ctx: *mut [u64; 11], data: *const u8, len: usize);
    fn MD5Final(out: *mut u8, ctx: *mut [u64; 11]);
}

#[link(name = "crypto")]
unsafe extern "C" {
    fn AES_set_decrypt_key(key: *const u8, bits: i32, schedule: *mut u32) -> i32;
    fn AES_decrypt(input: *const u8, output: *mut u8, schedule: *const u32);
    fn SHA1(input: *const u8, len: usize, output: *mut u8) -> *mut u8;
    fn EVP_sha1() -> *const c_void;
    fn HMAC(
        md: *const c_void,
        key: *const u8,
        key_len: i32,
        data: *const u8,
        len: usize,
        output: *mut u8,
        out_len: *mut u32,
    ) -> *mut u8;
    fn timingsafe_bcmp(a: *const u8, b: *const u8, len: usize) -> i32;
}

pub(super) fn check_release() -> Result<()> {
    let mut release = [0; 4];
    let mut len = release.len();
    if unsafe {
        sysctl(
            [1, 2].as_ptr(),
            2,
            release.as_mut_ptr(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    } != 0
        || &release != b"8.0\0"
    {
        return Err("Requires the OpenBSD 8.0 kernel".into());
    }
    Ok(())
}

fn checksum(bytes: &[u8]) -> [u8; 16] {
    let mut ctx = [0; 11];
    let mut out = [0; 16];
    unsafe {
        MD5Init(&mut ctx);
        MD5Update(&mut ctx, bytes.as_ptr(), bytes.len());
        MD5Final(out.as_mut_ptr(), &mut ctx);
    }
    out
}

fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn volume(meta: &Metadata) -> Result<[u8; 16]> {
    if word(meta, 44) != 512 || word(meta, HINT + 8) > 1024 {
        return Err("Expected 512-byte sectors and at most 1024 bcrypt rounds".into());
    }
    native_volume(meta, 1, 0)
}

fn native_volume(meta: &Metadata, members: usize, index: usize) -> Result<[u8; 16]> {
    let uuid: [u8; 16] = meta[16..32].try_into().unwrap();
    if meta[..8] != 0x4d4152436372616du64.to_le_bytes()
        || word(meta, 8) != 6
        || word(meta, 12) & !BIOC_SCNOAUTOASSEMBLE != 0
        || word(meta, 32) != members as u32
        || word(meta, 36) != index as u32
        || word(meta, 40) != 1
        || !matches!(word(meta, 44), 512 | 4096)
        || word(meta, 52) != if members == 1 { u32::from(b'C') } else { 0x1c }
        || meta[96..112] != checksum(&meta[..96])
        || word(meta, 148) != 528
    {
        return Err("Unexpected native v6 encrypted volume metadata".into());
    }
    for i in 0..members {
        let chunk = &meta[168 + i * 92..];
        if chunk[72..88] != checksum(&chunk[..16])
            || word(chunk, 4) != i as u32
            || chunk[56..72] != uuid
            || word(chunk, 88) != 0
        {
            return Err("Damaged or offline softraid member".into());
        }
    }
    if uuid == [0; 16] {
        return Err("Test volume UUID or generation mismatch".into());
    }
    let mut option = [0; 2480];
    let start = 168 + members * 92;
    option.copy_from_slice(&meta[start..start + 2480]);
    option[8..24].fill(0);
    if word(&option, 0) != 1
        || word(&option, 4) != 2480
        || meta[start + 8..start + 24] != checksum(&option)
        || word(&option, 24) != 2
        || word(&option, 28) != 3
        || word(&option, 32) != 1
        || word(&option, 2408) != 1
        || word(&option, HINT - CRYPTO) != HINT_SIZE as u32
        || word(&option, HINT - CRYPTO + 4) != 3
        || !(16..=4096).contains(&word(&option, HINT - CRYPTO + 8))
    {
        return Err("Unsupported or damaged crypto metadata or bcrypt hint".into());
    }
    Ok(uuid)
}

fn created_volume(meta: &Metadata, members: usize, index: usize) -> Result<[u8; 16]> {
    if word(meta, 12) != BIOC_SCNOAUTOASSEMBLE {
        return Err("Expected passphrase volume flags before installboot".into());
    }
    native_volume(meta, members, index)
}

pub(super) fn created(chunks: &[String], secret: DiskSecret) -> Result<[u8; 16]> {
    let mut first = [0; 4096];
    let mut volume = [0; 16];
    for (index, name) in chunks.iter().enumerate() {
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(O_NOFOLLOW)
            .open(format!("/dev/r{name}"))
            .map_err(|_| "Cannot open raw softraid member")?;
        let mut meta = [0; 4096];
        file.read_exact_at(&mut meta, META_OFFSET)
            .map_err(|_| "Cannot read softraid metadata")?;
        let id = created_volume(&meta, chunks.len(), index)?;
        let start = 168 + chunks.len() * 92;
        if index == 0 {
            volume = id;
            first[CRYPTO..CRYPTO + 2480].copy_from_slice(&meta[start..start + 2480]);
        } else if id != volume || first[CRYPTO..CRYPTO + 2480] != meta[start..start + 2480] {
            return Err("Softraid members disagree".into());
        }
    }
    let mut key = Zeroizing::new([0; 180]);
    secret.unlock(|pass| derive(pass, &first, &mut key))?;
    Ok(volume)
}

fn validate(meta: &Metadata, expected: &[u8; 16], generation: u64) -> Result<[u8; 16]> {
    let uuid = volume(meta)?;
    if &uuid != expected || generation != 1 {
        return Err("Test volume UUID or generation mismatch".into());
    }
    Ok(uuid)
}

fn allow_assembly(meta: &Metadata) -> Result<()> {
    if word(meta, 12) != 0 {
        return Err(
            "Refusing to change noautoassemble; use verify-vnd for read-only verification".into(),
        );
    }
    Ok(())
}

fn unit(target: &str) -> Result<u32> {
    match target.strip_prefix("/dev/vnd").map(str::as_bytes) {
        Some([n @ b'0'..=b'3', b'a']) => Ok(u32::from(n - b'0')),
        _ => Err("Expected a disposable /dev/vnd0a through /dev/vnd3a".into()),
    }
}

fn read(file: &File) -> Result<Metadata> {
    const DIOCGDINFO: usize = 0x40006465 | (1172 << 16);
    let mut label = [0u8; 1172];
    if unsafe { ioctl(file.as_raw_fd(), DIOCGDINFO, label.as_mut_ptr()) } != 0
        || word(&label, 40) != 512
        || label[160] != 19
        || label[158..160] != [0, 0]
        || !(529..=2_097_152).contains(&word(&label, 148))
    {
        return Err("Expected a small disposable RAID partition (at most 1 GiB)".into());
    }
    let mut meta = [0; 4096];
    file.read_exact_at(&mut meta, META_OFFSET)
        .map_err(|_| "Cannot read vnd metadata")?;
    let size = u64::from(word(&label, 148) - 528).to_le_bytes();
    if meta[56..64] != size || meta[208..216] != size || meta[216..224] != size {
        return Err("Softraid size does not match vnd partition".into());
    }
    Ok(meta)
}

#[repr(C)]
#[derive(Default)]
struct Message {
    kind: i32,
    text: [u32; 32],
}

#[repr(C)]
#[derive(Default)]
struct Bio {
    cookie: *mut c_void,
    controller: [u8; 16],
    status: i32,
    count: i32,
    messages: [Message; 5],
}

#[repr(C)]
struct Locate {
    bio: Bio,
    name: *const u8,
}

#[repr(C)]
struct Assemble {
    bio: Bio,
    devices: *const i32,
    length: u16,
    key_disk: i32,
    level: u16,
    flags: u32,
    opaque_size: u32,
    direction: u32,
    opaque_status: u32,
    opaque: *mut u8,
}

const _: () = assert!(size_of::<Locate>() == 704 && size_of::<Assemble>() == 744);
const BIOCLOCATE: usize = 0xc0004200 | (size_of::<Locate>() << 16);
const BIOCCREATERAID: usize = 0xc0004226 | (size_of::<Assemble>() << 16);

fn assemble(bio: &File, device: i32, key: &mut [u8; 180]) -> Result<()> {
    let mut locate = Locate {
        bio: Bio::default(),
        name: c"softraid0".as_ptr().cast(),
    };
    if unsafe { ioctl(bio.as_raw_fd(), BIOCLOCATE, &mut locate as *mut Locate) } != 0
        || locate.bio.cookie.is_null()
    {
        return Err("Cannot locate softraid0".into());
    }
    let mut request = Assemble {
        bio: Bio {
            cookie: locate.bio.cookie,
            ..Bio::default()
        },
        devices: &device,
        length: 4,
        key_disk: -1,
        level: b'C' as u16,
        flags: BIOC_SCDEVT,
        opaque_size: key.len() as u32,
        direction: BIOC_SOIN,
        opaque_status: 0,
        opaque: key.as_mut_ptr(),
    };
    if unsafe {
        ioctl(
            bio.as_raw_fd(),
            BIOCCREATERAID,
            &mut request as *mut Assemble,
        )
    } != 0
        || request.bio.status != 1
        || request.opaque_status != 1
    {
        return Err("Softraid did not confirm assembly; check system state before retrying".into());
    }
    Ok(())
}

fn check_key(meta: &Metadata, mask: &[u8; 32]) -> bool {
    let mut schedule = Zeroizing::new([0u32; 61]);
    let mut keys = Zeroizing::new([0u8; 2048]);
    let mut check = Zeroizing::new([0u8; 20]);
    let mut mac = Zeroizing::new([0u8; 20]);
    let mut len = 0;
    unsafe {
        let sha1 = EVP_sha1();
        if sha1.is_null()
            || AES_set_decrypt_key(mask.as_ptr(), 256, schedule.as_mut_ptr()) != 0
            || SHA1(mask.as_ptr(), mask.len(), check.as_mut_ptr()).is_null()
        {
            return false;
        }
        for (block, plain) in meta[CRYPTO + 104..HINT]
            .as_chunks::<16>()
            .0
            .iter()
            .zip(keys.as_chunks_mut::<16>().0)
        {
            AES_decrypt(block.as_ptr(), plain.as_mut_ptr(), schedule.as_ptr());
        }
        !HMAC(
            sha1,
            check.as_ptr(),
            20,
            keys.as_ptr(),
            keys.len(),
            mac.as_mut_ptr(),
            &mut len,
        )
        .is_null()
            && len == 20
            && timingsafe_bcmp(mac.as_ptr(), meta[CRYPTO + 2416..].as_ptr(), 20) == 0
    }
}

fn derive(
    pass: &[u8; 64],
    meta: &Metadata,
    key: &mut [u8; 180],
) -> std::result::Result<(), &'static str> {
    key[..4].copy_from_slice(&180u32.to_ne_bytes());
    key[4..8].copy_from_slice(&1u32.to_ne_bytes());
    let salt = &meta[HINT + 12..HINT + HINT_SIZE];
    let mask: &mut [u8; 32] = (&mut key[8..40]).try_into().unwrap();
    if unsafe {
        bcrypt_pbkdf(
            pass.as_ptr(),
            pass.len(),
            salt.as_ptr(),
            salt.len(),
            mask.as_mut_ptr(),
            mask.len(),
            word(meta, HINT + 8),
        )
    } != 0
        || !check_key(meta, mask)
    {
        return Err("Softraid key verification failed");
    }
    Ok(())
}

fn open(target: &str) -> Result<(File, i32, Metadata)> {
    let unit = unit(target)?;
    check_release()?;
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(O_NOFOLLOW)
        .open(format!("/dev/rvnd{unit}a"))
        .map_err(|_| "Cannot open raw vnd partition")?;
    let stat = file
        .metadata()
        .map_err(|_| "Cannot identify vnd partition")?;
    let minor = unit * 64;
    if !stat.file_type().is_char_device() || stat.rdev() != u64::from((41 << 8) | minor) {
        return Err("Not the requested vnd device".into());
    }
    let meta = read(&file)?;
    Ok((file, ((14 << 8) | minor) as i32, meta))
}

pub(super) fn existing(target: &str) -> Result<([u8; 16], DiskSecret)> {
    let (file, _, meta) = open(target)?;
    let uuid = volume(&meta)?;
    let mut input = Zeroizing::new([0u8; 66]);
    if unsafe {
        super::readpassphrase(
            c"Existing disposable volume passphrase: ".as_ptr(),
            input.as_mut_ptr().cast(),
            input.len(),
            2,
        )
    }
    .is_null()
    {
        return Err("A local terminal is required".into());
    }
    let pass = std::ffi::CStr::from_bytes_until_nul(&*input)
        .map_err(|_| "Invalid passphrase")?
        .to_bytes();
    let secret = DiskSecret::from_passphrase(pass)
        .map_err(|_| "Expected exactly 64 lowercase hex characters")?;
    let mut key = Zeroizing::new([0; 180]);
    derive(
        pass.try_into().map_err(|_| "Invalid length")?,
        &meta,
        &mut key,
    )?;
    drop(input);
    drop(key);
    if read(&file)? != meta {
        return Err("Test metadata changed; refusing enrollment".into());
    }
    Ok((uuid, secret))
}

pub(super) fn unlock(path: &str, pair: &Pair<'_>, target: &str, attach: bool) -> Result<()> {
    let (file, device, meta) = open(target)?;
    let record = &pair.records()[0];
    let uuid = validate(&meta, &record.volume, record.generation)?;
    let bio = if attach {
        allow_assembly(&meta)?;
        eprintln!("Test only: assembling {target} updates native softraid metadata.");
        Some(
            OpenOptions::new()
                .read(true)
                .write(true)
                .custom_flags(O_NOFOLLOW)
                .open("/dev/bio")
                .map_err(|_| "Cannot open /dev/bio")?,
        )
    } else {
        None
    };
    let secret = Device::open(path)?.unlock_pair(pair, &uuid)?;
    let mut key = Zeroizing::new([0; 180]);
    secret.unlock(|pass| derive(pass, &meta, &mut key))?;
    if read(&file)? != meta {
        return Err("Test metadata changed; refusing assembly".into());
    }
    let Some(bio) = bio else {
        drop(key);
        println!("Softraid disk key verified. No assembly requested.");
        return Ok(());
    };
    assemble(&bio, device, &mut key)?;
    drop(key);
    println!("Softraid confirmed test volume assembly. No filesystem mounted.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disposable_targets_only() {
        assert_eq!(unit("/dev/vnd3a"), Ok(3));
        for path in [
            "/dev/sd0a",
            "/dev/rvnd0a",
            "/dev/vnd0c",
            "/dev/vnd4a",
            "/dev/vnd00a",
            "/dev/vnd0a,/dev/sd0a",
            "vnd0a",
        ] {
            assert!(unit(path).is_err());
        }
    }

    fn fixture() -> Metadata {
        let mut meta = [0; 4096];
        meta[..8].copy_from_slice(b"marcCRAM");
        meta[16..32].fill(5);
        meta[224..240].fill(5);
        for (offset, value) in [
            (8, 6u32),
            (12, 4),
            (32, 1),
            (40, 1),
            (44, 512),
            (52, 67),
            (148, 528),
            (260, 1),
            (264, 2480),
            (284, 2),
            (288, 3),
            (292, 1),
            (2412, 140),
            (2416, 3),
            (2420, 16),
            (2668, 1),
        ] {
            meta[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        let digest = checksum(&meta[168..184]);
        meta[240..256].copy_from_slice(&digest);
        let digest = checksum(&meta[..96]);
        meta[96..112].copy_from_slice(&digest);
        let digest = checksum(&meta[260..2740]);
        meta[268..284].copy_from_slice(&digest);
        meta
    }

    #[test]
    fn new_volume_flags_and_rounds_match_bioctl_and_loader() {
        let mut meta = fixture();
        for flags in [0, 4, 8, 12] {
            meta[12] = flags;
            let header = checksum(&meta[..96]);
            meta[96..112].copy_from_slice(&header);
            assert_eq!(created_volume(&meta, 1, 0).is_ok(), flags == 4);
        }
        for rounds in [15u32, 16, 1024, 4096, 4097] {
            let mut meta = fixture();
            meta[HINT + 8..HINT + 12].copy_from_slice(&rounds.to_le_bytes());
            meta[268..284].fill(0);
            let digest = checksum(&meta[260..2740]);
            meta[268..284].copy_from_slice(&digest);
            assert_eq!(
                created_volume(&meta, 1, 0).is_ok(),
                (16..=4096).contains(&rounds)
            );
            assert_eq!(volume(&meta).is_ok(), (16..=1024).contains(&rounds));
        }
    }

    #[test]
    fn mirror_requires_both_online_members_and_the_right_slot() {
        let mut meta = fixture();
        meta.copy_within(260..2740, 352);
        meta.copy_within(168..260, 260);
        meta[264] = 1;
        meta[32] = 2;
        meta[52] = 0x1c;
        let checksum2 = checksum(&meta[260..276]);
        meta[332..348].copy_from_slice(&checksum2);
        for index in 0..2 {
            meta[36] = index as u8;
            let header = checksum(&meta[..96]);
            meta[96..112].copy_from_slice(&header);
            assert_eq!(created_volume(&meta, 2, index), Ok([5; 16]));
            assert!(native_volume(&meta, 2, 1 - index).is_err());
            assert!(volume(&meta).is_err());
            for offset in [224, 256, 316, 348, 360] {
                let mut bad = meta;
                bad[offset] ^= 1;
                assert!(native_volume(&bad, 2, index).is_err());
            }
        }
    }

    #[test]
    fn native_key_check_on_synthetic_blocks() {
        let mut meta = fixture();
        meta[2676..2696].copy_from_slice(&[
            249, 192, 74, 9, 209, 40, 226, 184, 39, 118, 193, 5, 39, 169, 119, 126, 143, 131, 213,
            241,
        ]);
        assert!(check_key(&meta, &[0; 32]));
        assert!(!check_key(&meta, &[1; 32]));
        meta[364] ^= 1;
        assert!(!check_key(&meta, &[0; 32]));
    }

    #[test]
    fn reject_unbound_or_damaged_metadata() {
        let meta = fixture();
        assert!(allow_assembly(&meta).is_err());
        assert_eq!(validate(&meta, &[5; 16], 1), Ok([5; 16]));
        assert!(validate(&meta, &[6; 16], 1).is_err());
        assert!(validate(&meta, &[5; 16], 2).is_err());
        assert!(validate(&[0; 4096], &[5; 16], 1).is_err());
        for offset in [
            0, 8, 32, 40, 52, 96, 148, 224, 240, 256, 260, 264, 268, 288, 2416, 2420, 2440,
        ] {
            let mut bad = meta;
            bad[offset] ^= 1;
            assert!(validate(&bad, &[5; 16], 1).is_err());
        }
    }
}

use super::*;
use std::mem::{offset_of, zeroed};

#[no_mangle]
unsafe extern "C" fn test_alloc(size: u32) -> *mut u8 {
    std::alloc::alloc(std::alloc::Layout::from_size_align(size as usize, 8).unwrap())
}
#[no_mangle]
unsafe extern "C" fn test_free(p: *mut u8, size: u32) {
    std::alloc::dealloc(
        p,
        std::alloc::Layout::from_size_align(size as usize, 8).unwrap(),
    );
}
extern "C" {
    fn bcrypt_pbkdf(
        p: *const u8,
        n: usize,
        salt: *const u8,
        s: usize,
        k: *mut u8,
        l: usize,
        rounds: u32,
    ) -> i32;
    fn sr_crypto_calculate_check_hmac_sha1(
        mask: *const u8,
        n: i32,
        keys: *const u8,
        l: i32,
        digest: *mut u8,
    );
    fn rijndael_set_key(ctx: *mut u32, key: *const u8, bits: i32) -> i32;
    fn rijndael_decrypt(ctx: *mut u32, input: *const u8, output: *mut u8);
}

#[test]
fn native_handoff() {
    assert_eq!(offset_of!(Volume, unit), 68);
    assert_eq!(offset_of!(Volume, next), 120);
    assert_eq!(offset_of!(LoadedImage, data), 56);
    unsafe {
        let mut wire = [7u8; 80];
        wire[16..].copy_from_slice(&b"0123456789abcdef".repeat(4));
        let mut record = [0u32; 620];
        for (offset, value) in [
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
            record[offset / 4] = value;
        }
        let mut mask = [0u8; 32];
        let mut ctx = [0u32; 122];
        let mut keys = [0u8; 2048];
        assert_eq!(
            bcrypt_pbkdf(
                wire[16..].as_ptr(),
                64,
                [0; 128].as_ptr(),
                128,
                mask.as_mut_ptr(),
                32,
                16
            ),
            0
        );
        assert_eq!(rijndael_set_key(ctx.as_mut_ptr(), mask.as_ptr(), 256), 0);
        for block in keys.chunks_exact_mut(16) {
            rijndael_decrypt(ctx.as_mut_ptr(), [0; 16].as_ptr(), block.as_mut_ptr());
        }
        sr_crypto_calculate_check_hmac_sha1(
            mask.as_ptr(),
            32,
            keys.as_ptr(),
            2048,
            record.as_mut_ptr().cast::<u8>().add(2416),
        );
        let raw = record.as_mut_ptr();
        let mut metadata = Metadata {
            record: raw,
            next: null_mut(),
        };
        let mut v: Volume = zeroed();
        v.uuid = [7; 16];
        v.level = 0x1c;
        v.flags = 8;
        v.unit = 2;
        v.options = &mut metadata;
        let mut other: Volume = zeroed();
        other.next = &mut v;
        let mut attempt = |mut data: [u8; 80], size: u32| {
            let mut image = LoadedImage {
                prefix: [0; 6],
                size,
                data: data.as_mut_ptr(),
            };
            let result = consume(&mut image, &mut other);
            assert_eq!(image.size, 0);
            assert!(image.data.is_null());
            assert!(data[..size as usize].iter().all(|x| *x == 0));
            assert_eq!(secret_getc(), 10);
            result
        };
        assert_eq!(attempt(wire, 79), None);
        for (index, byte) in [(0, 1), (16, b'A'), (79, 0), (79, b'0')] {
            let mut bad = wire;
            bad[index] = byte;
            assert_eq!(attempt(bad, 80), None);
        }
        raw.add(2156 / 4).write(2);
        assert_eq!(attempt(wire, 80), None);
        raw.add(2156 / 4).write(3);
        assert_eq!(attempt(wire, 80), Some(b'2'));
        assert_eq!(std::slice::from_raw_parts(v.mask, 32), mask);
        assert_eq!(std::slice::from_raw_parts(v.keys, 2048), keys);
        test_free(v.mask, 32);
        test_free(v.keys, 2048);
    }
}

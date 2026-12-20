#![feature(c_variadic)]
#![cfg_attr(not(test), no_std)]
use core::ptr::null_mut;

#[repr(C)]
struct Volume {
    uuid: [u8; 16],
    level: u32,
    id: u32,
    chunks: u32,
    flags: u32,
    state: u32,
    size: i64,
    sector: u32,
    data_block: u32,
    generation: u64,
    found: u32,
    unit: u32,
    part: u8,
    disk: *mut (),
    keys: *mut u8,
    mask: *mut u8,
    members: *mut (),
    options: *mut Metadata,
    next: *mut Volume,
}
#[repr(C)]
struct Metadata {
    record: *const u32,
    next: *mut Metadata,
}

#[repr(C)]
struct LoadedImage {
    prefix: [usize; 6],
    size: u32,
    data: *mut u8,
}

extern "C" {
    fn sr_crypto_unlock_volume(v: *mut Volume) -> i32;
}

#[link_section = ".data"]
static mut INPUT: *mut u8 = null_mut();
#[link_section = ".data"]
static mut LEFT: usize = 0;
#[no_mangle]
unsafe extern "C" fn secret_getc() -> i32 {
    if LEFT == 0 {
        return b'\n' as i32;
    }
    let byte = INPUT.read_volatile();
    INPUT.write_volatile(0);
    INPUT = INPUT.add(1);
    LEFT -= 1;
    byte as i32
}

#[no_mangle]
extern "C" fn no_idle() -> i32 {
    0
}

#[no_mangle]
unsafe extern "C" fn no_prompt(_: *const u8, _: ...) {}

unsafe fn supported(mut item: *mut Metadata) -> bool {
    let mut found = false;
    while !item.is_null() {
        let p = (*item).record;
        if p.is_null() {
            return false;
        }
        if p.read() == 1 {
            let field = |offset: usize| p.add(offset / 4).read();
            if found
                || field(4) != 2480
                || field(24) != 2
                || field(28) != 3
                || field(32) != 1
                || field(2152) != 140
                || field(2156) != 3
                || !(16..=4096).contains(&field(2160))
                || field(2408) != 1
            {
                return false;
            }
            found = true;
        }
        item = (*item).next;
    }
    found
}

unsafe fn unlock(mut v: *mut Volume, data: *mut u8) -> Option<u8> {
    let uuid = data.cast::<[u8; 16]>().read();
    if uuid == [0; 16] {
        return None;
    }
    for n in 16..80 {
        if !matches!(data.add(n).read_volatile(), b'0'..=b'9' | b'a'..=b'f') {
            return None;
        }
    }
    while !v.is_null() && (*v).uuid != uuid {
        v = (*v).next;
    }
    if v.is_null()
        || !matches!((*v).level, 0x43 | 0x1c)
        || (*v).flags & 8 == 0
        || !matches!((*v).state, 0 | 2)
        || (*v).unit > 9
        || !(*v).keys.is_null()
        || !supported((*v).options)
    {
        return None;
    }
    INPUT = data.add(16);
    LEFT = 64;
    let result = sr_crypto_unlock_volume(v);
    let consumed = LEFT == 0;
    INPUT = null_mut();
    LEFT = 0;
    if result == 0 && consumed && !(*v).keys.is_null() && !(*v).mask.is_null() {
        Some(b'0' + (*v).unit as u8)
    } else {
        None
    }
}

unsafe fn consume(image: &mut LoadedImage, volumes: *mut Volume) -> Option<u8> {
    let data = image.data;
    let len = image.size as usize;
    image.data = null_mut();
    image.size = 0;
    if data.is_null() {
        return None;
    }
    let result = if len == 80 {
        unlock(volumes, data)
    } else {
        None
    };
    for n in 0..len.min(80) {
        data.add(n).write_volatile(0);
    }
    result
}

#[cfg(not(test))]
mod firmware {
    use super::*;
    use core::ptr;
    #[repr(C)]
    struct Services {
        header: [u64; 3],
        before_handle: [usize; 16],
        handle: unsafe extern "win64" fn(usize, *const u32, *mut *mut LoadedImage) -> usize,
        before_exit: [usize; 7],
        exit: unsafe extern "win64" fn(usize, usize, usize, *const u16) -> usize,
    }
    extern "C" {
        static BS: *const Services;
        static IH: usize;
        static sr_volumes: *mut Volume;
        fn sr_clear_keys();
        fn devopen(file: *mut (), path: *const u8, rest: *mut *const u8) -> i32;
    }
    #[link_section = ".data"]
    static mut UNIT: u8 = 0;

    #[no_mangle]
    unsafe extern "C" fn select_volume(_: i32, dest: *mut u8) {
        let guid = [0x5b1b31a1, 0x11d29562, 0xa0003f8e, 0x3b7269c9];
        let mut image = null_mut();
        if ((*BS).handle)(IH, guid.as_ptr(), &mut image) == 0 && !image.is_null() {
            if let Some(unit) = consume(&mut *image, sr_volumes) {
                UNIT = unit;
                ptr::copy_nonoverlapping([b's', b'r', unit, b'a', 0].as_ptr(), dest, 5);
                return;
            }
        }
        sr_clear_keys();
        ((*BS).exit)(IH, (1usize << 63) | 15, 0, ptr::null());
        loop {
            core::hint::spin_loop();
        }
    }

    #[no_mangle]
    extern "C" fn deny_unlock(_: *mut Volume) -> i32 {
        -1
    }

    #[no_mangle]
    unsafe extern "C" fn selected_open(
        file: *mut (),
        path: *const u8,
        rest: *mut *const u8,
    ) -> i32 {
        if UNIT == 0 || path.is_null() {
            return 1;
        }
        for (n, byte) in [b's', b'r', UNIT, b'a', b':'].into_iter().enumerate() {
            if path.add(n).read() != byte {
                return 1;
            }
        }
        devopen(file, path, rest)
    }
}

#[cfg(test)]
mod tests;

use omakase_unlock::DiskSecret;
use zeroize::Zeroize;

pub type Options = [u8; 80];

pub fn prepare(
    options: &mut Options,
    uuid: &[u8; 16],
    secret: DiskSecret,
    verify: impl FnOnce(&[u8; 64]) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    secret.unlock(|passphrase| {
        verify(passphrase)?;
        options[..16].copy_from_slice(uuid);
        options[16..].copy_from_slice(passphrase);
        Ok(())
    })
}

pub fn transfer(
    options: &mut Options,
    start: impl FnOnce(&mut Options) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    let result = start(options);
    options.zeroize();
    result.and(Err("OpenBSD loader returned"))
}

#[cfg(any(test, all(feature = "production", target_os = "uefi")))]
const fn decode_hex(value: &str) -> [u8; 32] {
    let bytes = value.as_bytes();
    if bytes.len() != 64 {
        panic!("OMAKASE_LOADER_SHA256 must be 64 hexadecimal digits");
    }
    let digit = |byte: u8| match byte {
        b'0'..=b'9' => byte - b'0',
        b'a'..=b'f' => byte - b'a' + 10,
        b'A'..=b'F' => byte - b'A' + 10,
        _ => panic!("OMAKASE_LOADER_SHA256 must be 64 hexadecimal digits"),
    };
    let mut digest = [0; 32];
    let mut i = 0;
    while i < 32 {
        digest[i] = digit(bytes[i * 2]) << 4 | digit(bytes[i * 2 + 1]);
        i += 1;
    }
    digest
}

#[cfg(target_os = "uefi")]
mod image {
    use super::Options;
    use core::mem::MaybeUninit;
    use core::ptr::NonNull;
    use sha2::{Digest, Sha256};
    use uefi::boot::{self, LoadImageSource, MemoryType};
    use uefi::proto::BootPolicy;
    use uefi::proto::device_path::{
        DevicePath,
        build::{DevicePathBuilder, media::FilePath},
    };
    use uefi::proto::loaded_image::LoadedImage;
    use uefi::proto::media::file::{File, FileAttribute, FileInfo, FileMode};
    use uefi::{Handle, cstr16};

    #[cfg(feature = "production")]
    const LOADER_SHA256: [u8; 32] =
        super::decode_hex(option_env!("OMAKASE_LOADER_SHA256").unwrap_or(""));

    struct PoolBuffer {
        ptr: NonNull<u8>,
        len: usize,
    }

    impl PoolBuffer {
        fn new(len: usize) -> Result<Self, &'static str> {
            let ptr = boot::allocate_pool(MemoryType::LOADER_DATA, len)
                .map_err(|_| "Cannot allocate loader buffer")?;
            Ok(Self { ptr, len })
        }

        fn as_mut(&mut self) -> &mut [u8] {
            unsafe { core::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
        }
    }

    impl Drop for PoolBuffer {
        fn drop(&mut self) {
            unsafe {
                let _ = boot::free_pool(self.ptr);
            }
        }
    }

    fn read_loader() -> Result<PoolBuffer, &'static str> {
        let filesystem = boot::get_image_file_system(boot::image_handle())
            .map_err(|_| "Cannot open boot filesystem")?;
        let mut root = filesystem
            .open_volume()
            .map_err(|_| "Cannot open boot volume")?;
        let handle = root
            .open(
                cstr16!("\\EFI\\BOOT\\OPENBSD.EFI"),
                FileMode::Read,
                FileAttribute::empty(),
            )
            .map_err(|_| "Cannot open OPENBSD.EFI")?;
        let mut file = handle
            .into_regular_file()
            .ok_or("Expected a regular OPENBSD.EFI")?;
        let mut storage = [0u8; 512];
        let info = file
            .get_info::<FileInfo>(&mut storage)
            .map_err(|_| "Cannot read OPENBSD.EFI size")?;
        let size = usize::try_from(info.file_size()).map_err(|_| "OPENBSD.EFI too large")?;
        if size == 0 || size > 16 * 1024 * 1024 {
            return Err("Invalid OPENBSD.EFI size");
        }
        let mut buffer = PoolBuffer::new(size)?;
        let mut used = 0;
        while used < size {
            let count = file
                .read(&mut buffer.as_mut()[used..])
                .map_err(|_| "Cannot read OPENBSD.EFI")?;
            if count == 0 {
                return Err("Short OPENBSD.EFI");
            }
            used += count;
        }
        if used != size {
            return Err("Invalid OPENBSD.EFI size");
        }
        #[cfg(feature = "production")]
        if Sha256::digest(buffer.as_mut())[..] != LOADER_SHA256 {
            return Err("Wrong OPENBSD.EFI");
        }
        Ok(buffer)
    }

    pub struct Loader(Handle);

    impl Loader {
        pub fn load() -> Result<Self, &'static str> {
            let parent = boot::image_handle();
            let device = boot::open_protocol_exclusive::<LoadedImage>(parent)
                .map_err(|_| "Cannot open boot image")?
                .device()
                .ok_or("Missing boot device")?;
            let path = boot::open_protocol_exclusive::<DevicePath>(device)
                .map_err(|_| "Missing boot device path")?;
            if path.instance_iter().count() != 1 {
                return Err("Ambiguous boot device path");
            }
            let mut buffer = [MaybeUninit::uninit(); 4096];
            let mut builder = DevicePathBuilder::with_buf(&mut buffer);
            for node in path.node_iter() {
                builder = builder
                    .push(&node)
                    .map_err(|_| "Invalid boot device path")?;
            }
            drop(path);
            let device_path = builder
                .push(&FilePath {
                    path_name: cstr16!("\\EFI\\BOOT\\OPENBSD.EFI"),
                })
                .and_then(|b| b.finalize())
                .map_err(|_| "Invalid loader path")?;
            let mut loader = read_loader()?;
            let child = Self(
                boot::load_image(
                    parent,
                    LoadImageSource::FromBuffer {
                        buffer: loader.as_mut(),
                        file_path: Some(device_path),
                    },
                )
                .map_err(|_| "Cannot load OPENBSD.EFI")?,
            );
            let image = boot::open_protocol_exclusive::<LoadedImage>(child.0)
                .map_err(|_| "Cannot inspect loader")?;
            if image.code_type() != MemoryType::LOADER_CODE {
                return Err("Invalid OpenBSD loader type");
            }
            Ok(child)
        }

        pub fn start(self, options: &mut Options) -> Result<(), &'static str> {
            let mut image = boot::open_protocol_exclusive::<LoadedImage>(self.0)
                .map_err(|_| "Cannot open loader")?;
            unsafe { image.set_load_options(options.as_mut_ptr(), options.len() as u32) };
            drop(image);
            boot::start_image(self.0).map_err(|_| "OpenBSD loader failed")
        }
    }

    impl Drop for Loader {
        fn drop(&mut self) {
            if let Ok(mut image) = boot::open_protocol_exclusive::<LoadedImage>(self.0) {
                unsafe { image.set_load_options(core::ptr::null(), 0) };
                drop(image);
                let _ = boot::unload_image(self.0);
            }
        }
    }
}

#[cfg(target_os = "uefi")]
pub use image::Loader;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loader_digest_decodes_hex() {
        assert_eq!(decode_hex(&"ab".repeat(32)), [0xab; 32]);
    }

    #[test]
    fn failed_disk_check_does_not_publish_options() {
        let mut options = [0; 80];
        let result = prepare(
            &mut options,
            &[7; 16],
            DiskSecret::generate().unwrap(),
            |_| Err("Key check failed"),
        );
        assert_eq!(result, Err("Key check failed"));
        assert_eq!(options, [0; 80]);
    }

    #[test]
    fn exact_binary_options_and_wipe_on_every_return() {
        let uuid = core::array::from_fn(|i| i as u8);
        let ascii = *b"0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        for result in [Ok(()), Err("StartImage refused")] {
            let mut options = [0xff; 80];
            prepare(
                &mut options,
                &uuid,
                DiskSecret::from_passphrase(&ascii).unwrap(),
                |value| {
                    assert_eq!(value, &ascii);
                    Ok(())
                },
            )
            .unwrap();
            let outcome = transfer(&mut options, |bytes| {
                assert_eq!(bytes[..16], uuid);
                assert_eq!(bytes[16..], ascii);
                result
            });
            assert!(outcome.is_err());
            assert_eq!(options, [0; 80]);
        }
    }
}

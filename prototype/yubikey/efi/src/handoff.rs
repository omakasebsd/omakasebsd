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

#[cfg(target_os = "uefi")]
mod image {
    use super::Options;
    use core::mem::MaybeUninit;
    use uefi::boot::{self, LoadImageSource, MemoryType};
    use uefi::proto::BootPolicy;
    use uefi::proto::device_path::{
        DevicePath,
        build::{DevicePathBuilder, media::FilePath},
    };
    use uefi::proto::loaded_image::LoadedImage;
    use uefi::{Handle, cstr16};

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
            let child = Self(
                boot::load_image(
                    parent,
                    LoadImageSource::FromDevicePath {
                        device_path,
                        boot_policy: BootPolicy::ExactMatch,
                    },
                )
                .map_err(|_| "Cannot load OPENBSD.EFI")?,
            );
            let image = boot::open_protocol_exclusive::<LoadedImage>(child.0)
                .map_err(|_| "Cannot inspect loader")?;
            if image.device() != Some(device) || image.code_type() != MemoryType::LOADER_CODE {
                return Err("Invalid OpenBSD loader device or type");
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

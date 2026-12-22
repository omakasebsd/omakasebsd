#![cfg_attr(target_os = "uefi", no_std)]
#![cfg_attr(target_os = "uefi", no_main)]

#[cfg(target_os = "uefi")]
macro_rules! line {
    ($screen:expr, $($args:tt)*) => {
        $screen.append(format_args!("{}\n", format_args!($($args)*)))
    };
}

#[path = "../../efi-display.rs"]
mod display;
#[cfg(target_os = "uefi")]
mod firmware;
mod screen;
mod usb;
#[cfg(target_os = "uefi")]
use uefi::prelude::*;

#[cfg(target_os = "uefi")]
#[entry]
fn main() -> Status {
    if uefi::helpers::init().is_err() {
        return Status::ABORTED;
    }
    firmware::run();
    Status::SUCCESS
}

fn request(algorithm: u16, index: u8) -> [u8; 20] {
    let mut command = [0; 20];
    command[0..2].copy_from_slice(&0x8001u16.to_be_bytes());
    command[5] = 20;
    command[6..10].copy_from_slice(&0x17eu32.to_be_bytes());
    command[13] = 1;
    command[14..16].copy_from_slice(&algorithm.to_be_bytes());
    command[16] = 3;
    command[17 + usize::from(index / 8)] = 1 << (index % 8);
    command
}

fn measurement<'buf>(
    command: &[u8],
    response: &'buf [u8],
    width: usize,
) -> Result<&'buf [u8], u32> {
    let invalid = u32::MAX;
    let number = |offset| {
        response
            .get(offset..offset + 4)
            .and_then(|bytes| bytes.try_into().ok())
            .map(u32::from_be_bytes)
            .ok_or(invalid)
    };
    let status = number(6)?;
    if status != 0 {
        return Err(status);
    }
    if response[..2] != [0x80, 1]
        || number(2)? as usize != 30 + width
        || number(14)? != 1
        || response.get(18..24) != command.get(14..20)
        || number(24)? != 1
        || response.get(28..30) != Some(&(width as u16).to_be_bytes())
    {
        return Err(invalid);
    }
    response.get(30..30 + width).ok_or(invalid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_only_command() {
        assert_eq!(
            &request(11, 7),
            &[
                128, 1, 0, 0, 0, 20, 0, 0, 1, 126, 0, 0, 0, 1, 0, 11, 3, 128, 0, 0
            ]
        );
        assert_eq!(&request(12, 23)[17..20], &[0, 0, 128]);
    }

    #[test]
    fn validates_pcr_selection_and_length() {
        let command = request(11, 7);
        let mut reply = [0; 62];
        reply[..2].copy_from_slice(&[128, 1]);
        reply[5] = 62;
        reply[17] = 1;
        reply[18..24].copy_from_slice(&command[14..20]);
        reply[27] = 1;
        reply[29] = 32;
        assert_eq!(measurement(&command, &reply, 32), Ok(&reply[30..]));
        for length in 0..62 {
            assert!(measurement(&command, &reply[..length], 32).is_err());
        }
        for offset in [0, 5, 17, 19, 20, 21, 27, 29] {
            reply[offset] ^= 1;
            assert!(measurement(&command, &reply, 32).is_err());
            reply[offset] ^= 1;
        }
        reply[9] = 42;
        assert_eq!(measurement(&command, &reply, 32), Err(42));
    }
}

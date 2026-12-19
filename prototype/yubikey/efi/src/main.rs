#![cfg_attr(target_os = "uefi", no_std)]
#![cfg_attr(target_os = "uefi", no_main)]

mod display;
#[cfg(target_os = "uefi")]
mod firmware;
mod info;

#[cfg(not(any(test, target_os = "uefi")))]
compile_error!("Build the probe for x86_64-unknown-uefi");

const BROADCAST: [u8; 4] = [0xff; 4];
const INIT: u8 = 0x86;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    All,
    Touch,
    Keyboard,
    Rescan,
    Exit,
}

fn action(character: char, passed: bool) -> Action {
    match character.to_ascii_uppercase() {
        'A' if passed => Action::All,
        'T' if passed => Action::Touch,
        'M' if passed => Action::Keyboard,
        'R' => Action::Rescan,
        _ => Action::Exit,
    }
}

enum Discovery<Device> {
    Missing,
    Multiple,
    Ready(Device),
}

fn wait_for_key<Device>(
    mut scan: impl FnMut() -> Result<Discovery<Device>, &'static str>,
    mut cancelled: impl FnMut() -> Result<bool, &'static str>,
    mut prompt: impl FnMut(&str),
    mut pause: impl FnMut(),
) -> Result<Option<Device>, &'static str> {
    let mut previous = None;
    loop {
        if cancelled()? {
            return Ok(None);
        }
        let message = match scan()? {
            Discovery::Missing => "Insert your YubiKey",
            Discovery::Multiple => "Leave just one YubiKey connected",
            Discovery::Ready(device) => return Ok(Some(device)),
        };
        if previous != Some(message) {
            prompt(message);
            previous = Some(message);
        }
        pause();
    }
}

#[derive(Default)]
struct MaskTest {
    count: usize,
}

impl MaskTest {
    const MASK: &'static str = "XXXX";

    fn display(&self) -> &'static str {
        &Self::MASK[..self.count]
    }

    fn input(&mut self, character: char) -> bool {
        match character {
            '0'..='9' if self.count < Self::MASK.len() => self.count += 1,
            '\u{8}' => self.count = self.count.saturating_sub(1),
            '\r' => return self.count == Self::MASK.len(),
            _ => (),
        }
        false
    }
}

fn init_packet(nonce: [u8; 8]) -> [u8; 64] {
    let mut packet = [0; 64];
    packet[..4].copy_from_slice(&BROADCAST);
    packet[4] = INIT;
    packet[6] = 8;
    packet[7..15].copy_from_slice(&nonce);
    packet
}

fn supports_cbor(reply: &[u8], nonce: [u8; 8]) -> bool {
    reply.len() == 64
        && reply[..4] == BROADCAST
        && reply[4] == INIT
        && reply[5..7] == [0, 17]
        && reply[7..15] == nonce
        && reply[15..19] != [0; 4]
        && reply[15..19] != BROADCAST
        && reply[19] == 2
        && reply[23] & 0x04 != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_rescan_is_available_after_failed_preflight() {
        for (key, expected) in [
            ('a', Action::All),
            ('T', Action::Touch),
            ('m', Action::Keyboard),
        ] {
            assert_eq!(action(key, true), expected);
            assert_eq!(action(key, false), Action::Exit);
        }
        for passed in [true, false] {
            assert_eq!(action('r', passed), Action::Rescan);
            assert_eq!(action('\u{1b}', passed), Action::Exit);
        }
    }

    #[test]
    fn insertion_and_removal_refresh_only_changed_prompts() {
        use Discovery::*;
        let mut scans = [Missing, Missing, Multiple, Multiple, Ready(42)].into_iter();
        let mut prompts = Vec::new();
        let mut pauses = 0;
        let result = wait_for_key(
            || Ok(scans.next().unwrap()),
            || Ok(false),
            |message| prompts.push(message.to_owned()),
            || pauses += 1,
        );
        assert_eq!(result, Ok(Some(42)));
        assert_eq!(pauses, 4);
        assert_eq!(
            prompts,
            ["Insert your YubiKey", "Leave just one YubiKey connected"]
        );
    }

    #[test]
    fn escape_cancels_before_another_scan() {
        let mut keys = [false, true].into_iter();
        let mut scans = 0;
        let result = wait_for_key(
            || {
                scans += 1;
                Ok(Discovery::<u8>::Missing)
            },
            || Ok(keys.next().unwrap()),
            |_| (),
            || (),
        );
        assert_eq!(result, Ok(None));
        assert_eq!(scans, 1);
    }

    #[test]
    fn attached_key_and_firmware_errors_do_not_wait() {
        for scan in [Ok(Discovery::Ready(3)), Err("USB error")] {
            let mut once = Some(scan);
            let result = wait_for_key(
                || once.take().unwrap(),
                || Ok(false),
                |_| panic!(),
                || panic!(),
            );
            assert!(matches!(result, Ok(Some(3)) | Err("USB error")));
        }
    }

    #[test]
    fn mask_test_counts_only_four_digits_and_requires_enter() {
        let mut test = MaskTest::default();
        for character in "\u{8}a \r".chars() {
            assert!(!test.input(character));
            assert_eq!(test.display(), "");
        }
        for character in "01234".chars() {
            assert!(!test.input(character));
        }
        assert_eq!(test.display(), "XXXX");
        assert!(!test.input('\u{8}'));
        assert_eq!(test.display(), "XXX");
        assert!(!test.input('\r'));
        assert!(!test.input('9'));
        assert!(test.input('\r'));
    }

    #[test]
    fn broadcast_init_is_padded() {
        let packet = init_packet([0x12; 8]);
        assert_eq!(&packet[..7], &[255, 255, 255, 255, 0x86, 0, 8]);
        assert_eq!(packet[7..15], [0x12; 8]);
        assert_eq!(packet[15..], [0; 49]);
    }

    #[test]
    fn require_matching_ctap2_reply() {
        let nonce = [42; 8];
        let mut reply = init_packet(nonce);
        reply[6] = 17;
        reply[15..24].copy_from_slice(&[1, 2, 3, 4, 2, 5, 8, 0, 5]);
        assert!(supports_cbor(&reply, nonce));
        for length in 0..64 {
            assert!(!supports_cbor(&reply[..length], nonce));
        }
        for index in (0..15).chain([19]) {
            reply[index] ^= 1;
            assert!(!supports_cbor(&reply, nonce));
            reply[index] ^= 1;
        }
        for reserved in [[0; 4], BROADCAST] {
            let mut invalid = reply;
            invalid[15..19].copy_from_slice(&reserved);
            assert!(!supports_cbor(&invalid, nonce));
        }
        reply[23] = 1;
        assert!(!supports_cbor(&reply, nonce));
    }
}

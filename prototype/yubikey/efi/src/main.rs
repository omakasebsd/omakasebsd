#![cfg_attr(target_os = "uefi", no_std)]
#![cfg_attr(target_os = "uefi", no_main)]

mod assertion;
mod auth;
mod controller;
mod disk;
mod display;
mod enrollment;
#[cfg(target_arch = "x86_64")]
mod entropy;
#[cfg(target_os = "uefi")]
mod firmware;
#[cfg(feature = "production")]
mod handoff;
mod info;
mod timer;
mod usb_input;

#[cfg(not(any(test, target_os = "uefi")))]
compile_error!("Build the probe for x86_64-unknown-uefi");

const BROADCAST: [u8; 4] = [0xff; 4];
const INIT: u8 = 0x86;

#[cfg(any(test, not(feature = "production")))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Disk,
    Authenticate,
    Both,
    All,
    Touch,
    Keyboard,
    Rescan,
    Exit,
}

#[cfg(any(test, not(feature = "production")))]
fn action(character: char, passed: bool) -> Action {
    match character.to_ascii_uppercase() {
        'D' if passed => Action::Disk,
        'U' if passed => Action::Authenticate,
        'B' if passed => Action::Both,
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
    swap: bool,
    mut scan: impl FnMut() -> Result<Discovery<Device>, &'static str>,
    mut cancelled: impl FnMut() -> Result<bool, &'static str>,
    mut prompt: impl FnMut(&str),
    mut pause: impl FnMut(),
) -> Result<Option<Device>, &'static str> {
    let mut previous = None;
    let mut awaiting_removal = swap;
    loop {
        if cancelled()? {
            return Ok(None);
        }
        let message = match scan()? {
            Discovery::Missing if swap => {
                awaiting_removal = false;
                "Insert the second YubiKey"
            }
            _ if awaiting_removal => "Remove all YubiKeys",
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

#[cfg(any(test, not(feature = "production")))]
#[derive(Default)]
struct MaskTest {
    count: usize,
}

#[cfg(any(test, not(feature = "production")))]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutputReport {
    Interrupt(u8),
    SetReport,
}

fn send_init(
    endpoint: u8,
    nonce: [u8; 8],
    mut send: impl FnMut(OutputReport, &[u8; 64]) -> Result<(), &'static str>,
    pause: impl FnOnce(),
) -> Result<OutputReport, &'static str> {
    let packet = init_packet(nonce);
    let interrupt = OutputReport::Interrupt(endpoint);
    if send(interrupt, &packet).is_ok() {
        return Ok(interrupt);
    }
    pause();
    if send(interrupt, &packet).is_ok() {
        return Ok(interrupt);
    }
    send(OutputReport::SetReport, &packet)?;
    Ok(OutputReport::SetReport)
}

fn ping_packets(channel: [u8; 4], nonce: [u8; 8]) -> [[u8; 64]; 2] {
    let mut packets = [[0; 64]; 2];
    let [first, second] = &mut packets;
    first[..4].copy_from_slice(&channel);
    first[4..7].copy_from_slice(&[0x81, 0, 116]);
    second[..4].copy_from_slice(&channel);
    for (index, byte) in first[7..].iter_mut().chain(&mut second[5..]).enumerate() {
        *byte = nonce[index % nonce.len()] ^ index as u8;
    }
    packets
}

fn control_report_error(reply: &[u8; 64], output: OutputReport) -> &'static str {
    if reply[1..5] == BROADCAST && reply[5] == INIT {
        return "HID GET REPORT shifted INIT";
    }
    if reply[4..7] == [INIT, 0, 17] {
        return "HID GET REPORT wrong INIT channel";
    }
    if reply[1..].iter().all(|byte| *byte == 0) {
        return "HID GET REPORT empty payload";
    }
    match output {
        OutputReport::Interrupt(_) => "Interrupt OUT. HID GET unrelated",
        OutputReport::SetReport => "HID SET and GET. Unrelated reply",
    }
}

fn init_exchange(
    nonce: [u8; 8],
    mut read: impl FnMut(&mut [u8; 64], usize) -> Result<(), &'static str>,
) -> Result<Option<[u8; 4]>, &'static str> {
    let mut reply = [0; 64];
    if read(&mut reply, 1500).is_err() {
        return Ok(None);
    }
    match init_channel(&mut reply, nonce, |packet| read(packet, 250)) {
        Ok(channel) => Ok(Some(channel)),
        Err("INIT wrong broadcast channel" | "INIT nonce mismatch" | "INIT request echoed"
            | "INIT unexpected command" | "INIT wrong reply length") => Ok(None),
        Err(error) => Err(error),
    }
}

fn init_channel(
    reply: &mut [u8; 64],
    nonce: [u8; 8],
    mut next: impl FnMut(&mut [u8; 64]) -> Result<(), &'static str>,
) -> Result<[u8; 4], &'static str> {
    for attempt in 0..=4 {
        let reason = if reply[..4] != BROADCAST {
            "INIT wrong broadcast channel"
        } else if reply[4] == 0xbf && reply[5..7] == [0, 1] {
            return Err(match reply[7] {
                0x01 => "INIT command rejected",
                0x03 => "INIT length rejected",
                0x06 => "INIT channel busy",
                0x0b => "INIT channel rejected",
                _ => "INIT device error",
            });
        } else if reply[4] != INIT {
            "INIT unexpected command"
        } else if reply[5..7] == [0, 8] && reply[7..15] == nonce {
            "INIT request echoed"
        } else if reply[5..7] != [0, 17] {
            "INIT wrong reply length"
        } else if reply[7..15] != nonce {
            "INIT nonce mismatch"
        } else {
            let channel = [reply[15], reply[16], reply[17], reply[18]];
            if channel == [0; 4] || channel == BROADCAST {
                return Err("INIT reserved channel");
            }
            if reply[19] != 2 {
                return Err("INIT unexpected HID version");
            }
            if reply[23] & 0x04 == 0 {
                return Err("INIT missing CBOR capability");
            }
            return Ok(channel);
        };
        if attempt == 4 {
            return Err(reason);
        }
        let mut packet = [0; 64];
        if next(&mut packet).is_err() {
            return Err(reason);
        }
        *reply = packet;
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_rescan_is_available_after_failed_preflight() {
        for (key, expected) in [
            ('d', Action::Disk),
            ('u', Action::Authenticate),
            ('b', Action::Both),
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
    fn swap_requires_an_empty_scan_before_accepting_another_key() {
        use Discovery::*;
        let mut scans = [Ready(1), Multiple, Ready(2), Missing, Missing, Ready(3)].into_iter();
        let mut prompts = Vec::new();
        let result = wait_for_key(
            true,
            || Ok(scans.next().unwrap()),
            || Ok(false),
            |message| prompts.push(message.to_owned()),
            || (),
        );
        assert_eq!(result, Ok(Some(3)));
        assert_eq!(
            prompts,
            ["Remove all YubiKeys", "Insert the second YubiKey"]
        );
    }

    #[test]
    fn insertion_and_removal_refresh_only_changed_prompts() {
        use Discovery::*;
        let mut scans = [Missing, Missing, Multiple, Multiple, Ready(42)].into_iter();
        let mut prompts = Vec::new();
        let mut pauses = 0;
        let result = wait_for_key(
            false,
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
            false,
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
                false,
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
    fn ping_spans_two_full_reports_on_the_assigned_channel() {
        let [first, second] = ping_packets([1, 2, 3, 4], [0x55; 8]);
        assert_eq!(first[..7], [1, 2, 3, 4, 0x81, 0, 116]);
        assert_eq!(second[..5], [1, 2, 3, 4, 0]);
        assert_eq!(first[63], 0x55 ^ 56);
        assert_eq!(second[5], 0x55 ^ 57);
        assert_eq!(second[63], 0x55 ^ 115);
    }

    #[test]
    fn only_init_negotiates_the_output_transport() {
        use OutputReport::{Interrupt, SetReport};
        for success in 1..=4 {
            let mut attempts = vec![];
            let mut paused = false;
            let result = send_init(2, [7; 8], |mode, packet| {
                assert_eq!(packet, &init_packet([7; 8]));
                attempts.push(mode);
                if attempts.len() == success { Ok(()) } else { Err("failed") }
            }, || paused = true);
            assert_eq!(paused, success != 1);
            assert_eq!(attempts, [Interrupt(2), Interrupt(2), SetReport][..success.min(3)]);
            assert_eq!(result, match success {
                1 | 2 => Ok(Interrupt(2)),
                3 => Ok(SetReport),
                _ => Err("failed"),
            });
        }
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
        let check = |mut packet| init_channel(&mut packet, nonce, |_| Err("timeout"));
        assert_eq!(check(reply), Ok([1, 2, 3, 4]));
        for index in (0..15).chain([19]) {
            reply[index] ^= 1;
            assert!(check(reply).is_err());
            reply[index] ^= 1;
        }
        for reserved in [[0; 4], BROADCAST] {
            let mut invalid = reply;
            invalid[15..19].copy_from_slice(&reserved);
            assert_eq!(check(invalid), Err("INIT reserved channel"));
        }
        reply[23] = 1;
        assert_eq!(check(reply), Err("INIT missing CBOR capability"));
    }

    #[test]
    fn distinguish_unrelated_control_reports() {
        let mut packet = [0; 64];
        packet[0] = 1;
        let error = |packet: &[u8; 64]| control_report_error(packet, OutputReport::SetReport);
        assert_eq!(error(&packet), "HID GET REPORT empty payload");
        packet[1..5].fill(255);
        packet[5] = INIT;
        assert_eq!(error(&packet), "HID GET REPORT shifted INIT");
        packet[4..7].copy_from_slice(&[INIT, 0, 17]);
        assert_eq!(error(&packet), "HID GET REPORT wrong INIT channel");
    }

    #[test]
    fn unrelated_reports_do_not_select_a_transport() {
        let nonce = [42; 8];
        let mut valid = init_packet(nonce);
        valid[6] = 17;
        valid[15..24].copy_from_slice(&[1, 2, 3, 4, 2, 5, 8, 0, 5]);
        let mut other = valid;
        other[..4].copy_from_slice(&[1, 2, 3, 4]);
        let mut reads = 0;
        assert_eq!(init_exchange(nonce, |packet, _| {
            reads += 1;
            *packet = other;
            Ok(())
        }), Ok(None));
        assert_eq!(reads, 5);
        let mut packets = [other, valid].into_iter();
        assert_eq!(init_exchange(nonce, |packet, _| {
            *packet = packets.next().unwrap();
            Ok(())
        }), Ok(Some([1, 2, 3, 4])));
        valid[23] = 0;
        assert_eq!(init_exchange(nonce, |packet, _| {
            *packet = valid;
            Ok(())
        }), Err("INIT missing CBOR capability"));
    }

    #[test]
    fn init_drains_stale_reports_but_requires_current_nonce() {
        let nonce = [42; 8];
        let mut valid = init_packet(nonce);
        valid[6] = 17;
        valid[15..24].copy_from_slice(&[1, 2, 3, 4, 2, 5, 8, 0, 5]);
        let mut stale = valid;
        stale[7] ^= 1;
        let mut packets = [stale, valid].into_iter();
        assert_eq!(init_channel(&mut init_packet(nonce), nonce, |packet| {
            *packet = packets.next().unwrap();
            Ok(())
        }), Ok([1, 2, 3, 4]));
        let mut reads = 0;
        let repeated = stale;
        assert_eq!(init_channel(&mut stale, nonce, |packet| {
            reads += 1;
            *packet = repeated;
            Ok(())
        }), Err("INIT nonce mismatch"));
        assert_eq!(reads, 4);
        assert_eq!(init_channel(&mut init_packet(nonce), nonce, |_| Err("timeout")),
            Err("INIT request echoed"));
        valid[4..8].copy_from_slice(&[0xbf, 0, 1, 6]);
        assert_eq!(init_channel(&mut valid, nonce, |_| panic!()), Err("INIT channel busy"));
    }
}

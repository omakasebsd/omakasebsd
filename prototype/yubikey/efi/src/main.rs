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

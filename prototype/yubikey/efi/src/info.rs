use minicbor::Decoder;
use zeroize::Zeroizing;

const CBOR: u8 = 0x90;
const KEEPALIVE: u8 = 0xbb;
const ERROR: u8 = 0xbf;
const MAX_KEEPALIVES: usize = 20;
const GET_INFO: u8 = 0x04;
const INVALID: &str = "Invalid GetInfo reply";
type Check = Result<(), &'static str>;

pub fn request(channel: [u8; 4]) -> [u8; 64] {
    let mut packet = [0; 64];
    packet[..4].copy_from_slice(&channel);
    packet[4..8].copy_from_slice(&[CBOR, 0, 1, GET_INFO]);
    packet
}

pub fn selection_request(channel: [u8; 4]) -> [u8; 64] {
    let mut packet = request(channel);
    packet[7] = 0x0b;
    packet
}

pub fn cancel_request(channel: [u8; 4]) -> [u8; 64] {
    let mut packet = [0; 64];
    packet[..4].copy_from_slice(&channel);
    packet[4] = 0x91;
    packet
}

pub fn selection(channel: [u8; 4], mut read: impl FnMut(&mut [u8; 64]) -> Check) -> Check {
    let mut packet = [0; 64];
    loop {
        read(&mut packet)?;
        if packet[..4] != channel || packet[5..7] != [0, 1] {
            return Err("Invalid selection reply");
        }
        match (packet[4], packet[7]) {
            (KEEPALIVE, 1 | 2) => continue,
            (CBOR, 0) => return Ok(()),
            (CBOR, 1) => return Err("Selection not supported"),
            (CBOR, 0x2d) => return Err("Touch cancelled"),
            (CBOR, 0x2f | 0x3a) => return Err("Touch timed out"),
            _ => return Err("Selection failed"),
        }
    }
}

pub fn agreement_request(channel: [u8; 4]) -> [u8; 64] {
    let mut packet = request(channel);
    packet[6..13].copy_from_slice(&[6, 0x06, 0xa2, 1, 2, 2, 2]);
    packet
}

pub fn agreement(
    channel: [u8; 4],
    read: impl FnMut(&mut [u8; 64]) -> Check,
    mut random: impl FnMut(&mut [u8; 32]) -> Check,
    pair: Option<&omakase_unlock::Pair<'_>>,
    max_message: usize,
) -> Result<Option<super::auth::Session>, &'static str> {
    let peer = response(channel, read, validate_key)?;
    let seed = checked_seed(&mut random)?;
    let keys = derive_keys(&peer, &seed)?;
    if keys[0] == keys[1] || keys.contains(&[0; 32]) {
        return Err("Invalid derived keys");
    }
    if let Some(pair) = pair {
        let private = p256::SecretKey::from_slice(&*seed).map_err(|_| "Invalid ephemeral key")?;
        let mut entropy = Zeroizing::new([0; 32]);
        random(&mut entropy)?;
        if entropy[..16] == [0; 16] || entropy[..16] == seed[..16] {
            return Err("Invalid salt IV");
        }
        let mut challenge = [0; 32];
        random(&mut challenge)?;
        if challenge == [0; 32] || challenge == *seed || challenge == *entropy {
            return Err("Invalid assertion challenge");
        }
        if entropy[16..] == [0; 16] || entropy[..16] == entropy[16..] {
            return Err("Invalid PIN IV");
        }
        let mut inputs = Zeroizing::new([0; 2560]);
        inputs[0] = 2;
        let length = super::enrollment::assertion_inputs(
            pair,
            &private.public_key(),
            &keys,
            entropy.first_chunk().unwrap(),
            &challenge,
            &mut inputs[1..],
        )?;
        if length + 38 > max_message || length + 38 > inputs.len() {
            return Err("Pair exceeds key message limit");
        }
        return Ok(Some(super::auth::Session {
            keys,
            challenge,
            public: private.public_key(),
            iv: *entropy.last_chunk().unwrap(),
            request: inputs,
            length: length + 1,
        }));
    }
    Ok(None)
}

fn checked_seed(
    mut random: impl FnMut(&mut [u8; 32]) -> Check,
) -> Result<Zeroizing<[u8; 32]>, &'static str> {
    let mut first = Zeroizing::new([0; 32]);
    let mut second = Zeroizing::new([0; 32]);
    random(&mut first)?;
    random(&mut second)?;
    if *first == [0; 32] || *second == [0; 32] || first == second {
        return Err("Zero or repeated RNG sample");
    }
    Ok(second)
}

fn derive_keys(
    peer: &p256::PublicKey,
    seed: &[u8; 32],
) -> Result<Zeroizing<[[u8; 32]; 2]>, &'static str> {
    let private = p256::SecretKey::from_slice(seed).map_err(|_| "Invalid ephemeral key")?;
    let shared = p256::ecdh::diffie_hellman(private.to_nonzero_scalar(), peer.as_affine());
    let hkdf = shared.extract::<sha2::Sha256>(None);
    let mut keys = Zeroizing::new([[0; 32]; 2]);
    hkdf.expand(b"CTAP2 HMAC key", &mut keys[0])
        .map_err(|_| "HMAC key derivation failed")?;
    hkdf.expand(b"CTAP2 AES key", &mut keys[1])
        .map_err(|_| "AES key derivation failed")?;
    Ok(keys)
}

fn validate_key(data: &[u8]) -> Result<p256::PublicKey, &'static str> {
    const HEADER: &[u8] = &[0xa1, 1, 0xa5, 1, 2, 3, 0x38, 24, 0x20, 1, 0x21, 0x58, 32];
    if data.len() != 80 || !data.starts_with(HEADER) || data[45..48] != [0x22, 0x58, 32] {
        return Err("Invalid key agreement reply");
    }
    let mut point = [0; 65];
    point[0] = 4;
    point[1..33].copy_from_slice(&data[13..45]);
    point[33..].copy_from_slice(&data[48..]);
    p256::PublicKey::from_sec1_bytes(&point).map_err(|_| "Invalid P256 public key")
}

pub fn retry_request(channel: [u8; 4]) -> [u8; 64] {
    let mut packet = request(channel);
    packet[6..11].copy_from_slice(&[4, 0x06, 0xa1, 2, 1]);
    packet
}

pub fn receive(
    channel: [u8; 4],
    read: impl FnMut(&mut [u8; 64]) -> Check,
) -> Result<(usize, bool), &'static str> {
    response(channel, read, |data| {
        let info = parse(data).ok_or(INVALID)?;
        let limit = (
            info.max_message.unwrap_or(1024),
            info.permissions == Some(true),
        );
        info.check()?;
        Ok(limit)
    })
}

pub const LAST_RETRY: &str = "Only one PIN retry remaining";

pub fn retry_status(
    channel: [u8; 4],
    read: impl FnMut(&mut [u8; 64]) -> Check,
) -> Result<&'static str, &'static str> {
    response(channel, read, |data| {
        let (count, blocked) = match data {
            [0xa1, 3, count] | [0xa2, 3, count, 4, 0xf4] => (*count, false),
            [0xa2, 3, count, 4, 0xf5] => (*count, true),
            _ => return Err("Invalid PIN retry reply"),
        };
        match count {
            0 => Err("PIN blocked. Use another key"),
            9.. => Err("Invalid PIN retry count"),
            _ if blocked => Err("PIN blocked. Reinsert key"),
            1 => Ok(LAST_RETRY),
            2 => Ok("Two PIN retries remaining"),
            3 => Ok("Three PIN retries remaining"),
            4 => Ok("Four PIN retries remaining"),
            5 => Ok("Five PIN retries remaining"),
            6 => Ok("Six PIN retries remaining"),
            7 => Ok("Seven PIN retries remaining"),
            8 => Ok("Eight PIN retries remaining"),
        }
    })
}

fn response<Output>(
    channel: [u8; 4],
    read: impl FnMut(&mut [u8; 64]) -> Check,
    decode: impl FnOnce(&[u8]) -> Result<Output, &'static str>,
) -> Result<Output, &'static str> {
    transaction(channel, false, read, decode)
}

pub fn transaction<Output>(
    channel: [u8; 4],
    allow_touch: bool,
    mut read: impl FnMut(&mut [u8; 64]) -> Check,
    decode: impl FnOnce(&[u8]) -> Result<Output, &'static str>,
) -> Result<Output, &'static str> {
    let mut packet = Zeroizing::new([0; 64]);
    let limit = if allow_touch { 600 } else { MAX_KEEPALIVES };
    for count in 0..=limit {
        read(&mut packet)?;
        if packet[..4] != channel {
            return Err("Wrong CTAP2 channel");
        }
        match packet[4] {
            CBOR => break,
            KEEPALIVE if packet[5..7] != [0, 1] => return Err("Invalid keepalive length"),
            KEEPALIVE => match packet[7] {
                2 if allow_touch && count < limit => continue,
                1 if count < limit => continue,
                1 => return Err("CTAP2 processing timeout"),
                2 => return Err("Unexpected touch request"),
                _ => return Err("Invalid keepalive status"),
            },
            ERROR if packet[5..7] != [0, 1] => return Err("Invalid HID error length"),
            ERROR => {
                return Err(match packet[7] {
                    0x01 => "Invalid HID command",
                    0x03 => "Invalid HID message length",
                    0x05 => "HID message timeout",
                    0x06 => "HID channel busy",
                    0x0b => "Invalid HID channel",
                    _ => "CTAP2 HID error",
                });
            }
            _ => return Err("Wrong CTAP2 command"),
        }
    }
    let length = u16::from_be_bytes([packet[5], packet[6]]) as usize;
    let mut message = Zeroizing::new([0; 2048]);
    if length == 0 || length > message.len() {
        return Err("Invalid CTAP2 length");
    }
    match packet[7] {
        0 => (),
        0x2e => return Err("No matching credential"),
        0x2d => return Err("Authentication cancelled"),
        0x2f | 0x3a => return Err("Authentication timed out"),
        0x31 => return Err("Incorrect PIN. Not retried"),
        0x33 => return Err("PIN authorization failed"),
        0x32 => return Err("PIN blocked. Use another key"),
        0x34 => return Err("PIN blocked. Reinsert key"),
        _ => return Err("Key rejected CTAP2 command"),
    }
    let first = length.min(57);
    message[..first].copy_from_slice(&packet[7..7 + first]);
    for (sequence, chunk) in message[first..length].chunks_mut(59).enumerate() {
        read(&mut packet)?;
        if packet[..4] != channel || packet[4] as usize != sequence {
            return Err("CTAP2 packet out of order");
        }
        chunk.copy_from_slice(&packet[5..5 + chunk.len()]);
    }
    decode(&message[1..length])
}

#[derive(Default)]
struct Capabilities {
    fido2: bool,
    hmac: bool,
    protection: bool,
    pin: Option<bool>,
    permissions: Option<bool>,
    protocol_two: bool,
    max_credentials: Option<u64>,
    max_message: Option<usize>,
    force_change: bool,
    es256: bool,
}

impl Capabilities {
    fn check(self) -> Check {
        if !self.fido2 {
            return Err("FIDO2 not advertised");
        }
        if !self.hmac {
            return Err("HMAC secret not advertised");
        }
        if !self.protection {
            return Err("CredProtect not advertised");
        }
        if !self.es256 {
            return Err("ES256 not advertised");
        }
        if !self.protocol_two {
            return Err("PIN protocol two not advertised");
        }
        if matches!(self.max_credentials, Some(0 | 1)) {
            return Err("Key cannot list two credentials");
        }
        match self.pin {
            None => Err("Client PIN not supported"),
            Some(false) => Err("PIN not configured"),
            Some(true) if self.force_change => Err("PIN change required"),
            Some(true) => Ok(()),
        }
    }
}

fn parse(bytes: &[u8]) -> Option<Capabilities> {
    let mut decoder = Decoder::new(bytes);
    let mut info = Capabilities::default();
    let mut previous = 0;
    for _ in 0..decoder.map().ok()?? {
        let key = decoder.u32().ok()?;
        if key <= previous {
            return None;
        }
        previous = key;
        match key {
            1 | 2 => {
                for _ in 0..decoder.array().ok()?? {
                    match (key, decoder.str().ok()?) {
                        (1, "FIDO_2_0" | "FIDO_2_1" | "FIDO_2_2") => info.fido2 = true,
                        (2, "hmac-secret") => info.hmac = true,
                        (2, "credProtect") => info.protection = true,
                        _ => (),
                    }
                }
            }
            4 => {
                for _ in 0..decoder.map().ok()?? {
                    let name = decoder.str().ok()?;
                    let value = decoder.bool().ok()?;
                    if name == "pinUvAuthToken" && info.permissions.replace(value).is_some() {
                        return None;
                    }
                    if name == "clientPin" && info.pin.replace(value).is_some() {
                        return None;
                    }
                }
            }
            5 => info.max_message = Some(decoder.u32().ok()? as usize),
            6 => {
                for _ in 0..decoder.array().ok()?? {
                    info.protocol_two |= decoder.u8().ok()? == 2;
                }
            }
            7 => info.max_credentials = Some(decoder.u64().ok()?),
            10 => {
                for _ in 0..decoder.array().ok()?? {
                    let mut algorithm = None;
                    let mut kind = None;
                    for _ in 0..decoder.map().ok()?? {
                        match decoder.str().ok()? {
                            "alg" if algorithm.is_none() => algorithm = Some(decoder.i32().ok()?),
                            "type" if kind.is_none() => kind = Some(decoder.str().ok()?),
                            "alg" | "type" => return None,
                            _ => decoder.skip().ok()?,
                        }
                    }
                    info.es256 |= algorithm == Some(-7) && kind == Some("public-key");
                }
            }
            12 => info.force_change = decoder.bool().ok()?,
            _ => decoder.skip().ok()?,
        }
    }
    (decoder.position() == bytes.len()).then_some(info)
}

pub fn self_test() -> Check {
    let peer = p256::PublicKey::from_affine(p256::AffinePoint::GENERATOR)
        .map_err(|_| "Invalid test point")?;
    let mut seed = [0; 32];
    seed[31] = 2;
    let keys = derive_keys(&peer, &seed)?;
    let expected = [
        [
            100, 202, 84, 28, 116, 115, 228, 165, 38, 164, 71, 166, 95, 36, 199, 85, 214, 9, 143,
            131, 65, 214, 115, 24, 148, 187, 36, 30, 106, 107, 242, 137,
        ],
        [
            255, 221, 17, 218, 102, 86, 102, 249, 229, 169, 155, 161, 138, 28, 246, 116, 164, 241,
            173, 246, 138, 67, 107, 249, 215, 242, 25, 152, 9, 16, 232, 119,
        ],
    ];
    if *keys != expected {
        return Err("Protocol two self test failed");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHANNEL: [u8; 4] = [1, 2, 3, 4];
    const INFO: &[u8] = b"\xa7\x01\x81hFIDO_2_1\x02\x82khmac-secretkcredProtect\x03\x50abcdefghijklmnop\x04\xa1iclientPin\xf5\x06\x82\x02\x01\x0a\x81\xa2calg\x26dtypejpublic-key\x0c\xf4";

    fn packets() -> [[u8; 64]; 2] {
        let mut first = request(CHANNEL);
        first[6] = (INFO.len() + 1) as u8;
        first[7] = 0;
        first[8..].copy_from_slice(&INFO[..56]);
        let mut second = [0; 64];
        second[..4].copy_from_slice(&CHANNEL);
        second[5..5 + INFO.len() - 56].copy_from_slice(&INFO[56..]);
        [first, second]
    }

    fn replay(packets: &[[u8; 64]]) -> Check {
        let mut frames = packets.iter();
        receive(CHANNEL, |buffer| {
            *buffer = *frames.next().ok_or("Timeout")?;
            Ok(())
        })
        .map(|_| ())
    }

    #[test]
    fn selection_and_cancel_send_no_parameters() {
        let select = selection_request(CHANNEL);
        assert_eq!(select[..8], [1, 2, 3, 4, 0x90, 0, 1, 11]);
        assert_eq!(select[8..], [0; 56]);
        let cancel = cancel_request(CHANNEL);
        assert_eq!(cancel[..5], [1, 2, 3, 4, 0x91]);
        assert_eq!(cancel[5..], [0; 59]);
    }

    #[test]
    fn only_a_complete_selection_success_confirms_touch() {
        let mut success = request(CHANNEL);
        success[7] = 0;
        let mut waiting = success;
        waiting[4] = KEEPALIVE;
        waiting[7] = 2;
        let mut processing = waiting;
        processing[7] = 1;
        let run = |frames: &[[u8; 64]]| {
            let mut frames = frames.iter();
            selection(CHANNEL, |packet| {
                *packet = *frames.next().ok_or("Touch timed out")?;
                Ok(())
            })
        };
        assert_eq!(run(&[processing, waiting, waiting, success]), Ok(()));
        assert_eq!(run(&[waiting; 100]), Err("Touch timed out"));
        for index in [0, 4, 5, 6, 7] {
            let mut invalid = success;
            invalid[index] ^= 1;
            assert!(run(&[invalid, success]).is_err());
        }
        waiting[7] = 3;
        assert!(run(&[waiting, success]).is_err());
    }

    #[test]
    fn check_advertised_capacity_for_primary_and_backup() {
        assert_eq!(parse(INFO).unwrap().check(), Ok(()));
        let index = INFO.windows(2).position(|part| part == [10, 0x81]).unwrap();
        for limit in [0, 1, 2, 8, 0xf5] {
            let mut data = INFO.to_vec();
            data[0] += 1;
            data.splice(index..index, [7, limit]);
            if limit == 0xf5 {
                assert!(parse(&data).is_none());
            } else {
                assert_eq!(parse(&data).unwrap().check().is_ok(), limit >= 2);
            }
        }
    }

    #[test]
    fn require_protocol_two_in_either_order() {
        let mut data = INFO.to_vec();
        let index = data
            .windows(4)
            .position(|part| part == [6, 0x82, 2, 1])
            .unwrap();
        data.swap(index + 2, index + 3);
        assert_eq!(parse(&data).unwrap().check(), Ok(()));
        data[index + 3] = 3;
        assert!(parse(&data).unwrap().check().is_err());
    }

    #[test]
    fn agreement_requires_a_complete_valid_cose_public_key() {
        use p256::elliptic_curve::sec1::ToEncodedPoint;
        let query = agreement_request(CHANNEL);
        assert_eq!(query[..13], [1, 2, 3, 4, 0x90, 0, 6, 6, 0xa2, 1, 2, 2, 2]);
        assert_eq!(query[13..], [0; 51]);
        let point = p256::AffinePoint::GENERATOR.to_encoded_point(false);
        let mut data = vec![0xa1, 1, 0xa5, 1, 2, 3, 0x38, 24, 0x20, 1, 0x21, 0x58, 32];
        data.extend_from_slice(point.x().unwrap());
        data.extend_from_slice(&[0x22, 0x58, 32]);
        data.extend_from_slice(point.y().unwrap());
        let mut frames = packets();
        frames[0][6] = 81;
        frames[0][8..].copy_from_slice(&data[..56]);
        frames[1][5..29].copy_from_slice(&data[56..]);
        let mut frames = frames.into_iter();
        let mut samples = [1, 2].into_iter();
        agreement(
            CHANNEL,
            |packet| {
                *packet = frames.next().ok_or("Timeout")?;
                Ok(())
            },
            |seed| {
                seed[31] = samples.next().unwrap();
                Ok(())
            },
            None,
            1024,
        )
        .unwrap();
        for index in [1, 4, 7, 9, 10, 12, 45, 47, 79] {
            data[index] ^= 1;
            assert!(validate_key(&data).is_err());
            data[index] ^= 1;
        }
        assert!(validate_key(&data[..79]).is_err());
        data.push(0);
        assert!(validate_key(&data).is_err());
    }

    #[test]
    fn protocol_two_keys_match_independent_hkdf_for_twice_the_generator() {
        assert_eq!(self_test(), Ok(()));
    }

    #[test]
    fn firmware_rng_rejects_zero_repeated_or_failed_reads() {
        for values in [[0, 1], [1, 0], [7, 7]] {
            let mut samples = values.into_iter();
            assert!(
                checked_seed(|buffer| {
                    buffer.fill(samples.next().unwrap());
                    Ok(())
                })
                .is_err()
            );
        }
        let mut reads = [Ok(()), Err("RNG failed")].into_iter();
        assert_eq!(
            checked_seed(|_| reads.next().unwrap()).err(),
            Some("RNG failed")
        );
    }

    #[test]
    fn reject_invalid_ephemeral_scalars() {
        let peer = p256::PublicKey::from_affine(p256::AffinePoint::GENERATOR).unwrap();
        for seed in [[0; 32], [255; 32]] {
            assert!(derive_keys(&peer, &seed).is_err());
        }
    }

    #[test]
    fn retry_query_contains_only_get_retries() {
        let packet = retry_request(CHANNEL);
        assert_eq!(packet[..11], [1, 2, 3, 4, 0x90, 0, 4, 6, 0xa1, 2, 1]);
        assert_eq!(packet[11..], [0; 53]);
    }

    #[test]
    fn distinguish_blocked_and_malformed_retry_states() {
        let status = |data: &[u8]| {
            retry_status(CHANNEL, |packet| {
                *packet = request(CHANNEL);
                packet[6] = data.len() as u8;
                packet[7..7 + data.len()].copy_from_slice(data);
                Ok(())
            })
        };
        assert_eq!(status(&[0, 0xa1, 3, 8]), Ok("Eight PIN retries remaining"));
        assert_eq!(
            status(&[0, 0xa2, 3, 1, 4, 0xf4]),
            Ok("Only one PIN retry remaining")
        );
        assert_eq!(
            status(&[0, 0xa2, 3, 2, 4, 0xf5]),
            Err("PIN blocked. Reinsert key")
        );
        assert_eq!(
            status(&[0, 0xa1, 3, 0]),
            Err("PIN blocked. Use another key")
        );
        assert_eq!(status(&[0x32]), status(&[0, 0xa1, 3, 0]));
        assert_eq!(status(&[0x34]), status(&[0, 0xa2, 3, 2, 4, 0xf5]));
        for invalid in [
            &[0, 0xa0][..],
            &[0, 0xa1, 3],
            &[0, 0xa1, 3, 9],
            &[0, 0xa1, 3, 1, 0],
            &[0, 0xa2, 3, 2, 3, 1],
            &[0, 0xa2, 3, 2, 4, 1],
        ] {
            assert!(status(invalid).is_err());
        }
    }

    #[test]
    fn read_only_command_and_fragmented_reply() {
        let packet = request(CHANNEL);
        assert_eq!(packet[..8], [1, 2, 3, 4, 0x90, 0, 1, 4]);
        assert_eq!(packet[8..], [0; 56]);
        assert_eq!(replay(&packets()), Ok(()));
    }

    #[test]
    fn processing_keepalives_before_fragmented_reply() {
        let mut processing = request(CHANNEL);
        processing[4] = KEEPALIVE;
        processing[7] = 1;
        let [first, second] = packets();
        assert_eq!(replay(&[processing, processing, first, second]), Ok(()));
        assert_eq!(replay(&[processing]), Err("Timeout"));
        assert_eq!(
            replay(&[processing; MAX_KEEPALIVES + 1]),
            Err("CTAP2 processing timeout")
        );
        for (offset, value) in [(0, 0), (5, 1), (6, 2), (7, 0), (7, 2), (7, 3)] {
            let mut invalid = processing;
            invalid[offset] = value;
            assert!(replay(&[invalid, first, second]).is_err());
        }
        assert!(replay(&[first, processing, second]).is_err());
    }

    #[test]
    fn authentication_errors_stop_before_decoding_or_retrying() {
        for (status, expected) in [
            (0x31, "Incorrect PIN. Not retried"),
            (0x34, "PIN blocked. Reinsert key"),
            (0x32, "PIN blocked. Use another key"),
            (0x2e, "No matching credential"),
            (0x2d, "Authentication cancelled"),
        ] {
            let mut frame = request(CHANNEL);
            frame[7] = status;
            let mut reply = Some(frame);
            let result: Check = transaction(
                CHANNEL,
                false,
                |packet| {
                    *packet = reply.take().unwrap();
                    Ok(())
                },
                |_| panic!(),
            );
            assert_eq!(result, Err(expected));
        }
    }

    #[test]
    fn only_assertions_can_wait_for_presence() {
        let mut waiting = request(CHANNEL);
        waiting[4] = KEEPALIVE;
        waiting[7] = 2;
        let mut complete = request(CHANNEL);
        complete[7] = 0;
        for allow_touch in [true, false] {
            let mut frames = [waiting, complete].into_iter();
            let result = transaction(
                CHANNEL,
                allow_touch,
                |packet| {
                    *packet = frames.next().unwrap();
                    Ok(())
                },
                |_| Ok(()),
            );
            assert_eq!(result.is_ok(), allow_touch);
        }
    }

    #[test]
    fn report_hid_errors_without_retrying() {
        let mut error = request(CHANNEL);
        error[4] = ERROR;
        error[7] = 6;
        assert_eq!(replay(&[error]), Err("HID channel busy"));
        error[6] = 0;
        assert_eq!(replay(&[error]), Err("Invalid HID error length"));
    }

    #[test]
    fn reject_bad_framing_and_status() {
        for (frame, offset) in [(0, 0), (0, 4), (0, 5), (0, 7), (1, 0), (1, 4)] {
            let mut frames = packets();
            frames[frame][offset] ^= 0xff;
            assert!(replay(&frames).is_err());
        }
        assert_eq!(replay(&packets()[..1]), Err("Timeout"));
    }

    #[test]
    fn reject_incomplete_or_ambiguous_maps() {
        for size in 0..INFO.len() {
            assert!(parse(&INFO[..size]).is_none());
        }
        assert!(parse(&[INFO, &[0]].concat()).is_none());
        assert!(parse(b"\xa2\x01\x80\x01\x80").is_none());
        assert!(parse(b"\xa1\x04\xa2iclientPin\xf4iclientPin\xf5").is_none());
    }

    #[test]
    fn require_every_advertised_prerequisite() {
        for field in [
            "FIDO_2_1",
            "hmac-secret",
            "credProtect",
            "clientPin",
            "public-key",
        ] {
            let mut data = INFO.to_vec();
            let index = data
                .windows(field.len())
                .position(|part| part == field.as_bytes())
                .unwrap();
            data[index] = b'X';
            assert!(parse(&data).unwrap().check().is_err());
        }
        for value in [0xf5, 0xf4, 0x26] {
            let mut data = INFO.to_vec();
            let index = data.iter().position(|byte| *byte == value).unwrap();
            data[index] ^= 1;
            assert!(parse(&data).unwrap().check().is_err());
        }
    }
}

use minicbor::Decoder;

const CBOR: u8 = 0x90;
const GET_INFO: u8 = 0x04;
const INVALID: &str = "Invalid GetInfo reply";
type Check = Result<(), &'static str>;

pub fn request(channel: [u8; 4]) -> [u8; 64] {
    let mut packet = [0; 64];
    packet[..4].copy_from_slice(&channel);
    packet[4..8].copy_from_slice(&[CBOR, 0, 1, GET_INFO]);
    packet
}

pub fn receive(channel: [u8; 4], mut read: impl FnMut(&mut [u8; 64]) -> Check) -> Check {
    let mut packet = [0; 64];
    read(&mut packet)?;
    if packet[..4] != channel || packet[4] != CBOR {
        return Err("Unexpected GetInfo packet");
    }
    let length = u16::from_be_bytes([packet[5], packet[6]]) as usize;
    let mut message = [0; 2048];
    if length == 0 || length > message.len() {
        return Err("Invalid GetInfo length");
    }
    if packet[7] != 0 {
        return Err("Key rejected GetInfo");
    }
    let first = length.min(57);
    message[..first].copy_from_slice(&packet[7..7 + first]);
    for (sequence, chunk) in message[first..length].chunks_mut(59).enumerate() {
        read(&mut packet)?;
        if packet[..4] != channel || packet[4] as usize != sequence {
            return Err("GetInfo packet out of order");
        }
        chunk.copy_from_slice(&packet[5..5 + chunk.len()]);
    }
    parse(&message[1..length]).ok_or(INVALID)?.check()
}

#[derive(Default)]
struct Capabilities {
    fido2: bool,
    hmac: bool,
    protection: bool,
    pin: Option<bool>,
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
                    if name == "clientPin" && info.pin.replace(value).is_some() {
                        return None;
                    }
                }
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    const CHANNEL: [u8; 4] = [1, 2, 3, 4];
    const INFO: &[u8] = b"\xa6\x01\x81hFIDO_2_1\x02\x82khmac-secretkcredProtect\x03\x50abcdefghijklmnop\x04\xa1iclientPin\xf5\x0a\x81\xa2calg\x26dtypejpublic-key\x0c\xf4";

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
    }

    #[test]
    fn read_only_command_and_fragmented_reply() {
        let packet = request(CHANNEL);
        assert_eq!(packet[..8], [1, 2, 3, 4, 0x90, 0, 1, 4]);
        assert_eq!(packet[8..], [0; 56]);
        assert_eq!(replay(&packets()), Ok(()));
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

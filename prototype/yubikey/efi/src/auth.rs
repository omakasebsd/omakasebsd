use aes::cipher::{BlockModeDecrypt, BlockModeEncrypt, KeyIvInit, block_padding::NoPadding};
use hmac::{Hmac, KeyInit, Mac};
use minicbor::{Encoder, encode::write::Cursor};
use p256::elliptic_curve::sec1::ToSec1Point;
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

pub struct Pin {
    bytes: Zeroizing<[u8; 63]>,
    length: usize,
}

impl Pin {
    pub fn new() -> Self {
        Self {
            bytes: Zeroizing::new([0; 63]),
            length: 0,
        }
    }

    pub fn input(&mut self, character: char) -> Result<bool, &'static str> {
        match character {
            '\r' if self.length >= 4 => return Ok(true),
            '\r' => return Err("PIN too short. Not sent"),
            '\u{8}' if self.length > 0 => {
                self.length -= 1;
                self.bytes[self.length].zeroize();
            }
            '\u{8}' => (),
            ' '..='~' if self.length < self.bytes.len() => {
                self.bytes[self.length] = character as u8;
                self.length += 1;
            }
            _ => return Err("Invalid PIN input. Not sent"),
        }
        Ok(false)
    }
}

pub struct Session {
    pub keys: Zeroizing<[[u8; 32]; 2]>,
    pub challenge: [u8; 32],
    pub public: p256::PublicKey,
    pub iv: [u8; 16],
    pub request: Zeroizing<[u8; 2560]>,
    pub length: usize,
}

impl Session {
    pub fn pin_request(&self, pin: &mut Pin, bytes: &mut [u8]) -> Result<usize, &'static str> {
        let length = core::mem::take(&mut pin.length);
        if length < 4 {
            pin.bytes.zeroize();
            return Err("PIN too short. Not sent");
        }
        let mut digest = Sha256::digest(&pin.bytes[..length]);
        pin.bytes.zeroize();
        let mut encrypted = Zeroizing::new([0; 32]);
        encrypted[..16].copy_from_slice(&self.iv);
        let result = cbc::Encryptor::<aes::Aes256>::new((&self.keys[1]).into(), (&self.iv).into())
            .encrypt_padded_b2b::<NoPadding>(&digest[..16], &mut encrypted[16..]);
        digest.as_mut_slice().zeroize();
        result.map_err(|_| "PIN encryption failed")?;
        let point = self.public.to_sec1_point(false);
        let mut encoder = Encoder::new(Cursor::new(bytes));
        let encode = |enc: &mut Encoder<Cursor<&mut [u8]>>| {
            enc.u8(6)?.map(6)?.u8(1)?.u8(2)?;
            enc.u8(2)?
                .u8(9)?
                .u8(3)?
                .map(5)?
                .u8(1)?
                .u8(2)?
                .u8(3)?
                .i8(-25)?
                .i8(-1)?
                .u8(1)?;
            enc.i8(-2)?
                .bytes(&point.as_bytes()[1..33])?
                .i8(-3)?
                .bytes(&point.as_bytes()[33..])?;
            enc.u8(6)?
                .bytes(&*encrypted)?
                .u8(9)?
                .u8(2)?
                .u8(10)?
                .str(omakase_unlock::RP)?;
            Ok::<(), minicbor::encode::Error<minicbor::encode::write::EndOfSlice>>(())
        };
        encode(&mut encoder).map_err(|_| "Cannot encode PIN command")?;
        Ok(encoder.into_writer().position())
    }

    pub fn authorize(&mut self, response: &[u8]) -> Result<&[u8], &'static str> {
        if response.len() != 52 || response[..4] != [0xa1, 2, 0x58, 48] {
            return Err("Invalid PIN token reply");
        }
        let end = self.length;
        if end < 2 || end > self.request.len() - 37 || self.request[..2] != [2, 0xa5] {
            return Err("Invalid assertion request");
        }
        let mut token = Zeroizing::new([0; 32]);
        let iv = response[4..]
            .first_chunk::<16>()
            .ok_or("Invalid token IV")?;
        cbc::Decryptor::<aes::Aes256>::new((&self.keys[1]).into(), iv.into())
            .decrypt_padded_b2b::<NoPadding>(&response[20..], &mut *token)
            .map_err(|_| "Token decryption failed")?;
        let mut mac = Hmac::<Sha256>::new_from_slice(&*token).map_err(|_| "Invalid PIN token")?;
        mac.update(&self.challenge);
        let mut auth = mac.finalize().into_bytes();
        self.request[1] = 0xa7;
        self.request[end..end + 3].copy_from_slice(&[6, 0x58, 32]);
        self.request[end + 3..end + 35].copy_from_slice(&auth);
        auth.as_mut_slice().zeroize();
        self.request[end + 35..end + 37].copy_from_slice(&[7, 2]);
        Ok(&self.request[..end + 37])
    }
}

pub fn send(
    channel: [u8; 4],
    command: &[u8],
    mut write: impl FnMut(&[u8; 64]) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    if command.is_empty() || command.len() > 7609 {
        return Err("Invalid command size");
    }
    let mut packet = Zeroizing::new([0; 64]);
    packet[..4].copy_from_slice(&channel);
    packet[4] = 0x90;
    packet[5..7].copy_from_slice(&(command.len() as u16).to_be_bytes());
    let first = command.len().min(57);
    packet[7..7 + first].copy_from_slice(&command[..first]);
    write(&packet)?;
    for (index, part) in command[first..].chunks(59).enumerate() {
        packet[4] = index as u8;
        packet[5..].fill(0);
        packet[5..5 + part.len()].copy_from_slice(part);
        write(&packet)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_truncation_or_silent_input_substitution() {
        let mut pin = Pin::new();
        assert!(pin.input('\r').is_err());
        assert!(pin.input('é').is_err());
        for _ in 0..63 {
            assert_eq!(pin.input('7'), Ok(false));
        }
        assert!(pin.input('8').is_err());
        pin.input('\u{8}').unwrap();
        assert_eq!(pin.bytes[62], 0);
        assert_eq!(pin.input('\r'), Ok(true));
    }

    #[test]
    fn pin_and_permission_are_bound_to_assertion() {
        let mut session = Session {
            keys: Zeroizing::new([[1; 32], [2; 32]]),
            challenge: [3; 32],
            public: p256::SecretKey::from_slice(&[4; 32]).unwrap().public_key(),
            iv: [5; 16],
            request: Zeroizing::new([0; 2560]),
            length: 2,
        };
        session.request[..2].copy_from_slice(&[2, 0xa5]);
        let mut pin = Pin::new();
        for digit in "1234".chars() {
            pin.input(digit).unwrap();
        }
        let mut bytes = [0; 256];
        let length = session.pin_request(&mut pin, &mut bytes).unwrap();
        assert!(pin.bytes.iter().all(|&byte| byte == 0));
        assert_eq!(pin.length, 0);
        assert!(session.pin_request(&mut pin, &mut bytes).is_err());
        for digit in "1234".chars() {
            pin.input(digit).unwrap();
        }
        assert!(session.pin_request(&mut pin, &mut []).is_err());
        assert!(pin.bytes.iter().all(|&byte| byte == 0));
        assert_eq!(pin.length, 0);
        assert_eq!(bytes[..7], [6, 0xa6, 1, 2, 2, 9, 3]);
        let mut decoder = minicbor::Decoder::new(&bytes[7..length]);
        decoder.skip().unwrap();
        assert_eq!(decoder.u8().unwrap(), 6);
        let encrypted = decoder.bytes().unwrap();
        let mut hash = [0; 16];
        cbc::Decryptor::<aes::Aes256>::new((&[2; 32]).into(), (&[5; 16]).into())
            .decrypt_padded_b2b::<NoPadding>(&encrypted[16..], &mut hash)
            .unwrap();
        assert_eq!(hash, Sha256::digest(b"1234")[..16]);
        assert_eq!(decoder.u8().unwrap(), 9);
        assert_eq!(decoder.u8().unwrap(), 2);
        assert_eq!(decoder.u8().unwrap(), 10);
        assert_eq!(decoder.str().unwrap(), omakase_unlock::RP);
        assert!(session.authorize(&[]).is_err());
        let mut reply = [6; 52];
        reply[..4].copy_from_slice(&[0xa1, 2, 0x58, 48]);
        cbc::Encryptor::<aes::Aes256>::new((&[2; 32]).into(), (&[6; 16]).into())
            .encrypt_padded_b2b::<NoPadding>(&[7; 32], &mut reply[20..])
            .unwrap();
        let command = session.authorize(&reply).unwrap();
        assert_eq!(command[..5], [2, 0xa7, 6, 0x58, 32]);
        let mut mac = Hmac::<Sha256>::new_from_slice(&[7; 32]).unwrap();
        mac.update(&[3; 32]);
        mac.verify_slice(&command[5..37]).unwrap();
        assert_eq!(command[37..], [7, 2]);
        assert!(session.authorize(&reply).is_err());
    }

    #[test]
    fn fragment_once_and_stop_on_failure() {
        let mut frames = Vec::new();
        send([1; 4], &[7; 117], |frame| {
            frames.push(*frame);
            Ok(())
        })
        .unwrap();
        assert_eq!(frames.len(), 3);
        assert_eq!(frames[0][4..7], [0x90, 0, 117]);
        assert_eq!(frames[1][4], 0);
        assert_eq!(frames[2][4..7], [1, 7, 0]);
        let mut writes = 0;
        assert!(
            send([1; 4], &[7; 117], |_| {
                writes += 1;
                Err("Stopped")
            })
            .is_err()
        );
        assert_eq!(writes, 1);
    }
}

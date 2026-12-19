#![no_std]
#![forbid(unsafe_code)]

use chacha20poly1305::{AeadInPlace, KeyInit, XChaCha20Poly1305};
use hkdf::Hkdf;
use minicbor::{Decoder, Encoder, encode::write::Cursor};
use sha2::Sha256;
use zeroize::Zeroizing;

const CONTEXT: &[u8] = b"OmakaseBSD disk-unlock v1";
pub const RP: &str = "unlock.omakasebsd.org";
const MAX_HEADER: usize = 1536;

pub const MAX_PAIR: usize = 2 * (MAX_HEADER + 96) + 16;

pub struct Pair<'a>([Record<'a>; 2]);

impl<'a> Pair<'a> {
    pub fn new(first: Record<'a>, second: Record<'a>) -> Result<Self, Error> {
        if first.volume != second.volume
            || first.generation != second.generation
            || first.id == second.id
            || first.credential.id == second.credential.id
            || first.credential.public_key == second.credential.public_key
            || first.credential.salt == second.credential.salt
        {
            return Err(Error::InvalidRecord);
        }
        Ok(Self([first, second]))
    }

    pub fn records(&self) -> &[Record<'a>; 2] {
        &self.0
    }

    pub fn salts(&self) -> [u8; 64] {
        let mut salts = [0; 64];
        for (chunk, record) in salts.as_chunks_mut::<32>().0.iter_mut().zip(&self.0) {
            *chunk = record.credential.salt;
        }
        salts
    }

    pub fn select(&self, id: &[u8]) -> Result<(&Record<'a>, usize), Error> {
        self.0
            .iter()
            .enumerate()
            .find(|(_, record)| record.credential.id == id)
            .map(|(index, record)| (record, index))
            .ok_or(Error::InvalidRecord)
    }

    pub fn encode(&self, destination: &mut [u8]) -> Result<usize, Error> {
        let mut encoder = Encoder::new(Cursor::new(destination));
        encoder
            .array(3)
            .and_then(|enc| enc.u8(1))
            .map_err(|_| Error::InvalidRecord)?;
        let mut buffer = [0; MAX_HEADER + 96];
        for record in &self.0 {
            let length = record.encode(&mut buffer)?;
            encoder
                .bytes(&buffer[..length])
                .map_err(|_| Error::InvalidRecord)?;
        }
        Ok(encoder.into_writer().position())
    }

    pub fn decode(bytes: &'a [u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_PAIR {
            return Err(Error::InvalidRecord);
        }
        let mut decoder = Decoder::new(bytes);
        if decoder.array().ok() != Some(Some(3)) || decoder.u8().ok() != Some(1) {
            return Err(Error::InvalidRecord);
        }
        let mut next = || Record::decode(decoder.bytes().map_err(|_| Error::InvalidRecord)?);
        let pair = Self::new(next()?, next()?)?;
        let mut canonical = [0; MAX_PAIR];
        let length = pair.encode(&mut canonical)?;
        if &canonical[..length] != bytes {
            return Err(Error::InvalidRecord);
        }
        Ok(pair)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Random,
    InvalidRecord,
    Authentication,
}

pub struct DiskSecret(Zeroizing<[u8; 64]>);

impl DiskSecret {
    fn validate(self) -> Result<Self, Error> {
        if !self.0.iter().all(|byte| b"0123456789abcdef".contains(byte)) {
            return Err(Error::InvalidRecord);
        }
        Ok(self)
    }

    #[cfg(target_os = "openbsd")]
    pub fn from_passphrase(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() != 64 {
            return Err(Error::InvalidRecord);
        }
        let mut data = Zeroizing::new([0; 64]);
        data.copy_from_slice(bytes);
        Self(data).validate()
    }

    pub fn unlock(
        self,
        consume: impl FnOnce(&[u8; 64]) -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        consume(&self.0)
    }
}

#[cfg(not(target_os = "uefi"))]
impl DiskSecret {
    pub fn generate() -> Result<Self, Error> {
        let mut random = Zeroizing::new([0u8; 32]);
        getrandom::fill(&mut *random).map_err(|_| Error::Random)?;
        let mut secret = Zeroizing::new([0u8; 64]);
        let digits = b"0123456789abcdef";
        for (pair, byte) in secret.as_chunks_mut::<2>().0.iter_mut().zip(random.iter()) {
            pair[0] = digits[usize::from(byte >> 4)];
            pair[1] = digits[usize::from(byte & 15)];
        }
        Ok(Self(secret))
    }
}

pub struct Credential<'a> {
    pub id: &'a [u8],
    pub public_key: [u8; 64],
    pub salt: [u8; 32],
}

pub struct Record<'a> {
    pub volume: [u8; 16],
    pub generation: u64,
    pub credential: Credential<'a>,
    id: [u8; 16],
    nonce: [u8; 24],
    ciphertext: [u8; 64],
    tag: [u8; 16],
}

#[cfg(not(target_os = "uefi"))]
fn random<const SIZE: usize>() -> Result<[u8; SIZE], Error> {
    let mut bytes = [0; SIZE];
    getrandom::fill(&mut bytes).map_err(|_| Error::Random)?;
    Ok(bytes)
}

impl<'a> Record<'a> {
    fn cipher(&self, output: &[u8; 32]) -> Result<XChaCha20Poly1305, Error> {
        let mut key = Zeroizing::new([0u8; 32]);
        Hkdf::<Sha256>::new(Some(&self.volume), output)
            .expand_multi_info(&[CONTEXT, &self.id], &mut *key)
            .map_err(|_| Error::InvalidRecord)?;
        Ok(XChaCha20Poly1305::new((&*key).into()))
    }

    fn header<'buf>(&self, buf: &'buf mut [u8; MAX_HEADER]) -> Result<&'buf [u8], Error> {
        if !(1..=1024).contains(&self.credential.id.len()) {
            return Err(Error::InvalidRecord);
        }
        let mut encoder = Encoder::new(Cursor::new(&mut buf[..]));
        encoder
            .array(11)
            .and_then(|enc| enc.u8(1))
            .and_then(|enc| enc.u8(1))
            .and_then(|enc| enc.bytes(&self.volume))
            .and_then(|enc| enc.u64(self.generation))
            .and_then(|enc| enc.bytes(&self.id))
            .and_then(|enc| enc.str(RP))
            .and_then(|enc| enc.bytes(self.credential.id))
            .and_then(|enc| enc.bytes(&self.credential.public_key))
            .and_then(|enc| enc.bytes(&self.credential.salt))
            .and_then(|enc| enc.bytes(&self.nonce))
            .and_then(|enc| enc.i8(-7))
            .map_err(|_| Error::InvalidRecord)?;
        let length = encoder.into_writer().position();
        Ok(&buf[..length])
    }

    #[cfg(not(target_os = "uefi"))]
    pub fn seal(
        volume: [u8; 16],
        generation: u64,
        credential: Credential<'a>,
        output: &[u8; 32],
        secret: &DiskSecret,
    ) -> Result<Self, Error> {
        let mut record = Self {
            volume,
            generation,
            credential,
            id: random()?,
            nonce: random()?,
            ciphertext: [0; 64],
            tag: [0; 16],
        };
        let mut buffer = [0; MAX_HEADER];
        let header = record.header(&mut buffer)?;
        let mut data = Zeroizing::new(*secret.0);
        record.tag = record
            .cipher(output)?
            .encrypt_in_place_detached((&record.nonce).into(), header, &mut *data)
            .map_err(|_| Error::Authentication)?
            .into();
        record.ciphertext = *data;
        Ok(record)
    }

    pub fn open(
        &self,
        volume: &[u8; 16],
        generation: u64,
        output: &[u8; 32],
    ) -> Result<DiskSecret, Error> {
        if volume != &self.volume || generation != self.generation {
            return Err(Error::InvalidRecord);
        }
        let mut buffer = [0; MAX_HEADER];
        let header = self.header(&mut buffer)?;
        let mut data = Zeroizing::new(self.ciphertext);
        self.cipher(output)?
            .decrypt_in_place_detached((&self.nonce).into(), header, &mut *data, (&self.tag).into())
            .map_err(|_| Error::Authentication)?;
        DiskSecret(data).validate()
    }

    pub fn encode(&self, destination: &mut [u8]) -> Result<usize, Error> {
        let mut buffer = [0; MAX_HEADER];
        let header = self.header(&mut buffer)?;
        let mut encoder = Encoder::new(Cursor::new(destination));
        encoder
            .array(3)
            .and_then(|enc| enc.bytes(header))
            .and_then(|enc| enc.bytes(&self.ciphertext))
            .and_then(|enc| enc.bytes(&self.tag))
            .map_err(|_| Error::InvalidRecord)?;
        Ok(encoder.into_writer().position())
    }

    pub fn decode(bytes: &'a [u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_HEADER + 96 {
            return Err(Error::InvalidRecord);
        }
        let mut outer = Decoder::new(bytes);
        if outer.array().ok() != Some(Some(3)) {
            return Err(Error::InvalidRecord);
        }
        let mut fields = Decoder::new(outer.bytes().map_err(|_| Error::InvalidRecord)?);
        if fields.array().ok() != Some(Some(11))
            || fields.u8().ok() != Some(1)
            || fields.u8().ok() != Some(1)
        {
            return Err(Error::InvalidRecord);
        }
        let volume = fixed(&mut fields)?;
        let generation = fields.u64().map_err(|_| Error::InvalidRecord)?;
        let id = fixed(&mut fields)?;
        if fields.str().ok() != Some(RP) {
            return Err(Error::InvalidRecord);
        }
        let credential = Credential {
            id: fields.bytes().map_err(|_| Error::InvalidRecord)?,
            public_key: fixed(&mut fields)?,
            salt: fixed(&mut fields)?,
        };
        let nonce = fixed(&mut fields)?;
        if fields.i8().ok() != Some(-7) {
            return Err(Error::InvalidRecord);
        }
        let record = Self {
            volume,
            generation,
            credential,
            id,
            nonce,
            ciphertext: fixed(&mut outer)?,
            tag: fixed(&mut outer)?,
        };
        let mut canonical = [0; MAX_HEADER + 96];
        let length = record.encode(&mut canonical)?;
        if &canonical[..length] != bytes {
            return Err(Error::InvalidRecord);
        }
        Ok(record)
    }
}

fn fixed<const SIZE: usize>(decoder: &mut Decoder<'_>) -> Result<[u8; SIZE], Error> {
    decoder
        .bytes()
        .ok()
        .and_then(|value| value.try_into().ok())
        .ok_or(Error::InvalidRecord)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn credential(id: &[u8]) -> Credential<'_> {
        Credential {
            id,
            public_key: [4; 64],
            salt: random().unwrap(),
        }
    }

    #[test]
    fn either_key_unlocks_same_secret() {
        let secret = DiskSecret::generate().unwrap();
        assert!(
            secret
                .0
                .iter()
                .all(|byte| b"0123456789abcdef".contains(byte))
        );
        let volume = [9; 16];
        for key in [1, 2] {
            let id = [key; 64];
            let record = Record::seal(volume, 1, credential(&id), &[key; 32], &secret).unwrap();
            let mut bytes = [0; 2048];
            let length = record.encode(&mut bytes).unwrap();
            let saved = Record::decode(&bytes[..length]).unwrap();
            assert!(saved.open(&volume, 1, &[key; 32]).unwrap().0 == secret.0);
            assert!(saved.open(&volume, 1, &[3 - key; 32]).is_err());
            assert!(saved.open(&[8; 16], 1, &[key; 32]).is_err());
            assert!(saved.open(&volume, 2, &[key; 32]).is_err());
        }
    }

    #[cfg(target_os = "openbsd")]
    #[test]
    fn import_only_exact_softraid_test_passphrases() {
        for value in [&[b'0'; 63][..], &[b'0'; 65], &[b'A'; 64], &[0; 64]] {
            assert!(DiskSecret::from_passphrase(value).is_err());
        }
        DiskSecret::from_passphrase(&[b'f'; 64])
            .unwrap()
            .unlock(|bytes| {
                assert_eq!(bytes, &[b'f'; 64]);
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn reject_authenticated_non_hex_disk_secret() {
        let secret = DiskSecret(Zeroizing::new([b'G'; 64]));
        let record = Record::seal([1; 16], 1, credential(b"primary"), &[7; 32], &secret).unwrap();
        assert!(matches!(
            record.open(&[1; 16], 1, &[7; 32]),
            Err(Error::InvalidRecord)
        ));
    }

    #[test]
    fn reject_corruption_and_truncation() {
        let secret = DiskSecret::generate().unwrap();
        let record = Record::seal([1; 16], 1, credential(b"primary"), &[7; 32], &secret).unwrap();
        let mut bytes = [0; 2048];
        let length = record.encode(&mut bytes).unwrap();
        assert!(Record::decode(&bytes[..length + 1]).is_err());
        for index in 0..length {
            assert!(Record::decode(&bytes[..index]).is_err());
            bytes[index] ^= 1;
            assert!(
                Record::decode(&bytes[..length])
                    .and_then(|record| record.open(&[1; 16], 1, &[7; 32]))
                    .is_err()
            );
            bytes[index] ^= 1;
        }
    }
}

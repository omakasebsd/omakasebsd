use aes::cipher::{BlockModeEncrypt, KeyIvInit, block_padding::NoPadding};
use hmac::{Hmac, Mac};
use minicbor::{Encoder, encode::write::Cursor};
use omakase_unlock::{MAX_PAIR, Pair};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use sha2::Sha256;

pub fn load<'a>(
    buffer: &'a mut [u8; MAX_PAIR + 1],
    mut read: impl FnMut(&mut [u8]) -> Result<usize, &'static str>,
) -> Result<Pair<'a>, &'static str> {
    let mut used = 0;
    loop {
        let count = read(&mut buffer[used..])?;
        if count == 0 {
            break;
        }
        if count > MAX_PAIR - used {
            return Err("Pair file too large");
        }
        used += count;
    }
    let pair = Pair::decode(&buffer[..used]).map_err(|_| "Invalid pair file")?;
    for record in pair.records() {
        let mut point = [4; 65];
        point[1..].copy_from_slice(&record.credential.public_key);
        p256::PublicKey::from_sec1_bytes(&point).map_err(|_| "Invalid credential public key")?;
    }
    Ok(pair)
}

pub fn assertion_inputs(
    pair: &Pair<'_>,
    public: &p256::PublicKey,
    keys: &[[u8; 32]; 2],
    iv: &[u8; 16],
    challenge: &[u8; 32],
    destination: &mut [u8],
) -> Result<usize, &'static str> {
    let mut encrypted = [0; 80];
    encrypted[..16].copy_from_slice(iv);
    cbc::Encryptor::<aes::Aes256>::new((&keys[1]).into(), iv.into())
        .encrypt_padded_b2b::<NoPadding>(&pair.salts(), &mut encrypted[16..])
        .map_err(|_| "Cannot encrypt salts")?;
    let mut mac = Hmac::<Sha256>::new_from_slice(&keys[0]).map_err(|_| "Invalid HMAC key")?;
    mac.update(&encrypted);
    let tag = mac.finalize().into_bytes();
    let point = public.to_encoded_point(false);
    let mut encoder = Encoder::new(Cursor::new(destination));
    let encode = |encoder: &mut Encoder<Cursor<&mut [u8]>>| {
        encoder
            .map(5)?
            .u8(1)?
            .str(omakase_unlock::RP)?
            .u8(2)?
            .bytes(challenge)?
            .u8(3)?
            .array(2)?;
        for record in pair.records() {
            encoder
                .map(2)?
                .str("id")?
                .bytes(record.credential.id)?
                .str("type")?
                .str("public-key")?;
        }
        encoder.u8(4)?.map(1)?.str("hmac-secret")?.map(4)?;
        encoder
            .u8(1)?
            .map(5)?
            .u8(1)?
            .u8(2)?
            .u8(3)?
            .i8(-25)?
            .i8(-1)?
            .u8(1)?;
        encoder
            .i8(-2)?
            .bytes(&point.as_bytes()[1..33])?
            .i8(-3)?
            .bytes(&point.as_bytes()[33..])?;
        encoder
            .u8(2)?
            .bytes(&encrypted)?
            .u8(3)?
            .bytes(&tag)?
            .u8(4)?
            .u8(2)?;
        encoder.u8(5)?.map(1)?.str("up")?.bool(true)?;
        Ok::<(), minicbor::encode::Error<minicbor::encode::write::EndOfSlice>>(())
    };
    encode(&mut encoder).map_err(|_| "Assertion inputs too large")?;
    Ok(encoder.into_writer().position())
}

#[cfg(test)]
mod tests {
    use super::*;
    use aes::cipher::BlockModeDecrypt;
    use omakase_unlock::{Credential, DiskSecret, Record};

    fn manifest(invalid: bool) -> Vec<u8> {
        let secret = DiskSecret::generate().unwrap();
        let seal = |index: u8, id: &'static [u8]| {
            let private = p256::SecretKey::from_slice(&[index; 32]).unwrap();
            let mut public_key = [0; 64];
            if !invalid || index == 1 {
                public_key
                    .copy_from_slice(&private.public_key().to_encoded_point(false).as_bytes()[1..]);
            }
            Record::seal(
                [1; 16],
                1,
                Credential {
                    id,
                    public_key,
                    salt: [index; 32],
                },
                &[index; 32],
                &secret,
            )
            .unwrap()
        };
        let pair = Pair::new(seal(1, b"primary"), seal(2, b"backup")).unwrap();
        let mut bytes = vec![0; MAX_PAIR];
        let length = pair.encode(&mut bytes).unwrap();
        bytes.truncate(length);
        bytes
    }

    #[test]
    fn reject_bad_files_and_read_failures() {
        let mut buffer = [0; MAX_PAIR + 1];
        for bytes in [vec![], manifest(true), vec![0; MAX_PAIR + 1]] {
            let mut source = bytes.as_slice();
            assert!(
                load(&mut buffer, |out| Ok(
                    std::io::Read::read(&mut source, out).unwrap()
                ))
                .is_err()
            );
        }
        assert!(load(&mut buffer, |_| Err("Read failed")).is_err());
    }

    #[test]
    fn prepare_both_credentials_and_authenticated_salts_in_record_order() {
        let bytes = manifest(false);
        let mut source = bytes.as_slice();
        let mut buffer = [0; MAX_PAIR + 1];
        let pair = load(&mut buffer, |out| {
            Ok(std::io::Read::read(&mut source, &mut out[..7]).unwrap())
        })
        .unwrap();
        let public = p256::SecretKey::from_slice(&[9; 32]).unwrap().public_key();
        let keys = [[3; 32], [4; 32]];
        let mut output = [0; 2400];
        assert!(
            assertion_inputs(&pair, &public, &keys, &[5; 16], &[6; 32], &mut output[..12]).is_err()
        );
        let length =
            assertion_inputs(&pair, &public, &keys, &[5; 16], &[6; 32], &mut output).unwrap();
        let mut decoder = minicbor::Decoder::new(&output[..length]);
        assert_eq!(decoder.map().unwrap(), Some(5));
        assert_eq!(decoder.u8().unwrap(), 1);
        assert_eq!(decoder.str().unwrap(), omakase_unlock::RP);
        assert_eq!(decoder.u8().unwrap(), 2);
        assert_eq!(decoder.bytes().unwrap(), &[6; 32]);
        assert_eq!(decoder.u8().unwrap(), 3);
        assert_eq!(decoder.array().unwrap(), Some(2));
        for id in [b"primary".as_slice(), b"backup"] {
            assert_eq!(decoder.map().unwrap(), Some(2));
            assert_eq!(decoder.str().unwrap(), "id");
            assert_eq!(decoder.bytes().unwrap(), id);
            assert_eq!(decoder.str().unwrap(), "type");
            assert_eq!(decoder.str().unwrap(), "public-key");
        }
        assert_eq!(decoder.u8().unwrap(), 4);
        assert_eq!(decoder.map().unwrap(), Some(1));
        assert_eq!(decoder.str().unwrap(), "hmac-secret");
        assert_eq!(decoder.map().unwrap(), Some(4));
        assert_eq!(decoder.u8().unwrap(), 1);
        decoder.skip().unwrap();
        assert_eq!(decoder.u8().unwrap(), 2);
        let encrypted = decoder.bytes().unwrap();
        assert_eq!(&encrypted[..16], &[5; 16]);
        assert_eq!(decoder.u8().unwrap(), 3);
        let mut mac = Hmac::<Sha256>::new_from_slice(&keys[0]).unwrap();
        mac.update(encrypted);
        mac.verify_slice(decoder.bytes().unwrap()).unwrap();
        let mut salts = [0; 64];
        cbc::Decryptor::<aes::Aes256>::new((&keys[1]).into(), (&[5; 16]).into())
            .decrypt_padded_b2b::<NoPadding>(&encrypted[16..], &mut salts)
            .unwrap();
        assert_eq!(salts, pair.salts());
        assert_eq!(decoder.u8().unwrap(), 4);
        assert_eq!(decoder.u8().unwrap(), 2);
        assert_eq!(decoder.u8().unwrap(), 5);
        assert_eq!(decoder.map().unwrap(), Some(1));
        assert_eq!(decoder.str().unwrap(), "up");
        assert!(decoder.bool().unwrap());
        assert_eq!(decoder.position(), length);
    }
}

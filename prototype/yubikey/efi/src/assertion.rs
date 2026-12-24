use aes::cipher::{BlockModeDecrypt, KeyIvInit, block_padding::NoPadding};
use omakase_unlock::{DiskSecret, Pair, RP};
use p256::ecdsa::{Signature, VerifyingKey, signature::DigestVerifier};
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

struct Assertion<'a> {
    id: &'a [u8],
    auth: &'a [u8],
    signature: &'a [u8],
}

fn bytes<'a>(input: &mut &'a [u8]) -> Option<&'a [u8]> {
    let mut decoder = minicbor::Decoder::new(input);
    let value = decoder.bytes().ok()?;
    let header = match value.len() {
        0..=23 => 1,
        24..=255 => 2,
        256..=1024 => 3,
        _ => return None,
    };
    if decoder.position() != header + value.len() {
        return None;
    }
    *input = &input[decoder.position()..];
    Some(value)
}

fn parse(reply: &[u8]) -> Option<Assertion<'_>> {
    let (map, rest) = reply.split_first()?;
    let suffix: &[u8] = match map {
        0xa3 => &[],
        0xa4 => &[5, 1],
        _ => return None,
    };
    let mut rest = rest.strip_prefix(b"\x01\xa2\x62id")?;
    let id = bytes(&mut rest)?;
    rest = rest.strip_prefix(b"\x64type\x6apublic-key\x02")?;
    let auth = bytes(&mut rest)?;
    rest = rest.strip_prefix(&[3])?;
    let signature = bytes(&mut rest)?;
    if id.is_empty() || !(8..=72).contains(&signature.len()) || rest != suffix {
        return None;
    }
    Some(Assertion {
        id,
        auth,
        signature,
    })
}

pub fn verify(
    reply: &[u8],
    pair: &Pair<'_>,
    challenge: &[u8; 32],
    keys: &[[u8; 32]; 2],
    volume: &[u8; 16],
    generation: u64,
) -> Result<DiskSecret, &'static str> {
    let assertion = parse(reply).ok_or("Invalid assertion reply")?;
    let (record, index) = pair
        .select(assertion.id)
        .map_err(|_| "Unknown credential")?;
    let auth = assertion.auth;
    let (header, extensions) = auth
        .split_at_checked(37)
        .ok_or("Short authenticator data")?;
    if header[..32] != Sha256::digest(RP)[..] || header[32] != 0x85 {
        return Err("Invalid assertion RP or flags");
    }
    let encrypted: &[u8; 80] = extensions
        .strip_prefix(b"\xa1\x6bhmac-secret\x58\x50")
        .and_then(|data| data.try_into().ok())
        .ok_or("Invalid hmac-secret output")?;
    let mut point = [4; 65];
    point[1..].copy_from_slice(&record.credential.public_key);
    let public =
        VerifyingKey::from_sec1_bytes(&point).map_err(|_| "Invalid credential public key")?;
    let signature =
        Signature::from_der(assertion.signature).map_err(|_| "Invalid ES256 signature")?;
    public
        .verify_digest(
            |digest: &mut Sha256| {
                digest.update(auth);
                digest.update(challenge);
                Ok(())
            },
            &signature,
        )
        .map_err(|_| "Assertion signature failed")?;

    let (iv, ciphertext) = encrypted
        .split_first_chunk::<16>()
        .ok_or("Missing hmac-secret IV")?;
    let mut outputs = Zeroizing::new([0u8; 64]);
    cbc::Decryptor::<aes::Aes256>::new((&keys[1]).into(), iv.into())
        .decrypt_padded_b2b::<NoPadding>(ciphertext, &mut *outputs)
        .map_err(|_| "Cannot decrypt hmac-secret")?;
    let result = record.open(volume, generation, &outputs.as_chunks::<32>().0[index]);
    outputs.zeroize();
    result.map_err(|_| "Disk secret authentication failed")
}

#[cfg(test)]
mod tests {
    use super::*;
    use aes::cipher::BlockModeEncrypt;
    use minicbor::{Encoder, encode::write::Cursor};
    use omakase_unlock::{Credential, Record};
    use p256::ecdsa::{SigningKey, signature::Signer};

    const VOLUME: [u8; 16] = [9; 16];
    const CHALLENGE: [u8; 32] = [8; 32];
    const KEYS: [[u8; 32]; 2] = [[6; 32], [7; 32]];

    fn signer(n: u8) -> SigningKey {
        SigningKey::from_slice(&[n; 32]).unwrap()
    }

    fn pair() -> Pair<'static> {
        let secret = DiskSecret::generate().unwrap();
        let seal = |n, id: &'static [u8]| {
            let point = signer(n).verifying_key().to_sec1_point(false);
            let credential = Credential {
                id,
                public_key: point.as_bytes()[1..].try_into().unwrap(),
                salt: [n; 32],
            };
            Record::seal(VOLUME, 3, credential, &[n + 2; 32], &secret).unwrap()
        };
        Pair::new(seal(1, b"primary"), seal(2, b"backup")).unwrap()
    }

    fn auth() -> Vec<u8> {
        let mut data = Sha256::digest(RP).to_vec();
        data.extend([0x85, 0, 0, 0, 7]);
        let mut encrypted = [5; 80];
        cbc::Encryptor::<aes::Aes256>::new((&KEYS[1]).into(), (&[5; 16]).into())
            .encrypt_padded_b2b::<NoPadding>(&[[3; 32], [4; 32]].concat(), &mut encrypted[16..])
            .unwrap();
        let mut extension = [0; 128];
        let mut encoder = Encoder::new(Cursor::new(&mut extension[..]));
        encoder
            .map(1)
            .unwrap()
            .str("hmac-secret")
            .unwrap()
            .bytes(&encrypted)
            .unwrap();
        let length = encoder.into_writer().position();
        data.extend_from_slice(&extension[..length]);
        data
    }

    fn reply(id: &[u8], n: u8, data: &[u8], count: Option<u8>) -> Vec<u8> {
        let signature: Signature = signer(n).sign(&[data, &CHALLENGE].concat());
        let mut buffer = [0; 2048];
        let mut encoder = Encoder::new(Cursor::new(&mut buffer[..]));
        encoder.map(if count.is_some() { 4 } else { 3 }).unwrap();
        encoder.u8(1).unwrap().map(2).unwrap();
        encoder.str("id").unwrap().bytes(id).unwrap();
        encoder.str("type").unwrap().str("public-key").unwrap();
        encoder.u8(2).unwrap().bytes(data).unwrap();
        encoder
            .u8(3)
            .unwrap()
            .bytes(signature.to_der().as_bytes())
            .unwrap();
        if let Some(count) = count {
            encoder.u8(5).unwrap().u8(count).unwrap();
        }
        let length = encoder.into_writer().position();
        buffer[..length].to_vec()
    }

    fn check(pair: &Pair<'_>, message: &[u8]) -> bool {
        verify(message, pair, &CHALLENGE, &KEYS, &VOLUME, 3).is_ok()
    }

    #[test]
    fn unlocks_only_the_matching_record_and_half() {
        let pair = pair();
        let data = auth();
        assert!(check(&pair, &reply(b"primary", 1, &data, None)));
        assert!(check(&pair, &reply(b"backup", 2, &data, Some(1))));
        assert!(!check(&pair, &reply(b"backup", 1, &data, None)));
        assert!(!check(&pair, &reply(b"other", 1, &data, None)));
        let mut wrong = data;
        *wrong.last_mut().unwrap() ^= 1;
        assert!(!check(&pair, &reply(b"backup", 2, &wrong, None)));
    }

    #[test]
    fn binds_challenge_signed_data_and_record_context() {
        let pair = pair();
        let data = auth();
        let mut message = reply(b"primary", 1, &data, None);
        assert!(verify(&message, &pair, &[0; 32], &KEYS, &VOLUME, 3).is_err());
        assert!(verify(&message, &pair, &CHALLENGE, &[[1; 32]; 2], &VOLUME, 3).is_err());
        assert!(verify(&message, &pair, &CHALLENGE, &KEYS, &[0; 16], 3).is_err());
        assert!(verify(&message, &pair, &CHALLENGE, &KEYS, &VOLUME, 4).is_err());
        let start = message.windows(data.len()).position(|w| w == data).unwrap();
        for index in [start + 36, start + data.len() - 1, message.len() - 1] {
            message[index] ^= 1;
            assert!(!check(&pair, &message));
            message[index] ^= 1;
        }
    }

    #[test]
    fn rejects_signed_bad_rp_flags_and_extensions() {
        let pair = pair();
        let mut data = auth();
        for (index, mask) in [
            (0, 1),
            (32, 1),
            (32, 4),
            (32, 128),
            (32, 64),
            (37, 3),
            (39, 1),
            (51, 1),
        ] {
            data[index] ^= mask;
            assert!(!check(&pair, &reply(b"primary", 1, &data, None)));
            data[index] ^= mask;
        }
        for length in [0, 36, 37, data.len() - 1] {
            assert!(!check(&pair, &reply(b"primary", 1, &data[..length], None)));
        }
        data.push(0);
        assert!(!check(&pair, &reply(b"primary", 1, &data, None)));
    }

    #[test]
    fn rejects_truncation_noncanonical_and_ambiguous_replies() {
        let pair = pair();
        let mut message = reply(b"primary", 1, &auth(), Some(1));
        for length in 0..message.len() {
            assert!(!check(&pair, &message[..length]));
        }
        for count in [0, 2] {
            *message.last_mut().unwrap() = count;
            assert!(!check(&pair, &message));
        }
        *message.last_mut().unwrap() = 1;
        message.push(0);
        assert!(!check(&pair, &message));
        message.pop();
        message.splice(6..7, [0x58, 7]);
        assert!(!check(&pair, &message));
        assert!(parse(&reply(&[1; 1025], 1, &auth(), None)).is_none());
    }
}

use omakase_unlock::{Credential, DiskSecret, MAX_PAIR, Pair, Record};

fn seal(secret: &DiskSecret, id: u8, volume: u8, generation: u64) -> Record<'static> {
    let credential = Credential {
        id: if id == 1 { b"primary" } else { b"backup" },
        public_key: [id; 64],
        salt: [id; 32],
    };
    Record::seal([volume; 16], generation, credential, &[id; 32], secret).unwrap()
}

#[test]
fn select_by_id_in_either_order() {
    let secret = DiskSecret::generate().unwrap();
    for order in [[1, 2], [2, 1]] {
        let pair = Pair::new(seal(&secret, order[0], 9, 1), seal(&secret, order[1], 9, 1)).unwrap();
        let mut bytes = [0; MAX_PAIR];
        let length = pair.encode(&mut bytes).unwrap();
        let saved = Pair::decode(&bytes[..length]).unwrap();
        assert!(saved.select(b"").is_err());
        assert!(saved.select(b"other").is_err());
        for (index, key) in order.into_iter().enumerate() {
            let name: &[u8] = if key == 1 { b"primary" } else { b"backup" };
            let (record, selected) = saved.select(name).unwrap();
            assert_eq!(selected, index);
            assert_eq!(saved.salts().as_chunks::<32>().0[index], [key; 32]);
            assert!(record.open(&[9; 16], 1, &[key; 32]).is_ok());
            assert!(record.open(&[9; 16], 1, &[3 - key; 32]).is_err());
        }
    }
}

#[test]
fn reject_mixed_and_duplicate_records() {
    let secret = DiskSecret::generate().unwrap();
    let primary = || seal(&secret, 1, 9, 1);
    assert!(Pair::new(primary(), primary()).is_err());
    assert!(Pair::new(primary(), seal(&secret, 2, 8, 1)).is_err());
    assert!(Pair::new(primary(), seal(&secret, 2, 9, 2)).is_err());
    let mut backup = seal(&secret, 2, 9, 1);
    backup.credential.salt = [1; 32];
    assert!(Pair::new(primary(), backup).is_err());
    let mut backup = seal(&secret, 2, 9, 1);
    backup.credential.id = b"primary";
    assert!(Pair::new(primary(), backup).is_err());
}

#[test]
fn reject_malformed_manifest_before_authentication() {
    let secret = DiskSecret::generate().unwrap();
    let pair = Pair::new(seal(&secret, 1, 9, 1), seal(&secret, 2, 9, 1)).unwrap();
    let mut bytes = [0; MAX_PAIR + 1];
    assert!(pair.encode(&mut bytes[..32]).is_err());
    let length = pair.encode(&mut bytes).unwrap();
    for end in 0..length {
        assert!(Pair::decode(&bytes[..end]).is_err());
    }
    assert!(Pair::decode(&bytes).is_err());
    assert!(Pair::decode(&bytes[..length + 1]).is_err());
    bytes[1] = 2;
    assert!(Pair::decode(&bytes[..length]).is_err());
    bytes.copy_within(2..length, 3);
    bytes[1..3].copy_from_slice(&[0x18, 1]);
    assert!(Pair::decode(&bytes[..length + 1]).is_err());
}

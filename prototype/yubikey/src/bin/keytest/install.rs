use super::*;
use std::io::IsTerminal;
use std::os::fd::{AsFd, AsRawFd};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::process::{Command, Stdio};

unsafe extern "C" {
    fn ioctl(fd: c_int, request: usize, ...) -> c_int;
    fn timingsafe_bcmp(a: *const u8, b: *const u8, len: usize) -> c_int;
}

fn targets(chunks: &[String]) -> Result<&'static str> {
    let level = match chunks {
        [_] => "-cC",
        [a, b] if a != b => "-c1C",
        _ => return Err("Expected one or two distinct RAID partitions".into()),
    };
    for chunk in chunks {
        let number = chunk
            .strip_prefix("sd")
            .or_else(|| chunk.strip_prefix("wd"))
            .and_then(|s| s.strip_suffix('a'))
            .and_then(|s| s.parse::<u16>().ok());
        if !number.is_some_and(|n| chunk[2..] == format!("{n}a")) {
            return Err("Expected a RAID chunk such as sd0a".into());
        }
    }
    Ok(level)
}

fn confirm(prompt: &str, expected: &str) -> Result<()> {
    eprintln!("{prompt}");
    let mut line = String::new();
    if io::stdin()
        .read_line(&mut line)
        .map_err(|_| "Console read failed")?
        == 0
        || line.trim() != expected
    {
        return Err("Cancelled".into());
    }
    Ok(())
}

fn supported_usb(info: &[u8; 540]) -> bool {
    info[264..266] == 0x0407u16.to_ne_bytes() && info[266..268] == 0x1050u16.to_ne_bytes()
}

fn attached() -> Result<Option<String>> {
    let mut found = None;
    for slot in 0..4 {
        let path = format!("/dev/fido/{slot}");
        let f = match OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(0x100)
            .open(&path)
        {
            Ok(f) => f,
            Err(e) if e.raw_os_error() == Some(6) => continue,
            Err(e) => return Err(format!("Cannot check {path}: {e}")),
        };
        let stat = f.metadata().map_err(|_| "Cannot identify FIDO node")?;
        if !stat.file_type().is_char_device() || stat.rdev() != (98 << 8) | slot {
            return Err("Unexpected FIDO device node".into());
        }
        if found.is_some() {
            return Err("Connect only one YubiKey at a time".into());
        }
        let mut info = [0u8; 540];
        let request = 0x40005570 | (info.len() << 16);
        if unsafe { ioctl(f.as_raw_fd(), request, info.as_mut_ptr()) } != 0 || !supported_usb(&info)
        {
            return Err("EFI requires a YubiKey in USB mode 1050:0407".into());
        }
        found = Some(path);
    }
    Ok(found)
}

fn open_key() -> Result<Device> {
    let device = Device::open(&attached()?.ok_or("No YubiKey found")?)?;
    device.check_efi()?;
    Ok(device)
}

fn insert(label: &str) -> Result<Device> {
    confirm(
        &format!("Insert only the {label} YubiKey, wait for detection, then press Enter."),
        "",
    )?;
    open_key()
}

fn remove() -> Result<()> {
    confirm(
        "Remove the key. Leave ALL keys disconnected and press Enter.",
        "",
    )?;
    if attached()?.is_some() {
        return Err("Key still connected".into());
    }
    Ok(())
}

struct Key {
    id: Vec<u8>,
    public_key: [u8; 64],
    salt: [u8; 32],
    output: Zeroizing<[u8; 32]>,
}

impl Key {
    fn enroll(label: &str, exclude: Option<&[u8]>) -> Result<Self> {
        let mut device = insert(label)?;
        if !unsafe { fido_dev_has_pin(device.0) } {
            device.setup()?;
            drop(device);
            device = open_key()?;
        }
        let pin = device.efi_pin()?;
        let (id, public_key) = device.create(&pin, exclude)?;
        let salt = hardware::random()?;
        let output = device.derive(
            &pin,
            &Credential {
                id: &id,
                public_key,
                salt,
            },
        )?;
        Ok(Self {
            id,
            public_key,
            salt,
            output,
        })
    }

    fn seal(&self, volume: [u8; 16], secret: &DiskSecret) -> Result<Record<'_>> {
        let credential = Credential {
            id: &self.id,
            public_key: self.public_key,
            salt: self.salt,
        };
        Record::seal(volume, 1, credential, &self.output, secret)
            .map_err(|_| "Wrapping failed".into())
    }
}

fn pair<'a>(keys: &'a [Key; 2], volume: [u8; 16], secret: &DiskSecret) -> Result<Pair<'a>> {
    Pair::new(keys[0].seal(volume, secret)?, keys[1].seal(volume, secret)?)
        .map_err(|_| "Duplicate or incompatible credentials".into())
}

fn equal(a: DiskSecret, b: DiskSecret) -> Result<()> {
    a.unlock(|left| {
        b.unlock(|right| {
            if unsafe { timingsafe_bcmp(left.as_ptr(), right.as_ptr(), left.len()) } != 0 {
                return Err("Keys recovered different disk secrets");
            }
            Ok(())
        })
    })
    .map_err(String::from)
}

fn create(
    level: &str,
    chunks: &[String],
    pass: &[u8; 64],
) -> std::result::Result<(), &'static str> {
    let mut child = Command::new("/sbin/bioctl")
        .env_clear()
        .args([
            "-Cforce",
            level,
            &format!("-l{}", chunks.join(",")),
            "-s",
            "softraid0",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Cannot launch bioctl")?;
    let sent = child.stdin.take().is_some_and(|mut pipe| {
        pipe.write_all(pass)
            .and_then(|_| pipe.write_all(b"\n"))
            .is_ok()
    });
    if !child.wait().is_ok_and(|status| status.success()) || !sent {
        return Err("bioctl creation failed; check disk state before retrying");
    }
    Ok(())
}

fn console(stream: impl AsFd + IsTerminal) -> bool {
    stream.is_terminal()
        && stream
            .as_fd()
            .try_clone_to_owned()
            .and_then(|fd| File::from(fd).metadata())
            .is_ok_and(|stat| stat.file_type().is_char_device() && matches!(stat.rdev(), 0 | 256))
}

pub(super) fn run(file: &str, chunks: &[String]) -> Result<()> {
    let level = targets(chunks)?;
    rescue::check_release()?;
    if !console(io::stdin())
        || !console(io::stdout())
        || !console(io::stderr())
        || !File::open("/dev/tty").is_ok_and(|tty| tty.is_terminal())
    {
        return Err("Enrollment requires a local console and controlling tty".into());
    }
    if std::fs::symlink_metadata(file).is_ok() {
        return Err("Manifest already exists".into());
    }
    confirm(
        &format!(
            "This erases {}. No recovery passphrase. Losing both key/PIN pairs or all manifest copies permanently locks you out. Type INSTALL to proceed:",
            chunks.join(",")
        ),
        "INSTALL",
    )?;
    let primary = Key::enroll("primary", None)?;
    remove()?;
    let backup = Key::enroll("backup", Some(&primary.id))?;
    let keys = [primary, backup];
    let secret = DiskSecret::generate().map_err(|_| "Cannot generate disk secret")?;
    let temporary = hardware::random()?;
    let trial = pair(&keys, temporary, &secret)?;
    remove()?;
    for (index, label) in ["primary", "backup"].into_iter().enumerate() {
        let recovered = insert(label)?.verify_slot(&trial, index)?;
        let expected = trial.records()[index]
            .open(&temporary, 1, &keys[index].output)
            .map_err(|_| "Trial unwrap failed")?;
        equal(recovered, expected)?;
        if index == 0 {
            remove()?;
        }
    }
    let mut destination = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(file)
        .map_err(|e| format!("Cannot reserve manifest: {e}"))?;
    eprintln!("Creating encrypted volume. Do not interrupt.");
    secret.unlock(|pass| create(level, chunks, pass))?;
    let recover = || {
        trial.records()[0]
            .open(&temporary, 1, &keys[0].output)
            .map_err(|_| "Trial unwrap failed")
    };
    let volume = rescue::created(chunks, recover()?)?;
    let manifest = pair(&keys, volume, &recover()?)?;
    let mut bytes = [0; MAX_PAIR];
    let n = manifest
        .encode(&mut bytes)
        .map_err(|_| "Manifest encoding failed")?;
    let decoded = Pair::decode(&bytes[..n]).map_err(|_| "Invalid manifest")?;
    for (record, key) in decoded.records().iter().zip(&keys) {
        equal(
            record
                .open(&volume, 1, &key.output)
                .map_err(|_| "Final unwrap failed")?,
            recover()?,
        )?;
    }
    destination
        .write_all(&bytes[..n])
        .and_then(|_| destination.sync_all())
        .map_err(|_| "Cannot save encrypted manifest")?;
    drop(destination);
    if read_bounded(file)? != bytes[..n] {
        return Err("Manifest readback failed".into());
    }
    eprintln!(
        "Encrypted volume created. Both keys verified. Keep a separate copy of the manifest."
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_usb_mode() {
        let mut info = [0; 540];
        info[264..268].copy_from_slice(&[7, 4, 0x50, 0x10]);
        assert!(supported_usb(&info));
        for i in 264..268 {
            info[i] ^= 1;
            assert!(!supported_usb(&info));
            info[i] ^= 1;
        }
    }

    #[test]
    fn strict_chunks() {
        assert_eq!(targets(&["sd0a".into()]).unwrap(), "-cC");
        assert_eq!(targets(&["sd1a".into(), "sd12a".into()]).unwrap(), "-c1C");
        assert!(targets(&["sd1a".into(), "sd1a".into()]).is_err());
        for bad in [
            "sd0a,sd1a",
            "sd0c",
            "/dev/sd0a",
            "sd+1a",
            "sd01a",
            "-s",
            "sd0a\n",
        ] {
            assert!(targets(&[bad.into()]).is_err());
        }
    }
}

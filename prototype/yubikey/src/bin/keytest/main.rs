use omakase_unlock::{Credential, DiskSecret, MAX_PAIR, Pair, Record};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
mod hardware;
#[cfg(all(target_os = "openbsd", target_arch = "x86_64"))]
mod install;
#[cfg(all(target_os = "openbsd", target_arch = "x86_64"))]
mod rescue;
use std::ptr;
use zeroize::Zeroizing;

type Handle = *mut c_void;
type Result<T> = std::result::Result<T, String>;

#[link(name = "fido2")]
unsafe extern "C" {
    fn fido_init(flags: c_int);
    fn fido_dev_new() -> Handle;
    fn fido_dev_free(device: *mut Handle);
    fn fido_dev_close(device: Handle) -> c_int;
    fn fido_dev_set_timeout(device: Handle, timeout: c_int) -> c_int;
    fn fido_dev_open(device: Handle, path: *const c_char) -> c_int;
    fn fido_dev_has_pin(device: Handle) -> bool;
    fn fido_dev_supports_pin(device: Handle) -> bool;
    fn fido_dev_get_retry_count(device: Handle, count: *mut c_int) -> c_int;
    fn fido_dev_set_pin(device: Handle, new_pin: *const c_char, old_pin: *const c_char) -> c_int;
    fn fido_strerr(status: c_int) -> *const c_char;
    fn readpassphrase(
        prompt: *const c_char,
        buffer: *mut c_char,
        length: usize,
        flags: c_int,
    ) -> *mut c_char;
    fn setrlimit(resource: c_int, limits: *const [u64; 2]) -> c_int;
    fn mlockall(flags: c_int) -> c_int;
}

fn check(status: c_int) -> Result<()> {
    if status == 0 {
        return Ok(());
    }
    Err(unsafe { CStr::from_ptr(fido_strerr(status)) }
        .to_string_lossy()
        .into_owned())
}

struct Device(Handle);

impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            fido_dev_close(self.0);
            fido_dev_free(&mut self.0);
        }
    }
}

impl Device {
    fn open(path: &str) -> Result<Self> {
        if !path.strip_prefix("/dev/fido/").is_some_and(|index| {
            !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit())
        }) {
            return Err("Expected /dev/fido/N".into());
        }
        let path = CString::new(path).unwrap();
        unsafe { fido_init(2) };
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        loop {
            match Self::connect(&path) {
                Err(_) if std::time::Instant::now() < deadline => {
                    std::thread::sleep(std::time::Duration::from_millis(200));
                }
                result => return result,
            }
        }
    }

    fn connect(path: &CStr) -> Result<Self> {
        unsafe {
            let mut raw = fido_dev_new();
            if raw.is_null() {
                return Err("Cannot allocate authenticator".into());
            }
            if let Err(error) = check(fido_dev_set_timeout(raw, 30000))
                .and_then(|_| check(fido_dev_open(raw, path.as_ptr())))
            {
                fido_dev_free(&mut raw);
                return Err(error);
            }
            Ok(Self(raw))
        }
    }

    fn setup(&self) -> Result<()> {
        if unsafe { fido_dev_has_pin(self.0) } {
            return Err("PIN already configured. No change made.".into());
        }
        if !unsafe { fido_dev_supports_pin(self.0) } {
            return Err("PIN not supported".into());
        }
        eprintln!(
            "This sets the first FIDO2 PIN, shared by ALL FIDO applications on this key. Forgetting it may require a reset that destroys credentials. This does not change your disk."
        );
        eprint!("Type SET to continue, or Enter to cancel: ");
        io::stderr().flush().map_err(|error| error.to_string())?;
        let mut reply = String::new();
        io::stdin()
            .read_line(&mut reply)
            .map_err(|error| error.to_string())?;
        if reply.trim() != "SET" {
            return Err("Cancelled".into());
        }
        let pin = read_pin(c"New FIDO2 PIN (6-63 ASCII characters): ", true)?;
        let confirm = read_pin(c"Confirm FIDO2 PIN: ", true)?;
        if pin != confirm {
            return Err("PINs differ. No change made.".into());
        }
        check(unsafe { fido_dev_set_pin(self.0, pin.as_ptr().cast(), ptr::null()) })?;
        println!("FIDO2 PIN configured.");
        Ok(())
    }
}

fn read_pin(prompt: &CStr, new: bool) -> Result<Zeroizing<[u8; 128]>> {
    let mut buffer = Zeroizing::new([0u8; 128]);
    if unsafe { readpassphrase(prompt.as_ptr(), buffer.as_mut_ptr().cast(), buffer.len(), 2) }
        .is_null()
    {
        return Err("A local terminal is required".into());
    }
    let bytes = CStr::from_bytes_until_nul(&*buffer)
        .map_err(|_| "Invalid PIN")?
        .to_bytes();
    if !(4..=63).contains(&bytes.len())
        || std::str::from_utf8(bytes).is_err()
        || (new && (bytes.len() < 6 || !bytes.iter().all(u8::is_ascii_graphic)))
    {
        return Err("Invalid PIN length or characters. No PIN submitted.".into());
    }
    Ok(buffer)
}

fn read_bounded(file: &str) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(file)
        .and_then(|file| file.take(MAX_PAIR as u64 + 1).read_to_end(&mut bytes))
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

fn load(file: &str) -> Result<Vec<u8>> {
    let bytes = read_bounded(file)?;
    Record::decode(&bytes).map_err(|_| "Invalid test record")?;
    Ok(bytes)
}

fn combine(primary: &str, backup: &str, destination: &str) -> Result<()> {
    let first = read_bounded(primary)?;
    let second = read_bounded(backup)?;
    let pair = Pair::new(
        Record::decode(&first).map_err(|_| "Invalid primary record")?,
        Record::decode(&second).map_err(|_| "Invalid backup record")?,
    )
    .map_err(|_| "Duplicate or incompatible records")?;
    let mut bytes = [0; MAX_PAIR];
    let length = pair.encode(&mut bytes).map_err(|_| "Cannot encode pair")?;
    Pair::decode(&bytes[..length]).map_err(|_| "Invalid manifest")?;
    save(destination, &bytes[..length])?;
    println!("Pair saved. Test both keys independently with unlock.");
    Ok(())
}

fn unlock(path: &str, record: &Record<'_>) -> Result<DiskSecret> {
    let device = Device::open(path)?;
    let pin = device.pin()?;
    let output = device.derive(&pin, &record.credential)?;
    record
        .open(&record.volume, 1, &output)
        .map_err(|_| "Record authentication failed".into())
}

enum Enrollment<'a> {
    Synthetic,
    Backup(&'a Record<'a>),
    #[cfg(all(target_os = "openbsd", target_arch = "x86_64"))]
    Vnd(&'a str),
}

fn enroll(path: &str, file: &str, enrollment: Enrollment<'_>) -> Result<()> {
    if std::path::Path::new(file)
        .try_exists()
        .map_err(|error| error.to_string())?
    {
        return Err("Refusing to overwrite an existing file".into());
    }
    let (volume, secret, source) = match enrollment {
        Enrollment::Backup(record) => {
            eprintln!("Authenticate the original key first.");
            let secret = unlock(path, record)?;
            eprintln!(
                "Disconnect the original key. Insert the backup in the same port, then press Enter."
            );
            let mut line = String::new();
            if io::stdin()
                .read_line(&mut line)
                .map_err(|error| error.to_string())?
                == 0
            {
                return Err("Cancelled".into());
            }
            (record.volume, secret, Some(record))
        }
        Enrollment::Synthetic => (
            hardware::random()?,
            DiskSecret::generate().map_err(|_| "Cannot generate test secret")?,
            None,
        ),
        #[cfg(all(target_os = "openbsd", target_arch = "x86_64"))]
        Enrollment::Vnd(target) => {
            let (volume, secret) = rescue::existing(target)?;
            (volume, secret, None)
        }
    };
    let mut device = Device::open(path)?;
    if source.is_some() && !unsafe { fido_dev_has_pin(device.0) } {
        device.setup()?;
        drop(device);
        device = Device::open(path)?;
    }
    let pin = device.pin()?;
    let (id, public_key) = device.create(&pin, source.map(|record| record.credential.id))?;
    let credential = Credential {
        id: &id,
        public_key,
        salt: hardware::random()?,
    };
    let output = device.derive(&pin, &credential)?;
    let record =
        Record::seal(volume, 1, credential, &output, &secret).map_err(|_| "Wrapping failed")?;
    let mut bytes = [0; 2048];
    let length = record.encode(&mut bytes).map_err(|_| "Encoding failed")?;
    save(file, &bytes[..length])?;
    println!("Encrypted test record saved. Run verify in a fresh process.");
    Ok(())
}

fn save(file: &str, bytes: &[u8]) -> Result<()> {
    let mut destination = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(file)
        .map_err(|error| error.to_string())?;
    destination
        .write_all(bytes)
        .and_then(|_| destination.sync_all())
        .map_err(|error| error.to_string())?;
    if read_bounded(file)? != bytes {
        return Err("Readback failed".into());
    }
    Ok(())
}

fn run() -> Result<()> {
    if unsafe { setrlimit(4, &[0, 0]) } != 0 || unsafe { mlockall(3) } != 0 {
        return Err(format!(
            "Cannot protect process memory: {}",
            io::Error::last_os_error()
        ));
    }
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        #[cfg(all(target_os = "openbsd", target_arch = "x86_64"))]
        [action, file, chunks @ ..] if action == "install" => install::run(file, chunks),
        [action, primary, backup, destination] if action == "pair" => combine(primary, backup, destination),
        #[cfg(all(target_os = "openbsd", target_arch = "x86_64"))]
        [action, path, file, target] if action == "unlock-vnd" || action == "verify-vnd" => {
            let bytes = read_bounded(file)?;
            let pair = Pair::decode(&bytes).map_err(|_| "Invalid manifest")?;
            rescue::unlock(path, &pair, target, action == "unlock-vnd")
        }
        [action, path, file] if action == "unlock" => {
            let bytes = read_bounded(file)?;
            let pair = Pair::decode(&bytes).map_err(|_| "Invalid manifest")?;
            if pair.records()[0].generation != 1 { return Err("Unexpected test generation".into()); }
            Device::open(path)?.unlock_pair(&pair, &pair.records()[0].volume)?;
            println!("Paired test unlock succeeded. No disk encryption settings changed.");
            Ok(())
        }
        [action, path] if action == "setup-pin" => Device::open(path)?.setup(),
        [action, path] if action == "status" => {
            let device = Device::open(path)?;
            if unsafe { fido_dev_has_pin(device.0) } {
                let mut retries = 0;
                check(unsafe { fido_dev_get_retry_count(device.0, &mut retries) })?;
                println!("PIN configured. Retries remaining: {retries}");
            } else {
                println!("No FIDO2 PIN set.");
            }
            Ok(())
        }
        [action, path, file] if action == "enroll" => enroll(path, file, Enrollment::Synthetic),
        #[cfg(all(target_os = "openbsd", target_arch = "x86_64"))]
        [action, path, file, target] if action == "enroll-vnd" => enroll(path, file, Enrollment::Vnd(target)),
        [action, path, file] if action == "verify" => {
            let bytes = load(file)?;
            let record = Record::decode(&bytes).map_err(|_| "Invalid test record")?;
            unlock(path, &record)?;
            println!("Test secret authenticated and recovered. No disk accessed.");
            Ok(())
        }
        [action, path, original, backup] if action == "backup" => {
            let bytes = load(original)?;
            let record = Record::decode(&bytes).map_err(|_| "Invalid test record")?;
            enroll(path, backup, Enrollment::Backup(&record))
        }
        _ => Err(
            "usage: keytest install output-manifest-path chunk [second-chunk]\n       keytest status|setup-pin|enroll|verify|backup|unlock /dev/fido/N [record [backup]]\n       keytest pair primary backup manifest\n       keytest enroll-vnd /dev/fido/N primary /dev/vndNa\n       keytest verify-vnd|unlock-vnd /dev/fido/N manifest /dev/vndNa (OpenBSD 8.0/amd64 only)"
                .into(),
        ),
    }
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}

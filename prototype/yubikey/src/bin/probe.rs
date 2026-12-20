use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::process::ExitCode;

#[link(name = "fido2")]
unsafe extern "C" {
    fn fido_init(flags: c_int);
    fn fido_dev_new() -> *mut c_void;
    fn fido_dev_free(device: *mut *mut c_void);
    fn fido_dev_close(device: *mut c_void) -> c_int;
    fn fido_dev_set_timeout(device: *mut c_void, timeout: c_int) -> c_int;
    fn fido_dev_open(device: *mut c_void, path: *const c_char) -> c_int;
    fn fido_dev_get_cbor_info(device: *mut c_void, info: *mut c_void) -> c_int;
    fn fido_dev_supports_pin(device: *const c_void) -> bool;
    fn fido_dev_has_pin(device: *const c_void) -> bool;
    fn fido_dev_supports_cred_prot(device: *const c_void) -> bool;
    fn fido_cbor_info_new() -> *mut c_void;
    fn fido_cbor_info_free(info: *mut *mut c_void);
    fn fido_cbor_info_new_pin_required(info: *const c_void) -> bool;
    fn fido_cbor_info_algorithm_count(info: *const c_void) -> usize;
    fn fido_cbor_info_algorithm_cose(info: *const c_void, index: usize) -> c_int;
    fn fido_cbor_info_algorithm_type(info: *const c_void, index: usize) -> *const c_char;
    fn fido_cbor_info_extensions_len(info: *const c_void) -> usize;
    fn fido_cbor_info_extensions_ptr(info: *const c_void) -> *const *const c_char;
    fn fido_strerr(status: c_int) -> *const c_char;
}

struct Probe {
    device: *mut c_void,
    info: *mut c_void,
    opened: bool,
}

impl Drop for Probe {
    fn drop(&mut self) {
        unsafe {
            if self.opened {
                fido_dev_close(self.device);
            }
            fido_dev_free(&mut self.device);
            fido_cbor_info_free(&mut self.info);
        }
    }
}

fn check(status: c_int) -> Result<(), String> {
    if status == 0 {
        return Ok(());
    }
    Err(unsafe { CStr::from_ptr(fido_strerr(status)) }
        .to_string_lossy()
        .into_owned())
}

fn probe(path: &CStr) -> Result<bool, String> {
    const DISABLE_U2F_FALLBACK: c_int = 2;
    const ES256: c_int = -7;
    unsafe {
        fido_init(DISABLE_U2F_FALLBACK);
        let mut handle = Probe {
            device: fido_dev_new(),
            info: fido_cbor_info_new(),
            opened: false,
        };
        let device = handle.device;
        let info = handle.info;
        if device.is_null() || info.is_null() {
            return Err("Cannot allocate FIDO context".into());
        }
        check(fido_dev_set_timeout(device, 5000))?;
        check(fido_dev_open(device, path.as_ptr()))?;
        handle.opened = true;
        check(fido_dev_get_cbor_info(device, info))?;
        let extensions = fido_cbor_info_extensions_ptr(info);
        let hmac = !extensions.is_null()
            && (0..fido_cbor_info_extensions_len(info)).any(|index| {
                let name = *extensions.add(index);
                !name.is_null() && CStr::from_ptr(name) == c"hmac-secret"
            });
        let es256 = (0..fido_cbor_info_algorithm_count(info)).any(|index| {
            let kind = fido_cbor_info_algorithm_type(info, index);
            !kind.is_null()
                && CStr::from_ptr(kind) == c"public-key"
                && fido_cbor_info_algorithm_cose(info, index) == ES256
        });
        let checks = [
            ("ES256 advertised", es256),
            ("hmac-secret", hmac),
            ("credProtect", fido_dev_supports_cred_prot(device)),
            ("PIN supported", fido_dev_supports_pin(device)),
            ("PIN configured", fido_dev_has_pin(device)),
            (
                "No mandatory PIN change",
                !fido_cbor_info_new_pin_required(info),
            ),
        ];
        for (label, value) in checks {
            println!("{label}: {value}");
        }
        Ok(checks.iter().all(|(_, value)| *value))
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [path] = args.as_slice() else {
        return ExitCode::FAILURE;
    };
    if !path
        .strip_prefix("/dev/fido/")
        .is_some_and(|index| !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit()))
    {
        eprintln!("usage: probe /dev/fido/0");
        return ExitCode::FAILURE;
    }
    match probe(&CString::new(path.as_bytes()).unwrap()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(2),
        Err(message) => {
            eprintln!("{path}: {message}");
            ExitCode::FAILURE
        }
    }
}

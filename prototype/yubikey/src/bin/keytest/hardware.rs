use super::*;
use omakase_unlock::{Credential, Pair};

enum Selection<'a> {
    Single(&'a Credential<'a>),
    Pair(&'a Pair<'a>),
}

impl<'a> Selection<'a> {
    fn resolve(&self, id: &[u8]) -> Result<(&'a Credential<'a>, usize)> {
        match self {
            Self::Single(credential) if !id.is_empty() && id == credential.id => Ok((credential, 0)),
            Self::Pair(pair) => pair
                .select(id)
                .map(|(record, index)| (&record.credential, index))
                .map_err(|_| "Missing or unknown credential ID".into()),
            _ => Err("Unexpected credential ID".into()),
        }
    }
}

struct Verified {
    index: usize,
    output: Zeroizing<[u8; 32]>,
}
use std::slice;

const RP: &CStr = c"unlock.omakasebsd.org";
const ES256: c_int = -7;
const HMAC_SECRET: c_int = 1;
const UV_REQUIRED: c_int = 3;
const OPT_FALSE: c_int = 1;
const OPT_TRUE: c_int = 2;

unsafe extern "C" {
    fn fido_cbor_info_new() -> Handle;
    fn fido_cbor_info_free(info: *mut Handle);
    fn fido_dev_get_cbor_info(device: Handle, info: Handle) -> c_int;
    fn fido_cbor_info_protocols_ptr(info: Handle) -> *const u8;
    fn fido_cbor_info_protocols_len(info: Handle) -> usize;
    fn fido_cbor_info_new_pin_required(info: Handle) -> bool;
    fn fido_dev_supports_permissions(device: Handle) -> bool;
    fn fido_dev_supports_cred_prot(device: Handle) -> bool;
    fn fido_cbor_info_algorithm_count(info: Handle) -> usize;
    fn fido_cbor_info_algorithm_cose(info: Handle, index: usize) -> c_int;
    fn fido_cbor_info_algorithm_type(info: Handle, index: usize) -> *const c_char;
    fn fido_cbor_info_extensions_len(info: Handle) -> usize;
    fn fido_cbor_info_extensions_ptr(info: Handle) -> *const *const c_char;
    fn fido_cred_new() -> Handle;
    fn fido_cred_free(cred: *mut Handle);
    fn fido_cred_set_type(cred: Handle, kind: c_int) -> c_int;
    fn fido_cred_set_clientdata_hash(cred: Handle, data: *const u8, len: usize) -> c_int;
    fn fido_cred_set_rp(cred: Handle, id: *const c_char, name: *const c_char) -> c_int;
    fn fido_cred_set_user(
        cred: Handle,
        id: *const u8,
        len: usize,
        name: *const c_char,
        display: *const c_char,
        icon: *const c_char,
    ) -> c_int;
    fn fido_cred_exclude(cred: Handle, id: *const u8, len: usize) -> c_int;
    fn fido_cred_set_rk(cred: Handle, value: c_int) -> c_int;
    fn fido_cred_set_uv(cred: Handle, value: c_int) -> c_int;
    fn fido_cred_set_extensions(cred: Handle, flags: c_int) -> c_int;
    fn fido_cred_set_prot(cred: Handle, policy: c_int) -> c_int;
    fn fido_dev_make_cred(dev: Handle, cred: Handle, pin: *const c_char) -> c_int;
    fn fido_cred_verify(cred: Handle) -> c_int;
    fn fido_cred_verify_self(cred: Handle) -> c_int;
    fn fido_cred_x5c_len(cred: Handle) -> usize;
    fn fido_cred_flags(cred: Handle) -> u8;
    fn fido_cred_prot(cred: Handle) -> c_int;
    fn fido_cred_id_len(cred: Handle) -> usize;
    fn fido_cred_id_ptr(cred: Handle) -> *const u8;
    fn fido_cred_pubkey_len(cred: Handle) -> usize;
    fn fido_cred_pubkey_ptr(cred: Handle) -> *const u8;
    fn fido_assert_new() -> Handle;
    fn fido_assert_free(assertion: *mut Handle);
    fn fido_assert_set_clientdata_hash(assertion: Handle, data: *const u8, len: usize) -> c_int;
    fn fido_assert_set_rp(assertion: Handle, rp: *const c_char) -> c_int;
    fn fido_assert_set_up(assertion: Handle, value: c_int) -> c_int;
    fn fido_assert_set_uv(assertion: Handle, value: c_int) -> c_int;
    fn fido_assert_set_extensions(assertion: Handle, flags: c_int) -> c_int;
    fn fido_assert_set_hmac_salt(assertion: Handle, salt: *const u8, len: usize) -> c_int;
    fn fido_assert_allow_cred(assertion: Handle, id: *const u8, len: usize) -> c_int;
    fn fido_dev_get_assert(dev: Handle, assertion: Handle, pin: *const c_char) -> c_int;
    fn fido_assert_count(assertion: Handle) -> usize;
    fn fido_assert_flags(assertion: Handle, index: usize) -> u8;
    fn fido_assert_verify(assertion: Handle, index: usize, kind: c_int, pk: Handle) -> c_int;
    fn fido_assert_id_len(assertion: Handle, index: usize) -> usize;
    fn fido_assert_id_ptr(assertion: Handle, index: usize) -> *const u8;
    fn fido_assert_hmac_secret_len(assertion: Handle, index: usize) -> usize;
    fn fido_assert_hmac_secret_ptr(assertion: Handle, index: usize) -> *const u8;
    fn es256_pk_new() -> Handle;
    fn es256_pk_free(key: *mut Handle);
    fn es256_pk_from_ptr(key: Handle, data: *const u8, len: usize) -> c_int;
}

struct Owned(Handle, unsafe extern "C" fn(*mut Handle));
impl Owned {
    unsafe fn new(
        create: unsafe extern "C" fn() -> Handle,
        free: unsafe extern "C" fn(*mut Handle),
    ) -> Result<Self> {
        let raw = unsafe { create() };
        if raw.is_null() {
            return Err("FIDO allocation failed".into());
        }
        Ok(Self(raw, free))
    }
}
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { (self.1)(&mut self.0) }
    }
}

pub fn random<const SIZE: usize>() -> Result<[u8; SIZE]> {
    let mut value = [0; SIZE];
    getrandom::fill(&mut value).map_err(|error| error.to_string())?;
    Ok(value)
}

fn require_presence(flags: u8) -> Result<()> {
    if flags & 0x05 != 0x05 {
        return Err("Missing user presence or verification".into());
    }
    Ok(())
}

fn valid_efi_pin(bytes: &[u8]) -> bool {
    (4..=63).contains(&bytes.len()) && bytes.iter().all(|b| (b' '..=b'~').contains(b))
}

impl Device {
    pub(super) fn check_efi(&self) -> Result<()> {
        unsafe {
            let handle = Owned::new(fido_cbor_info_new, fido_cbor_info_free)?;
            let info = handle.0;
            check(fido_dev_get_cbor_info(self.0, info))?;
            let protocols = fido_cbor_info_protocols_ptr(info);
            if protocols.is_null()
                || !slice::from_raw_parts(protocols, fido_cbor_info_protocols_len(info))
                    .contains(&2)
                || !fido_dev_supports_permissions(self.0)
            {
                return Err("EFI requires CTAP PIN/UV protocol 2 and scoped tokens".into());
            }
            let extensions = fido_cbor_info_extensions_ptr(info);
            let hmac = !extensions.is_null()
                && (0..fido_cbor_info_extensions_len(info)).any(|i| {
                    let name = *extensions.add(i);
                    !name.is_null() && CStr::from_ptr(name) == c"hmac-secret"
                });
            let es256 = (0..fido_cbor_info_algorithm_count(info)).any(|i| {
                let name = fido_cbor_info_algorithm_type(info, i);
                !name.is_null()
                    && CStr::from_ptr(name) == c"public-key"
                    && fido_cbor_info_algorithm_cose(info, i) == ES256
            });
            if !hmac
                || !es256
                || !fido_dev_supports_cred_prot(self.0)
                || fido_cbor_info_new_pin_required(info)
            {
                return Err(
                    "EFI requires ES256, credProtect, hmac-secret and no pending PIN change".into(),
                );
            }
        }
        Ok(())
    }

    pub(super) fn efi_pin(&self) -> Result<Zeroizing<[u8; 128]>> {
        let pin = self.pin()?;
        if !valid_efi_pin(
            CStr::from_bytes_until_nul(&*pin)
                .map_err(|_| "Invalid PIN")?
                .to_bytes(),
        ) {
            return Err(
                "EFI requires 4-63 printable ASCII PIN characters. No PIN submitted.".into(),
            );
        }
        Ok(pin)
    }

    pub fn pin(&self) -> Result<Zeroizing<[u8; 128]>> {
        if !unsafe { fido_dev_has_pin(self.0) } {
            return Err("Configure a FIDO2 PIN first".into());
        }
        let mut retries = 0;
        check(unsafe { fido_dev_get_retry_count(self.0, &mut retries) })?;
        if retries < 2 {
            return Err("PIN blocked or only one retry remaining. Stopping.".into());
        }
        eprintln!("PIN retries remaining: {retries}. No automatic retry.");
        read_pin(c"Security key PIN: ", false)
    }

    pub fn create(&self, pin: &[u8; 128], exclude: Option<&[u8]>) -> Result<(Vec<u8>, [u8; 64])> {
        let challenge = random::<32>()?;
        let user = random::<32>()?;
        unsafe {
            let handle = Owned::new(fido_cred_new, fido_cred_free)?;
            let cred = handle.0;
            check(fido_cred_set_type(cred, ES256))?;
            check(fido_cred_set_clientdata_hash(
                cred,
                challenge.as_ptr(),
                challenge.len(),
            ))?;
            check(fido_cred_set_rp(
                cred,
                RP.as_ptr(),
                c"OmakaseBSD disk unlock".as_ptr(),
            ))?;
            check(fido_cred_set_user(
                cred,
                user.as_ptr(),
                user.len(),
                c"test".as_ptr(),
                ptr::null(),
                ptr::null(),
            ))?;
            if let Some(id) = exclude {
                check(fido_cred_exclude(cred, id.as_ptr(), id.len()))?;
            }
            check(fido_cred_set_rk(cred, OPT_FALSE))?;
            check(fido_cred_set_extensions(cred, HMAC_SECRET))?;
            check(fido_cred_set_prot(cred, UV_REQUIRED))?;
            eprintln!("Touch the key to create a non-discoverable disk credential.");
            check(fido_dev_make_cred(self.0, cred, pin.as_ptr().cast()))?;
            require_presence(fido_cred_flags(cred))?;
            check(fido_cred_set_uv(cred, OPT_TRUE))?;
            if fido_cred_prot(cred) != UV_REQUIRED {
                return Err("Required credential protection missing".into());
            }
            check(if fido_cred_x5c_len(cred) == 0 {
                fido_cred_verify_self(cred)
            } else {
                fido_cred_verify(cred)
            })?;
            let length = fido_cred_id_len(cred);
            let id = fido_cred_id_ptr(cred);
            let key = fido_cred_pubkey_ptr(cred);
            if !(1..=1024).contains(&length)
                || id.is_null()
                || key.is_null()
                || fido_cred_pubkey_len(cred) != 64
            {
                return Err("Invalid credential".into());
            }
            Ok((
                slice::from_raw_parts(id, length).to_vec(),
                unsafe { std::ptr::read_unaligned(key.cast::<[u8; 64]>()) },
            ))
        }
    }

    pub fn derive(
        &self,
        pin: &[u8; 128],
        credential: &Credential<'_>,
    ) -> Result<Zeroizing<[u8; 32]>> {
        Ok(self.assertion(pin, Selection::Single(credential))?.output)
    }

    pub fn unlock_pair(&self, pair: &Pair<'_>, volume: &[u8; 16]) -> Result<DiskSecret> {
        let pin = self.pin()?;
        let verified = self.assertion(&pin, Selection::Pair(pair))?;
        pair.records()[verified.index]
            .open(volume, 1, &verified.output)
            .map_err(|_| "Record authentication failed".into())
    }

    #[cfg(all(target_os = "openbsd", target_arch = "x86_64"))]
    pub(super) fn verify_slot(&self, pair: &Pair<'_>, expected: usize) -> Result<DiskSecret> {
        let pin = self.efi_pin()?;
        let verified = self.assertion(&pin, Selection::Pair(pair))?;
        if verified.index != expected {
            return Err("Wrong key for this verification step".into());
        }
        let record = &pair.records()[expected];
        record
            .open(&record.volume, 1, &verified.output)
            .map_err(|_| "Independent key verification failed".into())
    }

    fn assertion(&self, pin: &[u8; 128], selection: Selection<'_>) -> Result<Verified> {
        let challenge = random::<32>()?;
        unsafe {
            let assertion = Owned::new(fido_assert_new, fido_assert_free)?;
            let key = Owned::new(es256_pk_new, es256_pk_free)?;
            let request = assertion.0;
            check(fido_assert_set_clientdata_hash(
                request,
                challenge.as_ptr(),
                challenge.len(),
            ))?;
            check(fido_assert_set_rp(request, RP.as_ptr()))?;
            check(fido_assert_set_up(request, OPT_TRUE))?;
            let allow = |credential: &Credential<'_>| {
                check(fido_assert_allow_cred(
                    request,
                    credential.id.as_ptr(),
                    credential.id.len(),
                ))
            };
            let both;
            let salts: &[u8] = match &selection {
                Selection::Single(credential) => {
                    allow(credential)?;
                    &credential.salt
                }
                Selection::Pair(pair) => {
                    for record in pair.records() {
                        allow(&record.credential)?;
                    }
                    both = pair.salts();
                    &both
                }
            };
            check(fido_assert_set_extensions(request, HMAC_SECRET))?;
            check(fido_assert_set_hmac_salt(
                request,
                salts.as_ptr(),
                salts.len(),
            ))?;
            eprintln!("Touch the key to verify the disk credential.");
            check(fido_dev_get_assert(self.0, request, pin.as_ptr().cast()))?;
            if fido_assert_count(request) != 1 {
                return Err("Expected one assertion".into());
            }
            require_presence(fido_assert_flags(request, 0))?;
            check(fido_assert_set_uv(request, OPT_TRUE))?;
            let length = fido_assert_id_len(request, 0);
            let id = fido_assert_id_ptr(request, 0);
            let returned = if length == 0 {
                &[][..]
            } else if length <= 1024 && !id.is_null() {
                slice::from_raw_parts(id, length)
            } else {
                return Err("Invalid credential ID".into());
            };
            let (credential, index) = selection.resolve(returned)?;
            check(es256_pk_from_ptr(
                key.0,
                credential.public_key.as_ptr(),
                credential.public_key.len(),
            ))?;
            check(fido_assert_verify(request, 0, ES256, key.0))?;
            let secret = fido_assert_hmac_secret_ptr(request, 0);
            if secret.is_null() || fido_assert_hmac_secret_len(request, 0) != salts.len() {
                return Err("Missing hmac-secret result".into());
            }
            let mut output = Zeroizing::new([0; 32]);
            output.copy_from_slice(&slice::from_raw_parts(secret, salts.len())[index * 32..][..32]);
            Ok(Verified { index, output })
        }
    }
}

#[test]
fn firmware_pin_alphabet() {
    assert!(valid_efi_pin(b"a ~!"));
    assert!(valid_efi_pin(&[b' '; 63]));
    assert!(!valid_efi_pin(&[b'0'; 64]));
    assert!(!valid_efi_pin(b"123"));
    for byte in 0..=255 {
        assert_eq!(valid_efi_pin(&[byte; 4]), (32..=126).contains(&byte));
    }
}

#[test]
fn presence_and_verification_are_both_required() {
    for flags in 0..=255u8 {
        assert_eq!(
            require_presence(flags).is_ok(),
            flags & 1 != 0 && flags & 4 != 0
        );
    }
}

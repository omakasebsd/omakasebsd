use crate::screen::Screen;
use uefi::boot::{OpenProtocolAttributes, OpenProtocolParams, SearchType};
use uefi::prelude::*;
use uefi::proto::console::text::Key;
use uefi::proto::tcg::v2::{EventLogFormat, Tcg};
use uefi::runtime::VariableVendor;
use uefi::{CStr16, Guid, cstr16, guid};

const BANKS: [(u16, usize, &str); 5] = [
    (4, 20, "SHA1"),
    (11, 32, "SHA256"),
    (12, 48, "SHA384"),
    (13, 64, "SHA512"),
    (18, 32, "SM3-256"),
];

fn flag(name: &CStr16) -> &'static str {
    let mut value = [0];
    match runtime::get_variable(name, &VariableVendor::GLOBAL_VARIABLE, &mut value) {
        Ok(([0], _)) => "off",
        Ok(([1], _)) => "on",
        Ok(_) => "invalid",
        Err(error) if error.status() == Status::NOT_FOUND => "absent",
        Err(_) => "unreadable",
    }
}

fn available(protocol: Guid) -> &'static str {
    match boot::locate_handle_buffer(SearchType::ByProtocol(&protocol)) {
        Ok(handles) if !handles.is_empty() => "yes",
        Err(error) if error.status() != Status::NOT_FOUND => "unknown",
        _ => "no",
    }
}

fn variable(name: &CStr16, vendor: &VariableVendor) -> &'static str {
    match runtime::get_variable(name, vendor, &mut []) {
        Ok(_) => "empty",
        Err(error) if error.status() == Status::BUFFER_TOO_SMALL => "present",
        Err(error) if error.status() == Status::NOT_FOUND => "absent",
        Err(_) => "unknown",
    }
}

fn rng() -> &'static str {
    use uefi::proto::rng::Rng;
    let Ok(handle) = boot::get_handle_for_protocol::<Rng>() else {
        return "not found";
    };
    let Ok(mut rng) = boot::open_protocol_exclusive::<Rng>(handle) else {
        return "open failed";
    };
    super::rng_check(|buffer| rng.get_rng(None, buffer).is_ok())
}

fn overview(screen: &mut Screen) {
    line!(screen, "OmakaseBoot probe | read-only, not attestation");
    line!(
        screen,
        "UEFI {}  {}  rev {:x}",
        system::uefi_revision(),
        system::firmware_vendor(),
        system::firmware_revision()
    );
    line!(
        screen,
        "SecureBoot: {}   SetupMode: {}",
        flag(cstr16!("SecureBoot")),
        flag(cstr16!("SetupMode"))
    );
    line!(
        screen,
        "AuditMode: {}    DeployedMode: {}",
        flag(cstr16!("AuditMode")),
        flag(cstr16!("DeployedMode"))
    );
    let global = &VariableVendor::GLOBAL_VARIABLE;
    let database = &VariableVendor::IMAGE_SECURITY_DATABASE;
    line!(
        screen,
        "PK:{} KEK:{} db:{} dbx:{}",
        variable(cstr16!("PK"), global),
        variable(cstr16!("KEK"), global),
        variable(cstr16!("db"), database),
        variable(cstr16!("dbx"), database)
    );
    line!(
        screen,
        "RNG: {}  Software SHA256: {}",
        rng(),
        if super::software_sha256() {
            "OK"
        } else {
            "failed"
        }
    );
    line!(
        screen,
        "Hash: {}  Hash2: {}  Security2: {}",
        available(guid!("42881c98-a4f3-44b0-a39d-dfa18667d8cd")),
        available(guid!("da836f8d-217f-4ca0-99c2-1ca4e16077ea")),
        available(guid!("94ab2f58-1438-4ef1-9152-18941a3a0e68"))
    );
}

fn banks(screen: &mut Screen, label: &str, mask: u32) {
    screen.append(format_args!("{label} ({mask:#x}):"));
    for (bit, (_, _, name)) in BANKS.iter().enumerate() {
        if mask & (1 << bit) != 0 {
            screen.append(format_args!(" {name}"));
        }
    }
    line!(screen, "");
}

fn key() -> char {
    system::with_stdin(|input| {
        let Ok(event) = input.wait_for_key_event() else {
            return 'Q';
        };
        loop {
            if boot::wait_for_event(core::slice::from_ref(&event)).is_err() {
                return 'Q';
            }
            match input.read_key() {
                Ok(Some(Key::Printable(value))) => return char::from(value).to_ascii_uppercase(),
                Ok(None) => continue,
                _ => return 'Q',
            }
        }
    })
}

fn page(screen: &mut Screen, tpm: &mut Tcg, algorithm: u16, width: usize, name: &str, first: u8) {
    let _ = system::with_stdout(|out| out.clear());
    line!(
        screen,
        "{name} PCR values | current boot, not a trusted baseline"
    );
    for index in first..first + 8 {
        let command = super::request(algorithm, index);
        let mut response = [0; 128];
        screen.append(format_args!("{index:02} "));
        match tpm.submit_command(&command, &mut response) {
            Err(error) => line!(screen, "UEFI: {:?}", error.status()),
            Ok(()) => match super::measurement(&command, &response, width) {
                Err(u32::MAX) => line!(screen, "invalid or missing PCR"),
                Err(code) => line!(screen, "TPM: {code:#x}"),
                Ok(bytes) => {
                    for (offset, byte) in bytes.iter().enumerate() {
                        if offset == 32 {
                            screen.append(format_args!("\n   "));
                        }
                        screen.append(format_args!("{byte:02x}"));
                    }
                    line!(screen, "");
                }
            },
        }
    }
}

fn menu(screen: &mut Screen) -> char {
    line!(screen, "U: USB details   R: rescan   Esc: exit");
    screen.show();
    let selection = key();
    if selection != 'U' {
        return selection;
    }
    for index in 0.. {
        let mut details = Screen::new();
        let more = super::usb::show(&mut details, Some(index));
        if more {
            line!(details, "Enter: next   R: overview   Esc: exit");
        } else {
            line!(details, "Enter/R: overview   Esc: exit");
        }
        details.show();
        match key() {
            '\r' if more => continue,
            '\r' | 'R' => return 'R',
            _ => return 'Q',
        }
    }
    'Q'
}

fn inspect(screen: &mut Screen) -> uefi::Result<bool> {
    let handle = boot::get_handle_for_protocol::<Tcg>()?;
    let mut tpm = unsafe {
        boot::open_protocol::<Tcg>(
            OpenProtocolParams {
                handle,
                agent: boot::image_handle(),
                controller: None,
            },
            OpenProtocolAttributes::GetProtocol,
        )?
    };
    let caps = tpm.get_capability()?;
    line!(
        screen,
        "TCG2 {}.{}   TPM present: {}   manufacturer: {:08x}",
        caps.protocol_version.major,
        caps.protocol_version.minor,
        caps.tpm_present(),
        caps.manufacturer_id
    );
    if !caps.tpm_present() {
        return Err(Status::NOT_FOUND.into());
    }
    let active = caps.active_pcr_banks.bits();
    banks(screen, "Supported", caps.hash_algorithm_bitmap.bits());
    banks(screen, "Active", active);
    for format in [EventLogFormat::TCG_2, EventLogFormat::TCG_1_2] {
        let modern = format == EventLogFormat::TCG_2;
        screen.append(format_args!(
            "Event log {}: ",
            if modern { "2.0" } else { "1.2" }
        ));
        if !caps.supported_event_logs.contains(format) {
            line!(screen, "not advertised");
            continue;
        }
        let result = if modern {
            tpm.get_event_log_v2().map(|log| log.is_truncated())
        } else {
            tpm.get_event_log_v1().map(|log| log.is_truncated())
        };
        match result {
            Ok(true) => line!(screen, "available, truncated"),
            Ok(false) => line!(screen, "available"),
            Err(error) => line!(screen, "{:?}", error.status()),
        }
    }
    if active & 31 == 0 {
        return Err(Status::UNSUPPORTED.into());
    }
    if active & 2 != 0 {
        screen.append(format_args!("SHA256 PCR reads:"));
        for index in [0, 2, 4, 7] {
            let command = super::request(11, index);
            let mut response = [0; 128];
            let result = match tpm.submit_command(&command, &mut response) {
                Err(_) => "UEFI error",
                Ok(()) => match super::measurement(&command, &response, 32) {
                    Ok(bytes) if bytes == [0; 32] => "zero",
                    Ok(_) => "OK",
                    Err(_) => "failed",
                },
            };
            screen.append(format_args!(" {index}:{result}"));
        }
        line!(screen, "");
    } else {
        line!(screen, "SHA256 PCR bank inactive");
    }
    line!(screen, "P: all PCR values");
    match menu(screen) {
        'P' => (),
        'R' => return Ok(true),
        _ => return Ok(false),
    }
    for (bit, (algorithm, width, name)) in BANKS.into_iter().enumerate() {
        if active & (1 << bit) == 0 {
            continue;
        }
        for first in [0, 8, 16] {
            let mut screen = Screen::new();
            page(&mut screen, &mut tpm, algorithm, width, name, first);
            line!(
                screen,
                "Enter: next   R: overview   Other: exit to firmware"
            );
            screen.show();
            match key() {
                '\r' => (),
                'R' => return Ok(true),
                _ => return Ok(false),
            }
        }
    }
    Ok(true)
}

pub fn run() {
    let _ = boot::set_watchdog_timer(0, 0x10000, None);
    loop {
        let _ = system::with_stdout(|out| out.clear());
        let mut screen = Screen::new();
        overview(&mut screen);
        super::usb::show(&mut screen, None);
        match inspect(&mut screen) {
            Ok(true) => continue,
            Ok(false) => return,
            Err(error) => line!(screen, "TCG2 unavailable: {:?}", error.status()),
        }
        if menu(&mut screen) != 'R' {
            return;
        }
    }
}

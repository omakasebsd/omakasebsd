use super::usb_input::{Input, Mode};
use super::{Discovery, OutputReport, init_channel, init_exchange, send_init, wait_for_key};
use core::time::Duration;
use uefi::boot::{OpenProtocolAttributes, OpenProtocolParams, ScopedProtocol, SearchType};
use uefi::prelude::*;
use uefi::println;
use uefi::proto::console::text::{Key, ScanCode};
use uefi::proto::{rng::Rng, usb::io::UsbIo};

#[cfg(not(feature = "production"))]
mod diagnostic;

pub(super) const FIDO_INTERFACE: u8 = 1;

impl OutputReport {
    pub(crate) fn send(self, usb: &mut UsbIo, packet: &[u8; 64], timeout: u32) -> Result<(), &'static str> {
        use uefi::proto::usb::io::ControlTransfer;
        match self {
            Self::Interrupt(endpoint) => match usb.sync_interrupt_send(endpoint, packet, timeout as usize) {
                Ok(64) => Ok(()),
                Ok(_) => Err("Short USB interrupt write"),
                Err(_) => Err("USB interrupt write failed"),
            },
            Self::SetReport => usb.control_transfer(
                0x21, 0x09, 0x0200, u16::from(FIDO_INTERFACE),
                ControlTransfer::DataOut(packet), timeout,
            ).map_err(|error| match error.status() {
                Status::TIMEOUT => "HID SET_REPORT timed out",
                Status::UNSUPPORTED => "HID SET_REPORT unsupported",
                Status::INVALID_PARAMETER => "HID SET_REPORT invalid parameter",
                _ => "HID SET_REPORT failed",
            }),
        }
    }
}

fn endpoints(usb: &mut UsbIo) -> Option<(u8, u8)> {
    let device = usb.device_descriptor().ok()?;
    if device.id_vendor != 0x1050 || device.id_product != 0x0407 {
        return None;
    }
    let interface = usb.interface_descriptor().ok()?;
    if interface.interface_class != 3
        || interface.interface_subclass != 0
        || interface.interface_protocol != 0
        || interface.num_endpoints != 2
        || interface.interface_number != FIDO_INTERFACE
    {
        return None;
    }
    let mut input = None;
    let mut output = None;
    for index in 0..2 {
        let endpoint = usb.endpoint_descriptor(index).ok()?;
        let address = endpoint.endpoint_address;
        if endpoint.attributes & 3 != 3 || endpoint.max_packet_size != 64 || address & 15 == 0 {
            return None;
        }
        if address & 128 != 0 {
            input = Some(address);
        } else {
            output = Some(address);
        }
    }
    Some((input?, output?))
}

fn usb_interface(handle: Handle) -> uefi::Result<ScopedProtocol<UsbIo>> {
    unsafe {
        boot::open_protocol(
            OpenProtocolParams {
                handle,
                agent: boot::image_handle(),
                controller: None,
            },
            OpenProtocolAttributes::GetProtocol,
        )
    }
}

fn screen(lines: &[&str]) {
    if super::display::show(lines).is_err() {
        for line in lines {
            println!("{line}");
        }
    }
}

fn scan() -> Result<Discovery<Handle>, &'static str> {
    let handles = match boot::locate_handle_buffer(SearchType::from_proto::<UsbIo>()) {
        Ok(handles) => handles,
        Err(error) if error.status() == Status::NOT_FOUND => return Ok(Discovery::Missing),
        Err(_) => return Err("Cannot scan UEFI USB devices"),
    };
    let mut candidate = None;
    for &handle in handles.iter() {
        let Ok(mut usb) = usb_interface(handle) else {
            continue;
        };
        if endpoints(&mut usb).is_some() && candidate.replace(handle).is_some() {
            return Ok(Discovery::Multiple);
        }
    }
    Ok(candidate.map_or(Discovery::Missing, Discovery::Ready))
}

fn escape_pressed() -> Result<bool, &'static str> {
    system::with_stdin(|input| match input.read_key() {
        Ok(Some(Key::Special(ScanCode::ESCAPE))) => Ok(true),
        Ok(Some(Key::Printable(character))) => Ok(char::from(character) == '\u{1b}'),
        Ok(_) => Ok(false),
        Err(_) => Err("Cannot read firmware keyboard"),
    })
}

fn touch_test(
    input: &mut Input<'_>,
    output: OutputReport,
    channel: [u8; 4],
) -> Result<&'static str, &'static str> {
    use super::info::{cancel_request, selection, selection_request};

    screen(&["Touch your YubiKey", "Esc cancels. No PIN required"]);
    let timer = super::timer::Deadline::new()?;
    let result = (|| {
        input.send(output, &selection_request(channel), 1500)?;
        let check = || {
            if timer.expired()? {
                return Err("Touch timed out");
            }
            if escape_pressed()? {
                return Err("Touch cancelled");
            }
            Ok(())
        };
        let result = selection(channel, |packet| {
            check()?;
            input.read(packet, 500)?;
            check()
        });
        if result.is_err() {
            let _ = input.send(output, &cancel_request(channel), 500);
        }
        result.map(|_| "Touch test passed")
    })();
    result
}

fn read_pair(
    buffer: &mut [u8; omakase_unlock::MAX_PAIR + 1],
) -> Result<Option<omakase_unlock::Pair<'_>>, &'static str> {
    use uefi::proto::media::file::{File, FileAttribute, FileMode};
    let mut filesystem = boot::get_image_file_system(boot::image_handle())
        .map_err(|_| "Cannot open boot filesystem")?;
    let mut root = filesystem
        .open_volume()
        .map_err(|_| "Cannot open boot volume")?;
    #[cfg(feature = "production")]
    let path = cstr16!("\\EFI\\BOOT\\KEYS.CBR");
    #[cfg(not(feature = "production"))]
    let path = cstr16!("\\PAIR.CBOR");
    let handle = match root.open(path, FileMode::Read, FileAttribute::empty()) {
        Ok(handle) => handle,
        Err(error) if error.status() == Status::NOT_FOUND => return Ok(None),
        Err(_) => return Err("Cannot open pair file"),
    };
    let mut file = handle
        .into_regular_file()
        .ok_or("Expected a regular pair file")?;
    super::enrollment::load(buffer, |bytes| {
        file.read(bytes).map_err(|_| "Cannot read pair file")
    })
    .map(Some)
}

fn security_pin(retries: &str, pin: &mut super::auth::Pin) -> Result<(), &'static str> {
    system::with_stdin(|input| input.reset(false)).map_err(|_| "Cannot reset keyboard")?;
    screen(&[
        "Security key PIN",
        retries,
        "ASCII only. Input hidden",
        "Enter submits once. Esc cancels",
    ]);
    for _ in 0..1500 {
        match system::with_stdin(|input| input.read_key()).map_err(|_| "Keyboard failed")? {
            None => (),
            Some(Key::Special(ScanCode::ESCAPE)) => return Err("PIN cancelled"),
            Some(Key::Special(_)) => return Err("Unsupported key. PIN not sent"),
            Some(Key::Printable(character)) => {
                if pin.input(char::from(character))? {
                    return Ok(());
                }
            }
        }
        boot::stall(Duration::from_millis(20));
    }
    Err("PIN entry timed out")
}

struct Transport<'a> {
    input: Input<'a>,
    channel: [u8; 4],
    output: OutputReport,
}

impl Transport<'_> {
    fn exchange<Output>(
        &mut self,
        command: &[u8],
        touch: bool,
        decode: impl FnOnce(&[u8]) -> Result<Output, &'static str>,
    ) -> Result<Output, &'static str> {
        let timer = super::timer::Deadline::new()?;
        let result = (|| {
            let check = || {
                if timer.expired()? {
                    return Err("Authentication timed out");
                }
                if escape_pressed()? {
                    return Err("Authentication cancelled");
                }
                Ok(())
            };
            super::auth::send(self.channel, command, |packet| {
                check()?;
                self.input.send(self.output, packet, 500)
            })?;
            super::info::transaction(
                self.channel,
                touch,
                |packet| {
                    check()?;
                    self.input.read(packet, 500)?;
                    check()
                },
                decode,
            )
        })();
        if result.is_err() {
            let _ = self.input.send(
                self.output,
                &super::info::cancel_request(self.channel),
                500,
            );
        }
        result
    }
}

enum Unlock<'a> {
    #[cfg(not(feature = "production"))]
    Record,
    #[cfg(not(feature = "production"))]
    Disk(&'a super::disk::Disk),
    #[cfg(feature = "production")]
    Boot(&'a super::disk::Disk, &'a mut super::handoff::Options),
}

fn probe(
    handle: Handle,
    touch: bool,
    unlock: Option<Unlock<'_>>,
    pair: Option<&omakase_unlock::Pair<'_>>,
) -> Result<&'static str, &'static str> {
    screen(&["YubiKey FIDO interface found", "Checking random source"]);
    let mut rng = match boot::get_handle_for_protocol::<Rng>() {
        Ok(handle) => Some(
            boot::open_protocol_exclusive::<Rng>(handle).map_err(|_| "Cannot open UEFI RNG")?,
        ),
        Err(error) if error.status() == Status::NOT_FOUND => None,
        Err(_) => return Err("Cannot locate UEFI RNG"),
    };
    let source = if rng.is_some() { "UEFI RNG" } else { "CPU RDRAND" };
    let mut random = |buffer: &mut [u8]| match &mut rng {
        Some(protocol) => protocol.get_rng(None, buffer).map_err(|_| "Firmware RNG failed"),
        None => super::entropy::cpu_random(buffer),
    };
    let mut nonce = [0u8; 8];
    random(&mut nonce)?;
    if nonce == [0; 8] {
        return Err("Invalid RNG output");
    }
    screen(&[source, "Checking CTAP2 support"]);
    let mut usb = usb_interface(handle).map_err(|_| "Cannot reopen USB interface")?;
    let (address, endpoint) = endpoints(&mut usb).ok_or("USB interface changed")?;
    let output = send_init(
        endpoint,
        nonce,
        |mode, packet| mode.send(&mut usb, packet, 1500),
        || boot::stall(Duration::from_millis(500)),
    )?;
    let mut reply = [0; 64];
    let mut input = Input::new(&mut usb, address);
    let mut mode = Mode::Sync;
    let mut channel = init_exchange(nonce, |packet, timeout| input.read(packet, timeout))?;
    if channel.is_none() {
        screen(&["Trying asynchronous USB input"]);
        if input.start(Mode::Async).is_ok() {
            mode = Mode::Async;
            channel = init_exchange(nonce, |packet, timeout| input.read(packet, timeout.min(500)))?;
            if channel.is_none() {
                let previous = nonce;
                random(&mut nonce)?;
                if nonce == [0; 8] || nonce == previous {
                    return Err("Invalid RNG output");
                }
                input.send(output, &super::init_packet(nonce), 1500)?;
                channel = init_exchange(nonce, |packet, timeout| input.read(packet, timeout))?;
            }
        }
    }
    if channel.is_none() && output == OutputReport::SetReport {
        screen(&["Trying USB host controller"]);
        mode = Mode::Sync;
        input.start(mode)?;
        let device = input.usb().device_descriptor().map_err(|_| "Cannot read USB descriptor")?;
        let previous = nonce;
        random(&mut nonce)?;
        if nonce == [0; 8] || nonce == previous {
            return Err("Invalid RNG output");
        }
        let mut results = [[0xff; 4]; 6];
        match super::controller::connect(handle, &device, address, endpoint, nonce, &mut results) {
            Ok((host, assigned)) => {
                input.use_host(host);
                channel = Some(assigned);
            }
            Err(error) if results[2] != [0xff; 4] => return Err(error),
            Err(_) => (),
        }
    }
    let channel = if let Some(channel) = channel {
        channel
    } else {
        mode = Mode::Control;
        input.start(mode)?;
        screen(&["INIT. Trying HID GET REPORT"]);
        input.read(&mut reply, 1500)?;
        match init_channel(&mut reply, nonce, |packet| {
            boot::stall(Duration::from_millis(50));
            input.read(packet, 250)
        }) {
            Err("INIT wrong broadcast channel") => {
                return Err(super::control_report_error(&reply, output));
            }
            result => result?,
        }
    };
    if touch {
        screen(&["Checking multi packet USB echo"]);
        let packets = super::ping_packets(channel, nonce);
        for packet in &packets {
            input.send(output, packet, 1500)?;
        }
        for expected in packets {
            input.read(&mut reply, 1500)?;
            if reply != expected {
                return Err("USB echo mismatch");
            }
        }
    }
    screen(&["CTAP2 channel established", "Checking key capabilities"]);
    input.send(output, &super::info::request(channel), 1500)?;
    let (max_message, scoped) = super::info::receive(channel, |packet| {
        input.read(packet, 500).map_err(|_| "GetInfo USB read failed")
    })?;
    if unlock.is_some() && !scoped {
        return Err("Scoped PIN tokens required");
    }
    screen(&["Key capabilities confirmed", "Checking PIN retry count"]);
    input.send(output, &super::info::retry_request(channel), 1500)?;
    let retries = super::info::retry_status(channel, |packet| {
        input.read(packet, 500).map_err(|_| "PIN retry query read failed")
    })?;
    screen(&[retries, "Checking key agreement public key"]);
    input.send(output, &super::info::agreement_request(channel), 1500)?;
    let session = super::info::agreement(
        channel,
        |packet| input.read(packet, 500).map_err(|_| "Key agreement USB read failed"),
        |seed| random(seed),
        pair,
        max_message,
    )?;
    if let Some(target) = unlock {
        let pair = pair.ok_or("Pair file required")?;
        let mut session = session.ok_or("No session")?;
        if pair.records()[0].generation != 1 {
            return Err("Unsupported record generation");
        }
        if retries == super::info::LAST_RETRY {
            return Err("Last retry. Use another key");
        }
        let volume = match &target {
            #[cfg(not(feature = "production"))]
            Unlock::Record => &pair.records()[0].volume,
            #[cfg(not(feature = "production"))]
            Unlock::Disk(disk) => &disk.volume.uuid,
            #[cfg(feature = "production")]
            Unlock::Boot(disk, _) => &disk.volume.uuid,
        };
        let host = input.take_host();
        drop(input);
        let mut pin = super::auth::Pin::new();
        security_pin(retries, &mut pin)?;
        drop(usb);
        if !matches!(scan()?, Discovery::Ready(current) if current == handle) {
            return Err("Key changed. PIN not sent");
        }
        let mut usb = usb_interface(handle).map_err(|_| "Key disconnected")?;
        if endpoints(&mut usb) != Some((address, endpoint)) {
            return Err("USB interface changed");
        }
        let mut input = Input::new(&mut usb, address);
        if let Some(mut host) = host {
            let device = input.usb().device_descriptor().map_err(|_| "Key disconnected")?;
            host.verify(&device)?;
            input.use_host(host);
        } else {
            input.start(mode)?;
        }
        let mut transport = Transport {
            channel,
            input,
            output,
        };
        let mut request = zeroize::Zeroizing::new([0; 256]);
        let length = session.pin_request(&mut pin, &mut *request)?;
        screen(&["Verifying PIN"]);
        let length = transport.exchange(&request[..length], false, |reply| {
            session.authorize(reply).map(|command| command.len())
        })?;
        drop(request);
        screen(&["Touch your security key", "Esc cancels"]);
        let secret = transport.exchange(&session.request[..length], true, |reply| {
            super::assertion::verify(reply, pair, &session.challenge, &session.keys, volume, 1)
        })?;
        drop(transport);
        drop(session);
        return match target {
            #[cfg(not(feature = "production"))]
            Unlock::Record => Ok("PIN and assertion verified"),
            #[cfg(not(feature = "production"))]
            Unlock::Disk(disk) => {
                screen(&["Verifying softraid keys"]);
                secret.unlock(|passphrase| disk.unlock(passphrase))?;
                Ok("Keys cleared. No boot attempted")
            }
            #[cfg(feature = "production")]
            Unlock::Boot(disk, options) => {
                screen(&["Verifying softraid keys"]);
                super::handoff::prepare(options, &disk.volume.uuid, secret, |passphrase| {
                    disk.unlock(passphrase)
                })?;
                Ok("Starting OpenBSD")
            }
        };
    }
    if touch {
        touch_test(&mut input, output, channel)?;
        input.send(output, &super::info::retry_request(channel), 1500)?;
        if super::info::retry_status(channel, |packet| input.read(packet, 500))? != retries {
            return Err("PIN retry count changed");
        }
    }
    Ok(retries)
}

fn next_key() -> Option<Key> {
    system::with_stdin(|input| {
        let events = [input.wait_for_key_event().ok()?];
        loop {
            boot::wait_for_event(&events).ok()?;
            if let Some(key) = input.read_key().ok()? {
                return Some(key);
            }
        }
    })
}

#[cfg(not(feature = "production"))]
fn mask_test() -> Status {
    let mut test = super::MaskTest::default();
    loop {
        screen(&[
            "Keyboard test only",
            "Never enter a real PIN",
            "Type four zeros then Enter",
            test.display(),
            "Backspace edits. Esc cancels",
        ]);
        match next_key() {
            None => return Status::DEVICE_ERROR,
            Some(Key::Special(ScanCode::ESCAPE)) => return Status::ABORTED,
            Some(Key::Special(_)) => (),
            Some(Key::Printable(character)) => match char::from(character) {
                '\u{1b}' => return Status::ABORTED,
                digit if test.input(digit) => return Status::SUCCESS,
                _ => (),
            },
        }
    }
}

#[entry]
fn main() -> Status {
    if uefi::helpers::init().is_err() {
        return Status::ABORTED;
    }
    let _ = boot::set_watchdog_timer(0, 0x10000, None);
    run()
}

#[cfg(feature = "production")]
fn attempt() -> Result<(), &'static str> {
    use super::handoff::{Loader, transfer};
    use zeroize::Zeroizing;

    screen(&["OmakaseBSD", "Locating softraid volume"]);
    let mut buffer = [0; omakase_unlock::MAX_PAIR + 1];
    let pair = read_pair(&mut buffer)?.ok_or("Missing KEYS.CBR")?;
    let disk = super::disk::locate(&pair.records()[0].volume)?;
    let loader = Loader::load()?;
    super::info::self_test()?;
    screen(&["Insert an enrolled security key", "Esc cancels"]);
    let handle = wait_for_key(
        false,
        scan,
        escape_pressed,
        |message| screen(&[message, "Esc cancels"]),
        || boot::stall(Duration::from_millis(250)),
    )?
    .ok_or("Cancelled")?;
    let mut options = Zeroizing::new([0; 80]);
    let message = probe(
        handle,
        false,
        Some(Unlock::Boot(&disk, &mut options)),
        Some(&pair),
    )?;
    screen(&[message]);
    transfer(&mut options, |bytes| loader.start(bytes))
}

#[cfg(feature = "production")]
fn run() -> Status {
    loop {
        let error = attempt().err().unwrap_or("OpenBSD loader returned");
        screen(&["OmakaseBSD unlock stopped", error, "R retry. Esc exit"]);
        match next_key() {
            Some(Key::Printable(c)) if char::from(c).eq_ignore_ascii_case(&'r') => (),
            _ => return Status::ABORTED,
        }
    }
}

#[cfg(not(feature = "production"))]
fn run() -> Status {
    use super::{Action, action};
    'rescan: loop {
        let mut buffer = [0; omakase_unlock::MAX_PAIR + 1];
        let pair = read_pair(&mut buffer);
        let selection = pair.as_ref().map_err(|error| *error).and_then(|_| {
            wait_for_key(
                false,
                scan,
                escape_pressed,
                |message| {
                    screen(&[
                        "OmakaseBSD USB diagnostic",
                        message,
                        "No PIN or touch required",
                        "Esc to return to firmware",
                    ])
                },
                || boot::stall(Duration::from_millis(250)),
            )
        });
        let pair = pair.ok().flatten();
        let outcome = match selection {
            Ok(None) => return Status::ABORTED,
            Ok(Some(handle)) => {
                let result = probe(handle, false, None, pair.as_ref());
                if result.is_err() && pair.is_none() {
                    if let Err(error) = diagnostic::show(handle) {
                        screen(&["USB diagnostic stopped", error, "Any key to continue"]);
                        let _ = next_key();
                    }
                }
                result
            }
            Err(error) => Err(error),
        };
        let (status, result, detail) = match outcome {
            Ok(retries) if pair.is_some() => {
                (Status::SUCCESS, "PASS. Assertion inputs prepared", retries)
            }
            Ok(retries) => (Status::SUCCESS, "PASS. Protocol two keys derived", retries),
            Err(error) => (Status::DEVICE_ERROR, "FAIL", error),
        };
        let mut title = result;
        let mut message = detail;
        let mut exit_status = status;
        loop {
            screen(&[
                "OmakaseBSD USB diagnostic",
                title,
                message,
                if pair.is_some() {
                    "Pair loaded. U verify. D disk"
                } else {
                    "No pair loaded"
                },
                if outcome.is_ok() {
                    "B both. A one. T touch. M keyboard"
                } else {
                    "No disk unlock attempted"
                },
                "R rescan. Esc exit",
            ]);
            let choice = match next_key() {
                Some(Key::Printable(character)) => action(char::from(character), outcome.is_ok()),
                Some(_) => Action::Exit,
                None => {
                    boot::stall(Duration::from_secs(10));
                    return Status::DEVICE_ERROR;
                }
            };
            match choice {
                Action::Exit => return exit_status,
                Action::Rescan => continue 'rescan,
                Action::Keyboard | Action::All | Action::Both => {
                    exit_status = mask_test();
                    if exit_status != Status::SUCCESS {
                        title = "Keyboard test stopped";
                        message = "No touch requested";
                        continue;
                    }
                    if choice == Action::Keyboard {
                        title = "Keyboard test passed";
                        message = "No PIN submitted";
                        continue;
                    }
                }
                Action::Touch | Action::Authenticate | Action::Disk => (),
            }
            let checked = (|| {
                super::info::self_test()?;
                let Discovery::Ready(handle) = scan()? else {
                    return Err("Connect exactly one YubiKey");
                };
                if choice == Action::Disk {
                    let pair = pair.as_ref().ok_or("Pair file required")?;
                    screen(&["Locating softraid volume"]);
                    let disk = super::disk::locate(&pair.records()[0].volume)?;
                    return probe(handle, false, Some(Unlock::Disk(&disk)), Some(pair));
                }
                if choice == Action::Authenticate {
                    return probe(handle, false, Some(Unlock::Record), pair.as_ref());
                }
                let retries = probe(handle, true, None, pair.as_ref())?;
                if choice != Action::Both {
                    return Ok(retries);
                }
                let second = wait_for_key(
                    true,
                    scan,
                    escape_pressed,
                    |prompt| screen(&["First key passed", prompt, "Esc cancels"]),
                    || boot::stall(Duration::from_millis(250)),
                )?
                .ok_or("Swap cancelled")?;
                probe(second, true, None, pair.as_ref())?;
                Ok("Both retry counts unchanged")
            })();
            (exit_status, title, message) = match checked {
                Ok(summary) if choice == Action::Disk => {
                    (Status::SUCCESS, "Softraid sectors decrypted", summary)
                }
                Ok(summary) if choice == Action::Authenticate => {
                    (Status::SUCCESS, "Test secret unwrapped", summary)
                }
                Ok(summary) if choice == Action::Both => {
                    (Status::SUCCESS, "Both runs passed", summary)
                }
                Ok(retries) if choice == Action::All => {
                    (Status::SUCCESS, "All checks passed", retries)
                }
                Ok(retries) => (Status::SUCCESS, "Touch test passed", retries),
                Err(error) => (Status::ABORTED, "Check stopped", error),
            };
        }
    }
}

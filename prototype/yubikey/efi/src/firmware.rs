use super::{Discovery, init_packet, supports_cbor, wait_for_key};
use core::time::Duration;
use uefi::boot::{OpenProtocolAttributes, OpenProtocolParams, ScopedProtocol, SearchType};
use uefi::prelude::*;
use uefi::println;
use uefi::proto::console::text::{Key, ScanCode};
use uefi::proto::{rng::Rng, usb::io::UsbIo};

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
        || interface.interface_number != 1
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
    usb: &mut UsbIo,
    input: u8,
    output: u8,
    channel: [u8; 4],
) -> Result<&'static str, &'static str> {
    use super::info::{cancel_request, selection, selection_request};
    use boot::{EventType, TimerTrigger, Tpl};

    screen(&["Touch your YubiKey", "Esc cancels. No PIN required"]);
    let timer = unsafe { boot::create_event(EventType::TIMER, Tpl::APPLICATION, None, None) }
        .map_err(|_| "Cannot create touch timer")?;
    let result = (|| {
        boot::set_timer(&timer, TimerTrigger::Relative(Duration::from_secs(30)))
            .map_err(|_| "Cannot start touch timer")?;
        if usb
            .sync_interrupt_send(output, &selection_request(channel), 1500)
            .map_err(|_| "Selection send failed")?
            != 64
        {
            return Err("Short selection write");
        }
        let check = || {
            if boot::check_event(&timer).map_err(|_| "Touch timer failed")? {
                return Err("Touch timed out");
            }
            if escape_pressed()? {
                return Err("Touch cancelled");
            }
            Ok(())
        };
        let result = selection(channel, |packet| {
            check()?;
            if usb
                .sync_interrupt_receive(input, packet, 500)
                .map_err(|_| "Touch receive failed")?
                != 64
            {
                return Err("Short selection reply");
            }
            check()
        });
        if result.is_err() {
            let _ = usb.sync_interrupt_send(output, &cancel_request(channel), 500);
        }
        result.map(|_| "Touch test passed")
    })();
    let _ = boot::close_event(timer);
    result
}

fn probe(handle: Handle, touch: bool) -> Result<&'static str, &'static str> {
    screen(&["YubiKey FIDO interface found", "Checking UEFI RNG"]);
    let rng_handle =
        boot::get_handle_for_protocol::<Rng>().map_err(|_| "UEFI RNG protocol unavailable")?;
    let mut rng =
        boot::open_protocol_exclusive::<Rng>(rng_handle).map_err(|_| "Cannot open UEFI RNG")?;
    let mut nonce = [0u8; 8];
    rng.get_rng(None, &mut nonce)
        .map_err(|_| "Firmware RNG failed")?;
    if nonce == [0; 8] {
        return Err("Invalid RNG output");
    }
    screen(&["UEFI RNG returned a nonce", "Checking CTAP2 support"]);
    let mut usb = usb_interface(handle).map_err(|_| "Cannot reopen USB interface")?;
    let (input, output) = endpoints(&mut usb).ok_or("USB interface changed")?;
    let length = usb
        .sync_interrupt_send(output, &init_packet(nonce), 1500)
        .map_err(|_| "CTAPHID INIT send failed")?;
    if length != 64 {
        return Err("Short USB write");
    }
    let mut reply = [0; 64];
    let length = usb
        .sync_interrupt_receive(input, &mut reply, 1500)
        .map_err(|_| "CTAPHID INIT receive failed")?;
    if length != 64 || !supports_cbor(&reply, nonce) {
        return Err("Invalid INIT reply or no CTAP2");
    }
    let channel = [reply[15], reply[16], reply[17], reply[18]];
    screen(&["CTAP2 channel established", "Checking key capabilities"]);
    let length = usb
        .sync_interrupt_send(output, &super::info::request(channel), 1500)
        .map_err(|_| "GetInfo send failed")?;
    if length != 64 {
        return Err("Short GetInfo write");
    }
    let read = |usb: &mut UsbIo, packet: &mut [u8; 64]| {
        let length = usb
            .sync_interrupt_receive(input, packet, 500)
            .map_err(|_| "CTAP2 receive failed")?;
        if length != 64 {
            return Err("Short CTAP2 reply");
        }
        Ok(())
    };
    super::info::receive(channel, |packet| read(&mut usb, packet))?;
    screen(&["Key capabilities confirmed", "Checking PIN retry count"]);
    let length = usb
        .sync_interrupt_send(output, &super::info::retry_request(channel), 1500)
        .map_err(|_| "PIN retry query failed")?;
    if length != 64 {
        return Err("Short PIN retry query");
    }
    let retries = super::info::retry_status(channel, |packet| read(&mut usb, packet))?;
    screen(&[retries, "Checking key agreement public key"]);
    let length = usb
        .sync_interrupt_send(output, &super::info::agreement_request(channel), 1500)
        .map_err(|_| "Key agreement query failed")?;
    if length != 64 {
        return Err("Short key agreement query");
    }
    super::info::agreement(channel, |packet| read(&mut usb, packet))?;
    if touch {
        touch_test(&mut usb, input, output, channel)?;
        let length = usb
            .sync_interrupt_send(output, &super::info::retry_request(channel), 1500)
            .map_err(|_| "Final retry query failed")?;
        if length != 64 {
            return Err("Short final retry query");
        }
        if super::info::retry_status(channel, |packet| read(&mut usb, packet))? != retries {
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
    use super::{Action, action};
    'rescan: loop {
        let selection = wait_for_key(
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
        );
        let outcome = match selection {
            Ok(None) => return Status::ABORTED,
            Ok(Some(handle)) => probe(handle, false),
            Err(error) => Err(error),
        };
        let (status, result, detail) = match outcome {
            Ok(retries) => (Status::SUCCESS, "PASS. P256 public key valid", retries),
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
                if outcome.is_ok() {
                    "A all. T touch. M keyboard"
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
                Action::Keyboard | Action::All => {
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
                Action::Touch => (),
            }
            let checked = match scan() {
                Ok(Discovery::Ready(handle)) => probe(handle, true),
                Ok(_) => Err("Connect exactly one YubiKey"),
                Err(error) => Err(error),
            };
            (exit_status, title, message) = match checked {
                Ok(retries) if choice == Action::All => {
                    (Status::SUCCESS, "All checks passed", retries)
                }
                Ok(retries) => (Status::SUCCESS, "Touch test passed", retries),
                Err(error) => (Status::ABORTED, "Check stopped", error),
            };
        }
    }
}

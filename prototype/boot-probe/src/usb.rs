use minicbor::Decoder;

#[derive(Default, Debug)]
struct Info {
    version: u8,
    hmac: bool,
    rk: bool,
    uv: bool,
    pin: Option<bool>,
    protocol_two: bool,
    force_change: bool,
}

fn parse(bytes: &[u8]) -> Option<Info> {
    let mut d = Decoder::new(bytes);
    let mut info = Info::default();
    let mut previous = 0;
    for _ in 0..d.map().ok()?? {
        let key = d.u32().ok()?;
        if key <= previous {
            return None;
        }
        previous = key;
        match key {
            1 | 2 => {
                for _ in 0..d.array().ok()?? {
                    match (key, d.str().ok()?) {
                        (1, "FIDO_2_0") => info.version = info.version.max(20),
                        (1, "FIDO_2_1") => info.version = info.version.max(21),
                        (1, "FIDO_2_2") => info.version = info.version.max(22),
                        (1, "FIDO_2_3") => info.version = info.version.max(23),
                        (2, "hmac-secret") => info.hmac = true,
                        _ => (),
                    }
                }
            }
            4 => {
                for _ in 0..d.map().ok()?? {
                    let name = d.str().ok()?;
                    let value = d.bool().ok()?;
                    match name {
                        "clientPin" if info.pin.replace(value).is_some() => return None,
                        "rk" => info.rk = value,
                        "uv" => info.uv = value,
                        _ => (),
                    }
                }
            }
            6 => {
                for _ in 0..d.array().ok()?? {
                    info.protocol_two |= d.u8().ok()? == 2;
                }
            }
            12 => info.force_change = d.bool().ok()?,
            _ => d.skip().ok()?,
        }
    }
    (info.version != 0 && d.position() == bytes.len()).then_some(info)
}

type Packet = [u8; 64];
type Channel = [u8; 4];
type Reply<T> = Result<T, &'static str>;

fn channel(packet: &Packet, nonce: &[u8; 8]) -> Reply<Channel> {
    if packet[..7] != [255, 255, 255, 255, 0x86, 0, 17] || packet[7..15] != *nonce {
        return Err("INIT mismatch");
    }
    let id = [packet[15], packet[16], packet[17], packet[18]];
    if id == [0; 4] || id == [255; 4] {
        return Err("invalid channel");
    }
    if packet[23] & 4 == 0 {
        return Err("no CTAP2");
    }
    Ok(id)
}

fn receive(id: Channel, mut read: impl FnMut() -> Reply<Packet>) -> Reply<Info> {
    let mut data = [0; 7609];
    for _ in 0..32 {
        let packet = read()?;
        if packet[..4] != id {
            return Err("wrong channel");
        }
        let len = u16::from_be_bytes([packet[5], packet[6]]) as usize;
        match packet[4] {
            0xbb if len == 1 && matches!(packet[7], 1 | 2) => continue,
            0xbf => return Err("CTAPHID error"),
            0x90 if (1..=data.len()).contains(&len) => (),
            _ => return Err("bad GetInfo frame"),
        }
        if packet[7] != 0 {
            return Err("GetInfo rejected");
        }
        let first = len.min(57);
        data[..first].copy_from_slice(&packet[7..7 + first]);
        for (seq, chunk) in data[first..len].chunks_mut(59).enumerate() {
            let next = read()?;
            if next[..4] != id || next[4] as usize != seq {
                return Err("bad continuation");
            }
            chunk.copy_from_slice(&next[5..5 + chunk.len()]);
        }
        return parse(&data[1..len]).ok_or("invalid GetInfo");
    }
    Err("keepalive limit")
}

#[cfg(target_os = "uefi")]
pub use firmware::show;

#[cfg(target_os = "uefi")]
mod firmware {
    use super::*;
    use uefi::boot::{self, OpenProtocolAttributes, OpenProtocolParams, SearchType};
    use uefi::proto::rng::Rng;
    use uefi::proto::usb::io::{ControlTransfer, UsbIo};

    struct Interface {
        vendor: u16,
        product: u16,
        number: u8,
        input: u8,
        output: Option<u8>,
    }

    fn identify(usb: &mut UsbIo) -> Reply<Interface> {
        let hid = usb
            .interface_descriptor()
            .map_err(|_| "interface read failed")?;
        if hid.interface_class != 3 || hid.interface_subclass != 0 || hid.interface_protocol != 0 {
            return Err("not FIDO HID");
        }
        let mut input = None;
        let mut output = None;
        for index in 0..hid.num_endpoints {
            let ep = usb
                .endpoint_descriptor(index)
                .map_err(|_| "endpoint read failed")?;
            let addr = ep.endpoint_address;
            if ep.attributes & 3 != 3 || ep.max_packet_size != 64 || addr & 15 == 0 {
                continue;
            }
            if addr & 128 != 0 {
                input = Some(addr);
            } else {
                output = Some(addr);
            }
        }
        let input = input.ok_or("no 64-byte interrupt IN")?;
        let device = usb.device_descriptor().map_err(|_| "device read failed")?;
        let (vendor, product, number) = (device.id_vendor, device.id_product, hid.interface_number);
        if (vendor, product, number) != (0x1050, 0x0407, 1) {
            let mut report = [0; 7];
            usb.control_transfer(
                0x81,
                6,
                0x2200,
                number.into(),
                ControlTransfer::DataIn(&mut report),
                500,
            )
            .map_err(|_| "HID report read failed")?;
            if report != [0x06, 0xd0, 0xf1, 0x09, 1, 0xa1, 1] {
                return Err("unrecognized HID report");
            }
        }
        Ok(Interface {
            vendor,
            product,
            number,
            input,
            output,
        })
    }

    fn nonce() -> [u8; 8] {
        let mut bytes = [0; 8];
        if let Ok(handle) = boot::get_handle_for_protocol::<Rng>()
            && let Ok(mut rng) = boot::open_protocol_exclusive::<Rng>(handle)
            && rng.get_rng(None, &mut bytes).is_ok()
            && bytes != [0; 8]
        {
            return bytes;
        }
        unsafe { core::arch::x86_64::_rdtsc() }.to_be_bytes()
    }

    impl Interface {
        fn send(&self, usb: &mut UsbIo, packet: &Packet) -> Reply<()> {
            if let Some(ep) = self.output {
                return match usb.sync_interrupt_send(ep, packet, 1000) {
                    Ok(64) => Ok(()),
                    _ => Err("interrupt write failed"),
                };
            }
            usb.control_transfer(
                0x21,
                9,
                0x0200,
                self.number.into(),
                ControlTransfer::DataOut(packet),
                1000,
            )
            .map_err(|_| "SET_REPORT failed")
        }

        fn read(&self, usb: &mut UsbIo) -> Reply<Packet> {
            let mut packet = [0; 64];
            match usb.sync_interrupt_receive(self.input, &mut packet, 1000) {
                Ok(64) => Ok(packet),
                _ => Err("interrupt read failed"),
            }
        }

        fn init(&self, usb: &mut UsbIo) -> Reply<Channel> {
            let nonce = nonce();
            let mut packet = [0; 64];
            packet[..7].copy_from_slice(&[255, 255, 255, 255, 0x86, 0, 8]);
            packet[7..15].copy_from_slice(&nonce);
            self.send(usb, &packet)?;
            for _ in 0..4 {
                let reply = self.read(usb)?;
                if reply[..4] == [255; 4] && reply[7..15] == nonce {
                    return channel(&reply, &nonce);
                }
            }
            Err("no matching INIT")
        }

        fn probe(&mut self, usb: &mut UsbIo) -> Reply<Info> {
            let id = match self.init(usb) {
                Err("no CTAP2") => return Err("no CTAP2"),
                Err(_) if self.output.take().is_some() => self.init(usb)?,
                result => result?,
            };
            let mut packet = [0; 64];
            packet[..4].copy_from_slice(&id);
            packet[4..8].copy_from_slice(&[0x90, 0, 1, 4]);
            self.send(usb, &packet)?;
            receive(id, || self.read(usb))
        }
    }

    pub fn show(screen: &mut crate::screen::Screen, page: Option<usize>) -> bool {
        let handles = match boot::locate_handle_buffer(SearchType::from_proto::<UsbIo>()) {
            Ok(handles) => handles,
            Err(error) => {
                line!(screen, "USB I/O: {:?}", error.status());
                return false;
            }
        };
        let mut found = false;
        let mut failed = 0;
        let start = page.unwrap_or(0) * 6;
        let limit = if page.is_some() {
            line!(
                screen,
                "USB interfaces: {} | YubiKey 1050:0407",
                handles.len()
            );
            6
        } else {
            handles.len()
        };
        for (index, &handle) in handles.iter().enumerate().skip(start).take(limit) {
            let params = OpenProtocolParams {
                handle,
                agent: boot::image_handle(),
                controller: None,
            };
            let Ok(mut usb) = (unsafe {
                boot::open_protocol::<UsbIo>(params, OpenProtocolAttributes::GetProtocol)
            }) else {
                failed += 1;
                if page.is_some() {
                    line!(screen, "{index}: USB open failed");
                }
                continue;
            };
            if page.is_some() {
                let (Ok(device), Ok(hid)) = (usb.device_descriptor(), usb.interface_descriptor())
                else {
                    line!(screen, "{index}: descriptor read failed");
                    continue;
                };
                let (vendor, product) = (device.id_vendor, device.id_product);
                line!(
                    screen,
                    "{index}: {vendor:04x}:{product:04x} if={} class={:02x}/{:02x}/{:02x} ep={}",
                    hid.interface_number,
                    hid.interface_class,
                    hid.interface_subclass,
                    hid.interface_protocol,
                    hid.num_endpoints
                );
                match identify(&mut usb) {
                    Ok(key) => line!(
                        screen,
                        "   FIDO IN={:02x} OUT={:02x}",
                        key.input,
                        key.output.unwrap_or(0)
                    ),
                    Err(reason) => line!(screen, "   {reason}"),
                }
                continue;
            }
            let Ok(mut key) = identify(&mut usb) else {
                continue;
            };
            found = true;
            let result = key.probe(&mut usb);
            let transport = if key.output.is_some() {
                "IRQ"
            } else {
                "SET_REPORT"
            };
            line!(
                screen,
                "FIDO {:04x}:{:04x} if={} {}",
                key.vendor,
                key.product,
                key.number,
                transport
            );
            match result {
                Ok(info) => {
                    let pin = match info.pin {
                        Some(true) if info.force_change => "change",
                        Some(true) => "set",
                        Some(false) => "unset",
                        None => "n/a",
                    };
                    let yn = |v| if v { "yes" } else { "no" };
                    line!(
                        screen,
                        "  2.{} hmac-secret={} rk={}\n  PIN={} UV={} proto2={}",
                        info.version % 10,
                        yn(info.hmac),
                        yn(info.rk),
                        pin,
                        yn(info.uv),
                        yn(info.protocol_two)
                    );
                }
                Err(e) => line!(screen, "  {e}"),
            }
        }
        if page.is_some() {
            return handles.len() > start + limit;
        }
        if !found {
            line!(
                screen,
                "USB: {} handles, {failed} open failures, no FIDO",
                handles.len()
            );
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INFO: &[u8] = b"\xa5\x01\x82hFIDO_2_1hFIDO_2_0\x02\x81khmac-secret\x04\xa3brk\xf5buv\xf4iclientPin\xf5\x06\x82\x01\x02\x0c\xf4";

    #[test]
    fn capabilities() {
        let info = parse(INFO).unwrap();
        assert!(info.hmac && info.rk && info.protocol_two && !info.uv);
        assert_eq!(info.version, 21);
        assert_eq!(parse(b"\xa1\x01\x81hFIDO_2_3").unwrap().version, 23);
        assert_eq!(info.pin, Some(true));
        assert_eq!(parse(b"\xa1\x01\x81hFIDO_2_0").unwrap().pin, None);
        assert_eq!(
            parse(b"\xa2\x01\x81hFIDO_2_0\x04\xa1iclientPin\xf4")
                .unwrap()
                .pin,
            Some(false)
        );
        for end in 0..INFO.len() {
            assert!(parse(&INFO[..end]).is_none());
        }
    }

    #[test]
    fn init_checks_nonce_channel_and_cbor() {
        let mut packet = [0; 64];
        packet[..7].copy_from_slice(&[255, 255, 255, 255, 0x86, 0, 17]);
        packet[23] = 4;
        assert!(channel(&packet, &[0; 8]).is_err());
        packet[15] = 1;
        assert!(channel(&packet, &[1; 8]).is_err());
        assert_eq!(channel(&packet, &[0; 8]), Ok([1, 0, 0, 0]));
        packet[23] = 0;
        assert!(channel(&packet, &[0; 8]).is_err());
    }

    #[test]
    fn keepalive_and_fragmentation() {
        let mut keep = [1; 64];
        keep[4..8].copy_from_slice(&[0xbb, 0, 1, 1]);
        let mut first = [1; 64];
        first[4..8].copy_from_slice(&[0x90, 0, INFO.len() as u8 + 1, 0]);
        first[8..].copy_from_slice(&INFO[..56]);
        let mut last = [1; 64];
        last[4] = 0;
        last[5..5 + INFO.len() - 56].copy_from_slice(&INFO[56..]);
        let replay = |last| {
            let mut packets = [keep, first, last].into_iter();
            receive([1; 4], || packets.next().ok_or("missing packet"))
        };
        assert!(replay(last).unwrap().hmac);
        last[4] = 1;
        assert!(replay(last).is_err());
        assert!(receive([1; 4], || Ok(keep)).is_err());
    }
}

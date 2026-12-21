use uefi_raw::protocol::usb::DeviceDescriptor;

const LAST_ADDRESS: u8 = 16;

fn unique_address(
    mut matches: impl FnMut(u8) -> bool,
) -> Result<Option<u8>, &'static str> {
    let mut found = None;
    for address in 1..=LAST_ADDRESS {
        if matches(address) && found.replace(address).is_some() {
            return Err("Ambiguous USB device address");
        }
    }
    Ok(found)
}

fn matches_device(expected: &DeviceDescriptor, bytes: &[u8; 18]) -> bool {
    expected.id_vendor == 0x1050
        && expected.id_product == 0x0407
        && expected.num_configurations == 1
        && bytes[..2] == [18, 1]
        && bytes[2..4] == expected.bcd_usb.to_le_bytes()
        && bytes[4..8] == [expected.device_class, expected.device_subclass,
            expected.device_protocol, expected.max_packet_size]
        && bytes[8..10] == expected.id_vendor.to_le_bytes()
        && bytes[10..12] == expected.id_product.to_le_bytes()
        && bytes[12..14] == expected.bcd_device.to_le_bytes()
        && bytes[14..] == [expected.str_manufacturer, expected.str_product,
            expected.str_serial_number, expected.num_configurations]
}

const COMPLETE: [u8; 4] = [0, 0, 0, 64];

#[derive(Default)]
struct Pipe {
    toggle: u8,
    bulk: bool,
}

impl Pipe {
    fn transfer(&mut self, mut send: impl FnMut(bool, &mut u8) -> [u8; 4]) -> [u8; 4] {
        let mut toggle = self.toggle;
        let status = send(self.bulk, &mut toggle);
        if status == COMPLETE && toggle <= 1 {
            self.toggle = toggle;
        }
        status
    }
}

fn try_bulk(status: [u8; 4]) -> bool {
    matches!(status, [2 | 3, 0, 0, 0])
}

#[cfg(target_os = "uefi")]
mod firmware {
    use super::{COMPLETE, DeviceDescriptor, Pipe, matches_device, try_bulk, unique_address};
    use zeroize::Zeroize;
    use core::ptr;
    use uefi::boot::{self, OpenProtocolAttributes, OpenProtocolParams, ScopedProtocol};
    use uefi::proto::device_path::{DevicePath, DevicePathNodeEnum};
    use uefi::proto::unsafe_protocol;
    use uefi::{Handle, Status};
    use uefi_raw::protocol::usb::host_controller::{
        HostControllerState, Speed, TransactionTranslator, Usb2HostControllerProtocol,
    };
    use uefi_raw::protocol::usb::{DataDirection, DeviceRequest, UsbTransferStatus};

    #[repr(transparent)]
    #[unsafe_protocol(Usb2HostControllerProtocol::GUID)]
    struct Controller(Usb2HostControllerProtocol);

    #[repr(align(64))]
    struct Buffer([u8; 64]);

    impl Drop for Buffer {
        fn drop(&mut self) {
            self.0.zeroize();
        }
    }

    fn params(handle: Handle) -> OpenProtocolParams {
        OpenProtocolParams { handle, agent: boot::image_handle(), controller: None }
    }

    struct Route {
        controller: ScopedProtocol<Controller>,
        translator: Option<TransactionTranslator>,
        root: u8,
        port: u8,
        speed: Speed,
    }

    impl Route {
        fn locate(handle: Handle) -> Result<Self, &'static str> {
            let path = unsafe {
                boot::open_protocol::<DevicePath>(params(handle), OpenProtocolAttributes::GetProtocol)
            }.map_err(|_| "No USB device path")?;
            let mut remaining = &*path;
            let parent = boot::locate_device_path::<Controller>(&mut remaining)
                .map_err(|_| "No USB2 host controller protocol")?;
            let mut nodes = remaining.node_iter();
            let Some(Ok(DevicePathNodeEnum::MessagingUsb(first))) = nodes.next().map(|node| node.as_enum()) else {
                return Err("No USB root port in path");
            };
            let root = first.parent_port_number();
            let port = match nodes.next().map(|node| node.as_enum()) {
                None if first.interface() == 1 => 0,
                Some(Ok(DevicePathNodeEnum::MessagingUsb(child)))
                    if child.interface() == 1 && nodes.next().is_none() => {
                        child.parent_port_number().checked_add(1).ok_or("Bad hub port")?
                    }
                _ => return Err("Unsupported USB hub path"),
            };
            let mut controller = unsafe {
                boot::open_protocol::<Controller>(params(parent), OpenProtocolAttributes::GetProtocol)
            }.map_err(|_| "Cannot open USB controller")?;
            let raw = &mut controller.0;
            let mut speed = Speed::FULL;
            let mut ports = 0;
            let mut wide = 0;
            let mut state = HostControllerState::HALT;
            if unsafe { (raw.get_capability)(raw, &mut speed, &mut ports, &mut wide) } != Status::SUCCESS
                || root >= ports
                || unsafe { (raw.get_state)(raw, &mut state) } != Status::SUCCESS
                || state != HostControllerState::OPERATIONAL
            {
                return Err("USB controller not operational");
            }
            Ok(Self { controller, translator: None, root, port, speed })
        }

        fn descriptor(&mut self, address: u8, speed: Speed, size: u8) -> Option<[u8; 18]> {
            let request = DeviceRequest {
                request_type: 0x80, request: 6, value: 0x0100, index: 0, length: 18,
            };
            let mut buffer = Buffer([0; 64]);
            let mut length = 18;
            let mut flags = UsbTransferStatus::empty();
            let raw = &mut self.controller.0;
            let status = unsafe {
                (raw.control_transfer)(raw, address, speed, usize::from(size), &request,
                    DataDirection::DATA_IN, buffer.0.as_mut_ptr().cast(), &mut length, 50,
                    self.translator.as_ref().map_or(ptr::null(), ptr::from_ref), &mut flags)
            };
            if status != Status::SUCCESS || !flags.is_empty() || length != 18 {
                return None;
            }
            buffer.0[..18].try_into().ok()
        }

        fn address(&mut self, expected: &DeviceDescriptor) -> Result<u8, &'static str> {
            if !matches!(expected.max_packet_size, 8 | 16 | 32 | 64) {
                return Err("Unsupported USB packet size");
            }
            if self.port != 0 && self.speed == Speed::HIGH {
                let hub = unique_address(|address| {
                    self.descriptor(address, Speed::HIGH, 64).is_some_and(|bytes| {
                        bytes[..2] == [18, 1] && bytes[4] == 9 && matches!(bytes[6], 1 | 2)
                    })
                })?.ok_or("No high speed hub found")?;
                self.translator = Some(TransactionTranslator { hub_address: hub, port_number: self.port });
            }
            let mut matches = |address| self.descriptor(address, Speed::FULL, expected.max_packet_size)
                .is_some_and(|bytes| matches_device(expected, &bytes));
            let address = unique_address(&mut matches)?.ok_or("No matching USB address")?;
            if !matches(address) {
                return Err("USB address changed");
            }
            Ok(address)
        }

        fn transfer(&mut self, address: u8, endpoint: u8, packet: &mut Buffer,
            pipe: &mut Pipe, timeout: usize) -> [u8; 4] {
            pipe.transfer(|bulk, toggle| {
            let mut length = packet.0.len();
            let mut flags = UsbTransferStatus::empty();
            let raw = &mut self.controller.0;
            let translator = self.translator.as_ref().map_or(ptr::null(), ptr::from_ref);
            let data = packet.0.as_mut_ptr().cast();
            let status = unsafe {
                if bulk {
                    let buffers = [data];
                    (raw.bulk_transfer)(raw, address, endpoint, Speed::FULL, 64, 1,
                        buffers.as_ptr(), &mut length, toggle, timeout, translator, &mut flags)
                } else {
                    (raw.sync_interrupt_transfer)(raw, address, endpoint, Speed::FULL, 64,
                        data, &mut length, toggle, timeout, translator, &mut flags)
                }
            };
            let flags = flags.bits();
            [status.0 as u8, (flags >> 8) as u8, flags as u8,
                if status == Status::SUCCESS && length == 64 && *toggle <= 1 { 64 } else { 0 }]
            })
        }
    }

    pub struct Session {
        route: Route,
        device: DeviceDescriptor,
        address: u8,
        input: u8,
        output: u8,
        reader: Pipe,
        writer: Pipe,
    }

    impl Session {
        pub fn verify(&mut self, device: &DeviceDescriptor) -> Result<(), &'static str> {
            if *device != self.device || !self.route.descriptor(self.address, Speed::FULL,
                device.max_packet_size).is_some_and(|bytes| matches_device(device, &bytes)) {
                return Err("USB key changed. PIN not sent");
            }
            Ok(())
        }

        pub fn send(&mut self, packet: &[u8; 64], timeout: usize) -> Result<(), &'static str> {
            let mut buffer = Buffer(*packet);
            if self.route.transfer(self.address, self.output, &mut buffer, &mut self.writer, timeout) != COMPLETE {
                return Err("Host USB write failed");
            }
            Ok(())
        }

        pub fn read(&mut self, packet: &mut [u8; 64], timeout: usize) -> Result<(), &'static str> {
            let mut buffer = Buffer([0; 64]);
            if self.route.transfer(self.address, self.input, &mut buffer, &mut self.reader, timeout) != COMPLETE {
                return Err("Host USB read failed");
            }
            packet.copy_from_slice(&buffer.0);
            Ok(())
        }
    }

    pub fn connect(handle: Handle, expected: &DeviceDescriptor, input: u8, output: u8,
        nonce: [u8; 8], results: &mut [[u8; 4]; 6]) -> Result<(Session, [u8; 4]), &'static str> {
        let mut route = Route::locate(handle)?;
        results[0] = [route.speed.0, route.root, route.port, expected.max_packet_size];
        let address = route.address(expected)?;
        results[1] = [address, route.translator.map_or(0, |hub| hub.hub_address), input, output];
        let mut reader = Pipe::default();
        let mut writer = Pipe::default();
        let mut request = Buffer(crate::init_packet(nonce));
        results[2] = route.transfer(address, output, &mut request, &mut writer, 1500);
        if try_bulk(results[2]) {
            request.0 = crate::init_packet(nonce);
            writer.bulk = true;
            results[3] = route.transfer(address, output, &mut request, &mut writer, 1500);
            if results[3] != COMPLETE {
                return Err("Host bulk OUT failed");
            }
        } else if results[2] != COMPLETE {
            return Err("Host interrupt OUT failed");
        }
        let mut reply = Buffer([0; 64]);
        results[4] = route.transfer(address, input, &mut reply, &mut reader, 1500);
        if try_bulk(results[4]) {
            reply.0.fill(0);
            reader.bulk = true;
            results[5] = route.transfer(address, input, &mut reply, &mut reader, 1500);
            if results[5] != COMPLETE {
                return Err("Host bulk IN failed");
            }
        } else if results[4] != COMPLETE {
            return Err("Host interrupt IN failed");
        }
        let mut session = Session { route, device: *expected, address, input, output, reader, writer };
        let channel = crate::init_channel(&mut reply.0, nonce, |packet| session.read(packet, 250))?;
        Ok((session, channel))
    }
}

#[cfg(target_os = "uefi")]
pub use firmware::{Session, connect};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions_keep_independent_toggles_and_never_repeat_failed_writes() {
        let mut writer = Pipe { toggle: 0, bulk: true };
        let mut reader = Pipe::default();
        for expected in [0, 1, 0] {
            assert_eq!(writer.transfer(|bulk, toggle| {
                assert!(bulk);
                assert_eq!(*toggle, expected);
                *toggle ^= 1;
                COMPLETE
            }), COMPLETE);
        }
        assert_eq!(reader.transfer(|bulk, toggle| {
            assert!(!bulk);
            assert_eq!(*toggle, 0);
            *toggle = 1;
            COMPLETE
        }), COMPLETE);
        let mut calls = 0;
        let failed = writer.transfer(|_, toggle| {
            calls += 1;
            assert_eq!(*toggle, 1);
            *toggle = 0;
            [2, 0, 0, 0]
        });
        assert_ne!(failed, COMPLETE);
        assert_eq!(calls, 1);
        assert_eq!(writer.toggle, 1);
    }

    #[test]
    fn bulk_only_after_rejected_interrupt() {
        assert!(try_bulk([2, 0, 0, 0]));
        assert!(try_bulk([3, 0, 0, 0]));
        for status in [COMPLETE, [0x12, 0, 1, 0], [2, 0, 2, 0], [0, 0, 0, 0], [0xff; 4]] {
            assert!(!try_bulk(status));
        }
    }

    #[test]
    fn refuse_missing_ambiguous_or_changed_devices() {
        assert_eq!(unique_address(|_| false), Ok(None));
        assert_eq!(unique_address(|address| address == 5), Ok(Some(5)));
        assert!(unique_address(|address| matches!(address, 2 | 4)).is_err());
        let device = DeviceDescriptor {
            length: 18, descriptor_type: 1, bcd_usb: 0x200, device_class: 0,
            device_subclass: 0, device_protocol: 0, max_packet_size: 64,
            id_vendor: 0x1050, id_product: 0x0407, bcd_device: 0x0504,
            str_manufacturer: 1, str_product: 2, str_serial_number: 0, num_configurations: 1,
        };
        let mut bytes = [18, 1, 0, 2, 0, 0, 0, 64, 0x50, 0x10, 7, 4, 4, 5, 1, 2, 0, 1];
        assert!(matches_device(&device, &bytes));
        for index in 0..bytes.len() {
            bytes[index] ^= 1;
            assert!(!matches_device(&device, &bytes));
            bytes[index] ^= 1;
        }
    }
}

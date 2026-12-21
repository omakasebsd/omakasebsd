use core::ffi::c_void;
use core::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use uefi_raw::Status;
use uefi_raw::protocol::usb::UsbTransferStatus;

const SLOTS: usize = 40;

#[cfg(target_os = "uefi")]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Sync,
    Async,
    Control,
}

fn control_read(
    packet: &mut [u8; 64],
    timeout: usize,
    mut request: impl FnMut(&mut [u8; 64]) -> Result<(), &'static str>,
    mut pause: impl FnMut(),
) -> Result<(), &'static str> {
    for _ in 0..timeout.div_ceil(50) {
        packet.fill(0);
        request(packet)?;
        if packet[..4] != [0; 4] {
            return Ok(());
        }
        pause();
    }
    Err("HID GET REPORT returned no data")
}

struct Reports {
    packets: [[AtomicU8; 64]; SLOTS],
    head: AtomicUsize,
    tail: AtomicUsize,
    failed: AtomicBool,
}

impl Reports {
    const fn new() -> Self {
        Self {
            packets: [const { [const { AtomicU8::new(0) }; 64] }; SLOTS],
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            failed: AtomicBool::new(false),
        }
    }

    fn push(&self, packet: &[u8; 64]) {
        let tail = self.tail.load(Ordering::Relaxed);
        let next = (tail + 1) % SLOTS;
        if next == self.head.load(Ordering::Acquire) {
            self.failed.store(true, Ordering::Release);
            return;
        }
        for (byte, value) in self.packets[tail].iter().zip(packet) {
            byte.store(*value, Ordering::Relaxed);
        }
        self.tail.store(next, Ordering::Release);
    }

    fn pop(&self, packet: &mut [u8; 64]) -> Result<bool, &'static str> {
        if self.failed.load(Ordering::Acquire) {
            return Err("USB async transfer failed");
        }
        let head = self.head.load(Ordering::Relaxed);
        if head == self.tail.load(Ordering::Acquire) {
            return Ok(false);
        }
        for (value, byte) in packet.iter_mut().zip(&self.packets[head]) {
            *value = byte.swap(0, Ordering::Relaxed);
        }
        self.head.store((head + 1) % SLOTS, Ordering::Release);
        Ok(true)
    }

    fn clear(&self) {
        for byte in self.packets.iter().flatten() {
            byte.store(0, Ordering::Relaxed);
        }
        self.head.store(0, Ordering::Relaxed);
        self.tail.store(0, Ordering::Relaxed);
        self.failed.store(false, Ordering::Release);
    }
}

static REPORTS: Reports = Reports::new();

unsafe extern "efiapi" fn receive(
    data: *const c_void,
    length: usize,
    _: *const c_void,
    status: UsbTransferStatus,
) -> Status {
    if status == UsbTransferStatus::NAK {
        return Status::SUCCESS;
    }
    if !status.is_empty() || length != 64 || data.is_null() {
        REPORTS.failed.store(true, Ordering::Release);
        return Status::DEVICE_ERROR;
    }
    REPORTS.push(unsafe { &*data.cast::<[u8; 64]>() });
    Status::SUCCESS
}

#[cfg(target_os = "uefi")]
mod firmware {
    use super::{Mode, REPORTS, Status, control_read, receive};
    use core::{ptr, time::Duration};
    use uefi::{boot, proto::usb::io::UsbIo};
    use uefi_raw::protocol::usb::io::UsbIoProtocol;

    pub struct Input<'a> {
        usb: &'a mut UsbIo,
        endpoint: u8,
        mode: Mode,
        host: Option<crate::controller::Session>,
    }

    impl<'a> Input<'a> {
        pub fn new(usb: &'a mut UsbIo, endpoint: u8) -> Self {
            Self { usb, endpoint, mode: Mode::Sync, host: None }
        }

        pub fn usb(&mut self) -> &mut UsbIo {
            self.usb
        }

        pub fn use_host(&mut self, session: crate::controller::Session) {
            self.stop();
            self.host = Some(session);
        }

        pub fn take_host(&mut self) -> Option<crate::controller::Session> {
            self.host.take()
        }

        pub fn send(&mut self, output: crate::OutputReport, packet: &[u8; 64], timeout: u32) -> Result<(), &'static str> {
            match &mut self.host {
                Some(host) => host.send(packet, timeout as usize),
                None => output.send(self.usb, packet, timeout),
            }
        }

        fn register(&mut self, start: bool) -> Status {
            let raw = ptr::from_mut(&mut *self.usb).cast::<UsbIoProtocol>();
            unsafe {
                ((*raw).async_interrupt_transfer)(
                    raw, self.endpoint, start.into(), 8, 64,
                    if start { Some(receive) } else { None }, ptr::null(),
                )
            }
        }

        pub fn start(&mut self, mode: Mode) -> Result<(), &'static str> {
            if self.mode == Mode::Async {
                self.stop();
            }
            if mode != Mode::Async {
                self.mode = mode;
                return Ok(());
            }
            REPORTS.clear();
            match self.register(true) {
                Status::SUCCESS => self.mode = Mode::Async,
                Status::UNSUPPORTED => return Err("USB async input unsupported"),
                Status::INVALID_PARAMETER => return Err("USB async input rejected"),
                _ => return Err("Cannot start USB async input"),
            }
            Ok(())
        }

        pub fn read(&mut self, packet: &mut [u8; 64], timeout: usize) -> Result<(), &'static str> {
            if let Some(host) = &mut self.host {
                return host.read(packet, timeout);
            }
            if self.mode == Mode::Control {
                use uefi::proto::usb::io::ControlTransfer;
                return control_read(packet, timeout, |buffer| {
                    self.usb.control_transfer(
                        0xa1, 0x01, 0x0100, u16::from(crate::firmware::FIDO_INTERFACE),
                        ControlTransfer::DataIn(buffer), 40,
                    ).map_err(|error| match error.status() {
                        Status::UNSUPPORTED => "HID GET REPORT unsupported",
                        Status::TIMEOUT => "HID GET REPORT timed out",
                        _ if error.data().contains(super::UsbTransferStatus::STALL) => "HID GET REPORT stalled",
                        _ => "HID GET REPORT failed",
                    })
                }, || boot::stall(Duration::from_millis(10)));
            }
            if self.mode == Mode::Sync {
                return match self.usb.sync_interrupt_receive(self.endpoint, packet, timeout) {
                    Ok(64) => Ok(()),
                    Ok(_) => Err("Short USB interrupt read"),
                    Err(_) => Err("USB interrupt read failed"),
                };
            }
            if self.poll(packet, timeout)? {
                Ok(())
            } else {
                Err("USB async input timed out")
            }
        }

        pub fn poll(&self, packet: &mut [u8; 64], timeout: usize) -> Result<bool, &'static str> {
            use crate::timer::{Timer, poll};
            let timer = Timer::periodic();
            poll(
                timeout,
                || REPORTS.pop(packet),
                || timer.as_ref().is_some_and(Timer::wait),
                boot::stall,
            )
        }

        fn stop(&mut self) {
            if self.mode == Mode::Async {
                if self.register(false) != Status::SUCCESS {
                    uefi::println!("USB input could not stop. Power off and retry.");
                    loop {
                        boot::stall(Duration::from_secs(1));
                    }
                }
                REPORTS.clear();
                self.mode = Mode::Sync;
            }
        }
    }

    impl Drop for Input<'_> {
        fn drop(&mut self) {
            self.stop();
        }
    }
}

#[cfg(target_os = "uefi")]
pub use firmware::Input;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_input_waits_for_data_without_reusing_old_bytes() {
        let mut packet = [17; 64];
        let mut calls = 0;
        control_read(&mut packet, 500, |buffer| {
            calls += 1;
            if calls == 3 {
                buffer[..4].fill(255);
            }
            Ok(())
        }, || ()).unwrap();
        assert_eq!(calls, 3);
        assert_eq!(packet[4..], [0; 60]);
        let mut pauses = 0;
        assert!(control_read(&mut packet, 500, |_| Ok(()), || pauses += 1).is_err());
        assert_eq!(pauses, 10);
        assert_eq!(control_read(&mut packet, 500, |_| Err("stall"), || panic!()), Err("stall"));
    }

    #[test]
    fn ordered_reports_wrap_and_fail_on_overflow() {
        let reports = Reports::new();
        let mut packet = [0; 64];
        for round in 0..3 {
            for index in 0..36 {
                reports.push(&[round + index; 64]);
            }
            for index in 0..36 {
                assert_eq!(reports.pop(&mut packet), Ok(true));
                assert_eq!(packet, [round + index; 64]);
            }
            assert_eq!(reports.pop(&mut packet), Ok(false));
        }
        for _ in 0..SLOTS {
            reports.push(&[9; 64]);
        }
        assert!(reports.pop(&mut packet).is_err());
        reports.clear();
        assert_eq!(reports.pop(&mut packet), Ok(false));
        assert!(reports.packets.iter().flatten().all(|byte| byte.load(Ordering::Relaxed) == 0));
    }

    #[test]
    fn callback_rejects_bad_transfers() {
        let data = [42u8; 64];
        let mut packet = [0; 64];
        let submit = |length, status| unsafe {
            receive(data.as_ptr().cast(), length, core::ptr::null(), status)
        };
        assert_eq!(submit(0, UsbTransferStatus::NAK), Status::SUCCESS);
        assert_eq!(REPORTS.pop(&mut packet), Ok(false));
        assert_eq!(submit(64, UsbTransferStatus::SUCCESS), Status::SUCCESS);
        assert_eq!(REPORTS.pop(&mut packet), Ok(true));
        assert_eq!(packet, data);
        for (length, status) in [(63, UsbTransferStatus::SUCCESS), (64, UsbTransferStatus::STALL)] {
            assert_eq!(submit(length, status), Status::DEVICE_ERROR);
            assert!(REPORTS.pop(&mut packet).is_err());
            REPORTS.clear();
        }
    }
}

use super::{endpoints, next_key, screen, usb_interface};
use uefi::Handle;

pub(super) fn show(handle: Handle) -> Result<(), &'static str> {
    let mut usb = usb_interface(handle).map_err(|_| "Cannot reopen USB interface")?;
    let (input, output) = endpoints(&mut usb).ok_or("USB interface changed")?;
    let device = usb.device_descriptor().map_err(|_| "Cannot read USB descriptor")?;
    drop(usb);
    screen(&["USB host controller test", "Leave the key connected", "No PIN or touch required"]);
    let mut results = [[0xff; 4]; 6];
    let mut nonce = [0; 8];
    crate::entropy::cpu_random(&mut nonce)?;
    let status = match crate::controller::connect(handle, &device, input, output, nonce, &mut results) {
        Ok(_) => "Host INIT only. Preflight failed",
        Err(reason) => reason,
    };
    let lines = results.map(crate::display::hex);
    let text = lines.each_ref().map(|line| core::str::from_utf8(line).unwrap_or("Invalid"));
    screen(&[
        "USB host bulk test",
        "Speed root hub port packet", text[0],
        "Device hub IN OUT", text[1],
        "Interrupt OUT", text[2],
        "Bulk OUT", text[3],
        "Interrupt IN", text[4],
        "Bulk IN", text[5],
        status, "Any key to continue",
    ]);
    let _ = next_key();
    Ok(())
}

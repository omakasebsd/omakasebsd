#[path = "../../../efi-display.rs"]
mod graphics;

#[cfg(target_os = "uefi")]
pub fn show(lines: &[&str]) -> uefi::Result {
    graphics::show(lines, true)
}

#[cfg(any(test, all(target_os = "uefi", not(feature = "production"))))]
pub fn hex(bytes: [u8; 4]) -> [u8; 8] {
    let digits = b"0123456789ABCDEF";
    let mut output = [0; 8];
    for (pair, byte) in output.chunks_exact_mut(2).zip(bytes) {
        pair[0] = digits[usize::from(byte >> 4)];
        pair[1] = digits[usize::from(byte & 15)];
    }
    output
}

#[test]
fn formats_hex() {
    assert_eq!(hex([0, 0x81, 0xab, 0xff]), *b"0081ABFF");
}

import struct
from io import BytesIO
from pathlib import Path

import pytest
from click.testing import CliRunner
from ykman import device
from ykman._cli.__main__ import cli
from ykman.hid import list_otp_devices, openbsd
from yubikit.core import PID
from yubikit.core.otp import OtpConnection, calculate_crc

KEYBOARD = bytes.fromhex("05 01 09 06 a1 01 75 08 95 08 b1 02 c0")
FIDO = bytes.fromhex("06 d0 f1 09 01 a1 01 c0")


def test_discovery(monkeypatch, tmp_path):
    interfaces = {
        "other": (0x1234, 0x0407, KEYBOARD),
        "unknown": (0x1050, 0xFFFF, KEYBOARD),
        "disabled": (0x1050, 0x0406, KEYBOARD),
        "fido": (0x1050, 0x0407, FIDO),
        "truncated": (0x1050, 0x0407, KEYBOARD[:4]),
        "otp": (0x1050, 0x0407, KEYBOARD),
    }
    for name in interfaces:
        (tmp_path / name).touch()
    paths = [tmp_path / name for name in ["missing", *interfaces]]
    monkeypatch.setattr(openbsd, "glob", lambda pattern: paths)

    def ioctl(handle, request, buffer):
        vendor, product, descriptor = interfaces[Path(handle.name).name]
        if request == 0x421C5570:
            buffer.udi_vendorNo = vendor
            buffer.udi_productNo = product
        else:
            assert request == 0x44045515
            struct.pack_into("@i1024s", buffer, 0, len(descriptor), descriptor)

    monkeypatch.setattr(openbsd, "ioctl", ioctl)
    (key,) = list_otp_devices()
    assert key.path == tmp_path / "otp"
    assert key.pid == PID.YK4_OTP_FIDO_CCID
    interfaces["otp"] = interfaces["other"]
    with pytest.raises(OSError):
        key.open_connection(OtpConnection)


def test_cli_over_uhid(monkeypatch, caplog):
    monkeypatch.setattr(device, "_list_ccid_devices", lambda: [])
    monkeypatch.setattr(device, "_list_ctap_devices", lambda: [])
    monkeypatch.setattr(openbsd, "glob", lambda pattern: ["/dev/uhid0"])
    monkeypatch.setattr(openbsd, "open", lambda *args, **kwargs: BytesIO(), raising=False)
    status = bytes.fromhex("00 05 08 00 01 01 00 00")
    config = bytes.fromhex("01 02 033b 03 02 033b 04 01 03 0d 02 033b 0e 02 033b")
    responses = {0x10: bytes(4), 0x13: bytes([len(config)]) + config}
    pending = []
    commands = []

    def ioctl(handle, request, buffer):
        if request == 0x421C5570:
            buffer.udi_vendorNo = 0x1050
            buffer.udi_productNo = 0x0407
            return
        assert isinstance(buffer, bytearray) and len(buffer) == 1028
        if request == 0x44045515:
            struct.pack_into("@i1024s", buffer, 0, len(KEYBOARD), KEYBOARD)
            return
        assert struct.unpack_from("@i", buffer)[0] == 3
        if request == 0xC4045517:
            buffer[4:12] = pending.pop(0) if pending else status
            return
        assert request == 0x84045518
        assert not any(buffer[12:])
        if buffer[11] == 0x89:
            commands.append(buffer[5])
            data = responses[buffer[5]]
            data += struct.pack("<H", calculate_crc(data) ^ 0xFFFF)
            for index in range(0, len(data), 7):
                chunk = data[index:index + 7].ljust(7, b"\0")
                pending.append(chunk + bytes([0x40 + index // 7]))
            pending.append(bytes(7) + b"\x40")

    monkeypatch.setattr(openbsd, "ioctl", ioctl)
    runner = CliRunner()
    result = runner.invoke(cli, ["info"])
    assert result.exit_code == 0, result.exception
    assert "YubiKey 5C NFC" in result.output
    assert "5.8.0" in result.output
    assert commands == [0x10, 0x13]
    result = runner.invoke(cli, ["otp", "info"])
    assert result.exit_code == 0, result.exception
    assert "Slot 1: programmed" in result.output
    assert "Slot 2: empty" in result.output
    assert not pending
    assert not caplog.records

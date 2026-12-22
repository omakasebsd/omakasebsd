import logging
import struct
from fcntl import ioctl
from glob import glob

from fido2.hid.openbsd import USB_GET_DEVICEINFO, UsbDeviceInfo
from yubikit.core import PID
from yubikit.core.otp import FEATURE_RPT_SIZE, OtpConnection

from .base import USAGE_OTP, YUBICO_VID, OtpYubiKeyDevice

logger = logging.getLogger(__name__)

USB_GET_REPORT_DESC = 0x44045515
USB_GET_REPORT = 0xC4045517
USB_SET_REPORT = 0x84045518
UHID_FEATURE_REPORT = 3
USB_CTL_REPORT = struct.Struct("@i1024s")
OTP_COLLECTION = bytes((0x05, USAGE_OTP[0], 0x09, USAGE_OTP[1], 0xA1, 0x01))


def _otp_pid(handle):
    info = UsbDeviceInfo()
    ioctl(handle, USB_GET_DEVICEINFO, info)
    if info.udi_vendorNo != YUBICO_VID:
        return None
    try:
        pid = PID(info.udi_productNo)
    except ValueError:
        return None
    if not pid.supports_connection(OtpConnection):
        return None

    descriptor = bytearray(USB_CTL_REPORT.size)
    ioctl(handle, USB_GET_REPORT_DESC, descriptor)
    size, data = USB_CTL_REPORT.unpack(descriptor)
    if 0 < size <= len(data) and data[:size].startswith(OTP_COLLECTION):
        return pid
    return None


class UhidConnection(OtpConnection):
    def __init__(self, path):
        self.handle = open(path, "r+b", buffering=0)
        try:
            if _otp_pid(self.handle) is None:
                raise OSError(f"Not a YubiKey OTP interface: {path}")
        except BaseException:
            self.close()
            raise

    def close(self):
        self.handle.close()

    def receive(self):
        report = bytearray(USB_CTL_REPORT.pack(UHID_FEATURE_REPORT, b""))
        ioctl(self.handle, USB_GET_REPORT, report)
        return USB_CTL_REPORT.unpack(report)[1][:FEATURE_RPT_SIZE]

    def send(self, data):
        if len(data) != FEATURE_RPT_SIZE:
            raise ValueError("Invalid OTP feature report size")
        report = bytearray(USB_CTL_REPORT.pack(UHID_FEATURE_REPORT, data))
        ioctl(self.handle, USB_SET_REPORT, report)


def list_devices():
    devices = []
    for path in sorted(glob("/dev/uhid[0-9]*")):
        try:
            with open(path, "rb", buffering=0) as handle:
                pid = _otp_pid(handle)
            if pid is not None:
                devices.append(OtpYubiKeyDevice(path, pid, UhidConnection))
        except OSError as error:
            logger.debug("Skipping %s: %s", path, error)
    return devices

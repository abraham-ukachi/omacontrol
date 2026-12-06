//! Wheel scrolling on the host, straight through `uinput`.
//!
//! `ydotool` has no scroll command, so the host owns a tiny virtual wheel device of its
//! own: it opens `/dev/uinput`, registers the relative wheel axes and writes one event
//! pair per tick. The same `input` group membership that `ydotoold` needs covers this.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;

use libc::{input_event, timeval};

// The uinput setup ioctls, as <linux/uinput.h> defines them (an int-sized `_IOW`).
const UI_SET_EVBIT: libc::c_ulong = 0x4004_5500;
const UI_SET_RELBIT: libc::c_ulong = 0x4004_5503;
const UI_DEV_CREATE: libc::c_ulong = 0x5501;
const UI_DEV_DESTROY: libc::c_ulong = 0x5502;

const EV_SYN: u16 = 0x00;
const EV_REL: u16 = 0x02;
const REL_WHEEL: u16 = 0x08;
const REL_HWHEEL: u16 = 0x06;
const SYN_REPORT: u16 = 0;

/// A virtual wheel device on `/dev/uinput`, created on first use and destroyed on drop.
pub struct WheelDevice {
    file: File,
}

impl WheelDevice {
    /// Opens `/dev/uinput` and registers the wheel axes.
    pub fn open() -> io::Result<Self> {
        let file = OpenOptions::new().write(true).open("/dev/uinput")?;
        let fd = file.as_raw_fd();
        unsafe {
            for bit in [EV_SYN, EV_REL] {
                if libc::ioctl(fd, UI_SET_EVBIT, bit as libc::c_int) != 0 {
                    return Err(io::Error::last_os_error());
                }
            }
            for bit in [REL_WHEEL, REL_HWHEEL] {
                if libc::ioctl(fd, UI_SET_RELBIT, bit as libc::c_int) != 0 {
                    return Err(io::Error::last_os_error());
                }
            }
            if libc::ioctl(fd, UI_DEV_CREATE) != 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(Self { file })
    }

    /// Scrolls by whole wheel ticks: positive `dy` scrolls down, positive `dx` right.
    ///
    /// The kernel reads `REL_WHEEL` as up-positive, the phone's convention is
    /// down-positive, so the vertical ticks flip sign here.
    pub fn scroll(&mut self, dx: i32, dy: i32) -> io::Result<()> {
        if dy != 0 {
            self.emit(REL_WHEEL, -dy)?;
        }
        if dx != 0 {
            self.emit(REL_HWHEEL, dx)?;
        }
        Ok(())
    }

    /// One axis event followed by the report that applies it.
    fn emit(&mut self, axis: u16, ticks: i32) -> io::Result<()> {
        self.write_event(EV_REL, axis, ticks)?;
        self.write_event(EV_SYN, SYN_REPORT, 0)
    }

    fn write_event(&mut self, kind: u16, code: u16, value: i32) -> io::Result<()> {
        // The kernel ignores the timestamps of uinput events; zeroes keep the struct small.
        let event = input_event {
            time: timeval {
                tv_sec: 0,
                tv_usec: 0,
            },
            type_: kind,
            code,
            value,
        };
        let bytes = unsafe {
            std::slice::from_raw_parts(
                (&event as *const input_event) as *const u8,
                std::mem::size_of::<input_event>(),
            )
        };
        std::io::Write::write_all(&mut self.file, bytes)
    }
}

impl Drop for WheelDevice {
    fn drop(&mut self) {
        unsafe {
            libc::ioctl(self.file.as_raw_fd(), UI_DEV_DESTROY);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs /dev/uinput writable (the `input` group); skipped where it is missing.
    #[test]
    #[ignore]
    fn wheel_device_scrolls() {
        let Ok(mut device) = WheelDevice::open() else {
            eprintln!("skipped: /dev/uinput is not writable here");
            return;
        };
        device.scroll(0, 3).expect("a vertical scroll of 3 ticks");
        device.scroll(-2, 0).expect("a horizontal scroll of 2 ticks left");
        device.scroll(0, 0).expect("a no-op scroll");
    }
}

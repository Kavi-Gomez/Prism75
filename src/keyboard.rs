//! Windows wired F75. Only identity reads and volatile RGB frames are permitted.
use std::{
    io, mem,
    ptr::{null, null_mut},
    thread,
    time::Duration,
};
use windows_sys::{
    core::GUID,
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, HumanInterfaceDevice::*},
        Foundation::*,
        Storage::FileSystem::*,
    },
};

/// The firmware expects 126 RGB slots even though only 80 keys have LEDs.
pub const SLOTS: usize = 126;
pub type Frame = [[u8; 3]; SLOTS];
const IDENTIFY: [u8; 8] = [6, 0x82, 1, 0, 1, 0, 6, 0];
const STREAM: [u8; 8] = [6, 8, 0, 0, 1, 0, 0x7a, 1];

pub struct Board {
    handle: HANDLE,
    pub model: u16,
}
impl Drop for Board {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.handle);
        }
    }
}

fn identify(reply: &[u8; 520]) -> Option<u16> {
    if reply[..8] != IDENTIFY || reply[8..12] != [3, 0, 0, 0] {
        return None;
    }
    let id = u16::from_be_bytes([reply[12], reply[13]]);
    matches!(id, 0xcd | 0xe1 | 0x191).then_some(id)
}
fn packet(data: &Frame) -> [u8; 520] {
    let mut report = [0; 520];
    report[..8].copy_from_slice(&STREAM);
    report[8..8 + 3 * SLOTS].copy_from_slice(data.as_flattened());
    report
}
impl Board {
    /// Find a wired board and verify its identity before enabling RGB output.
    /// Several other keyboards use the same USB vendor and product IDs.
    pub fn connect() -> Result<Self, String> {
        unsafe {
            let mut guid = GUID::default();
            HidD_GetHidGuid(&mut guid);
            let mut size = 0;
            if CM_Get_Device_Interface_List_SizeW(&mut size, &guid, null(), 0) != 0 || size < 2 {
                return Err("HID list unavailable".into());
            }
            let mut paths = vec![0u16; size as usize];
            if CM_Get_Device_Interface_ListW(&guid, null(), paths.as_mut_ptr(), size, 0) != 0 {
                return Err("HID list changed".into());
            }
            let mut message = String::from("Waiting for wired F75");
            for path in paths.split_inclusive(|c| *c == 0) {
                let lower = String::from_utf16_lossy(path).to_ascii_lowercase();
                if !lower.contains("vid_258a&pid_010c&mi_01&col") || path.last() != Some(&0) {
                    continue;
                }
                let open = |rights| {
                    CreateFileW(
                        path.as_ptr(),
                        rights,
                        FILE_SHARE_READ | FILE_SHARE_WRITE,
                        null(),
                        OPEN_EXISTING,
                        0,
                        null_mut(),
                    )
                };
                // Inspect the descriptor first. The collection number can vary.
                let handle = open(0);
                if handle == INVALID_HANDLE_VALUE {
                    continue;
                }
                let probe = Self { handle, model: 0 };
                let mut prep = 0;
                if !HidD_GetPreparsedData(probe.handle, &mut prep) {
                    continue;
                }
                let mut caps = HIDP_CAPS::default();
                let status = HidP_GetCaps(prep, &mut caps);
                HidD_FreePreparsedData(prep);
                if status != HIDP_STATUS_SUCCESS
                    || caps.UsagePage != 0xff00
                    || caps.Usage != 1
                    || caps.FeatureReportByteLength != 520
                {
                    continue;
                }
                drop(probe);
                let handle = open(GENERIC_READ | GENERIC_WRITE);
                if handle == INVALID_HANDLE_VALUE {
                    message = format!("Cannot open RGB interface: {}", io::Error::last_os_error());
                    continue;
                }
                let mut board = Self { handle, model: 0 };
                let mut attr = HIDD_ATTRIBUTES {
                    Size: mem::size_of::<HIDD_ATTRIBUTES>() as _,
                    ..Default::default()
                };
                if !HidD_GetAttributes(handle, &mut attr)
                    || (attr.VendorID, attr.ProductID) != (0x258a, 0x010c)
                {
                    continue;
                }
                // Set the read request before GetFeature. An unprompted read can
                // return stale status bytes, so identify() also checks the echo.
                let mut request = [0u8; 520];
                request[..8].copy_from_slice(&IDENTIFY);
                thread::sleep(Duration::from_millis(25));
                if !HidD_SetFeature(handle, request.as_ptr().cast(), 520) {
                    message = format!("ID request failed: {}", io::Error::last_os_error());
                    continue;
                }
                thread::sleep(Duration::from_millis(30));
                let mut reply = [0u8; 520];
                reply[0] = 6;
                if !HidD_GetFeature(handle, reply.as_mut_ptr().cast(), 520) {
                    message = format!("ID read failed: {}", io::Error::last_os_error());
                    continue;
                }
                if let Some(id) = identify(&reply) {
                    board.model = id;
                    return Ok(board);
                }
                message = format!("Unrecognized device: {:02X?}", &reply[..14]);
            }
            Err(message)
        }
    }
    /// Submit one volatile frame. Success reports USB acceptance only.
    pub fn stream(&self, data: &Frame) -> io::Result<()> {
        let buf = packet(data);
        if unsafe { HidD_SetFeature(self.handle, buf.as_ptr().cast(), 520) } {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn check_identity() {
        let mut r = [0; 520];
        r[..8].copy_from_slice(&IDENTIFY);
        r[8] = 3;
        r[13] = 0xcd;
        assert_eq!(identify(&r), Some(205));
        r[13] = 0xa4;
        assert_eq!(identify(&r), None);
        r[13] = 0xcd;
        r[1] = 0;
        assert!(identify(&r).is_none());
    }
    #[test]
    fn live_packet() {
        let mut keys = [[0; 3]; 126];
        keys[14] = [255, 98, 15];
        let p = packet(&keys);
        assert_eq!(&p[..8], &[6, 8, 0, 0, 1, 0, 122, 1]);
        assert_eq!(&p[50..53], &keys[14]);
        assert!(p[386..].iter().all(|v| *v == 0));
    }
}

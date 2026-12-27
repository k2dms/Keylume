//! HID drivers for protocols that use a single control collection:
//! 258a:013b / 258a:002a, KT68, the magnetic K500-M61 / K500-M81, K500F-B81W
//! and K600-B82W.

use std::thread::sleep;
use std::time::Duration;

use hidapi::{HidApi, HidDevice};

use crate::driver::{
    KeyboardSession, ProtocolSpec, SPEC_002A, SPEC_013B, SPEC_EVISION, SPEC_KT68, SPEC_WITMOD,
    SPEC_YC3121,
};
use crate::error::CoreError;
use crate::protocol_010c::FeatureIo;
use crate::protocol_byk901::{self, SessionByk901, Variant};
use crate::protocol_evision::{self, SessionEvision};
use crate::protocol_kt68::{self, SessionKt68};
use crate::protocol_witmod::{self, ReportIo, SessionWitmod, PACKET_LEN};
use crate::protocol_yc3121::{self, SessionYc3121};
use crate::transport::{hid_error, open_path, scan_interfaces, HidInterface, KeyboardDriver};

const VENDOR_PAGES: std::ops::RangeInclusive<u16> = 0xFF00..=0xFFFF;
const WITMOD_INTERFACE: i32 = 3;
const EVISION_COLLECTION: (u16, u16) = (0xFF1C, 0x92);
const YC3121_COLLECTION: (u16, u16) = (0xFFFF, 2);

type WriteCheck = fn(&[u8]) -> Result<(), CoreError>;

/// Feature reports restricted to the allowlist of one protocol.
struct CheckedFeatures {
    device: HidDevice,
    check: WriteCheck,
}

impl FeatureIo for CheckedFeatures {
    fn send(&mut self, report: &[u8]) -> Result<(), CoreError> {
        (self.check)(report)?;
        self.device.send_feature_report(report).map_err(hid_error)
    }

    fn receive(&mut self, buffer: &mut [u8]) -> Result<usize, CoreError> {
        self.device.get_feature_report(buffer).map_err(hid_error)
    }

    fn wait(&mut self, duration: Duration) {
        sleep(duration);
    }
}

/// Interrupt reports restricted to the allowlist of one protocol.
struct CheckedReports {
    device: HidDevice,
    check: WriteCheck,
}

impl ReportIo for CheckedReports {
    fn write(&mut self, packet: &[u8]) -> Result<(), CoreError> {
        (self.check)(packet)?;
        let written = self.device.write(packet).map_err(hid_error)?;
        if written < packet.len() {
            return Err(CoreError::Hid(format!("записано {written} байт")));
        }
        Ok(())
    }

    fn read(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, CoreError> {
        let mut buffer = [0u8; PACKET_LEN];
        let n = self
            .device
            .read_timeout(&mut buffer, timeout.as_millis() as i32)
            .map_err(hid_error)?;
        Ok((n > 0).then(|| buffer[..n].to_vec()))
    }
}

/// Tries the control collections of one keyboard until a session opens.
fn open_first(
    driver: &dyn KeyboardDriver,
    api: &HidApi,
    key: &str,
    connect: impl Fn(&HidInterface, HidDevice) -> Result<Box<dyn KeyboardSession>, CoreError>,
) -> Result<Box<dyn KeyboardSession>, CoreError> {
    let mut last = CoreError::NotFound;
    let candidates = scan_interfaces(api).into_iter().filter(|d| {
        d.key == key
            && driver.spec().usb_ids.contains(&(d.vid, d.pid))
            && driver.accepts_interface(d)
    });
    for interface in candidates {
        match open_path(api, &interface.path).and_then(|device| connect(&interface, device)) {
            Ok(session) => return Ok(session),
            Err(error) => last = error,
        }
    }
    Err(last)
}

fn open_byk901(
    driver: &dyn KeyboardDriver,
    api: &HidApi,
    key: &str,
    variant: Variant,
) -> Result<Box<dyn KeyboardSession>, CoreError> {
    open_first(driver, api, key, |_, device| {
        let io = CheckedFeatures {
            device,
            check: protocol_byk901::assert_safe_write,
        };
        Ok(Box::new(SessionByk901::connect(key.into(), io, variant)?))
    })
}

pub struct Driver013b;
pub struct Driver002a;
pub struct DriverKt68;
pub struct DriverWitmod;
pub struct DriverEvision;
pub struct DriverYc3121;

impl KeyboardDriver for Driver013b {
    fn spec(&self) -> &'static ProtocolSpec {
        &SPEC_013B
    }

    fn accepts_interface(&self, interface: &HidInterface) -> bool {
        interface.usage_page == *VENDOR_PAGES.start()
    }

    fn open(&self, api: &HidApi, key: &str) -> Result<Box<dyn KeyboardSession>, CoreError> {
        open_byk901(self, api, key, Variant::Pid013b)
    }
}

impl KeyboardDriver for Driver002a {
    fn spec(&self) -> &'static ProtocolSpec {
        &SPEC_002A
    }

    fn accepts_interface(&self, interface: &HidInterface) -> bool {
        interface.usage_page == *VENDOR_PAGES.start()
    }

    fn open(&self, api: &HidApi, key: &str) -> Result<Box<dyn KeyboardSession>, CoreError> {
        open_byk901(self, api, key, Variant::Pid002a)
    }
}

impl KeyboardDriver for DriverKt68 {
    fn spec(&self) -> &'static ProtocolSpec {
        &SPEC_KT68
    }

    /// The commands go to the boot keyboard collection. Other keyboards share
    /// these USB ids, so nothing is opened unless the product name matches.
    fn accepts_interface(&self, interface: &HidInterface) -> bool {
        interface.product.trim() == protocol_kt68::PRODUCT
            && (interface.usage_page, interface.usage) == (0x0001, 0x0006)
    }

    fn open(&self, api: &HidApi, key: &str) -> Result<Box<dyn KeyboardSession>, CoreError> {
        open_first(self, api, key, |_, device| {
            let io = CheckedFeatures {
                device,
                check: protocol_kt68::assert_safe_write,
            };
            Ok(Box::new(SessionKt68::connect(key.into(), io)?))
        })
    }
}

/// The vendor SDK uses report 6 on collection 6 and report 1 elsewhere.
fn witmod_report_id(path: &str) -> u8 {
    if path.to_ascii_lowercase().contains("col06") {
        6
    } else {
        1
    }
}

impl KeyboardDriver for DriverWitmod {
    fn spec(&self) -> &'static ProtocolSpec {
        &SPEC_WITMOD
    }

    fn accepts_interface(&self, interface: &HidInterface) -> bool {
        interface.interface_number == WITMOD_INTERFACE
            && VENDOR_PAGES.contains(&interface.usage_page)
    }

    fn open(&self, api: &HidApi, key: &str) -> Result<Box<dyn KeyboardSession>, CoreError> {
        open_first(self, api, key, |interface, device| {
            Ok(Box::new(SessionWitmod::connect(
                key.into(),
                CheckedReports {
                    device,
                    check: protocol_witmod::assert_safe_write,
                },
                witmod_report_id(&interface.path),
            )?))
        })
    }
}

impl KeyboardDriver for DriverEvision {
    fn spec(&self) -> &'static ProtocolSpec {
        &SPEC_EVISION
    }

    fn accepts_interface(&self, interface: &HidInterface) -> bool {
        (interface.usage_page, interface.usage) == EVISION_COLLECTION
    }

    fn open(&self, api: &HidApi, key: &str) -> Result<Box<dyn KeyboardSession>, CoreError> {
        open_first(self, api, key, |_, device| {
            let io = CheckedReports {
                device,
                check: protocol_evision::assert_safe_write,
            };
            Ok(Box::new(SessionEvision::connect(key.into(), io)?))
        })
    }
}

impl KeyboardDriver for DriverYc3121 {
    fn spec(&self) -> &'static ProtocolSpec {
        &SPEC_YC3121
    }

    fn accepts_interface(&self, interface: &HidInterface) -> bool {
        (interface.usage_page, interface.usage) == YC3121_COLLECTION
    }

    fn open(&self, api: &HidApi, key: &str) -> Result<Box<dyn KeyboardSession>, CoreError> {
        open_first(self, api, key, |_, device| {
            let io = CheckedFeatures {
                device,
                check: protocol_yc3121::assert_safe_write,
            };
            Ok(Box::new(SessionYc3121::connect(key.into(), io)?))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn iface(page: u16, usage: u16, number: i32, product: &str) -> HidInterface {
        HidInterface {
            key: "k".into(),
            path: "p".into(),
            product: product.into(),
            vid: 0,
            pid: 0,
            usage_page: page,
            usage,
            interface_number: number,
        }
    }

    #[test]
    fn drivers_accept_only_their_control_collections() {
        for driver in [&Driver013b as &dyn KeyboardDriver, &Driver002a] {
            assert!(driver.accepts_interface(&iface(0xFF00, 1, 1, "")));
            assert!(!driver.accepts_interface(&iface(1, 6, 0, "")));
        }
        assert!(DriverKt68.accepts_interface(&iface(1, 6, 0, "KT68 RGB")));
        assert!(!DriverKt68.accepts_interface(&iface(1, 6, 0, "Gaming Keyboard")));
        assert!(!DriverKt68.accepts_interface(&iface(0xFFFF, 1, 1, "KT68 RGB")));
        assert!(DriverWitmod.accepts_interface(&iface(0xFF1B, 1, 3, "")));
        assert!(!DriverWitmod.accepts_interface(&iface(0xFF1B, 1, 1, "")));
        assert!(!DriverWitmod.accepts_interface(&iface(1, 6, 3, "")));
        assert!(DriverEvision.accepts_interface(&iface(0xFF1C, 0x92, 1, "")));
        assert!(!DriverEvision.accepts_interface(&iface(0xFF1C, 1, 1, "")));
        assert!(!DriverEvision.accepts_interface(&iface(1, 6, 0, "")));
        assert!(DriverYc3121.accepts_interface(&iface(0xFFFF, 2, 2, "")));
        assert!(!DriverYc3121.accepts_interface(&iface(0xFFFF, 1, 1, "")));
        assert!(!DriverYc3121.accepts_interface(&iface(1, 6, 0, "")));
    }

    #[test]
    fn report_id_follows_the_collection() {
        assert_eq!(
            witmod_report_id(r"\\?\hid#vid_0416&pid_7372&mi_03&Col06#x"),
            6
        );
        assert_eq!(witmod_report_id(r"\\?\hid#vid_0416&pid_7372&mi_03#x"), 1);
    }
}

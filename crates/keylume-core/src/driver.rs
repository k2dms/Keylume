//! Protocol-independent keyboard sessions and the capabilities of each registered protocol.

use serde::Serialize;

use crate::catalog::{self, EFFECTS};
use crate::error::CoreError;
use crate::model::{ApplyResult, DeviceSnapshot, EffectInfo, Lighting};

/// An open keyboard, independent of the HID reports its protocol uses.
pub trait KeyboardSession {
    fn key(&self) -> &str;

    /// Returns an opaque snapshot that the same protocol can later restore, and the decoded state.
    fn read(&mut self) -> Result<(Vec<u8>, DeviceSnapshot), CoreError>;

    fn apply(&mut self, lighting: &Lighting) -> Result<ApplyResult, CoreError>;

    /// Applies lighting, taking a manually selected preview layout into account.
    fn apply_with_layout(
        &mut self,
        lighting: &Lighting,
        layout_id: Option<&str>,
    ) -> Result<ApplyResult, CoreError> {
        if let Some(layout_id) = layout_id {
            validate_layout_choice(self.key(), layout_id)?;
            if layout_id == "kz75-rgb" && self.identified_model() != Some("kz75-rgb") {
                return Err(CoreError::Unsupported(
                    "раскладка kz75-rgb не подходит к этой клавиатуре".into(),
                ));
            }
            if let Some(model) = self.identified_model() {
                let expected = catalog::device_by_id(model).and_then(|d| d.layout_id);
                if expected != Some(layout_id) {
                    return Err(CoreError::Unsupported(format!(
                        "раскладка {layout_id} не подходит к этой клавиатуре"
                    )));
                }
            }
        }
        self.apply(lighting)
    }

    fn restore(&mut self, original: &[u8]) -> Result<ApplyResult, CoreError>;

    /// Catalog id when the protocol itself identifies the exact model.
    fn identified_model(&self) -> Option<&'static str> {
        None
    }
}

#[derive(Debug, Clone, Copy)]
pub enum LayoutPolicy {
    /// The USB ids do not identify the model; the user chooses a preview layout.
    Choice(&'static [&'static str]),
    /// The driver reads the model from the keyboard and uses that model's layout.
    Identified,
}

pub struct ProtocolSpec {
    pub family: &'static str,
    pub usb_ids: &'static [(u16, u16)],
    pub effects: &'static [EffectInfo],
    pub layouts: LayoutPolicy,
    pub restores_color: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtocolCapabilities {
    pub effects: &'static [EffectInfo],
    pub fixed_layout: bool,
    pub restores_color: bool,
}

pub static SPEC_0049: ProtocolSpec = ProtocolSpec {
    family: "sinowealth-258a-0049",
    usb_ids: &[(catalog::VID_SINOWEALTH, catalog::PID_0049)],
    effects: EFFECTS,
    layouts: LayoutPolicy::Choice(catalog::LAYOUT_IDS_0049),
    restores_color: false,
};

pub static SPEC_010C: ProtocolSpec = ProtocolSpec {
    family: "sinowealth-258a-010c",
    usb_ids: &[(catalog::VID_SINOWEALTH, catalog::PID_010C)],
    effects: crate::protocol_010c::EFFECTS,
    layouts: LayoutPolicy::Identified,
    restores_color: true,
};

/// Protocols implemented by Keylume. USB ids absent from this list are never opened.
pub static PROTOCOLS: &[&ProtocolSpec] = &[&SPEC_0049, &SPEC_010C];

pub fn protocol_for(vid: u16, pid: u16) -> Option<&'static ProtocolSpec> {
    let mut found = PROTOCOLS
        .iter()
        .copied()
        .filter(|spec| spec.usb_ids.contains(&(vid, pid)));
    let first = found.next()?;
    // Ambiguous registrations fail closed.
    if found.next().is_some() {
        return None;
    }
    Some(first)
}

impl ProtocolSpec {
    pub fn capabilities(&self) -> ProtocolCapabilities {
        ProtocolCapabilities {
            effects: self.effects,
            fixed_layout: matches!(self.layouts, LayoutPolicy::Identified),
            restores_color: self.restores_color,
        }
    }
}

fn key_protocol(key: &str) -> Option<&'static ProtocolSpec> {
    let (ids, _) = key.split_once('/')?;
    let (vid, pid) = ids.split_once(':')?;
    protocol_for(
        u16::from_str_radix(vid, 16).ok()?,
        u16::from_str_radix(pid, 16).ok()?,
    )
}

/// Checks a preview layout before it is remembered for a device.
/// Protocols with manual layout choice retain their existing permissive behaviour.
pub fn validate_layout_choice(key: &str, layout_id: &str) -> Result<(), CoreError> {
    if catalog::layout(layout_id).is_none() {
        return Err(CoreError::Unsupported(format!(
            "неизвестная раскладка {layout_id}"
        )));
    }
    if layout_id == "k500-b61" {
        return Err(CoreError::Unsupported(
            "K500-B61 доступна только в каталоге: протокол не подтверждён".into(),
        ));
    }
    if let Some(spec) = key_protocol(key) {
        if spec.family == SPEC_0049.family
            && matches!(layout_id, "k500-pro-b94w" | "k600t" | "kg75")
        {
            return Err(CoreError::Unsupported(format!(
                "раскладка {layout_id} не подходит к этой клавиатуре"
            )));
        }
        if matches!(spec.layouts, LayoutPolicy::Identified) {
            let allowed = catalog::DEVICES.iter().any(|d| {
                d.layout_id == Some(layout_id)
                    && d.support != crate::model::SupportTier::Cataloged
                    && match (d.vid, d.pid) {
                        (Some(v), Some(p)) => spec.usb_ids.contains(&(v, p)),
                        _ => false,
                    }
            });
            if !allowed {
                return Err(CoreError::Unsupported(format!(
                    "раскладка {layout_id} не подходит к этой клавиатуре"
                )));
            }
        }
    }
    Ok(())
}

/// Checks the layout against the model identified by an open session.
pub fn validate_session_layout(
    session: &dyn KeyboardSession,
    layout_id: &str,
) -> Result<(), CoreError> {
    if layout_id == "kz75-rgb" && session.identified_model() != Some("kz75-rgb") {
        return Err(CoreError::Unsupported(
            "раскладка kz75-rgb не подходит к этой клавиатуре".into(),
        ));
    }
    if let Some(model) = session.identified_model() {
        let expected = catalog::device_by_id(model).and_then(|d| d.layout_id);
        if expected != Some(layout_id) {
            return Err(CoreError::Unsupported(format!(
                "раскладка {layout_id} не подходит к этой клавиатуре"
            )));
        }
    }
    Ok(())
}

pub fn key_uses_saved_layout(key: &str) -> bool {
    !key_protocol(key)
        .map(|spec| matches!(spec.layouts, LayoutPolicy::Identified))
        .unwrap_or(false)
}

/// Whether a saved preview layout may override the layout reported by scanning.
pub fn uses_saved_layout(device: &crate::model::DetectedDevice) -> bool {
    if device.writable
        && device.vid == catalog::VID_SINOWEALTH
        && device.pid == catalog::PID_0049
        && device
            .catalog_id
            .as_deref()
            .is_some_and(crate::protocol::is_identified_lighting_model)
    {
        return false;
    }
    !protocol_for(device.vid, device.pid)
        .map(|spec| matches!(spec.layouts, LayoutPolicy::Identified))
        .unwrap_or(false)
}

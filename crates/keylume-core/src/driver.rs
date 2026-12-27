//! Protocol-independent keyboard sessions and the capabilities of each registered protocol.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::catalog::{self, EFFECTS};
use crate::error::CoreError;
use crate::model::{
    ApplyResult, CatalogDevice, DeviceSnapshot, EffectInfo, Lighting, SupportTier,
};
use crate::{
    protocol_byk901, protocol_evision, protocol_kt68, protocol_witmod, protocol_yc3121,
};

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
            if IDENTIFIED_LAYOUTS_0049.contains(&layout_id)
                && self.identified_model() != Some(layout_id)
            {
                return Err(CoreError::Unsupported(format!(
                    "раскладка {layout_id} не подходит к этой клавиатуре"
                )));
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

    /// Effect ids this keyboard supports when they differ from the protocol's list.
    fn supported_effects(&self) -> Option<Vec<u8>> {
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
    /// Effects of layouts whose firmware numbers them differently.
    pub layout_effects: &'static [(&'static str, &'static [EffectInfo])],
    pub layouts: LayoutPolicy,
    /// Models recognised by the driver whose exact USB ids are not known.
    pub models: &'static [&'static str],
    pub restores_color: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtocolCapabilities {
    pub effects: &'static [EffectInfo],
    pub layout_effects: BTreeMap<&'static str, &'static [EffectInfo]>,
    pub fixed_layout: bool,
    pub restores_color: bool,
}

pub static SPEC_0049: ProtocolSpec = ProtocolSpec {
    family: "sinowealth-258a-0049",
    usb_ids: &[(catalog::VID_SINOWEALTH, catalog::PID_0049)],
    effects: EFFECTS,
    layout_effects: &[],
    layouts: LayoutPolicy::Choice(catalog::LAYOUT_IDS_0049),
    models: &[],
    restores_color: false,
};

pub static SPEC_010C: ProtocolSpec = ProtocolSpec {
    family: "sinowealth-258a-010c",
    usb_ids: &[(catalog::VID_SINOWEALTH, catalog::PID_010C)],
    effects: crate::protocol_010c::EFFECTS,
    layout_effects: &[],
    layouts: LayoutPolicy::Identified,
    models: &[],
    restores_color: true,
};

pub static SPEC_013B: ProtocolSpec = ProtocolSpec {
    family: "sinowealth-258a-013b",
    usb_ids: &[(catalog::VID_SINOWEALTH, catalog::PID_013B)],
    effects: protocol_byk901::EFFECTS_013B,
    layout_effects: &[],
    layouts: LayoutPolicy::Choice(&["k500b-b87", "kz75", "kz104"]),
    models: &[],
    restores_color: false,
};

pub static SPEC_002A: ProtocolSpec = ProtocolSpec {
    family: "sinowealth-258a-002a",
    usb_ids: &[(catalog::VID_SINOWEALTH, catalog::PID_002A)],
    effects: protocol_byk901::EFFECTS_K500_B84,
    layout_effects: protocol_byk901::LAYOUT_EFFECTS_002A,
    layouts: LayoutPolicy::Choice(&["k500-b84", "k500f-b81-white"]),
    models: &[],
    restores_color: false,
};

pub static SPEC_KT68: ProtocolSpec = ProtocolSpec {
    family: "kt68-05ac-024f",
    usb_ids: &[(catalog::VID_APPLE, catalog::PID_K7)],
    effects: protocol_kt68::EFFECTS,
    layout_effects: &[],
    layouts: LayoutPolicy::Identified,
    models: &[],
    restores_color: true,
};

pub static SPEC_WITMOD: ProtocolSpec = ProtocolSpec {
    family: "witmod-magnetic",
    usb_ids: &[
        (0x0416, 0x7372),
        (0x0416, 0x7402),
        (0x0416, 0x7472),
        (0x0416, 0x7473),
        (0x0416, 0x7474),
        (0x4A4C, 0xE987),
        (0x4A4C, 0xE988),
        (0x1FC9, 0x0091),
    ],
    effects: protocol_witmod::EFFECTS,
    layout_effects: &[],
    layouts: LayoutPolicy::Identified,
    models: protocol_witmod::MODEL_IDS,
    restores_color: true,
};

pub static SPEC_EVISION: ProtocolSpec = ProtocolSpec {
    family: "evision-320f-511b",
    usb_ids: &[(catalog::VID_EVISION, catalog::PID_K500F_B81W)],
    effects: protocol_evision::EFFECTS,
    layout_effects: &[],
    layouts: LayoutPolicy::Identified,
    models: &[],
    restores_color: true,
};

pub static SPEC_YC3121: ProtocolSpec = ProtocolSpec {
    family: "yc3121-3151-4015",
    usb_ids: &[(catalog::VID_K600, catalog::PID_K600)],
    effects: protocol_yc3121::EFFECTS,
    layout_effects: &[],
    layouts: LayoutPolicy::Identified,
    models: &[],
    restores_color: true,
};

/// Protocols implemented by Keylume. USB ids absent from this list are never opened.
pub static PROTOCOLS: &[&ProtocolSpec] = &[
    &SPEC_0049,
    &SPEC_010C,
    &SPEC_013B,
    &SPEC_002A,
    &SPEC_KT68,
    &SPEC_WITMOD,
    &SPEC_EVISION,
    &SPEC_YC3121,
];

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
    /// Whether lighting of this catalog model is written with this protocol.
    pub fn serves(&self, device: &CatalogDevice) -> bool {
        device.support != SupportTier::Cataloged
            && match (device.vid, device.pid) {
                (Some(vid), Some(pid)) => self.usb_ids.contains(&(vid, pid)),
                _ => self.models.contains(&device.id),
            }
    }

    pub fn capabilities(&self) -> ProtocolCapabilities {
        ProtocolCapabilities {
            effects: self.effects,
            layout_effects: self.layout_effects.iter().copied().collect(),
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

/// Layouts that belong to keyboards with other protocols.
const FOREIGN_LAYOUTS_0049: &[&str] = &[
    "k500-pro-b94w",
    "k600t",
    "kg75",
    "kz75",
    "kz104",
    "k500f-b81-white",
    "k500-m61",
    "k500-m81",
    "kt68",
    "k500f-b81w",
    "k600-b82w",
];

/// Layouts accepted only when the keyboard itself reports that model.
const IDENTIFIED_LAYOUTS_0049: &[&str] = &["kz75-rgb", "k600g-b97w", "k500-b61"];

/// Checks a preview layout before it is remembered for a device.
/// 258a:0049 keyboards retain their existing permissive behaviour.
pub fn validate_layout_choice(key: &str, layout_id: &str) -> Result<(), CoreError> {
    if catalog::layout(layout_id).is_none() {
        return Err(CoreError::Unsupported(format!(
            "неизвестная раскладка {layout_id}"
        )));
    }
    if let Some(spec) = key_protocol(key) {
        if spec.family == SPEC_0049.family
            && FOREIGN_LAYOUTS_0049.contains(&layout_id)
        {
            return Err(CoreError::Unsupported(format!(
                "раскладка {layout_id} не подходит к этой клавиатуре"
            )));
        }
        let allowed = match spec.layouts {
            LayoutPolicy::Choice(_) if spec.family == SPEC_0049.family => true,
            LayoutPolicy::Choice(ids) => ids.contains(&layout_id),
            LayoutPolicy::Identified => catalog::DEVICES
                .iter()
                .any(|d| d.layout_id == Some(layout_id) && spec.serves(d)),
        };
        if !allowed {
            return Err(CoreError::Unsupported(format!(
                "раскладка {layout_id} не подходит к этой клавиатуре"
            )));
        }
    }
    Ok(())
}

/// Checks the layout against the model identified by an open session.
pub fn validate_session_layout(
    session: &dyn KeyboardSession,
    layout_id: &str,
) -> Result<(), CoreError> {
    if IDENTIFIED_LAYOUTS_0049.contains(&layout_id) && session.identified_model() != Some(layout_id)
    {
        return Err(CoreError::Unsupported(format!(
            "раскладка {layout_id} не подходит к этой клавиатуре"
        )));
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

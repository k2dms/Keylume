use serde::{Deserialize, Serialize};

/// An sRGB colour. Kept as plain bytes so it maps 1:1 to the wire format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const RED: Rgb = Rgb { r: 255, g: 0, b: 0 };

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Parses `RRGGBB` or `#RRGGBB`.
    pub fn from_hex(text: &str) -> Option<Self> {
        let hex = text.trim().trim_start_matches('#');
        if hex.len() != 6 || !hex.is_ascii() {
            return None;
        }
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some(Self { r, g, b })
    }

    pub fn to_hex(self) -> String {
        format!("{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

/// What the user chose in the lighting panel. `mode == 0` means the backlight is off;
/// modes `1..=20` are firmware effects. The previous mode is kept by the caller while
/// the light is off so switching it back on restores the last look.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lighting {
    pub mode: u8,
    /// 0..=4
    pub brightness: u8,
    /// 1..=4
    pub speed: u8,
    pub color: Rgb,
}

impl Default for Lighting {
    fn default() -> Self {
        Self {
            mode: 11,
            brightness: 3,
            speed: 3,
            color: Rgb::RED,
        }
    }
}

impl Lighting {
    /// Clamps values into the range the K500-B94 firmware accepts.
    pub fn sanitize(&mut self) {
        self.brightness = self.brightness.min(4);
        self.speed = self.speed.clamp(1, 4);
        if self.mode > 20 {
            self.mode = 0;
        }
    }

    /// Speed in the high nibble, brightness in the low nibble, as the firmware expects.
    pub fn packed_speed_brightness(&self) -> u8 {
        (self.speed.clamp(1, 4) << 4) | self.brightness.min(4)
    }
}

/// State reported by the keyboard itself. The device does not expose the base colour
/// over the known protocol, so colour is kept locally.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceSnapshot {
    pub mode: u8,
    pub brightness: Option<u8>,
    pub speed: Option<u8>,
    /// True when the firmware is in Game mode (vendor mode 21).
    pub game: bool,
    /// Colour reported by protocols that can read it back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Rgb>,
}

/// Result of writing a lighting state and reading the keyboard back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyResult {
    pub state: DeviceSnapshot,
    pub verified: bool,
}

/// A keyboard collection that Keylume can talk to right now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedDevice {
    /// Stable handle for the physical device instance (used to reopen its collections).
    pub key: String,
    pub vid: u16,
    pub pid: u16,
    pub product: String,
    pub family: String,
    pub display_name: String,
    pub layout_id: String,
    pub verified_profile: String,
    /// Catalog support tier for this connected board.
    #[serde(default = "default_support")]
    pub support: SupportTier,
    /// Real preview layouts the UI may offer.
    #[serde(default)]
    pub layout_choices: Vec<String>,
    /// True when USB IDs cannot identify the exact board geometry.
    #[serde(default)]
    pub needs_layout_choice: bool,
    /// Protocol family derived from VID/PID, not from the product string.
    #[serde(default)]
    pub protocol_family: String,
    /// True only after a successful 258a:0049 handshake and a recognized state frame.
    #[serde(default)]
    pub writable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Effects reported for this keyboard, when narrower than the protocol's list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect_ids: Option<Vec<u8>>,
}

fn default_support() -> SupportTier {
    SupportTier::Experimental
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SupportTier {
    /// Protocol and layout were confirmed on hardware by the Keylume project.
    Verified,
    /// Same USB family and driver, not yet confirmed on this exact model.
    Experimental,
    /// Listed for detection only; protocol is not implemented yet.
    Cataloged,
}

/// One lighting effect from the K500-B94 firmware.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EffectInfo {
    pub id: u8,
    pub name: &'static str,
    pub original: &'static str,
    pub speed: bool,
    pub brightness: bool,
    pub color: bool,
    /// Preview animation family understood by the frontend.
    pub animation: &'static str,
}

/// A keyboard model in the public catalog.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogDevice {
    pub id: &'static str,
    pub brand: &'static str,
    pub model: &'static str,
    pub support: SupportTier,
    pub protocol: &'static str,
    pub keys: u16,
    pub note: &'static str,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vid: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout_id: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    pub device: String,
    pub width: u32,
    pub height: u32,
    pub keys: Vec<LayoutKey>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutKey {
    pub id: String,
    pub label: String,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

use std::collections::BTreeMap;

use serde::Serialize;

use crate::model::{CatalogDevice, EffectInfo, Layout, SupportTier};

/// Sinowealth / Machenike USB identifiers used for detection.
pub const VID_SINOWEALTH: u16 = 0x258A;
pub const PID_0049: u16 = 0x0049;
pub const PID_010C: u16 = 0x010C;
pub const PID_013B: u16 = 0x013B;
pub const PID_002A: u16 = 0x002A;
pub const VID_APPLE: u16 = 0x05AC;
pub const PID_K7: u16 = 0x024F;
pub const VID_K600: u16 = 0x3151;
pub const PID_K600: u16 = 0x4015;
pub const VID_EVISION: u16 = 0x320F;
pub const PID_K500F_B81W: u16 = 0x511B;
pub const VID_RAID68: u16 = 0x2E3C;
pub const PID_RAID68: u16 = 0xC365;

/// Effects implemented by the K500-B94 firmware (1..=20).
///
/// Speed, brightness and custom-colour support come from the vendor `Cfg.ini` (`LedOpt*`).
/// Names follow the vendor's English strings; `name` is the Russian label shown in Keylume.
pub const EFFECTS: &[EffectInfo] = &[
    EffectInfo { id: 1, name: "Постоянный свет", original: "Fixed on", speed: false, brightness: true, color: true, animation: "fixed" },
    EffectInfo { id: 2, name: "Дыхание", original: "Respire", speed: true, brightness: true, color: true, animation: "breathe" },
    EffectInfo { id: 3, name: "Радуга", original: "Rainbow", speed: true, brightness: true, color: false, animation: "rainbow" },
    EffectInfo { id: 4, name: "Вспышка", original: "Flash away", speed: true, brightness: true, color: true, animation: "flash" },
    EffectInfo { id: 5, name: "Капли дождя", original: "Raindrops", speed: true, brightness: true, color: true, animation: "drops" },
    EffectInfo { id: 6, name: "Радужное колесо", original: "Rainbow wheel", speed: true, brightness: true, color: false, animation: "wheel" },
    EffectInfo { id: 7, name: "Сияющие волны", original: "Ripples shining", speed: true, brightness: true, color: true, animation: "ripples" },
    EffectInfo { id: 8, name: "Мерцание звёзд", original: "Stars twinkle", speed: true, brightness: true, color: true, animation: "stars" },
    EffectInfo { id: 9, name: "Растворение", original: "Shadow disappear", speed: true, brightness: true, color: true, animation: "shadow" },
    EffectInfo { id: 10, name: "Ретро-змейка", original: "Retro snake", speed: true, brightness: true, color: true, animation: "snake" },
    EffectInfo { id: 11, name: "Неоновый поток", original: "Neon stream", speed: true, brightness: true, color: true, animation: "stream" },
    EffectInfo { id: 12, name: "Реакция", original: "Reaction", speed: true, brightness: true, color: true, animation: "reaction" },
    EffectInfo { id: 13, name: "Синусоида", original: "Sine wave", speed: true, brightness: true, color: true, animation: "sine" },
    EffectInfo { id: 14, name: "Сканирование", original: "Retinue scanning", speed: true, brightness: true, color: true, animation: "scan" },
    EffectInfo { id: 15, name: "Ветряная мельница", original: "Rotating windmill", speed: true, brightness: true, color: false, animation: "windmill" },
    EffectInfo { id: 16, name: "Цветной водопад", original: "Colorful waterfall", speed: true, brightness: true, color: false, animation: "waterfall" },
    EffectInfo { id: 17, name: "Расцветание", original: "Blossoming", speed: true, brightness: true, color: false, animation: "blossom" },
    EffectInfo { id: 18, name: "Вращающийся шторм", original: "Rotating storm", speed: true, brightness: true, color: true, animation: "storm" },
    EffectInfo { id: 19, name: "Столкновение", original: "Collision", speed: true, brightness: true, color: true, animation: "collision" },
    EffectInfo { id: 20, name: "Совершенство", original: "Perfect", speed: true, brightness: true, color: true, animation: "perfect" },
];

const NOTE_VERIFIED: &str = "Проверено на устройстве: раскладка, эффекты, цвет, скорость и яркость.";
const NOTE_0049: &str = "Семейство Sinowealth 258a:0049. Запись только после успешного рукопожатия протокола.";
const NOTE_0049_DRIVER: &str = "Подключение по USB-кабелю. Модель определяется по идентификатору из официального драйвера; назначения клавиш сохраняются. На устройстве не проверялось.";
const NOTE_CATALOG: &str = "Другое семейство USB. Keylume только узнаёт устройство и не открывает его для записи.";
const NOTE_010C: &str = "Проводное подключение. Протокол взят из официального драйвера; запись только после проверки идентификатора модели. На устройстве не проверялось.";
const NOTE_KG98: &str = "Проводное подключение, пробная поддержка по официальному драйверу. Беспроводной приёмник не поддерживается. На устройстве не проверялось.";
const NOTE_BYK901: &str = "Подключение по USB-кабелю, белая подсветка без выбора цвета. Модель нужно выбрать вручную: клавиатура её не сообщает. На устройстве не проверялось.";
const NOTE_MAGNETIC: &str = "Магнитные переключатели, подключение по USB-кабелю. Поддерживается только подсветка; модель определяется по ответу клавиатуры. На устройстве не проверялось.";
const NOTE_KT68: &str = "Подключение по USB-кабелю. Подсветка, изменённая сочетаниями с Fn, в Keylume не видна. На устройстве не проверялось.";
const NOTE_EVISION: &str = "Подключение по USB-кабелю. Меняется подсветка активного профиля клавиатуры. На устройстве не проверялось.";
const NOTE_K600: &str = "Подключение по USB-кабелю. Модель определяется по номеру устройства из официального драйвера; приёмник 2,4 ГГц не поддерживается. На устройстве не проверялось.";
const NOTE_UNKNOWN: &str = "Есть в официальном магазине или на странице загрузок; протокол не подтверждён.";

/// Machenike keyboards from the official download catalog, the global store list,
/// and USB IDs confirmed in vendor `Cfg.ini` / public reports.
pub const DEVICES: &[CatalogDevice] = &[
    CatalogDevice { id: "k500-b94", brand: "Machenike", model: "K500-B94", support: SupportTier::Verified, protocol: "Sinowealth 258a:0049", keys: 95, note: NOTE_VERIFIED, vid: Some(VID_SINOWEALTH), pid: Some(PID_0049), layout_id: Some("k500-b94") },
    CatalogDevice { id: "sinowealth-258a0049", brand: "Sinowealth", model: "Gaming Keyboard 258a:0049", support: SupportTier::Experimental, protocol: "Sinowealth 258a:0049", keys: 0, note: NOTE_0049, vid: Some(VID_SINOWEALTH), pid: Some(PID_0049), layout_id: None },
    CatalogDevice { id: "k500-b61", brand: "Machenike", model: "K500-B61", support: SupportTier::Experimental, protocol: "Sinowealth 258a:0049", keys: 61, note: NOTE_0049_DRIVER, vid: Some(VID_SINOWEALTH), pid: Some(PID_0049), layout_id: Some("k500-b61") },
    CatalogDevice { id: "k500-b61w", brand: "Machenike", model: "K500-B61W", support: SupportTier::Experimental, protocol: "Sinowealth 258a:0049", keys: 63, note: NOTE_0049_DRIVER, vid: Some(VID_SINOWEALTH), pid: Some(PID_0049), layout_id: Some("k500-b61w") },
    CatalogDevice { id: "k500-b68", brand: "Machenike", model: "K500-B68", support: SupportTier::Experimental, protocol: "Sinowealth 258a:0049", keys: 69, note: NOTE_0049_DRIVER, vid: Some(VID_SINOWEALTH), pid: Some(PID_0049), layout_id: Some("k500-b68") },
    CatalogDevice { id: "k500-b84w", brand: "Machenike", model: "K500-B84W", support: SupportTier::Experimental, protocol: "Sinowealth 258a:0049", keys: 84, note: "VID/PID 258a:0049 подтверждены официальным Cfg.ini. На этой модели ещё не проверялось.", vid: Some(VID_SINOWEALTH), pid: Some(PID_0049), layout_id: Some("k500-b84w") },
    CatalogDevice { id: "k500a-b84w", brand: "Machenike", model: "K500A-B84W", support: SupportTier::Experimental, protocol: "Sinowealth 258a:0049", keys: 84, note: NOTE_0049_DRIVER, vid: Some(VID_SINOWEALTH), pid: Some(PID_0049), layout_id: Some("k500-b84w") },
    CatalogDevice { id: "k500a-b84", brand: "Machenike", model: "K500A-B84", support: SupportTier::Cataloged, protocol: "не реализован", keys: 84, note: NOTE_UNKNOWN, vid: None, pid: None, layout_id: None },
    CatalogDevice { id: "k500-b94w", brand: "Machenike", model: "K500-B94W", support: SupportTier::Experimental, protocol: "Sinowealth 258a:0049", keys: 94, note: NOTE_0049_DRIVER, vid: Some(VID_SINOWEALTH), pid: Some(PID_0049), layout_id: Some("k500-b94w") },
    CatalogDevice { id: "k500e-b108", brand: "Machenike", model: "K500E-B108", support: SupportTier::Experimental, protocol: "Sinowealth 258a:0049", keys: 108, note: NOTE_0049_DRIVER, vid: Some(VID_SINOWEALTH), pid: Some(PID_0049), layout_id: Some("k500e-b108") },
    CatalogDevice { id: "k600e-b87w", brand: "Machenike", model: "K600E-B87W", support: SupportTier::Experimental, protocol: "Sinowealth 258a:0049", keys: 88, note: NOTE_0049_DRIVER, vid: Some(VID_SINOWEALTH), pid: Some(PID_0049), layout_id: Some("k600e-b87w") },
    CatalogDevice { id: "kg87", brand: "Machenike", model: "KG87 Tri-Mode", support: SupportTier::Experimental, protocol: "Sinowealth 258a:0049", keys: 88, note: NOTE_0049_DRIVER, vid: Some(VID_SINOWEALTH), pid: Some(PID_0049), layout_id: Some("kg87") },
    CatalogDevice { id: "kg87-wired", brand: "Machenike", model: "KG87 Wired", support: SupportTier::Experimental, protocol: "Sinowealth 258a:0049", keys: 89, note: NOTE_0049_DRIVER, vid: Some(VID_SINOWEALTH), pid: Some(PID_0049), layout_id: Some("kg87-wired") },
    CatalogDevice { id: "air50-b84w", brand: "Machenike", model: "Air50-B84W", support: SupportTier::Experimental, protocol: "Sinowealth 258a:0049", keys: 84, note: NOTE_0049_DRIVER, vid: Some(VID_SINOWEALTH), pid: Some(PID_0049), layout_id: Some("air50-b84w") },
    CatalogDevice { id: "k600g", brand: "Machenike", model: "K600G", support: SupportTier::Cataloged, protocol: "Sinowealth 258a:0049", keys: 0, note: "Поддерживается модель K600G-B97W; для других вариантов K600G протокол не подтверждён.", vid: Some(VID_SINOWEALTH), pid: Some(PID_0049), layout_id: None },
    CatalogDevice { id: "gk80", brand: "Machenike", model: "GK80", support: SupportTier::Experimental, protocol: "Sinowealth 258a:0049", keys: 0, note: "Та же семья 258a:0049 по плану поддержки; запись только после рукопожатия.", vid: Some(VID_SINOWEALTH), pid: Some(PID_0049), layout_id: None },
    CatalogDevice { id: "k7-pro", brand: "Machenike", model: "K7 Pro", support: SupportTier::Experimental, protocol: "Sinowealth 258a:0049", keys: 0, note: "Та же семья 258a:0049 по плану поддержки; запись только после рукопожатия.", vid: Some(VID_SINOWEALTH), pid: Some(PID_0049), layout_id: None },
    CatalogDevice { id: "k500-pro", brand: "Machenike", model: "K500 Pro-B94", support: SupportTier::Experimental, protocol: "Sinowealth 258a:010C", keys: 95, note: NOTE_010C, vid: Some(VID_SINOWEALTH), pid: Some(PID_010C), layout_id: Some("k500-pro") },
    CatalogDevice { id: "kg98", brand: "Machenike", model: "KG98", support: SupportTier::Experimental, protocol: "Sinowealth 258a:010C", keys: 97, note: NOTE_KG98, vid: Some(VID_SINOWEALTH), pid: Some(PID_010C), layout_id: Some("kg98") },
    CatalogDevice { id: "k98-pro", brand: "Machenike", model: "K98 Pro", support: SupportTier::Cataloged, protocol: "Sinowealth 258a:010C", keys: 0, note: NOTE_CATALOG, vid: Some(VID_SINOWEALTH), pid: Some(PID_010C), layout_id: None },
    CatalogDevice { id: "k500f", brand: "Machenike", model: "K500F", support: SupportTier::Cataloged, protocol: "Sinowealth 258a:010C", keys: 0, note: "Часть плат K500F использует 258a:010C. Запись не выполняется.", vid: Some(VID_SINOWEALTH), pid: Some(PID_010C), layout_id: None },
    CatalogDevice { id: "k500f-b94", brand: "Machenike", model: "K500F-B94", support: SupportTier::Cataloged, protocol: "Sinowealth 258a:010C", keys: 0, note: NOTE_CATALOG, vid: Some(VID_SINOWEALTH), pid: Some(PID_010C), layout_id: None },
    CatalogDevice { id: "k500b-b87", brand: "Machenike", model: "K500B-B87", support: SupportTier::Experimental, protocol: "Sinowealth 258a:013B", keys: 87, note: NOTE_BYK901, vid: Some(VID_SINOWEALTH), pid: Some(PID_013B), layout_id: Some("k500b-b87") },
    CatalogDevice { id: "k500-b84", brand: "Machenike", model: "K500-B84", support: SupportTier::Experimental, protocol: "Sinowealth 258a:002A", keys: 84, note: NOTE_BYK901, vid: Some(VID_SINOWEALTH), pid: Some(PID_002A), layout_id: Some("k500-b84") },
    CatalogDevice { id: "k7", brand: "Machenike", model: "K7", support: SupportTier::Cataloged, protocol: "05AC:024F", keys: 0, note: NOTE_CATALOG, vid: Some(VID_APPLE), pid: Some(PID_K7), layout_id: None },
    CatalogDevice { id: "k600t", brand: "Machenike", model: "K600T B82W", support: SupportTier::Experimental, protocol: "Sinowealth 258a:010C", keys: 82, note: NOTE_KG98, vid: Some(0x258A), pid: Some(0x010C), layout_id: Some("k600t") },
    CatalogDevice { id: "raid68", brand: "Machenike", model: "Raid68", support: SupportTier::Cataloged, protocol: "2E3C:C365", keys: 68, note: "На странице загрузок указан только веб-конфигуратор; протокол не подтверждён. Только каталог.", vid: Some(VID_RAID68), pid: Some(PID_RAID68), layout_id: None },
    CatalogDevice { id: "k500-m61", brand: "Machenike", model: "K500-M61", support: SupportTier::Experimental, protocol: "WITMOD (магнитные переключатели)", keys: 61, note: NOTE_MAGNETIC, vid: None, pid: None, layout_id: Some("k500-m61") },
    CatalogDevice { id: "k500-m81", brand: "Machenike", model: "K500-M81", support: SupportTier::Experimental, protocol: "WITMOD (магнитные переключатели)", keys: 81, note: NOTE_MAGNETIC, vid: None, pid: None, layout_id: Some("k500-m81") },
    CatalogDevice { id: "k500", brand: "Machenike", model: "K500", support: SupportTier::Cataloged, protocol: "зависит от комплектации", keys: 0, note: NOTE_UNKNOWN, vid: None, pid: None, layout_id: None },
    CatalogDevice { id: "k500e", brand: "Machenike", model: "K500E", support: SupportTier::Cataloged, protocol: "зависит от комплектации", keys: 0, note: NOTE_UNKNOWN, vid: None, pid: None, layout_id: None },
    CatalogDevice { id: "k500w", brand: "Machenike", model: "K500W", support: SupportTier::Cataloged, protocol: "не реализован", keys: 0, note: NOTE_UNKNOWN, vid: None, pid: None, layout_id: None },
    CatalogDevice { id: "k500f-b81", brand: "Machenike", model: "K500F-B81", support: SupportTier::Cataloged, protocol: "не реализован", keys: 81, note: "Проводные версии RGB и с белой подсветкой используют разные протоколы; запись не подтверждена. Только каталог.", vid: None, pid: None, layout_id: None },
    CatalogDevice { id: "air50", brand: "Machenike", model: "Air50", support: SupportTier::Cataloged, protocol: "см. Air50-B84W", keys: 84, note: "В магазине как Air50 / Air50-B84. Живая поддержка только если плата отвечает как 258a:0049.", vid: None, pid: None, layout_id: Some("air50-b84w") },
    CatalogDevice { id: "k1", brand: "Machenike", model: "K1", support: SupportTier::Cataloged, protocol: "0C45:5004", keys: 104, note: "Отдельный протокол официального драйвера не реализован. Только каталог.", vid: Some(0x0C45), pid: Some(0x5004), layout_id: None },
    CatalogDevice { id: "k600", brand: "Machenike", model: "K600", support: SupportTier::Cataloged, protocol: "не реализован", keys: 0, note: NOTE_UNKNOWN, vid: None, pid: None, layout_id: None },
    CatalogDevice { id: "k600-b82w", brand: "Machenike", model: "K600-B82W", support: SupportTier::Experimental, protocol: "3151:4015", keys: 82, note: NOTE_K600, vid: Some(VID_K600), pid: Some(PID_K600), layout_id: Some("k600-b82w") },
    CatalogDevice { id: "k600e", brand: "Machenike", model: "K600E", support: SupportTier::Cataloged, protocol: "см. K600E-B87W", keys: 0, note: NOTE_UNKNOWN, vid: None, pid: None, layout_id: Some("k600e-b87w") },
    CatalogDevice { id: "k600g-b97w", brand: "Machenike", model: "K600G-B97W", support: SupportTier::Experimental, protocol: "Sinowealth 258a:0049", keys: 97, note: NOTE_0049_DRIVER, vid: Some(0x258A), pid: Some(0x0049), layout_id: Some("k600g-b97w") },
    CatalogDevice { id: "k600s", brand: "Machenike", model: "K600S", support: SupportTier::Cataloged, protocol: "не реализован", keys: 0, note: NOTE_UNKNOWN, vid: None, pid: None, layout_id: None },
    CatalogDevice { id: "k600-lite", brand: "Machenike", model: "K600 Lite", support: SupportTier::Cataloged, protocol: "не реализован", keys: 100, note: NOTE_UNKNOWN, vid: None, pid: None, layout_id: None },
    CatalogDevice { id: "k600-gen2", brand: "Machenike", model: "K600 Gen2", support: SupportTier::Cataloged, protocol: "не реализован", keys: 0, note: NOTE_UNKNOWN, vid: None, pid: None, layout_id: None },
    CatalogDevice { id: "kg75", brand: "Machenike", model: "KG75", support: SupportTier::Experimental, protocol: "Sinowealth 258a:010C", keys: 80, note: NOTE_KG98, vid: Some(0x258A), pid: Some(0x010C), layout_id: Some("kg75") },
    CatalogDevice { id: "kt68", brand: "Machenike", model: "KT68", support: SupportTier::Experimental, protocol: "05AC:024F", keys: 68, note: NOTE_KT68, vid: Some(0x05AC), pid: Some(0x024F), layout_id: Some("kt68") },
    CatalogDevice { id: "kt68-pro", brand: "Machenike", model: "KT68 Pro", support: SupportTier::Cataloged, protocol: "не реализован", keys: 68, note: NOTE_UNKNOWN, vid: None, pid: None, layout_id: None },
    CatalogDevice { id: "kt84", brand: "Machenike", model: "KT84-B84W", support: SupportTier::Cataloged, protocol: "0C45:8009", keys: 84, note: "Официальное приложение не умеет читать настройки подсветки, поэтому запись пока не включена. Только каталог.", vid: Some(0x0C45), pid: Some(0x8009), layout_id: None },
    CatalogDevice { id: "kz75", brand: "Machenike", model: "KZ75", support: SupportTier::Experimental, protocol: "Sinowealth 258a:013B", keys: 82, note: NOTE_BYK901, vid: Some(0x258A), pid: Some(0x013B), layout_id: Some("kz75") },
    CatalogDevice { id: "kz104", brand: "Machenike", model: "KZ104", support: SupportTier::Experimental, protocol: "Sinowealth 258a:013B", keys: 104, note: NOTE_BYK901, vid: Some(0x258A), pid: Some(0x013B), layout_id: Some("kz104") },
    CatalogDevice { id: "lancer68-pro", brand: "Machenike", model: "Lancer68 Pro", support: SupportTier::Cataloged, protocol: "не реализован", keys: 68, note: "На странице загрузок указан только веб-конфигуратор; протокол не подтверждён. Только каталог.", vid: None, pid: None, layout_id: None },
    CatalogDevice { id: "ck600", brand: "Machenike", model: "CK600", support: SupportTier::Cataloged, protocol: "не реализован", keys: 0, note: NOTE_UNKNOWN, vid: None, pid: None, layout_id: None },
    CatalogDevice { id: "k520", brand: "Machenike", model: "K520", support: SupportTier::Cataloged, protocol: "не реализован", keys: 0, note: NOTE_UNKNOWN, vid: None, pid: None, layout_id: None },
    CatalogDevice { id: "kz75-rgb", brand: "Machenike", model: "KZ75 RGB", support: SupportTier::Experimental, protocol: "Sinowealth 258a:0049", keys: 82, note: NOTE_0049_DRIVER, vid: Some(0x258A), pid: Some(0x0049), layout_id: Some("kz75-rgb") },
    CatalogDevice { id: "k500-pro-b94w", brand: "Machenike", model: "K500 Pro-B94W Tri-Mode", support: SupportTier::Experimental, protocol: "Sinowealth 258a:010C", keys: 95, note: NOTE_KG98, vid: Some(0x258A), pid: Some(0x010C), layout_id: Some("k500-pro-b94w") },
    CatalogDevice { id: "k500-b94-abnt2", brand: "Machenike", model: "K500-B94 ABNT2", support: SupportTier::Cataloged, protocol: "Sinowealth 258a:0049", keys: 95, note: "Тот же идентификатор, что у K500-B94; подключённая клавиатура определяется как K500-B94.", vid: Some(0x258A), pid: Some(0x0049), layout_id: None },
    CatalogDevice { id: "k500f-b81-rgb", brand: "Machenike", model: "K500F-B81 Wired RGB", support: SupportTier::Cataloged, protocol: "Sinowealth 258a:010C", keys: 82, note: "Формат записи подсветки отличается от реализованного протокола 258a:010C. Только каталог.", vid: Some(0x258A), pid: Some(0x010C), layout_id: None },
    CatalogDevice { id: "k500f-b81-white", brand: "Machenike", model: "K500F-B81 Wired White", support: SupportTier::Experimental, protocol: "Sinowealth 258a:002A", keys: 82, note: NOTE_BYK901, vid: Some(0x258A), pid: Some(0x002A), layout_id: Some("k500f-b81-white") },
    CatalogDevice { id: "k500f-b81w", brand: "Machenike", model: "K500F-B81W Tri-Mode", support: SupportTier::Experimental, protocol: "320F:511B", keys: 81, note: NOTE_EVISION, vid: Some(VID_EVISION), pid: Some(PID_K500F_B81W), layout_id: Some("k500f-b81w") },
    CatalogDevice { id: "k500f-b94w", brand: "Machenike", model: "K500F-B94W", support: SupportTier::Cataloged, protocol: "Sinowealth 258a:010C", keys: 94, note: "Официальный драйвер не подтверждает чтение таблицы цветов. Только каталог.", vid: Some(0x258A), pid: Some(0x010C), layout_id: None },
    CatalogDevice { id: "kt68-smart-screen", brand: "Machenike", model: "KT68 Smart Screen", support: SupportTier::Cataloged, protocol: "0C45:8006", keys: 69, note: "Официальное приложение и прошивка указывают разные USB ID; модель нельзя надёжно определить. Только каталог.", vid: Some(0x0C45), pid: Some(0x8006), layout_id: None },
];

pub const VERIFIED_LAYOUT_ID: &str = "k500-b94";

/// Preview layouts previously offered to every writable 258a:0049 keyboard.
pub const LAYOUT_IDS_0049: &[&str] = &[
    "k500-b94",
    "k500-b94w",
    "k500-b61w",
    "k500-b68",
    "k500-b84",
    "k500-b84w",
    "air50-b84w",
    "k500b-b87",
    "k600e-b87w",
    "kg87",
    "kg87-wired",
    "k500e-b108",
];

/// Preview layouts extracted from official vendor `Cfg.ini` / `KB.ini` geometry.
pub const LAYOUT_IDS: &[&str] = &[
    "k500-b94",
    "k500-b94w",
    "k500-b61",
    "k500-b61w",
    "k500-b68",
    "k500-b84",
    "k500-b84w",
    "air50-b84w",
    "k500b-b87",
    "k600e-b87w",
    "kg87",
    "kg87-wired",
    "k500e-b108",
    "k500-pro",
    "kg98",
    "kz75-rgb",
    "k500-pro-b94w",
    "k600t",
    "kg75",
    "kz75",
    "kz104",
    "k500f-b81-white",
    "k500-m61",
    "k500-m81",
    "kt68",
    "k600g-b97w",
    "k500f-b81w",
    "k600-b82w",
];

/// USB IDs that Keylume may notice during scan.
pub const SCAN_IDS: &[(u16, u16)] = &[
    (VID_SINOWEALTH, PID_0049),
    (VID_SINOWEALTH, PID_010C),
    (VID_SINOWEALTH, PID_013B),
    (VID_SINOWEALTH, PID_002A),
    (VID_APPLE, PID_K7),
    (VID_RAID68, PID_RAID68),
];

/// True when a protocol driver is registered for these USB ids.
/// The driver must still identify the connected keyboard before writing.
pub fn is_writable_family(vid: u16, pid: u16) -> bool {
    crate::driver::protocol_for(vid, pid).is_some()
}

pub fn usb_support(vid: u16, pid: u16) -> SupportTier {
    if is_writable_family(vid, pid) {
        SupportTier::Experimental
    } else {
        SupportTier::Cataloged
    }
}

pub fn family_name(vid: u16, pid: u16) -> String {
    format!("{vid:04x}:{pid:04x}")
}

pub fn protocol_family(vid: u16, pid: u16) -> &'static str {
    if let Some(spec) = crate::driver::protocol_for(vid, pid) {
        return spec.family;
    }
    match (vid, pid) {
        (VID_RAID68, PID_RAID68) => "raid68-2e3c-c365",
        _ => "unknown",
    }
}

pub fn match_usb(vid: u16, pid: u16) -> Vec<&'static CatalogDevice> {
    DEVICES
        .iter()
        .filter(|device| device.vid == Some(vid) && device.pid == Some(pid))
        .collect()
}

pub fn device_by_id(id: &str) -> Option<&'static CatalogDevice> {
    DEVICES.iter().find(|device| device.id == id)
}

pub fn layout_choices_for(vid: u16, pid: u16) -> Vec<String> {
    if let Some(spec) = crate::driver::protocol_for(vid, pid) {
        return match spec.layouts {
            crate::driver::LayoutPolicy::Choice(ids) => ids.iter().map(|id| (*id).to_string()).collect(),
            crate::driver::LayoutPolicy::Identified => DEVICES
                .iter()
                .filter(|d| spec.serves(d))
                .filter_map(|d| d.layout_id.map(str::to_string))
                .collect(),
        };
    }
    match_usb(vid, pid)
        .into_iter()
        .filter_map(|device| device.layout_id.map(str::to_string))
        .collect()
}

pub fn default_layout_id(vid: u16, pid: u16) -> String {
    if let Some(spec) = crate::driver::protocol_for(vid, pid) {
        // USB product strings are generic, so the first choice is only a preview default.
        return match spec.layouts {
            crate::driver::LayoutPolicy::Choice(ids) => ids.first().unwrap_or(&"").to_string(),
            crate::driver::LayoutPolicy::Identified => String::new(),
        };
    }
    layout_choices_for(vid, pid).into_iter().next().unwrap_or_default()
}

/// Parses a bundled preview layout. Coordinates come only from vendor geometry.
pub fn layout(id: &str) -> Option<Layout> {
    let json = match id {
        "k500-b94" => include_str!("../assets/layout-k500-b94.json"),
        "k500-b94w" => include_str!("../assets/layout-k500-b94w.json"),
        "k500-b61" => include_str!("../assets/layout-k500-b61.json"),
        "k500-b61w" => include_str!("../assets/layout-k500-b61w.json"),
        "k500-b68" => include_str!("../assets/layout-k500-b68.json"),
        "k500-b84" => include_str!("../assets/layout-k500-b84.json"),
        "k500-b84w" => include_str!("../assets/layout-k500-b84w.json"),
        "air50-b84w" => include_str!("../assets/layout-air50-b84w.json"),
        "k500b-b87" => include_str!("../assets/layout-k500b-b87.json"),
        "k600e-b87w" => include_str!("../assets/layout-k600e-b87w.json"),
        "kg87" => include_str!("../assets/layout-kg87.json"),
        "kg87-wired" => include_str!("../assets/layout-kg87-wired.json"),
        "k500e-b108" => include_str!("../assets/layout-k500e-b108.json"),
        "k500-pro" => include_str!("../assets/layout-k500-pro.json"),
        "kg98" => include_str!("../assets/layout-kg98.json"),
        "kz75-rgb" => include_str!("../assets/layout-kz75-rgb.json"),
        "k500-pro-b94w" => include_str!("../assets/layout-k500-pro-b94w.json"),
        "k600t" => include_str!("../assets/layout-k600t.json"),
        "kg75" => include_str!("../assets/layout-kg75.json"),
        "kz75" => include_str!("../assets/layout-kz75.json"),
        "kz104" => include_str!("../assets/layout-kz104.json"),
        "k500f-b81-white" => include_str!("../assets/layout-k500f-b81-white.json"),
        "k500-m61" => include_str!("../assets/layout-k500-m61.json"),
        "k500-m81" => include_str!("../assets/layout-k500-m81.json"),
        "kt68" => include_str!("../assets/layout-kt68.json"),
        "k600g-b97w" => include_str!("../assets/layout-k600g-b97w.json"),
        "k500f-b81w" => include_str!("../assets/layout-k500f-b81w.json"),
        "k600-b82w" => include_str!("../assets/layout-k600-b82w.json"),
        _ => return None,
    };
    serde_json::from_str(json).ok()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSnapshot {
    pub devices: &'static [CatalogDevice],
    pub effects: &'static [EffectInfo],
    pub protocols: BTreeMap<String, crate::driver::ProtocolCapabilities>,
    pub layouts: BTreeMap<String, Layout>,
}

pub fn snapshot() -> CatalogSnapshot {
    let mut layouts = BTreeMap::new();
    for id in LAYOUT_IDS {
        if let Some(layout) = layout(id) {
            layouts.insert((*id).to_string(), layout);
        }
    }
    CatalogSnapshot {
        devices: DEVICES,
        effects: EFFECTS,
        protocols: crate::driver::PROTOCOLS
            .iter()
            .map(|spec| (spec.family.to_string(), spec.capabilities()))
            .collect(),
        layouts,
    }
}

pub fn effect(id: u8) -> Option<&'static EffectInfo> {
    EFFECTS.iter().find(|e| e.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verified_tier_is_only_k500_b94() {
        let verified: Vec<_> = DEVICES.iter().filter(|d| d.support == SupportTier::Verified).collect();
        assert_eq!(verified.len(), 1);
        assert_eq!(verified[0].id, "k500-b94");
    }

    #[test]
    fn matches_0049_family_as_experimental() {
        let matched = match_usb(VID_SINOWEALTH, PID_0049);
        assert!(matched.iter().any(|d| d.id == "k500-b94"));
        assert!(matched.iter().any(|d| d.id == "k500-b61"));
        assert!(matched.iter().any(|d| d.id == "kg87"));
        assert_eq!(usb_support(VID_SINOWEALTH, PID_0049), SupportTier::Experimental);
        assert!(is_writable_family(VID_SINOWEALTH, PID_0049));
    }

    #[test]
    fn catalog_only_families_are_never_writable() {
        assert!(!is_writable_family(0x3554, 0xFA09));
        for &(vid, pid) in &[
            (0x0C45, 0x8009),
            (0x0C45, 0x5004),
            (VID_RAID68, PID_RAID68),
        ] {
            assert!(!is_writable_family(vid, pid), "{vid:04x}:{pid:04x}");
            assert_eq!(usb_support(vid, pid), SupportTier::Cataloged);
            assert!(!match_usb(vid, pid).is_empty());
        }
        assert!(match_usb(VID_SINOWEALTH, PID_010C).iter().any(|d| d.id == "kg98"));
    }

    #[test]
    fn previously_mislabelled_models_are_not_experimental() {
        for id in ["k500", "k98-pro", "k500f", "k500f-b94", "k500f-b94w", "k600g", "raid68", "k500a-b84"] {
            let device = device_by_id(id).expect(id);
            assert_eq!(device.support, SupportTier::Cataloged, "{id}");
        }
    }

    #[test]
    fn remaining_unconfirmed_models_stay_catalog_only() {
        for id in [
            "k500-b94-abnt2",
            "k1",
            "k500f-b81-rgb",
            "k500f-b94w",
            "k600g",
            "kt68-smart-screen",
            "kt84",
            "lancer68-pro",
            "raid68",
        ] {
            assert_eq!(
                device_by_id(id).unwrap().support,
                SupportTier::Cataloged,
                "{id}"
            );
        }
        let k600t = device_by_id("k600t").unwrap();
        assert_eq!((k600t.vid, k600t.pid), (Some(0x258A), Some(0x010C)));
        let b82 = match_usb(0x3151, 0x4015);
        assert_eq!(b82.len(), 1);
        assert_eq!(b82[0].id, "k600-b82w");

        let mut ids = std::collections::BTreeSet::new();
        for d in DEVICES {
            assert!(ids.insert(d.id), "duplicate catalog id {}", d.id);
        }
    }

    #[test]
    fn layout_lookup_returns_real_form_factors() {
        for (id, keys) in [
            ("k500-b61", 61),
            ("k500-b68", 69),
            ("k500-b84w", 84),
            ("kg87", 88),
            ("kg87-wired", 89),
            ("k600e-b87w", 88),
            ("k500-b94", 95),
            ("k500e-b108", 108),
            ("k500-pro", 95),
            ("kg98", 97),
            ("kz75-rgb", 82),
            ("k500-pro-b94w", 95),
            ("k600t", 82),
            ("kg75", 80),
            ("kz75", 82),
            ("kz104", 104),
            ("k500f-b81-white", 82),
            ("k500-m61", 61),
            ("k500-m81", 81),
            ("kt68", 68),
            ("k600g-b97w", 97),
            ("k500f-b81w", 81),
            ("k600-b82w", 82),
        ] {
            let layout = layout(id).unwrap_or_else(|| panic!("missing layout {id}"));
            assert_eq!(layout.keys.len(), keys, "{id}");
            assert!(layout.width > 0 && layout.height > 0);
        }
        assert!(layout("invented-60").is_none());
        let snap = snapshot();
        assert_eq!(snap.layouts.len(), LAYOUT_IDS.len());
        assert!(snap.layouts.contains_key(VERIFIED_LAYOUT_ID));
    }

    #[test]
    fn writable_family_exposes_layout_choices() {
        let choices = layout_choices_for(VID_SINOWEALTH, PID_0049);
        assert!(choices.iter().any(|id| id == "k500-b94"));
        assert!(!choices.iter().any(|id| id == "k500-b61"));
        assert!(choices.iter().any(|id| id == "kg87-wired"));
        assert_eq!(default_layout_id(VID_SINOWEALTH, PID_0049), "k500-b94");
        assert_eq!(default_layout_id(VID_SINOWEALTH, PID_013B), "k500b-b87");
        assert!(default_layout_id(VID_RAID68, PID_RAID68).is_empty());
        assert_eq!(choices, LAYOUT_IDS_0049);
        assert_eq!(choices.len(), 12);
        assert!(!choices.iter().any(|id| id == "k500-pro" || id == "kg98"));
        assert_eq!(layout_choices_for(VID_SINOWEALTH, PID_010C), vec!["k500-pro", "kg98", "k600t", "kg75", "k500-pro-b94w"]);
        assert!(default_layout_id(VID_SINOWEALTH, PID_010C).is_empty());
    }
}

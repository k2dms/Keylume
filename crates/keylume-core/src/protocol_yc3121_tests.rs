use super::*;
use std::cell::RefCell;
use std::rc::Rc;

struct Fake {
    number: u32,
    settings: Vec<u8>,
    reply: Vec<u8>,
    sent: Vec<Vec<u8>>,
    stale_replies: u32,
    echoes: u32,
    ignore_writes: bool,
}

#[derive(Clone)]
struct FakeIo(Rc<RefCell<Fake>>);

const SETTINGS: [u8; SETTINGS_LEN] = [4, 1, 3, 0x27, 10, 20, 30];

impl FakeIo {
    fn new(number: u32, settings: [u8; SETTINGS_LEN]) -> Self {
        Self(Rc::new(RefCell::new(Fake {
            number,
            settings: settings.to_vec(),
            reply: vec![0; 64],
            sent: Vec::new(),
            stale_replies: 0,
            echoes: 0,
            ignore_writes: false,
        })))
    }

    fn open(&self) -> SessionYc3121<FakeIo> {
        SessionYc3121::connect("3151:4015/a".into(), self.clone()).unwrap()
    }

    fn writes(&self) -> usize {
        let fake = self.0.borrow();
        fake.sent.iter().filter(|r| r[1] == SET_LIGHTING).count()
    }
}

impl FeatureIo for FakeIo {
    fn send(&mut self, report: &[u8]) -> Result<(), CoreError> {
        assert_safe_write(report).expect("only allowed reports reach the device");
        let mut fake = self.0.borrow_mut();
        fake.sent.push(report.to_vec());
        let mut reply = vec![0u8; 64];
        reply[0] = report[1];
        match report[1] {
            GET_DEVICE => reply[1..5].copy_from_slice(&fake.number.to_le_bytes()),
            GET_LIGHTING => reply[1..=SETTINGS_LEN].copy_from_slice(&fake.settings),
            _ if !fake.ignore_writes => fake.settings = report[2..2 + SETTINGS_LEN].to_vec(),
            _ => {}
        }
        fake.reply = reply;
        Ok(())
    }

    fn receive(&mut self, buffer: &mut [u8]) -> Result<usize, CoreError> {
        let mut fake = self.0.borrow_mut();
        buffer[1..].copy_from_slice(&fake.reply);
        if fake.echoes > 0 {
            fake.echoes -= 1;
            buffer.copy_from_slice(fake.sent.last().unwrap());
        }
        if fake.stale_replies > 0 {
            fake.stale_replies -= 1;
            buffer[1] = 0;
        }
        Ok(buffer.len())
    }

    fn wait(&mut self, _: Duration) {}
}

fn lighting(mode: u8, brightness: u8, speed: u8, color: Rgb) -> Lighting {
    Lighting {
        mode,
        brightness,
        speed,
        color,
    }
}

const COLOR_A: Rgb = Rgb::new(0x12, 0x34, 0x56);

#[test]
fn frames_carry_the_vendor_checksums() {
    let read = request(GET_LIGHTING);
    assert_eq!(read.len(), 65);
    assert_eq!(read[..10], [0, 0x87, 0, 0, 0, 0, 0, 0, 0x78, 0]);
    let write = settings_frame(&[1, 4, 4, 7, 0xFF, 0, 0]);
    assert_eq!(write[..11], [0, 7, 1, 4, 4, 7, 0xFF, 0, 0, 0xE9, 0]);
}

#[test]
fn only_the_k600_device_numbers_are_accepted() {
    for number in DEVICE_NUMBERS {
        let io = FakeIo::new(number, SETTINGS);
        assert_eq!(io.open().identified_model(), Some(MODEL_ID));
        assert_eq!(io.writes(), 0);
    }
    for number in [0, 1716, 1718, 1721 | 0x8000_0000, u32::MAX] {
        let io = FakeIo::new(number, SETTINGS);
        assert!(matches!(
            SessionYc3121::connect("k".into(), io.clone()),
            Err(CoreError::Unsupported(_))
        ));
        assert_eq!(io.0.borrow().sent.len(), 1, "nothing else is requested");
    }
}

#[test]
fn reads_state_and_named_colors() {
    let io = FakeIo::new(1721, SETTINGS);
    let (_, state) = io.open().read().unwrap();
    assert_eq!(
        (state.mode, state.brightness, state.speed),
        (4, Some(3), Some(3))
    );
    assert_eq!(state.color, Some(Rgb::new(10, 20, 30)));
    for (kind, color) in [
        (0, Some(Rgb::new(255, 0, 0))),
        (6, Some(Rgb::new(255, 0, 255))),
        (8, None),
    ] {
        let mut settings = SETTINGS;
        settings[OPTION] = kind;
        assert_eq!(parse(&settings).color, color);
    }
}

#[test]
fn every_effect_round_trips() {
    for effect in EFFECTS {
        for brightness in 0..=4 {
            for speed in 1..=4 {
                for color in [COLOR_A, WHITE] {
                    let io = FakeIo::new(1685, SETTINGS);
                    let result = io
                        .open()
                        .apply(&lighting(effect.id, brightness, speed, color))
                        .unwrap();
                    assert!(result.verified, "{}", effect.original);
                    assert_eq!(result.state.mode, effect.id);
                    assert_eq!(result.state.brightness, Some(brightness));
                    if effect.speed {
                        assert_eq!(result.state.speed, Some(speed));
                    }
                    assert_eq!(result.state.color, effect.color.then_some(color));
                }
            }
        }
    }
}

#[test]
fn motion_variant_is_kept_only_for_the_same_effect() {
    let io = FakeIo::new(1721, SETTINGS);
    let mut session = io.open();
    session.apply(&lighting(4, 4, 4, COLOR_A)).unwrap();
    assert_eq!(io.0.borrow().settings, [4, 0, 4, 0x27, 0x12, 0x34, 0x56]);
    session.apply(&lighting(7, 4, 4, WHITE)).unwrap();
    assert_eq!(io.0.borrow().settings, [7, 0, 4, 0x07, 0xFA, 0xFF, 0xFA]);
}

#[test]
fn switches_off_and_restores() {
    let io = FakeIo::new(1721, SETTINGS);
    let mut session = io.open();
    let (original, _) = session.read().unwrap();
    let off = session.apply(&lighting(0, 4, 4, COLOR_A)).unwrap();
    assert!(off.verified);
    assert_eq!((off.state.mode, off.state.brightness), (0, None));
    assert!(session.restore(&original).unwrap().verified);
    assert_eq!(io.0.borrow().settings, SETTINGS);
    for bad in [&b"KLKT6801"[..], SNAPSHOT_MAGIC, &original[..10]] {
        assert!(session.restore(bad).is_err());
    }
}

#[test]
fn unknown_data_and_effects_are_never_overwritten() {
    for (index, value) in [(0, 25), (SPEED, 5), (BRIGHTNESS, 5), (OPTION, 9)] {
        let mut settings = SETTINGS;
        settings[index] = value;
        let io = FakeIo::new(1721, settings);
        assert!(SessionYc3121::connect("k".into(), io.clone()).is_err());
        assert_eq!(io.writes(), 0);
    }
    let io = FakeIo::new(1721, SETTINGS);
    for mode in [13, 20, 21, 22, 66, 255] {
        assert!(io.open().apply(&lighting(mode, 4, 4, COLOR_A)).is_err());
    }
    assert_eq!(io.writes(), 0);
}

#[test]
fn stale_replies_are_retried_and_ignored_writes_reported() {
    let io = FakeIo::new(1721, SETTINGS);
    let mut session = io.open();
    io.0.borrow_mut().stale_replies = ATTEMPTS - 1;
    assert!(session.read().is_ok());
    io.0.borrow_mut().stale_replies = ATTEMPTS;
    assert!(session.read().is_err());
    io.0.borrow_mut().stale_replies = 0;
    io.0.borrow_mut().echoes = 1;
    assert_eq!(session.read().unwrap().1.mode, SETTINGS[0]);
    io.0.borrow_mut().ignore_writes = true;
    let result = session.apply(&lighting(2, 4, 4, COLOR_A)).unwrap();
    assert!(!result.verified);
}

#[test]
fn allowlist_blocks_everything_else() {
    for command in 0..=0xFF {
        if command == SET_LIGHTING {
            // Its checksum happens to form a valid "backlight off" frame.
            continue;
        }
        let allowed = [GET_DEVICE, GET_LIGHTING].contains(&command);
        assert_eq!(assert_safe_write(&request(command)).is_ok(), allowed);
    }
    let good = settings_frame(&SETTINGS);
    assert!(assert_safe_write(&good).is_ok());
    assert!(assert_safe_write(&good[..64]).is_err());
    assert!(assert_safe_write(&[]).is_err());
    for (index, value) in [(0, 25), (SPEED, 5), (BRIGHTNESS, 5), (OPTION, 9)] {
        let mut settings = SETTINGS;
        settings[index] = value;
        assert!(assert_safe_write(&settings_frame(&settings)).is_err());
    }
    for index in [0, 9, 10, 64] {
        let mut bad = good.clone();
        bad[index] ^= 1;
        assert!(assert_safe_write(&bad).is_err(), "byte {index}");
    }
}

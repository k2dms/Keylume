use super::*;
use crate::model::Rgb;
use std::cell::RefCell;
use std::rc::Rc;

const KEY_013B: &str = "258a:013b/a";
const KEY_002A: &str = "258a:002a/a";

struct Fake {
    report: Vec<u8>,
    writes: Vec<Vec<u8>>,
    failures: u32,
    length: usize,
    ignore_writes: bool,
}

#[derive(Clone)]
struct FakeIo(Rc<RefCell<Fake>>);

impl FakeIo {
    fn new(effect: u8, speed: u8, brightness: u8) -> Self {
        let mut report: Vec<u8> = (0..REPORT_LEN as u8).map(|i| 0x80 | i).collect();
        report[0] = REPORT_ID;
        report[EFFECT] = effect;
        report[SPEED] = speed;
        report[BRIGHTNESS] = brightness;
        Self(Rc::new(RefCell::new(Fake {
            report,
            writes: Vec::new(),
            failures: 0,
            length: REPORT_LEN,
            ignore_writes: false,
        })))
    }

    fn report(&self) -> Vec<u8> {
        self.0.borrow().report.clone()
    }

    fn write_count(&self) -> usize {
        self.0.borrow().writes.len()
    }
}

impl FeatureIo for FakeIo {
    fn send(&mut self, report: &[u8]) -> Result<(), CoreError> {
        let mut fake = self.0.borrow_mut();
        fake.writes.push(report.to_vec());
        if !fake.ignore_writes {
            fake.report = report.to_vec();
        }
        Ok(())
    }

    fn receive(&mut self, buffer: &mut [u8]) -> Result<usize, CoreError> {
        let mut fake = self.0.borrow_mut();
        assert_eq!((buffer.len(), buffer[0]), (REPORT_LEN, REPORT_ID));
        if fake.failures > 0 {
            fake.failures -= 1;
            return Err(CoreError::Hid("busy".into()));
        }
        buffer.copy_from_slice(&fake.report);
        Ok(fake.length)
    }

    fn wait(&mut self, _: Duration) {}
}

fn lighting(mode: u8, brightness: u8, speed: u8) -> Lighting {
    Lighting {
        mode,
        brightness,
        speed,
        color: Rgb::RED,
    }
}

fn open_013b(io: &FakeIo) -> SessionByk901<FakeIo> {
    SessionByk901::connect(KEY_013B.into(), io.clone(), Variant::Pid013b).unwrap()
}

fn open_002a(io: &FakeIo) -> SessionByk901<FakeIo> {
    SessionByk901::connect(KEY_002A.into(), io.clone(), Variant::Pid002a).unwrap()
}

#[test]
fn reads_state_with_inverted_speed() {
    for (hardware, speed) in [(5, 1), (4, 2), (3, 2), (2, 3), (1, 4)] {
        let io = FakeIo::new(2, hardware, 5);
        let (_, state) = open_013b(&io).read().unwrap();
        assert_eq!(state.mode, 2);
        assert_eq!(state.speed, Some(speed), "hardware speed {hardware}");
        assert_eq!(state.brightness, Some(4));
        assert_eq!(state.color, None);
        assert_eq!(io.write_count(), 0);
    }
}

#[test]
fn changes_only_effect_speed_and_brightness() {
    let io = FakeIo::new(1, 3, 5);
    let before = io.report();
    let result = open_013b(&io)
        .apply_with_layout(&lighting(9, 2, 4), Some("kz75"))
        .unwrap();
    assert!(result.verified);
    assert_eq!(result.state.mode, 9);
    assert_eq!(result.state.brightness, Some(2));
    assert_eq!(result.state.speed, Some(4));
    let after = io.report();
    assert_eq!(after[EFFECT], 9);
    assert_eq!(after[SPEED], 1);
    assert_eq!(after[BRIGHTNESS], 3);
    for i in (0..REPORT_LEN).filter(|i| ![EFFECT, SPEED, BRIGHTNESS].contains(i)) {
        assert_eq!(after[i], before[i], "byte {i}");
    }
}

#[test]
fn every_offered_effect_round_trips_at_every_level() {
    let cases = [
        ("k500b-b87", EFFECTS_013B, Variant::Pid013b),
        ("k500-b84", EFFECTS_K500_B84, Variant::Pid002a),
        ("k500f-b81-white", EFFECTS_K500F_B81_WHITE, Variant::Pid002a),
    ];
    for (layout, effects, variant) in cases {
        for effect in effects {
            for brightness in 1..=4 {
                for speed in 1..=4 {
                    let io = FakeIo::new(effects[0].id, 3, 5);
                    let key = if variant == Variant::Pid013b {
                        KEY_013B
                    } else {
                        KEY_002A
                    };
                    let mut session =
                        SessionByk901::connect(key.into(), io.clone(), variant).unwrap();
                    let result = session
                        .apply_with_layout(&lighting(effect.id, brightness, speed), Some(layout))
                        .unwrap();
                    assert!(result.verified);
                    assert_eq!(result.state.mode, effect.id, "{layout} {}", effect.original);
                    if effect.brightness {
                        assert_eq!(result.state.brightness, Some(brightness));
                    }
                    if effect.speed {
                        assert_eq!(result.state.speed, Some(speed));
                    }
                }
            }
        }
    }
}

#[test]
fn switches_off_with_the_method_of_each_variant() {
    let io = FakeIo::new(3, 3, 4);
    let result = open_013b(&io).apply(&lighting(0, 4, 4)).unwrap();
    assert!(result.verified);
    assert_eq!(result.state.mode, 0);
    assert_eq!(io.report()[EFFECT], 0);
    assert_eq!(io.report()[BRIGHTNESS], 4);

    for (layout, steady) in [("k500-b84", 7), ("k500f-b81-white", 1)] {
        let io = FakeIo::new(2, 3, 4);
        let result = open_002a(&io)
            .apply_with_layout(&lighting(0, 4, 4), Some(layout))
            .unwrap();
        assert!(result.verified);
        assert_eq!(result.state.mode, 0);
        assert_eq!(io.report()[EFFECT], steady);
        assert_eq!(io.report()[BRIGHTNESS], 0);
    }
}

#[test]
fn model_choice_is_required_when_effect_numbers_differ() {
    let io = FakeIo::new(7, 3, 5);
    let mut session = open_002a(&io);
    assert!(session.apply(&lighting(2, 4, 4)).is_err());
    assert!(session.apply(&lighting(0, 4, 4)).is_err());
    for foreign in ["kz75", "k500b-b87", "k500-b94", "kg98", "missing"] {
        assert!(
            session
                .apply_with_layout(&lighting(2, 4, 4), Some(foreign))
                .is_err(),
            "{foreign}"
        );
    }
    // Effect 1 exists on K500F-B81, but on K500-B84 it is the game key mode.
    assert!(session
        .apply_with_layout(&lighting(1, 4, 4), Some("k500-b84"))
        .is_err());
    assert_eq!(io.write_count(), 0);
}

#[test]
fn refuses_unknown_effects_and_formats_before_writing() {
    let io = FakeIo::new(1, 3, 5);
    let mut session = open_013b(&io);
    for mode in [12, 13, 30, 255] {
        assert!(session.apply(&lighting(mode, 4, 4)).is_err());
    }
    for (index, value) in [(0, 0x0B), (EFFECT, 31), (SPEED, 6), (BRIGHTNESS, 6)] {
        let good = io.report();
        io.0.borrow_mut().report[index] = value;
        assert!(session.apply(&lighting(1, 4, 4)).is_err(), "byte {index}");
        io.0.borrow_mut().report = good;
    }
    io.0.borrow_mut().length = 8;
    assert!(session.read().is_err());
    assert!(session.apply(&lighting(1, 4, 4)).is_err());
    assert_eq!(io.write_count(), 0);
}

#[test]
fn retries_temporary_read_failures() {
    let io = FakeIo::new(1, 3, 5);
    io.0.borrow_mut().failures = ATTEMPTS - 1;
    assert!(SessionByk901::connect(KEY_013B.into(), io.clone(), Variant::Pid013b).is_ok());
    io.0.borrow_mut().failures = ATTEMPTS;
    assert!(matches!(
        SessionByk901::connect(KEY_013B.into(), io, Variant::Pid013b),
        Err(CoreError::StateRead(_))
    ));
}

#[test]
fn restores_the_original_report_of_the_same_variant_only() {
    let io = FakeIo::new(12, 2, 4);
    let mut session = open_013b(&io);
    let before = io.report();
    let (original, _) = session.read().unwrap();
    session.apply(&lighting(2, 1, 1)).unwrap();
    assert!(session.restore(&original).unwrap().verified);
    assert_eq!(io.report(), before);

    let other = FakeIo::new(1, 3, 5);
    let mut other_session = open_002a(&other);
    assert!(other_session.restore(&original).is_err());
    assert!(other_session.restore(&original[..20]).is_err());
    assert!(other_session.restore(b"KL010C01").is_err());
    assert_eq!(other.write_count(), 0);
}

#[test]
fn restore_keeps_settings_other_than_lighting() {
    let io = FakeIo::new(4, 2, 3);
    let mut session = open_013b(&io);
    let (original, _) = session.read().unwrap();
    io.0.borrow_mut().report[2] = 1;
    session.apply(&lighting(1, 1, 1)).unwrap();
    assert!(session.restore(&original).unwrap().verified);
    let report = io.report();
    assert_eq!(
        (report[EFFECT], report[SPEED], report[BRIGHTNESS]),
        (4, 2, 3)
    );
    assert_eq!(report[2], 1);
}

#[test]
fn empty_reports_are_not_a_keyboard() {
    let io = FakeIo::new(4, 2, 3);
    io.0.borrow_mut().report[1..].fill(0);
    assert!(SessionByk901::connect(KEY_013B.into(), io.clone(), Variant::Pid013b).is_err());
    assert_eq!(io.write_count(), 0);
}

#[test]
fn reports_readback_mismatch() {
    let io = FakeIo::new(1, 3, 5);
    io.0.borrow_mut().ignore_writes = true;
    assert!(!open_013b(&io).apply(&lighting(2, 4, 4)).unwrap().verified);
}

#[test]
fn allowlist_accepts_only_the_lighting_report() {
    let good = FakeIo::new(1, 3, 5).report();
    assert!(assert_safe_write(&good).is_ok());
    assert!(assert_safe_write(&good[..41]).is_err());
    for id in [0x05, 0x06, 0x09, 0x0B, 0x0C] {
        let mut bad = good.clone();
        bad[0] = id;
        assert!(assert_safe_write(&bad).is_err());
    }
}

#[test]
fn effect_ids_are_unique_and_named() {
    for effects in [EFFECTS_013B, EFFECTS_K500_B84, EFFECTS_K500F_B81_WHITE] {
        let ids: std::collections::BTreeSet<_> = effects.iter().map(|e| e.id).collect();
        assert_eq!(ids.len(), effects.len());
        assert_eq!(effects[0].animation, "fixed");
        assert!(effects
            .iter()
            .all(|e| !e.color && e.id > 0 && e.id <= MAX_EFFECT));
    }
}

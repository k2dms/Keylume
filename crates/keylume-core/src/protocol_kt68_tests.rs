use super::*;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Default)]
struct Fake {
    stored: Vec<u8>,
    pending: Vec<Vec<u8>>,
    writing: bool,
    transferred: Vec<u8>,
    sent: Vec<Vec<u8>>,
    settings_writes: usize,
    saves: usize,
    rejections: u32,
    corrupt_sum: bool,
    ignore_writes: bool,
}

#[derive(Clone)]
struct FakeIo(Rc<RefCell<Fake>>);

fn settings(effect: u8) -> Vec<u8> {
    let mut data = vec![0u8; PAYLOAD];
    data[..4].copy_from_slice(&[effect, 1, 2, 3]);
    data[BRIGHTNESS] = 15;
    data[SPEED] = 10;
    data[MARKER..MARKER + 2].copy_from_slice(&[0xAA, 0x55]);
    data
}

impl FakeIo {
    fn new(stored: Vec<u8>) -> Self {
        Self(Rc::new(RefCell::new(Fake {
            stored,
            ..Fake::default()
        })))
    }

    fn open(&self) -> SessionKt68<FakeIo> {
        SessionKt68::connect("05ac:024f/a".into(), self.clone()).unwrap()
    }
}

impl FeatureIo for FakeIo {
    fn send(&mut self, report: &[u8]) -> Result<(), CoreError> {
        assert_safe_write(report).expect("only allowed reports reach the device");
        let mut fake = self.0.borrow_mut();
        fake.sent.push(report.to_vec());
        let data = report[1..].to_vec();
        if fake.writing {
            fake.writing = false;
            fake.settings_writes += 1;
            fake.transferred = data.clone();
            if !fake.ignore_writes {
                fake.stored = data;
            }
            return Ok(());
        }
        let mut reply = vec![0u8; PAYLOAD];
        reply[..2].copy_from_slice(&data[..2]);
        reply[ACK] = ACK_OK;
        fake.pending.clear();
        if fake.rejections > 0 {
            fake.rejections -= 1;
            reply[ACK] = 0xFF;
            fake.pending.push(reply);
            return Ok(());
        }
        match data[1] {
            WRITE => fake.writing = true,
            READ => fake.transferred = fake.stored.clone(),
            SAVE => fake.saves += 1,
            END => {
                let sum: u32 = fake.transferred.iter().map(|&b| u32::from(b)).sum();
                let sum = sum + u32::from(fake.corrupt_sum);
                reply[CHECKSUM..CHECKSUM + 4].copy_from_slice(&sum.to_le_bytes());
            }
            _ => {}
        }
        fake.pending.push(reply);
        if data[1] == READ {
            let stored = fake.stored.clone();
            fake.pending.push(stored);
        }
        Ok(())
    }

    fn receive(&mut self, buffer: &mut [u8]) -> Result<usize, CoreError> {
        let mut fake = self.0.borrow_mut();
        if fake.pending.is_empty() {
            return Err(CoreError::Hid("nothing to read".into()));
        }
        let reply = fake.pending.remove(0);
        buffer[1..].copy_from_slice(&reply);
        Ok(buffer.len())
    }

    fn wait(&mut self, _: Duration) {}
}

fn lighting(mode: u8, brightness: u8, speed: u8) -> Lighting {
    Lighting {
        mode,
        brightness,
        speed,
        color: Rgb::new(0x12, 0x34, 0x56),
    }
}

#[test]
fn reads_without_writing_settings() {
    let io = FakeIo::new(settings(7));
    let mut session = io.open();
    let (_, state) = session.read().unwrap();
    assert_eq!(
        (state.mode, state.brightness, state.speed),
        (7, Some(4), Some(3))
    );
    assert_eq!(state.color, Some(Rgb::new(1, 2, 3)));
    assert_eq!(session.identified_model(), Some("kt68"));
    let fake = io.0.borrow();
    assert_eq!((fake.settings_writes, fake.saves), (0, 0));
}

#[test]
fn every_effect_round_trips() {
    for effect in EFFECTS {
        for brightness in 0..=4 {
            for speed in 1..=4 {
                let io = FakeIo::new(settings(0));
                let result = io
                    .open()
                    .apply(&lighting(effect.id, brightness, speed))
                    .unwrap();
                assert!(result.verified, "{}", effect.original);
                assert_eq!(result.state.mode, effect.id);
                assert_eq!(result.state.brightness, Some(brightness));
                if effect.speed {
                    assert_eq!(result.state.speed, Some(speed));
                }
                assert_eq!(result.state.color.is_some(), effect.color);
                let direction = io.0.borrow().stored[DIRECTION];
                let allowed = directions(effect.id);
                assert!(allowed.is_empty() || allowed.contains(&direction));
                assert_eq!(io.0.borrow().saves, 1);
            }
        }
    }
}

#[test]
fn uses_the_vendor_write_sequence() {
    let io = FakeIo::new(settings(1));
    let mut session = io.open();
    io.0.borrow_mut().sent.clear();
    session.apply(&lighting(2, 4, 4)).unwrap();
    let codes: Vec<u8> = io.0.borrow().sent.iter().map(|r| r[2]).collect();
    // The fifth-from-last entry group contains the settings block itself, whose
    // second payload byte is the red channel 0x12.
    assert_eq!(
        codes,
        [BEGIN, READ, END, BEGIN, WRITE, 0x12, END, SAVE, BEGIN, READ, END]
    );
}

#[test]
fn switches_off_and_restores() {
    let io = FakeIo::new(settings(5));
    let mut session = io.open();
    let (original, _) = session.read().unwrap();
    assert_eq!(session.apply(&lighting(0, 4, 4)).unwrap().state.mode, 0);
    assert!(session.restore(&original).unwrap().verified);
    assert_eq!(io.0.borrow().stored, settings(5));
    assert!(session.restore(b"KL010C01").is_err());
    assert!(session.restore(&original[..30]).is_err());
}

#[test]
fn a_keyboard_without_stored_settings_can_be_configured() {
    let io = FakeIo::new(vec![0xFF; PAYLOAD]);
    let mut session = io.open();
    let (original, state) = session.read().unwrap();
    assert_eq!((state.mode, state.brightness), (1, None));
    assert!(session.apply(&lighting(1, 4, 4)).unwrap().verified);
    assert!(matches!(
        session.restore(&original),
        Err(CoreError::Unsupported(_))
    ));
}

#[test]
fn unknown_data_and_effects_are_never_overwritten() {
    for (index, value) in [
        (0, 20),
        (MARKER, 0),
        (BRIGHTNESS, 16),
        (SPEED, 16),
        (MULTICOLOR, 2),
        (DIRECTION, 4),
    ] {
        let mut data = settings(1);
        data[index] = value;
        let io = FakeIo::new(data);
        assert!(
            SessionKt68::connect("k".into(), io.clone()).is_err(),
            "byte {index}"
        );
        assert_eq!(io.0.borrow().settings_writes, 0);
    }
    let io = FakeIo::new(settings(1));
    for mode in [20, 0x80, 255] {
        assert!(io.open().apply(&lighting(mode, 4, 4)).is_err());
    }
    assert_eq!(io.0.borrow().settings_writes, 0);
}

#[test]
fn rejected_commands_are_repeated_once() {
    let io = FakeIo::new(settings(1));
    let mut session = io.open();
    io.0.borrow_mut().rejections = 1;
    assert!(session.read().is_ok());
    io.0.borrow_mut().rejections = 2;
    assert!(session.apply(&lighting(2, 4, 4)).is_err());
    assert_eq!(io.0.borrow().settings_writes, 0);
}

#[test]
fn detects_bad_checksums_and_ignored_writes() {
    let io = FakeIo::new(settings(1));
    let mut session = io.open();
    io.0.borrow_mut().ignore_writes = true;
    assert!(!session.apply(&lighting(2, 4, 4)).unwrap().verified);
    io.0.borrow_mut().corrupt_sum = true;
    assert!(session.read().is_err());
}

#[test]
fn allowlist_blocks_other_commands() {
    for code in 0..=0xFF {
        let allowed = [BEGIN, WRITE, READ, END, SAVE].contains(&code);
        assert_eq!(
            assert_safe_write(&command(code)).is_ok(),
            allowed,
            "{code:02x}"
        );
    }
    let good = [&[0u8][..], &settings(1)].concat();
    assert!(assert_safe_write(&good).is_ok());
    assert!(assert_safe_write(&good[..64]).is_err());
    let mut other_report = good;
    other_report[0] = 1;
    assert!(assert_safe_write(&other_report).is_err());
}

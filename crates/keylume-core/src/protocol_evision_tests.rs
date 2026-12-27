use super::*;
use std::cell::RefCell;
use std::rc::Rc;

struct Fake {
    memory: Vec<u8>,
    replies: Vec<Vec<u8>>,
    sent: Vec<Vec<u8>>,
    noise: Vec<Vec<u8>>,
    reject: Option<u8>,
    ignore_writes: bool,
    silent: bool,
}

#[derive(Clone)]
struct FakeIo(Rc<RefCell<Fake>>);

const BLOCK: [u8; LIGHTING_LEN] = [2, 5, 1, 1, 0, 10, 20, 30];

impl FakeIo {
    fn new(profile: u8, block: [u8; LIGHTING_LEN]) -> Self {
        let mut memory: Vec<u8> = (0..192).map(|i| 0xA0 | (i as u8 & 0x0F)).collect();
        memory[0] = profile;
        let start = usize::from(lighting_offset(profile.min(MAX_PROFILE)));
        memory[start..start + LIGHTING_LEN].copy_from_slice(&block);
        Self(Rc::new(RefCell::new(Fake {
            memory,
            replies: Vec::new(),
            sent: Vec::new(),
            noise: Vec::new(),
            reject: None,
            ignore_writes: false,
            silent: false,
        })))
    }

    fn open(&self) -> SessionEvision<FakeIo> {
        SessionEvision::connect("320f:511b/a".into(), self.clone()).unwrap()
    }

    fn commands(&self) -> Vec<u8> {
        self.0.borrow().sent.iter().map(|p| p[COMMAND]).collect()
    }
}

impl ReportIo for FakeIo {
    fn write(&mut self, report: &[u8]) -> Result<(), CoreError> {
        assert_safe_write(report).expect("only allowed reports reach the device");
        let mut fake = self.0.borrow_mut();
        fake.sent.push(report.to_vec());
        if fake.silent {
            return Ok(());
        }
        let len = usize::from(report[LENGTH]);
        let offset = usize::from(u16::from_le_bytes([report[OFFSET], report[OFFSET + 1]]));
        let mut reply = report.to_vec();
        if fake.reject == Some(report[COMMAND]) {
            reply[STATUS] = 0xFF;
        } else if report[COMMAND] == READ {
            reply[DATA..DATA + len].copy_from_slice(&fake.memory[offset..offset + len]);
        } else if report[COMMAND] == WRITE && !fake.ignore_writes {
            fake.memory[offset..offset + len].copy_from_slice(&report[DATA..DATA + len]);
        }
        let noise = fake.noise.clone();
        fake.replies.extend(noise);
        fake.replies.push(reply);
        Ok(())
    }

    fn read(&mut self, _: Duration) -> Result<Option<Vec<u8>>, CoreError> {
        let mut fake = self.0.borrow_mut();
        Ok((!fake.replies.is_empty()).then(|| fake.replies.remove(0)))
    }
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
fn frames_match_the_vendor_format() {
    let read = packet(READ, 0x41, 8, &[]);
    assert_eq!(read.len(), 64);
    assert_eq!(read[..8], [4, 0x4E, 0, 5, 8, 0x41, 0, 0]);
    let write = packet(WRITE, 1, 8, &[1, 5, 1, 0, 0, 255, 255, 255]);
    assert_eq!(write[1..3], (6u16 + 8 + 1 + 7 + 765).to_le_bytes());
}

#[test]
fn reads_the_active_profile_without_writing() {
    let io = FakeIo::new(1, BLOCK);
    let mut session = io.open();
    let (_, state) = session.read().unwrap();
    assert_eq!(
        (state.mode, state.brightness, state.speed),
        (2, Some(4), Some(3))
    );
    assert_eq!(state.color, Some(Rgb::new(10, 20, 30)));
    assert_eq!(session.identified_model(), Some(MODEL_ID));
    assert!(io.commands().iter().all(|&c| c == READ));
}

#[test]
fn every_effect_round_trips() {
    for effect in EFFECTS {
        for brightness in 0..=4 {
            for speed in 1..=4 {
                let io = FakeIo::new(0, BLOCK);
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
            }
        }
    }
}

#[test]
fn writes_only_the_lighting_bytes_of_the_active_profile() {
    for profile in 0..=MAX_PROFILE {
        let io = FakeIo::new(profile, BLOCK);
        let mut session = io.open();
        let before = io.0.borrow().memory.clone();
        io.0.borrow_mut().sent.clear();
        session.apply(&lighting(1, 4, 4)).unwrap();
        assert_eq!(io.commands(), [READ, READ, BEGIN, WRITE, END, READ, READ]);
        let start = usize::from(lighting_offset(profile));
        let after = io.0.borrow().memory.clone();
        assert_eq!(after[..start], before[..start]);
        assert_eq!(
            after[start + LIGHTING_LEN..],
            before[start + LIGHTING_LEN..]
        );
        // The direction of the previous effect is preserved.
        assert_eq!(
            after[start..start + LIGHTING_LEN],
            [1, 5, 1, 1, 0, 0x12, 0x34, 0x56]
        );
    }
}

#[test]
fn switches_off_and_restores() {
    let io = FakeIo::new(2, BLOCK);
    let mut session = io.open();
    let (original, _) = session.read().unwrap();
    let off = session.apply(&lighting(0, 4, 4)).unwrap();
    assert!(off.verified);
    assert_eq!((off.state.mode, off.state.brightness), (0, None));
    assert_eq!(io.0.borrow().memory[129], HARDWARE_OFF);
    assert!(session.restore(&original).unwrap().verified);
    assert_eq!(io.0.borrow().memory[129..137], BLOCK);

    let mut other_profile = original.clone();
    other_profile[SNAPSHOT_MAGIC.len()] = 3;
    for bad in [
        &b"KLKT6801"[..],
        SNAPSHOT_MAGIC,
        &original[..12],
        &other_profile,
    ] {
        assert!(session.restore(bad).is_err());
    }
}

#[test]
fn unknown_data_and_effects_are_never_overwritten() {
    for (index, value) in [
        (0, 0),
        (0, 31),
        (BRIGHTNESS, 6),
        (SPEED, 6),
        (MULTICOLOR, 2),
    ] {
        let mut block = BLOCK;
        block[index] = value;
        let io = FakeIo::new(0, block);
        assert!(SessionEvision::connect("k".into(), io.clone()).is_err());
        assert!(!io.commands().contains(&WRITE));
    }
    assert!(SessionEvision::connect("k".into(), FakeIo::new(3, BLOCK)).is_err());
    let io = FakeIo::new(0, BLOCK);
    for mode in [17, 19, 20, 21, 22, 255] {
        assert!(io.open().apply(&lighting(mode, 4, 4)).is_err(), "{mode}");
    }
    assert!(!io.commands().contains(&WRITE));
}

#[test]
fn unrelated_reports_are_skipped_and_silence_is_an_error() {
    let io = FakeIo::new(0, BLOCK);
    // A status report and another program's read of a whole profile.
    let foreign = packet(READ, 0x40, 0x31, &[1, 1, 1, 1, 0, 0, 9, 9, 9]);
    io.0.borrow_mut().noise = vec![packet(0xAA, 0, 0, &[]), foreign];
    let mut session = io.open();
    assert!(session.apply(&lighting(3, 2, 2)).unwrap().verified);
    io.0.borrow_mut().silent = true;
    assert!(session.read().is_err());
}

#[test]
fn replies_left_from_earlier_requests_are_discarded() {
    let io = FakeIo::new(0, BLOCK);
    let mut session = io.open();
    let stale = packet(READ, lighting_offset(0), LIGHTING_LEN, &[1; LIGHTING_LEN]);
    let stale_profile = packet(READ, 0, 1, &[2]);
    io.0.borrow_mut().replies = vec![stale_profile, stale];
    assert_eq!(session.read().unwrap().1.mode, BLOCK[0]);
}

#[test]
fn replies_without_an_address_are_accepted() {
    let request = packet(READ, 0x41, LIGHTING_LEN, &[]);
    assert!(answers(&request, &packet(READ, 0, 0, &[])));
    assert!(!answers(&request, &packet(READ, 1, LIGHTING_LEN, &[])));
    assert!(!answers(&request, &request[..63]));
}

#[test]
fn restoring_requires_the_saved_profile_to_be_active() {
    let io = FakeIo::new(0, BLOCK);
    let mut session = io.open();
    let (original, _) = session.read().unwrap();
    io.0.borrow_mut().memory[0] = 1;
    assert!(matches!(
        session.restore(&original),
        Err(CoreError::Unsupported(_))
    ));
    assert!(!io.commands().contains(&WRITE));
}

#[test]
fn a_rejected_write_still_closes_the_transaction() {
    let io = FakeIo::new(0, BLOCK);
    let mut session = io.open();
    io.0.borrow_mut().reject = Some(WRITE);
    assert!(session.apply(&lighting(1, 4, 4)).is_err());
    assert_eq!(io.commands().last(), Some(&END));

    io.0.borrow_mut().reject = Some(BEGIN);
    io.0.borrow_mut().sent.clear();
    assert!(session.apply(&lighting(1, 4, 4)).is_err());
    assert!(!io.commands().contains(&WRITE));
    assert_eq!(io.commands().last(), Some(&END));

    io.0.borrow_mut().reject = None;
    io.0.borrow_mut().ignore_writes = true;
    assert!(!session.apply(&lighting(1, 4, 4)).unwrap().verified);
}

#[test]
fn allowlist_blocks_everything_else() {
    for command in 0..=0xFF {
        let allowed = [BEGIN, END].contains(&command);
        assert_eq!(
            assert_safe_write(&packet(command, 0, 0, &[])).is_ok(),
            allowed,
            "{command}"
        );
    }
    let good = packet(WRITE, 65, LIGHTING_LEN, &BLOCK);
    assert!(assert_safe_write(&good).is_ok());
    assert!(assert_safe_write(&good[..63]).is_err());
    assert!(assert_safe_write(&[]).is_err());
    for offset in [0, 2, 64, 193] {
        assert!(assert_safe_write(&packet(WRITE, offset, LIGHTING_LEN, &BLOCK)).is_err());
    }
    for (index, value) in [(0, 31), (BRIGHTNESS, 6), (SPEED, 6), (MULTICOLOR, 2)] {
        let mut block = BLOCK;
        block[index] = value;
        assert!(assert_safe_write(&packet(WRITE, 65, LIGHTING_LEN, &block)).is_err());
    }
    let mut bad_sum = good;
    bad_sum[CHECKSUM] ^= 1;
    assert!(assert_safe_write(&bad_sum).is_err());
}

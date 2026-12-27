use super::*;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

const M61: &str = "7153_AUSXYXNHJHERGB";
const M81: &str = "7272USZAXNHJHERGB";

struct Fake {
    name: String,
    block: Vec<u8>,
    features: Vec<u8>,
    inbox: VecDeque<Vec<u8>>,
    writes: Vec<Vec<u8>>,
    ignore_writes: bool,
    silent: bool,
}

#[derive(Clone)]
struct FakeIo(Rc<RefCell<Fake>>);

impl FakeIo {
    fn new(name: &str) -> Self {
        let mut features: Vec<u8> = (0..=16).collect();
        features.extend([0xA5, 0x5A, 5, 5]);
        Self(Rc::new(RefCell::new(Fake {
            name: name.into(),
            block: vec![2, 3, 2, 10, 20, 30, 40, 50, 60, 1, 1, 1, 0, 0],
            features,
            inbox: VecDeque::new(),
            writes: Vec::new(),
            ignore_writes: false,
            silent: false,
        })))
    }

    fn block(&self) -> Vec<u8> {
        self.0.borrow().block.clone()
    }

    fn lighting_writes(&self) -> usize {
        self.0
            .borrow()
            .writes
            .iter()
            .filter(|p| (p[1], p[2]) == (CMD_LIGHTING, WRITE))
            .count()
    }

    fn open(&self) -> SessionWitmod<FakeIo> {
        SessionWitmod::connect("0416:7372/a".into(), self.clone(), 1).unwrap()
    }
}

impl ReportIo for FakeIo {
    fn write(&mut self, request: &[u8]) -> Result<(), CoreError> {
        assert_safe_write(request).expect("only allowed packets reach the device");
        let mut fake = self.0.borrow_mut();
        fake.writes.push(request.to_vec());
        if fake.silent {
            return Ok(());
        }
        let data = match (request[1], request[2]) {
            (CMD_IDENTITY, _) => format!("Hid Name:ABC,1.0,2,3,{}", fake.name).into_bytes(),
            (CMD_EFFECT_LIST, _) => fake.features.clone(),
            (CMD_LIGHTING, WRITE) => {
                if !fake.ignore_writes {
                    fake.block = request[DATA..DATA + LIGHTING_LEN].to_vec();
                }
                // The write is acknowledged with the same opcode and no data.
                Vec::new()
            }
            _ => fake.block.clone(),
        };
        let mut reply = vec![0u8; PACKET_LEN];
        reply[..2].copy_from_slice(&request[..2]);
        reply[DATA..DATA + data.len()].copy_from_slice(&data);
        fake.inbox.push_back(vec![1, 0x15, 0, 0]);
        fake.inbox.push_back(reply);
        Ok(())
    }

    fn read(&mut self, _: Duration) -> Result<Option<Vec<u8>>, CoreError> {
        Ok(self.0.borrow_mut().inbox.pop_front())
    }
}

fn lighting(mode: u8) -> Lighting {
    Lighting {
        mode,
        brightness: 4,
        speed: 4,
        color: Rgb::new(0x12, 0x34, 0x56),
    }
}

#[test]
fn identifies_only_machenike_names() {
    for (name, model) in [(M61, "k500-m61"), (M81, "k500-m81")] {
        assert_eq!(FakeIo::new(name).open().identified_model(), Some(model));
    }
    for name in ["L61HERGB", "7153_AUSHERGB", "x7272USZAXNHJHERGB", ""] {
        let io = FakeIo::new(name);
        let result = SessionWitmod::connect("k".into(), io.clone(), 1);
        assert!(matches!(result, Err(CoreError::Unsupported(_))), "{name}");
        assert_eq!(io.0.borrow().writes.len(), 1, "only the name is requested");
    }
}

#[test]
fn a_silent_device_is_an_error() {
    let io = FakeIo::new(M61);
    io.0.borrow_mut().silent = true;
    assert!(matches!(
        SessionWitmod::connect("k".into(), io, 1),
        Err(CoreError::StateRead(_))
    ));
}

#[test]
fn reads_state_and_hides_the_colour_of_multicolour_effects() {
    let io = FakeIo::new(M61);
    let mut session = io.open();
    let state = session.read().unwrap().1;
    assert_eq!(
        (state.mode, state.brightness, state.speed),
        (3, Some(3), Some(2))
    );
    assert_eq!(state.color, None);
    io.0.borrow_mut().block[COLOR_MODE] = SINGLE_COLOR;
    assert_eq!(session.read().unwrap().1.color, Some(Rgb::new(10, 20, 30)));
    assert_eq!(io.lighting_writes(), 0);
}

#[test]
fn applies_lighting_and_keeps_unrelated_bytes() {
    let io = FakeIo::new(M81);
    let result = io.open().apply(&lighting(2)).unwrap();
    assert!(result.verified);
    assert_eq!(result.state.mode, 2);
    assert_eq!(result.state.color, Some(Rgb::new(0x12, 0x34, 0x56)));
    assert_eq!(
        io.block(),
        [1, 4, 4, 0x12, 0x34, 0x56, 40, 50, 60, 1, 0, 1, 0, 0]
    );
    let write =
        io.0.borrow()
            .writes
            .iter()
            .find(|p| p[1..3] == [7, 0])
            .cloned()
            .unwrap();
    assert_eq!(write[..7], [1, 7, 0, 0, 0, 14, 1]);
}

#[test]
fn every_effect_round_trips() {
    for effect in EFFECTS {
        for brightness in 0..=4 {
            for speed in 1..=4 {
                let io = FakeIo::new(M61);
                let wanted = Lighting {
                    brightness,
                    speed,
                    ..lighting(effect.id)
                };
                let result = io.open().apply(&wanted).unwrap();
                assert!(result.verified);
                assert_eq!(result.state.mode, effect.id);
                assert_eq!(result.state.brightness, Some(brightness));
                if effect.speed {
                    assert_eq!(result.state.speed, Some(speed));
                }
                let allowed = directions(effect.id - 1);
                assert!(allowed.is_empty() || allowed.contains(&io.block()[DIRECTION]));
            }
        }
    }
}

#[test]
fn levels_reported_by_the_keyboard_are_respected() {
    for levels in 2..=MAX_LEVELS {
        assert_eq!(to_hardware(0, 4, levels), 0);
        assert_eq!(to_hardware(4, 4, levels), levels - 1);
        assert!((0..4).all(|s| to_hardware(s, 4, levels) <= to_hardware(s + 1, 4, levels)));
        if levels >= 5 {
            assert!((0..=4).all(|s| from_hardware(to_hardware(s, 4, levels), 4, levels) == s));
        }
    }
}

#[test]
fn switches_off_with_a_black_static_light() {
    let io = FakeIo::new(M61);
    let mut session = io.open();
    let result = session.apply(&lighting(0)).unwrap();
    assert!(result.verified);
    assert_eq!(result.state.mode, 0);
    assert_eq!(io.block()[..6], [0, 3, 2, 0, 0, 0]);
    assert_eq!(session.apply(&lighting(1)).unwrap().state.mode, 1);
}

#[test]
fn offers_only_effects_reported_by_the_keyboard() {
    let io = FakeIo::new(M61);
    io.0.borrow_mut().features = vec![0, 1, 10, 13, 0xA5, 0x5A, 5, 5];
    let mut session = io.open();
    assert_eq!(session.supported_effects(), Some(vec![1, 2]));
    for mode in [3, 11, 14, 18, 101, 255] {
        assert!(session.apply(&lighting(mode)).is_err(), "{mode}");
    }
    assert_eq!(io.lighting_writes(), 0);
}

#[test]
fn malformed_replies_stop_before_writing() {
    let bad_lists: [&[u8]; 5] = [
        &[0, 1, 2],
        &[0xA5, 0x5A, 5, 5],
        &[0, 1, 0xA5, 0x5A, 0, 5],
        &[0, 1, 0xA5, 0x5A, 5, 200],
        &[1, 2, 0xA5, 0x5A, 5, 5],
    ];
    for features in bad_lists {
        let io = FakeIo::new(M61);
        io.0.borrow_mut().features = features.to_vec();
        assert!(
            SessionWitmod::connect("k".into(), io, 1).is_err(),
            "{features:?}"
        );
    }
    for (index, value) in [
        (EFFECT, 17),
        (BRIGHTNESS, 20),
        (SPEED, 20),
        (DIRECTION, 8),
        (COLOR_MODE, 2),
    ] {
        let io = FakeIo::new(M61);
        io.0.borrow_mut().block[index] = value;
        assert!(io.open().apply(&lighting(1)).is_err(), "byte {index}");
        assert_eq!(io.lighting_writes(), 0);
    }
}

#[test]
fn restores_only_its_own_snapshot() {
    let io = FakeIo::new(M61);
    let before = io.block();
    let mut session = io.open();
    let (original, _) = session.read().unwrap();
    session.apply(&lighting(6)).unwrap();
    assert!(session.restore(&original).unwrap().verified);
    assert_eq!(io.block(), before);

    let other = FakeIo::new(M81);
    let mut other_session = other.open();
    assert!(other_session.restore(&original).is_err());
    assert!(other_session.restore(b"KLWITMD1").is_err());
    assert_eq!(other.lighting_writes(), 0);
}

#[test]
fn a_replaced_keyboard_is_not_written() {
    let io = FakeIo::new(M61);
    let mut session = io.open();
    io.0.borrow_mut().name = M81.into();
    assert!(session.apply(&lighting(1)).is_err());
    assert_eq!(io.lighting_writes(), 0);
}

#[test]
fn reports_readback_mismatch() {
    let io = FakeIo::new(M61);
    io.0.borrow_mut().ignore_writes = true;
    assert!(!io.open().apply(&lighting(1)).unwrap().verified);
}

#[test]
fn allowlist_blocks_other_commands() {
    for command in 0..=0xFF {
        for action in 0..=3 {
            let allowed = matches!((command, action), (0x07, 1) | (0x0A, 0) | (0x0D, 0));
            let request = packet(1, command, action, &[]);
            assert_eq!(
                assert_safe_write(&request).is_ok(),
                allowed,
                "{command:02x} {action}"
            );
        }
    }
    let block = FakeIo::new(M61).block();
    assert!(assert_safe_write(&packet(1, CMD_LIGHTING, WRITE, &block)).is_ok());
    assert!(assert_safe_write(&packet(2, CMD_LIGHTING, WRITE, &block)).is_err());
    let mut trailing = packet(1, CMD_LIGHTING, WRITE, &block);
    trailing[40] = 1;
    assert!(assert_safe_write(&trailing).is_err());
}

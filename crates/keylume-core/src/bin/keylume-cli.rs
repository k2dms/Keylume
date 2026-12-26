//! Small command-line front end to the core. Used for hardware checks and scripting:
//!
//! ```text
//! keylume-cli list
//! keylume-cli catalog
//! keylume-cli state [--key KEY]
//! keylume-cli apply --mode N [--brightness 0..4] [--speed 1..4] [--color RRGGBB] [--key KEY]
//! ```

use keylume_core::catalog;
use keylume_core::model::{Lighting, Rgb};
use keylume_core::driver::KeyboardSession;
use keylume_core::transport;
use keylume_core::CoreError;

struct Args {
    command: String,
    key: Option<String>,
    mode: Option<u8>,
    brightness: u8,
    speed: u8,
    color: Option<String>,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args {
        command: String::new(),
        key: None,
        mode: None,
        brightness: 3,
        speed: 3,
        color: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = |name: &str| it.next().ok_or_else(|| format!("для {name} нужно значение"));
        match arg.as_str() {
            "--key" => args.key = Some(value("--key")?),
            "--mode" => args.mode = Some(value("--mode")?.parse().map_err(|_| "--mode: нужно число 0..=20".to_string())?),
            "--brightness" => {
                args.brightness = value("--brightness")?
                    .parse()
                    .map_err(|_| "--brightness: нужно число 0..=4".to_string())?
            }
            "--speed" => {
                args.speed = value("--speed")?.parse().map_err(|_| "--speed: нужно число 1..=4".to_string())?
            }
            "--color" => args.color = Some(value("--color")?),
            other if other.starts_with('-') => return Err(format!("неизвестный параметр {other}")),
            other => {
                if !args.command.is_empty() {
                    return Err(format!("лишний аргумент {other}"));
                }
                args.command = other.to_string();
            }
        }
    }
    if !matches!(args.command.as_str(), "list" | "catalog" | "state" | "apply") {
        return Err("использование: keylume-cli list | catalog | state | apply --mode N".into());
    }
    Ok(args)
}

fn open(explicit: Option<&str>) -> Result<Box<dyn KeyboardSession>, CoreError> {
    match explicit {
        Some(key) => transport::open(key),
        None => transport::open(&transport::first_writable_key()?),
    }
}

fn to_json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string_pretty(value).expect("serializable")
}

fn run(args: Args) -> Result<String, CoreError> {
    match args.command.as_str() {
        "list" => {
            let devices = transport::scan()?;
            Ok(to_json(&devices))
        }
        "catalog" => Ok(to_json(&catalog::snapshot())),
        "state" => {
            let mut keyboard = open(args.key.as_deref())?;
            let (_, snapshot) = keyboard.read()?;
            Ok(to_json(&snapshot))
        }
        "apply" => {
            let mode = args.mode.ok_or_else(|| CoreError::Protocol("нужен --mode".into()))?;
            let color = match args.color.as_deref() {
                Some(text) => Rgb::from_hex(text).ok_or_else(|| CoreError::Protocol(format!("цвет {text}: нужен RRGGBB")))?,
                None => Rgb::RED,
            };
            let lighting = Lighting {
                mode,
                brightness: args.brightness,
                speed: args.speed,
                color,
            };
            let mut keyboard = open(args.key.as_deref())?;
            let result = keyboard.apply(&lighting)?;
            Ok(to_json(&result))
        }
        other => Err(CoreError::Protocol(format!("неизвестная команда {other}"))),
    }
}

fn main() {
    let result = parse_args().map_err(CoreError::Protocol).and_then(run);
    match result {
        Ok(text) => println!("{text}"),
        Err(error) => {
            eprintln!("ошибка: {error}");
            std::process::exit(1);
        }
    }
}

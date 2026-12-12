//! Discord: "Playing Grand Theft Auto VI" while the game runs from Sunline, through the Discord
//! program on this PC (its local pipe, `\\.\pipe\discord-ipc-N`; nothing goes on the internet from
//! here). With Discord closed nothing happens. The presence goes when the game ends: the pipe is
//! closed, which Discord takes as the end of the activity.
//!
//! The name shown after "Playing" is the Discord application's name (APP_ID), registered in the
//! Discord developer portal; its picture is the art asset named "cover" uploaded there.

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// The Discord application ("Grand Theft Auto VI"). Empty: the presence is off.
pub const APP_ID: &str = "1581449621752778766";

/// One frame of Discord's pipe: its kind, the JSON's length, the JSON (little-endian numbers).
fn frame(op: u32, json: &str) -> Vec<u8> {
    let mut b = Vec::with_capacity(8 + json.len());
    b.extend(op.to_le_bytes());
    b.extend((json.len() as u32).to_le_bytes());
    b.extend(json.as_bytes());
    b
}

fn read_frame(pipe: &mut impl Read) -> std::io::Result<(u32, String)> {
    let mut head = [0u8; 8];
    pipe.read_exact(&mut head)?;
    let op = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
    let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
    let mut body = vec![0u8; len.min(1 << 20)];
    pipe.read_exact(&mut body)?;
    Ok((op, String::from_utf8_lossy(&body).into_owned()))
}

fn activity(engine: &str, started: u64) -> String {
    serde_json::json!({
        "cmd": "SET_ACTIVITY",
        "nonce": "1",
        "args": {
            "pid": std::process::id(),
            "activity": {
                "details": engine,
                "timestamps": { "start": started },
                "assets": { "large_image": "cover", "large_text": "Grand Theft Auto VI" }
            }
        }
    })
    .to_string()
}

/// Shows the presence until `on` turns false (the game ended). Returns the switch; does nothing
/// when there is no application ID.
pub fn start(engine: &str) -> Arc<AtomicBool> {
    let on = Arc::new(AtomicBool::new(true));
    if APP_ID.is_empty() {
        return on;
    }
    let (flag, engine) = (on.clone(), engine.to_owned());
    std::thread::spawn(move || {
        let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        // Discord's pipe is one of discord-ipc-0 to 9 (the first free one when it started).
        let Some(mut pipe) = (0..10).find_map(|n| {
            std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{n}")).ok()
        }) else {
            return;
        };
        let hello = format!(r#"{{"v":1,"client_id":"{APP_ID}"}}"#);
        if pipe.write_all(&frame(0, &hello)).is_err() || read_frame(&mut pipe).is_err() {
            return;
        }
        if pipe.write_all(&frame(1, &activity(&engine, started))).is_err() || read_frame(&mut pipe).is_err() {
            return;
        }
        while flag.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        // Dropping the pipe closes it: Discord clears the activity.
    });
    on
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_kind_length_and_json() {
        let f = frame(1, "{}");
        assert_eq!(f, [1, 0, 0, 0, 2, 0, 0, 0, b'{', b'}']);
        let (op, body) = read_frame(&mut &f[..]).unwrap();
        assert_eq!((op, body.as_str()), (1, "{}"));
    }

    #[test]
    fn the_activity_names_the_engine_and_the_cover() {
        let a: serde_json::Value = serde_json::from_str(&activity("Sunline Vodka Engine", 42)).unwrap();
        assert_eq!(a["cmd"], "SET_ACTIVITY");
        assert_eq!(a["args"]["activity"]["details"], "Sunline Vodka Engine");
        assert_eq!(a["args"]["activity"]["timestamps"]["start"], 42);
        assert_eq!(a["args"]["activity"]["assets"]["large_image"], "cover");
    }
}

//! Online through Steam's network (its relays): no port to open on anyone's router.
//!
//! Steam is reached as Spacewar (app 480, Valve's open test app), so every player needs Steam open and
//! signed in. The game and VI:MP do not change: this bridge carries their traffic.
//! - Host: each Sunline that joins gets its own UDP socket to the server on this PC (127.0.0.1:7788), and
//!   each of its TCP connections (the lobby, info.json) its own TCP connection there.
//! - Join: the game and the lobby are given 127.0.0.1:<port> here; what arrives there goes to the host.
//!
//! Only Sunline is let in: a joiner says HELLO first (channel 2); the host carries nothing for one that has not.
//!
//! The bridge runs in a second, hidden Sunline.exe (`--steam`, see [`child`]), never in the Sunline that
//! starts the game: Steam puts its overlay into the process that reaches it, and from there into every
//! program that process starts, where Steam Input then takes the controller away from the game.
//! It writes what it knows as lines (`code`, `local`, `peers`, `error`) and ends when its input closes.
//!
//! Channels: 0 the game's UDP datagrams; 1 TCP (`id` u32 LE, kind u8 0 open / 1 data / 2 close, data);
//! 2 HELLO.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use steamworks::networking_types::{NetworkingIdentity, SendFlags};
use steamworks::{Client, SteamId};

const HELLO: &[u8] = b"SUNLINE-ONLINE-1";
const UDP: u32 = 0;
const TCP: u32 = 1;
const HI: u32 = 2;
/// A peer that sends nothing for this long is dropped (its sockets closed).
const IDLE: Duration = Duration::from_secs(60);

/// What the Online page shows of the bridge.
#[derive(Clone, Default)]
pub struct View {
    /// This player's Steam code (their SteamID64): what a host sends to friends.
    pub code: String,
    /// Join: the local address the game and the lobby use.
    pub local: String,
    /// Host: Sunlines joined through Steam now.
    pub peers: usize,
    pub error: String,
}

pub struct Bridge {
    pub view: Arc<Mutex<View>>,
    /// The bridge's input: it ends when this closes (dropped here, or Sunline gone).
    _alive: Option<ChildStdin>,
}

/// A SteamID64 typed by a player (17 digits starting 7656119).
pub fn parse_code(text: &str) -> Option<u64> {
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    (t.len() == 17 && t.starts_with("7656119")).then(|| t.parse().ok()).flatten()
}

/// What the bridge needs of a network: Steam here, memory in the tests.
pub(crate) trait Net {
    /// Runs the network's callbacks.
    fn pump(&self);
    fn send(&self, to: u64, ch: u32, data: &[u8], reliable: bool);
    /// The messages waiting on `ch`, with who sent each.
    fn recv(&self, ch: u32) -> Vec<(u64, Vec<u8>)>;
}

struct Steam {
    c: Client,
    msgs: steamworks::networking_messages::NetworkingMessages,
}

impl Steam {
    /// Accepts sessions from `only` (a joiner: its host), or from anyone (a host).
    fn new(c: Client, only: Option<u64>) -> Steam {
        let msgs = c.networking_messages();
        msgs.session_request_callback(move |r| {
            if only.is_none() || r.remote().steam_id().map(|i| i.raw()) == only {
                r.accept();
            } else {
                r.reject();
            }
        });
        Steam { c, msgs }
    }
}

impl Net for Steam {
    fn pump(&self) {
        self.c.run_callbacks();
    }
    fn send(&self, to: u64, ch: u32, data: &[u8], reliable: bool) {
        let flags = if reliable { SendFlags::RELIABLE_NO_NAGLE } else { SendFlags::UNRELIABLE_NO_NAGLE };
        let to = NetworkingIdentity::new_steam_id(SteamId::from_raw(to));
        let _ = self.msgs.send_message_to_user(to, flags | SendFlags::AUTO_RESTART_BROKEN_SESSION, data, ch);
    }
    fn recv(&self, ch: u32) -> Vec<(u64, Vec<u8>)> {
        self.msgs
            .receive_messages_on_channel(ch, 256)
            .into_iter()
            .filter_map(|m| Some((m.identity_peer().steam_id()?.raw(), m.data().to_vec())))
            .collect()
    }
}

fn frame(id: u32, kind: u8, data: &[u8]) -> Vec<u8> {
    let mut f = Vec::with_capacity(5 + data.len());
    f.extend_from_slice(&id.to_le_bytes());
    f.push(kind);
    f.extend_from_slice(data);
    f
}

fn unframe(m: &[u8]) -> Option<(u32, u8, &[u8])> {
    (m.len() >= 5).then(|| (u32::from_le_bytes([m[0], m[1], m[2], m[3]]), m[4], &m[5..]))
}

/// Reads what a non-blocking TCP stream has, and whether it closed.
fn drain(s: &mut TcpStream, buf: &mut [u8]) -> (Vec<u8>, bool) {
    let mut got = Vec::new();
    loop {
        match s.read(buf) {
            Ok(0) => return (got, true),
            Ok(n) => got.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == ErrorKind::WouldBlock => return (got, false),
            Err(_) => return (got, true),
        }
    }
}

/// Starts the hidden Sunline that reaches Steam, and keeps `view` as it says.
fn spawn(args: [String; 2], ctx: &eframe::egui::Context) -> Bridge {
    let view = Arc::new(Mutex::new(View::default()));
    let mut cmd = match std::env::current_exe() {
        Ok(me) => Command::new(me),
        Err(e) => {
            view.lock().unwrap().error = e.to_string();
            return Bridge { view, _alive: None };
        }
    };
    cmd.arg("--steam").args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            view.lock().unwrap().error = e.to_string();
            return Bridge { view, _alive: None };
        }
    };
    let (alive, out) = (child.stdin.take(), child.stdout.take());
    let (v, ctx) = (view.clone(), ctx.clone());
    std::thread::spawn(move || {
        for line in out.into_iter().flat_map(|o| BufReader::new(o).lines().map_while(Result::ok)) {
            hear(&mut v.lock().unwrap(), &line);
            ctx.request_repaint();
        }
        let _ = child.wait();
        // It ended by itself (Bridge gone: nobody reads this any more).
        let mut v = v.lock().unwrap();
        if v.error.is_empty() {
            v.error = "the Steam connection stopped".into();
        }
        drop(v);
        ctx.request_repaint();
    });
    Bridge { view, _alive: alive }
}

/// One line of the bridge into the view.
fn hear(v: &mut View, line: &str) {
    let (what, rest) = line.split_once(' ').unwrap_or((line, ""));
    match what {
        "code" => v.code = rest.into(),
        "local" => v.local = rest.into(),
        "peers" => v.peers = rest.parse().unwrap_or(0),
        "error" => v.error = rest.into(),
        _ => {}
    }
}

/// The view as lines, for [`hear`]. False when nobody listens any more.
fn tell(v: &View, out: &mut dyn Write) -> bool {
    let mut lines = format!("peers {}\n", v.peers);
    for (what, text) in [("code", &v.code), ("local", &v.local), ("error", &v.error)] {
        if !text.is_empty() {
            lines += &format!("{what} {}\n", text.replace(['\r', '\n'], " "));
        }
    }
    out.write_all(lines.as_bytes()).and_then(|_| out.flush()).is_ok()
}

/// The hidden Sunline's whole work: `--steam host <port>` or `--steam join <code>`. False when Sunline
/// was not started for that.
pub fn child() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [flag, role, number] = &args[..] else { return false };
    if flag != "--steam" {
        return false;
    }
    let stop = Arc::new(AtomicBool::new(false));
    let stop2 = stop.clone();
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
        stop2.store(true, Ordering::Relaxed);
        // Whatever still waits on the network or on Steam does not keep it open.
        std::thread::sleep(Duration::from_secs(2));
        std::process::exit(0);
    });
    let view = Mutex::new(View::default());
    let say = || {
        tell(&view.lock().unwrap(), &mut std::io::stdout());
    };
    let result = Client::init_app(480).map_err(|e| format!("Steam: {e}")).and_then(|c| {
        c.networking_utils().init_relay_network_access();
        view.lock().unwrap().code = c.user().steam_id().raw().to_string();
        say();
        match (role.as_str(), number.parse::<u64>()) {
            ("host", Ok(port)) => host_loop(&Steam::new(c, None), port as u16, &view, &stop, &say),
            ("join", Ok(code)) => join_loop(&Steam::new(c, Some(code)), code, &view, &stop, &say),
            _ => return Err("not a host or a join".into()),
        }
        Ok(())
    });
    if let Err(e) = result {
        view.lock().unwrap().error = e;
    }
    say();
    true
}

struct Peer {
    udp: UdpSocket,
    tcp: HashMap<u32, TcpStream>,
    seen: Instant,
}

/// Host: carries what Sunlines send through Steam to the server on this PC, and back.
pub fn host(port: u16, ctx: &eframe::egui::Context) -> Bridge {
    spawn(["host".into(), port.to_string()], ctx)
}

/// Join: the game and the lobby talk to 127.0.0.1:<port> here; it all goes to the host's Sunline.
pub fn join(code: u64, ctx: &eframe::egui::Context) -> Bridge {
    spawn(["join".into(), code.to_string()], ctx)
}

/// Writes all of `data` to a non-blocking stream.
fn write_all(s: &mut TcpStream, data: &[u8]) {
    let _ = s.set_nonblocking(false);
    let _ = s.write_all(data);
    let _ = s.set_nonblocking(true);
}

/// Sends what the local TCP streams have, and says which closed; drops those.
fn pump_tcp(net: &dyn Net, to: u64, tcp: &mut HashMap<u32, TcpStream>, buf: &mut [u8]) {
    tcp.retain(|&n, s| {
        let (got, closed) = drain(s, buf);
        if !got.is_empty() {
            net.send(to, TCP, &frame(n, 1, &got), true);
        }
        if closed {
            net.send(to, TCP, &frame(n, 2, &[]), true);
        }
        !closed
    });
}

pub(crate) fn host_loop(net: &dyn Net, port: u16, view: &Mutex<View>, stop: &AtomicBool, repaint: &dyn Fn()) {
    let server: SocketAddr = ([127, 0, 0, 1], port).into();
    let mut peers: HashMap<u64, Peer> = HashMap::new();
    let mut buf = vec![0u8; 65536];
    let mut last_count = usize::MAX;
    while !stop.load(Ordering::Relaxed) {
        net.pump();
        for (id, data) in net.recv(HI) {
            if data == HELLO && !peers.contains_key(&id) {
                if let Ok(udp) = UdpSocket::bind(("127.0.0.1", 0)) {
                    let _ = udp.connect(server);
                    let _ = udp.set_nonblocking(true);
                    peers.insert(id, Peer { udp, tcp: HashMap::new(), seen: Instant::now() });
                }
            }
            if let Some(p) = peers.get_mut(&id) {
                p.seen = Instant::now();
            }
        }
        for (id, data) in net.recv(UDP) {
            if let Some(p) = peers.get_mut(&id) {
                p.seen = Instant::now();
                let _ = p.udp.send(&data);
            }
        }
        for (id, data) in net.recv(TCP) {
            let Some(p) = peers.get_mut(&id) else { continue };
            let Some((n, kind, data)) = unframe(&data) else { continue };
            p.seen = Instant::now();
            match kind {
                0 => match TcpStream::connect_timeout(&server, Duration::from_secs(2)) {
                    Ok(s) => {
                        let _ = s.set_nonblocking(true);
                        let _ = s.set_nodelay(true);
                        p.tcp.insert(n, s);
                    }
                    Err(_) => net.send(id, TCP, &frame(n, 2, &[]), true),
                },
                1 => {
                    if let Some(s) = p.tcp.get_mut(&n) {
                        write_all(s, data);
                    }
                }
                _ => {
                    p.tcp.remove(&n);
                }
            }
        }
        // Back from the server.
        let now = Instant::now();
        peers.retain(|&id, p| {
            while let Ok(n) = p.udp.recv(&mut buf) {
                net.send(id, UDP, &buf[..n], false);
            }
            pump_tcp(net, id, &mut p.tcp, &mut buf);
            now.duration_since(p.seen) < IDLE
        });
        if peers.len() != last_count {
            last_count = peers.len();
            view.lock().unwrap().peers = last_count;
            repaint();
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

pub(crate) fn join_loop(net: &dyn Net, host: u64, view: &Mutex<View>, stop: &AtomicBool, repaint: &dyn Fn()) {
    // One port for both: the game's UDP and the lobby's TCP.
    let Some((udp, listen)) = (0..20).find_map(|_| {
        let u = UdpSocket::bind(("127.0.0.1", 0)).ok()?;
        let t = TcpListener::bind(("127.0.0.1", u.local_addr().ok()?.port())).ok()?;
        Some((u, t))
    }) else {
        view.lock().unwrap().error = "no local port".into();
        return;
    };
    let _ = udp.set_nonblocking(true);
    let _ = listen.set_nonblocking(true);
    view.lock().unwrap().local = format!("127.0.0.1:{}", udp.local_addr().map(|a| a.port()).unwrap_or(0));
    repaint();
    let mut game: Option<SocketAddr> = None;
    let mut tcp: HashMap<u32, TcpStream> = HashMap::new();
    let mut next = 1u32;
    let mut buf = vec![0u8; 65536];
    let mut hello: Option<Instant> = None;
    while !stop.load(Ordering::Relaxed) {
        net.pump();
        if hello.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
            net.send(host, HI, HELLO, true);
            hello = Some(Instant::now());
        }
        while let Ok((n, from)) = udp.recv_from(&mut buf) {
            game = Some(from);
            net.send(host, UDP, &buf[..n], false);
        }
        for (id, data) in net.recv(UDP) {
            if let (true, Some(g)) = (id == host, game) {
                let _ = udp.send_to(&data, g);
            }
        }
        while let Ok((s, _)) = listen.accept() {
            let _ = s.set_nonblocking(true);
            let _ = s.set_nodelay(true);
            net.send(host, TCP, &frame(next, 0, &[]), true);
            tcp.insert(next, s);
            next += 1;
        }
        for (id, data) in net.recv(TCP) {
            let Some((n, kind, data)) = unframe(&data) else { continue };
            if id != host {
                continue;
            }
            if kind == 1 {
                if let Some(s) = tcp.get_mut(&n) {
                    write_all(s, data);
                }
            } else if kind == 2 {
                if let Some(s) = tcp.remove(&n) {
                    let _ = s.shutdown(std::net::Shutdown::Both);
                }
            }
        }
        pump_tcp(net, host, &mut tcp, &mut buf);
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_bridge_tells_is_heard() {
        let said = View { code: "76561198000000001".into(), local: "127.0.0.1:5000".into(), peers: 2, error: "Steam:\nno".into() };
        let mut lines = Vec::new();
        assert!(tell(&said, &mut lines));
        let mut heard = View::default();
        String::from_utf8(lines).unwrap().lines().for_each(|l| hear(&mut heard, l));
        assert_eq!((heard.code, heard.local, heard.peers, heard.error), (said.code, said.local, 2, "Steam: no".into()));
    }

    #[test]
    fn codes_and_frames() {
        assert_eq!(parse_code(" 76561198000000001 "), Some(76561198000000001));
        assert_eq!(parse_code("1.2.3.4:7788"), None);
        assert_eq!(parse_code("7656119800000000"), None);
        let f = frame(7, 1, b"hi");
        assert_eq!(unframe(&f), Some((7, 1, &b"hi"[..])));
        assert_eq!(unframe(&[1, 2]), None);
    }
}

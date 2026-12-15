//! Online: GTA VI with friends through VI:MP (github.com/VI-MP/VI-MP, GPL-3.0-or-later, with
//! ViceHook, MIT), built from their source and kept in Sunline's `online` folder. One player
//! hosts: Sunline starts VI:MP's server hidden, asks the router to open its port (UPnP) and shows
//! the address to send. The others join by that address. At Play the client goes into Vodka
//! 2.0's mods folder for that start only, and the game plays on a copy of the saves, so what the
//! online game saves never reaches the story's.

use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use igd_next::{PortMappingProtocol, SearchOptions};

use crate::arabic::hidden;

/// VI:MP's port: UDP for the game and voice, TCP for the server's files.
pub const PORT: u16 = 7788;
/// The client, in `online\client`. Vodka leaves the `.asi` beside ViceHook to ViceHook, which
/// loads it.
const CLIENT: [&str; 3] = ["ViceHook.dll", "vimp.asi", "vimp.ini"];
/// The server's resources: VI:MP's example server, in `online\server\resources`.
const RESOURCES: [&str; 9] = ["sessionmanager", "spawnmanager", "basic-gamemode", "hardcap", "chat", "playerlist", "playernames", "playerblips", "pvp"];
const PLACED: &str = "sunline-mods.txt";

/// Sunline's `online` folder, beside Sunline.exe.
pub fn home() -> PathBuf {
    std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("online"))).unwrap_or_else(|| PathBuf::from("online"))
}

/// The server and the client are in Sunline's folder.
pub fn ready() -> bool {
    home().join("sunline-server.exe").is_file() && CLIENT.iter().all(|f| home().join("client").join(f).is_file())
}

/// What the name field keeps: Latin letters, digits, space, - and _ (VI:MP reads the name as
/// plain text, and the game's name tags have no Arabic letters), 20 at most.
pub fn name_chars(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_alphanumeric() || " -_".contains(*c)).take(20).collect()
}

/// What the password field keeps: Latin letters, digits and signs, no spaces or quotes.
pub fn password_chars(text: &str) -> String {
    text.chars().filter(|c| c.is_ascii_graphic() && *c != '"').take(32).collect()
}

/// The address to join, with the port when it has none: `1.2.3.4` is `1.2.3.4:7788`.
pub fn address(text: &str) -> String {
    let t = text.trim();
    if t.is_empty() || t.rsplit_once(':').is_some_and(|(_, p)| p.parse::<u16>().is_ok()) {
        t.to_owned()
    } else {
        format!("{t}:{PORT}")
    }
}

/// What the router said when it was asked to open the port.
#[derive(Clone, Default, PartialEq)]
pub enum Router {
    #[default]
    Idle,
    Asking,
    /// Open: friends join at this address.
    Open(IpAddr),
    /// Open, but the router's own address is not on the internet (the provider shares one
    /// address between homes, or a second router is in front): friends outside cannot reach it.
    Shared(IpAddr),
    /// No answer, or the router refused: why.
    Closed(String),
}

/// The server this Sunline started, and the router's answer.
#[derive(Default)]
pub struct Host {
    child: Option<Child>,
    gateway: Option<igd_next::Gateway>,
    pub router: Router,
    /// This PC on the home network (friends on the same Wi-Fi join there).
    pub lan: Option<IpAddr>,
    /// Why the server stopped by itself, when it did.
    pub ended: String,
}

impl Host {
    /// Whether the server runs. One that stopped by itself leaves its last log line in `ended`.
    pub fn running(&mut self) -> bool {
        match self.child.as_mut().map(|c| c.try_wait()) {
            Some(Ok(None)) => true,
            Some(_) => {
                self.child = None;
                let log = std::fs::read_to_string(home().join("server").join("server.log")).unwrap_or_default();
                self.ended = log.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").to_owned();
                if let Some(g) = self.gateway.take() {
                    close_port(&g);
                }
                self.router = Router::Idle;
                false
            }
            None => false,
        }
    }
}

/// The server's settings: every network (the router decides who reaches it), 8 players, not on
/// VI:MP's public list (sv_master stays off).
fn config(name: &str, password: &str) -> String {
    let name = name_chars(name).trim().to_owned();
    let title = if name.is_empty() { "Sunline".to_owned() } else { format!("{name} (Sunline)") };
    let mut c = format!(
        "endpoint_add_udp \"0.0.0.0:{PORT}\"\r\nendpoint_add_tcp \"0.0.0.0:{PORT}\"\r\nset sv_hostname \"{title}\"\r\nset sv_maxclients 8\r\nset vimp_pvp \"opt-in\"\r\nset vimp_spawn \"-2283.9,-5936.5,2.9,0\"\r\n"
    );
    let password = password_chars(password);
    if !password.is_empty() {
        c += &format!("set sv_password \"{password}\"\r\n");
    }
    for r in RESOURCES {
        c += &format!("ensure {r}\r\n");
    }
    c
}

/// A server an earlier Sunline started and left running (it closed without stopping it).
fn stop_stray() {
    let pid_file = home().join("server").join("server.pid");
    let Ok(pid) = std::fs::read_to_string(&pid_file) else { return };
    let pid = pid.trim().to_owned();
    let listed = hidden(&mut Command::new("tasklist"))
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase())
        .unwrap_or_default();
    if listed.contains("sunline-server.exe") {
        let _ = hidden(&mut Command::new("taskkill")).args(["/PID", &pid, "/F"]).output();
    }
    let _ = std::fs::remove_file(pid_file);
}

/// Starts the server hidden, then asks the router to open the port (on a thread: it can take
/// a few seconds).
pub fn start(host: &Arc<Mutex<Host>>, name: &str, password: &str, ctx: &eframe::egui::Context) -> Result<(), String> {
    stop(host);
    stop_stray();
    let dir = home().join("server");
    std::fs::write(dir.join("server.cfg"), config(name, password)).map_err(|e| e.to_string())?;
    let log = std::fs::File::create(dir.join("server.log")).map_err(|e| e.to_string())?;
    let err = log.try_clone().map_err(|e| e.to_string())?;
    let child = hidden(&mut Command::new(home().join("sunline-server.exe")))
        .args(["--cfg", "server.cfg"])
        .current_dir(&dir)
        .stdout(log)
        .stderr(err)
        .spawn()
        .map_err(|e| e.to_string())?;
    let _ = std::fs::write(dir.join("server.pid"), child.id().to_string());
    {
        let mut h = host.lock().unwrap();
        h.child = Some(child);
        h.router = Router::Asking;
        h.ended.clear();
    }
    let (host, ctx) = (host.clone(), ctx.clone());
    std::thread::spawn(move || {
        let (router, gateway, lan) = open_port();
        let mut h = host.lock().unwrap();
        if h.child.is_none() {
            // Stopped while the router was asked.
            if let Some(g) = gateway {
                close_port(&g);
            }
            return;
        }
        h.router = router;
        h.gateway = gateway;
        h.lan = lan;
        ctx.request_repaint();
    });
    Ok(())
}

/// Stops the server and closes the port on the router.
pub fn stop(host: &Arc<Mutex<Host>>) {
    let mut h = host.lock().unwrap();
    if let Some(mut c) = h.child.take() {
        let _ = c.kill();
        let _ = c.wait();
        let _ = std::fs::remove_file(home().join("server").join("server.pid"));
    }
    if let Some(g) = h.gateway.take() {
        close_port(&g);
    }
    h.router = Router::Idle;
}

/// This PC's address on the way to `towards` (no packet is sent: the system only picks the route).
fn local_ip(towards: IpAddr) -> Option<IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect(SocketAddr::new(towards, 1900)).ok()?;
    s.local_addr().ok().map(|a| a.ip())
}

/// An address on the internet: not a home network's, not the providers' shared range
/// (100.64.0.0/10, CGNAT), not a special one.
fn on_internet(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let o = v.octets();
            !(v.is_private() || v.is_loopback() || v.is_link_local() || v.is_unspecified() || v.is_broadcast() || v.is_documentation() || (o[0] == 100 && (o[1] & 0xC0) == 64))
        }
        IpAddr::V6(v) => !(v.is_loopback() || v.is_unspecified()),
    }
}

/// Asks the router (UPnP) to send the port's UDP and TCP to this PC.
fn open_port() -> (Router, Option<igd_next::Gateway>, Option<IpAddr>) {
    let mut o = SearchOptions::default();
    o.timeout = Some(Duration::from_secs(5));
    let g = match igd_next::search_gateway(o) {
        Ok(g) => g,
        Err(e) => return (Router::Closed(e.to_string()), None, local_ip(IpAddr::from([192, 168, 1, 1]))),
    };
    let Some(lan) = local_ip(g.addr.ip()) else {
        return (Router::Closed("no address on the home network".into()), None, None);
    };
    let mut why = String::new();
    for p in [PortMappingProtocol::UDP, PortMappingProtocol::TCP] {
        let to = SocketAddr::new(lan, PORT);
        // A lease of 0 is "until removed"; some routers take only a limited one.
        if let Err(e) = g.add_port(p, PORT, to, 0, "Sunline online").or_else(|_| g.add_port(p, PORT, to, 86_400, "Sunline online")) {
            why = e.to_string();
        }
    }
    let router = match g.get_external_ip() {
        _ if !why.is_empty() => Router::Closed(why),
        Ok(ip) if on_internet(ip) => Router::Open(ip),
        Ok(ip) => Router::Shared(ip),
        Err(e) => Router::Closed(e.to_string()),
    };
    (router, Some(g), Some(lan))
}

fn close_port(g: &igd_next::Gateway) {
    for p in [PortMappingProtocol::UDP, PortMappingProtocol::TCP] {
        let _ = g.remove_port(p, PORT);
    }
}

/// The players on the server now, from its log's join and leave lines.
pub fn players() -> Vec<String> {
    players_in(&std::fs::read_to_string(home().join("server").join("server.log")).unwrap_or_default())
}

fn players_in(log: &str) -> Vec<String> {
    let mut on: Vec<(String, String)> = Vec::new();
    let id_of = |tail: &str| tail.split(')').next().unwrap_or("").to_owned();
    for line in log.lines() {
        if let Some((_, rest)) = line.split_once("] join: ") {
            if let Some((name, tail)) = rest.split_once(" (id ") {
                on.push((id_of(tail), name.to_owned()));
            }
        } else if let Some((_, rest)) = line.split_once("] leave: ") {
            if let Some((_, tail)) = rest.split_once(" (id ") {
                let id = id_of(tail);
                on.retain(|(i, _)| *i != id);
            }
        }
    }
    on.into_iter().map(|(_, n)| n).collect()
}

/// Vodka's data folder for online play (`%LOCALAPPDATA%\vodka\online-data`): a new copy of the
/// player's (saves and settings) at each start, so the online game's saves stay out of the
/// story's.
pub fn saves_copy(data: &Path) -> std::io::Result<PathBuf> {
    let copy = data.with_file_name("online-data");
    let title = copy.join("7952987A");
    if title.exists() {
        std::fs::remove_dir_all(&title)?;
    }
    let from = data.join("7952987A");
    if from.is_dir() {
        crate::run::copy_tree(&from, &title)?;
    }
    Ok(copy)
}

/// Before Play: the client into the engine's mods folder, listed with the other mods Sunline
/// put there, so the next Play without it takes it out.
pub fn place(target: &Path) -> bool {
    if std::fs::create_dir_all(target).is_err() {
        return false;
    }
    let placed: Vec<&str> = CLIENT.iter().copied().filter(|f| std::fs::copy(home().join("client").join(f), target.join(f)).is_ok()).collect();
    let list = target.join(PLACED);
    let before = std::fs::read_to_string(&list).unwrap_or_default();
    let _ = std::fs::write(&list, before.lines().chain(placed.iter().copied()).collect::<Vec<_>>().join("\r\n"));
    placed.len() == CLIENT.len()
}

/// VI:MP's variables for this start: the server, the name, free roam (no police, the server's
/// spawn point, the story's scripts ended), the password.
pub fn env(server: &str, name: &str, password: &str) -> Vec<(String, String)> {
    let cache = home().join("cache");
    let _ = std::fs::create_dir_all(&cache);
    let mut v = vec![
        ("VIMP_SERVER".to_owned(), address(server)),
        ("VIMP_FREEROAM".to_owned(), "1".to_owned()),
        ("VIMP_CACHE_DIR".to_owned(), cache.to_string_lossy().into_owned()),
    ];
    let name = name_chars(name).trim().to_owned();
    if !name.is_empty() {
        v.push(("VIMP_NAME".to_owned(), name));
    }
    let password = password_chars(password);
    if !password.is_empty() {
        v.push(("VIMP_PASSWORD".to_owned(), password));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_get_the_port() {
        assert_eq!(address(" 1.2.3.4 "), "1.2.3.4:7788");
        assert_eq!(address("1.2.3.4:30120"), "1.2.3.4:30120");
        assert_eq!(address("play.example.com"), "play.example.com:7788");
        assert_eq!(address(""), "");
    }

    #[test]
    fn names_and_passwords_keep_plain_letters() {
        assert_eq!(name_chars("Samy_1 سامي!"), "Samy_1 ");
        assert_eq!(password_chars("a b\"c$"), "abc$");
    }

    #[test]
    fn shared_and_home_addresses_are_not_on_the_internet() {
        assert!(!on_internet("100.70.1.2".parse().unwrap()));
        assert!(!on_internet("192.168.1.5".parse().unwrap()));
        assert!(!on_internet("10.0.0.1".parse().unwrap()));
        assert!(on_internet("100.128.0.1".parse().unwrap()));
        assert!(on_internet("212.1.2.3".parse().unwrap()));
    }

    #[test]
    fn players_follow_join_and_leave() {
        let log = "[22:16:58] join: Samy (id 1) from 127.0.0.1:43085\n[22:16:58] join: Ahmad (id 2) from 127.0.0.1:58855\n[22:17:05] 2 player(s) [Samy#1, Ahmad#2]\n[22:17:06] leave: Samy (id 1): left\n";
        assert_eq!(players_in(log), vec!["Ahmad".to_owned()]);
    }

    #[test]
    fn the_config_has_the_password_and_no_public_list() {
        let c = config("Samy", "pw1");
        assert!(c.contains("set sv_password \"pw1\""));
        assert!(c.contains("set sv_hostname \"Samy (Sunline)\""));
        assert!(!c.contains("sv_master"));
        assert!(c.contains("ensure spawnmanager"));
    }
}

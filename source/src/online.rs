//! Online: GTA VI with friends through VI:MP (github.com/VI-MP/VI-MP, GPL-3.0-or-later, with
//! ViceHook, MIT), built from their source and kept in Sunline's `online` folder. One player
//! hosts: Sunline starts VI:MP's server hidden, asks the router to open its port (UPnP) and shows
//! the address to send. The others join by that address. At Play the client goes into the engine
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
/// The VI:MP release the client and server are built from.
pub const VERSION: &str = "0.3.9";
/// The client, in `online\client`. The engine leaves the `.asi` beside ViceHook to ViceHook, which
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

/// The host's choices for its server.
#[derive(Clone, Copy, Default, Debug)]
pub struct Rules {
    /// Story missions (else free roam).
    pub story: bool,
    /// The police in free roam.
    pub police: bool,
    /// The game's own people and traffic, 0 (players only) to 100 (the game's usual number).
    pub people: u8,
    pub traffic: u8,
    /// Everyone sees the same people, cars and trains. Off: each player has their own.
    pub shared: bool,
    /// Players can always hurt each other. Off: only those who typed /pvp.
    pub pvp: bool,
    /// The whole map without its fog, for everyone. Off: as each player's save has it.
    pub map: bool,
}

/// The server's settings: every network (the router decides who reaches it), 8 players, not on
/// VI:MP's public list (sv_master stays off), and no pulling a player out of their seat (getting
/// into a seat someone sits in gives a free seat instead).
fn config(name: &str, password: &str, r: Rules) -> String {
    let (story, police) = (r.story, r.police);
    let name = name_chars(name).trim().to_owned();
    let title = if name.is_empty() { "Sunline".to_owned() } else { format!("{name} (Sunline)") };
    let pvp = if r.pvp { "on" } else { "opt-in" };
    let (people, traffic) = (r.people.min(100), r.traffic.min(100));
    let shared = r.shared && people + traffic > 0;
    let mut c = format!(
        "endpoint_add_udp \"0.0.0.0:{PORT}\"\r\nendpoint_add_tcp \"0.0.0.0:{PORT}\"\r\nset sv_hostname \"{title}\"\r\nset sv_maxclients 8\r\nset vimp_pvp \"{pvp}\"\r\nset vimp_npc_dense {people}\r\nset vimp_traffic_dense {traffic}\r\nset vimp_worldsync \"{}\"\r\nset vimp_jacking \"off\"\r\nset vimp_spawn \"-2283.9,-5936.5,2.9,0\"\r\n",
        if shared { "on" } else { "off" }
    );
    if r.map {
        c += "set vimp_map_reveal \"on\"\r\n";
    }
    // The host's choices, for the players' Sunline (the lobby gives them).
    c += &format!("sets sunline_host \"{name}\"\r\nsets sunline_story \"{}\"\r\nsets sunline_police \"{}\"\r\nsets sunline_world \"{}\"\r\nsets sunline_pvp \"{}\"\r\n", story as u8, police as u8, (people + traffic > 0) as u8, r.pvp as u8);
    c += &format!("sets sunline_people \"{people}\"\r\nsets sunline_traffic \"{traffic}\"\r\nsets sunline_shared \"{}\"\r\nsets sunline_map \"{}\"\r\n", shared as u8, r.map as u8);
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
pub fn start(host: &Arc<Mutex<Host>>, name: &str, password: &str, rules: Rules, ctx: &eframe::egui::Context) -> Result<(), String> {
    stop(host);
    stop_stray();
    // Another program on the port (an earlier test's server): it would answer this PC's own
    // requests, and friends might reach it instead.
    for at in ["127.0.0.1", "0.0.0.0"] {
        if std::net::TcpListener::bind((at, PORT)).is_err() {
            return Err(format!("port {PORT} is taken by another program (close it, for example an earlier online test, then host again)"));
        }
    }
    let dir = home().join("server");
    std::fs::write(dir.join("server.cfg"), config(name, password, rules)).map_err(|e| e.to_string())?;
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

/// The named online saves: `%LOCALAPPDATA%\vodka\online-saves\<name>`, each a data folder of its own
/// that keeps what is played on it.
pub fn saves_home(data: &Path) -> PathBuf {
    data.with_file_name("online-saves")
}

pub fn saves_list(data: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(saves_home(data))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("7952987A").is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    v.sort_by_key(|n| n.to_lowercase());
    v
}

/// A new named online save, from the player's story saves as they are now.
pub fn saves_new(data: &Path, name: &str) -> Result<String, String> {
    let name = name_chars(name).trim().to_owned();
    if name.is_empty() {
        return Err("no name".into());
    }
    let to = saves_home(data).join(&name).join("7952987A");
    if to.exists() {
        return Err("a save of that name is there".into());
    }
    let from = data.join("7952987A");
    if from.is_dir() {
        crate::run::copy_tree(&from, &to).map_err(|e| e.to_string())?;
    } else {
        std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
    }
    Ok(name)
}

/// A named online save goes into Sunline's "old files" (nothing is deleted).
pub fn saves_remove(data: &Path, name: &str) -> Result<(), String> {
    let old = home().parent().map(|d| d.join("old files").join("online-saves")).unwrap_or_else(|| PathBuf::from("old files"));
    std::fs::create_dir_all(&old).map_err(|e| e.to_string())?;
    let from = saves_home(data).join(name);
    let mut to = old.join(name);
    let mut n = 2;
    while to.exists() {
        to = old.join(format!("{name} ({n})"));
        n += 1;
    }
    // Another drive (the saves under %LOCALAPPDATA%, old files beside Sunline): copied, then the copy's source taken away.
    if std::fs::rename(&from, &to).is_err() {
        crate::run::copy_tree(&from, &to).map_err(|e| e.to_string())?;
        std::fs::remove_dir_all(&from).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The data folder this online start plays on: the named save chosen (its settings file brought up
/// to the player's), else a new copy of the story saves.
pub fn saves_for_play(data: &Path, chosen: &str) -> std::io::Result<PathBuf> {
    let named = saves_home(data).join(chosen);
    if !chosen.is_empty() && named.join("7952987A").is_dir() {
        let _ = std::fs::copy(data.join("7952987A").join("settings.ini"), named.join("7952987A").join("settings.ini"));
        return Ok(named);
    }
    saves_copy(data)
}

/// The engine's data folder for online play (`%LOCALAPPDATA%\vodka\online-data`): a new copy of the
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
    // With the cheats in, their ViceHook (0.38.1) stays: it has every function vimp.asi calls,
    // with the same signatures, and Kerosene needs the newer ones VI:MP's lacks.
    let cheats = target.join("Kerosene.asi").is_file() && target.join("ViceHook.dll").is_file();
    let files: Vec<&str> = CLIENT.iter().copied().filter(|f| !(cheats && *f == "ViceHook.dll")).collect();
    let placed: Vec<&str> = files.iter().copied().filter(|f| std::fs::copy(home().join("client").join(f), target.join(f)).is_ok()).collect();
    let list = target.join(PLACED);
    let before = std::fs::read_to_string(&list).unwrap_or_default();
    let _ = std::fs::write(&list, before.lines().chain(placed.iter().copied()).collect::<Vec<_>>().join("\r\n"));
    placed.len() == files.len()
}

/// VI:MP's variables for this start: the server, the name, story missions or free roam (the
/// server's spawn point, the story's scripts ended) with or without the police, the password.
pub fn env(server: &str, name: &str, password: &str, story: bool, police: bool) -> Vec<(String, String)> {
    let cache = home().join("cache");
    let _ = std::fs::create_dir_all(&cache);
    let mut v = vec![
        ("VIMP_SERVER".to_owned(), address(server)),
        // Story missions: the save as it is (each player's own story). Else free roam, with or
        // without the police.
        ("VIMP_FREEROAM".to_owned(), if story { "0" } else { "1" }.to_owned()),
        ("VIMP_FREEROAM_WANTED".to_owned(), if police { "1" } else { "0" }.to_owned()),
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

/// What the host's lobby says: who is there, who plays, and the host's choices.
#[derive(Clone, Default)]
pub struct LobbyView {
    pub lobby: Vec<String>,
    pub playing: Vec<String>,
    pub host: String,
    pub rules: Rules,
    /// The host said how many people and cars (a Sunline before build 31 only says whether there are any).
    pub counted: bool,
    pub max: usize,
    /// Answered at least once.
    pub answered: bool,
    /// The last problem ("password", or the connection's), empty when the last ask was answered.
    pub error: String,
}

/// The lobby this Sunline is in (as host, or joined at an address), asked every few seconds.
pub struct Lobby {
    pub view: Arc<Mutex<LobbyView>>,
    stop: Arc<std::sync::atomic::AtomicBool>,
}

impl Drop for Lobby {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// One plain HTTP GET to the server's TCP port: (status, body).
fn http_get(addr: &str, path: &str, password: &str) -> Result<(u16, String), String> {
    use std::io::{Read, Write};
    use std::net::ToSocketAddrs;
    let to = addr.to_socket_addrs().map_err(|e| e.to_string())?.next().ok_or("no address")?;
    let mut s = std::net::TcpStream::connect_timeout(&to, Duration::from_secs(3)).map_err(|e| e.to_string())?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(3)));
    let mut req = format!("GET {path} HTTP/1.0\r\nHost: {addr}\r\n");
    if !password.is_empty() {
        req += &format!("X-VIMP-Password: {password}\r\n");
    }
    req += "\r\n";
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    let _ = s.take(256 * 1024).read_to_end(&mut buf);
    let text = String::from_utf8_lossy(&buf).into_owned();
    let status = text.split_whitespace().nth(1).and_then(|c| c.parse().ok()).ok_or("no answer")?;
    let body = text.split_once("\r\n\r\n").map(|(_, b)| b.to_owned()).unwrap_or_default();
    Ok((status, body))
}

fn ask_lobby(addr: &str, name: &str, password: &str) -> Result<LobbyView, String> {
    let name = name_chars(name).trim().replace(' ', "+");
    let (status, body) = http_get(addr, &format!("/vimp/sunline-lobby?name={name}"), &password_chars(password))?;
    if status == 401 {
        return Err("password".into());
    }
    if status != 200 {
        return Err(format!("HTTP {status}"));
    }
    let j: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let list = |k: &str| j[k].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect()).unwrap_or_default();
    let var = |k: &str| j["vars"][k].as_str().unwrap_or("").to_owned();
    let on = |k: &str| var(k) == "1";
    let amount = |k: &str| var(k).parse().unwrap_or(if on("sunline_world") { 50 } else { 0 });
    Ok(LobbyView {
        lobby: list("lobby"),
        playing: list("playing"),
        host: var("sunline_host"),
        rules: Rules { story: on("sunline_story"), police: on("sunline_police"), people: amount("sunline_people"), traffic: amount("sunline_traffic"), shared: on("sunline_shared"), pvp: on("sunline_pvp"), map: on("sunline_map") },
        counted: !var("sunline_people").is_empty(),
        max: j["max"].as_u64().unwrap_or(0) as usize,
        answered: true,
        error: String::new(),
    })
}

/// Joins the lobby at `addr` (the host's own at 127.0.0.1): says this player is there every few
/// seconds until the Lobby is dropped, and keeps what it answers.
pub fn lobby_join(addr: &str, name: &str, password: &str, ctx: &eframe::egui::Context) -> Lobby {
    let view = Arc::new(Mutex::new(LobbyView::default()));
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (a, n, p, v, st, ctx) = (address(addr), name.to_owned(), password.to_owned(), view.clone(), stop.clone(), ctx.clone());
    std::thread::spawn(move || {
        while !st.load(std::sync::atomic::Ordering::Relaxed) {
            let got = ask_lobby(&a, &n, &p);
            {
                let mut w = v.lock().unwrap();
                match got {
                    Ok(fresh) => *w = fresh,
                    Err(e) => w.error = e,
                }
            }
            ctx.request_repaint();
            for _ in 0..8 {
                if st.load(std::sync::atomic::Ordering::Relaxed) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        }
    });
    Lobby { view, stop }
}

/// VI:MP's public server list (read only: names, addresses, player counts).
const MASTERLIST: &str = "https://masterlist.vimp.app/servers";

/// One server of the public list.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Public {
    pub name: String,
    pub addr: String,
    pub players: u64,
    pub max: u64,
    pub version: String,
    pub locked: bool,
    pub official: bool,
}

impl Public {
    /// A server takes players of its own version or a newer one.
    pub fn takes_us(&self) -> bool {
        let numbers = |v: &str| v.split('.').map(|n| n.parse::<u32>().ok()).collect::<Option<Vec<_>>>();
        numbers(&self.version).is_none_or(|v| Some(v) <= numbers(VERSION))
    }
}

/// The public list as the Online page shows it.
#[derive(Clone, Default)]
pub enum PublicList {
    #[default]
    Idle,
    Loading,
    Done(Vec<Public>),
    Failed(String),
}

/// Reads the public list on a thread, into `into`.
pub fn public_fetch(into: &Arc<Mutex<PublicList>>, ctx: &eframe::egui::Context) {
    *into.lock().unwrap() = PublicList::Loading;
    let (into, ctx) = (into.clone(), ctx.clone());
    std::thread::spawn(move || {
        let got = crate::arabic::curl_text(MASTERLIST).and_then(|t| public_parse(&t));
        *into.lock().unwrap() = match got {
            Ok(list) => PublicList::Done(list),
            Err(e) => PublicList::Failed(e),
        };
        ctx.request_repaint();
    });
}

/// The masterlist's answer, the busiest servers first.
fn public_parse(text: &str) -> Result<Vec<Public>, String> {
    let json: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let servers = json["servers"].as_array().ok_or("no server list in the answer")?;
    let mut list: Vec<Public> = servers
        .iter()
        .filter_map(|s| {
            let ip = s["ip"].as_str()?;
            let port = s["port"].as_u64()?;
            let addr = if ip.contains(':') { format!("[{ip}]:{port}") } else { format!("{ip}:{port}") };
            Some(Public {
                name: s["name"].as_str().unwrap_or("?").chars().filter(|c| !c.is_control()).take(64).collect(),
                addr,
                players: s["players"].as_u64().unwrap_or(0),
                max: s["max_players"].as_u64().unwrap_or(0),
                version: s["version"].as_str().unwrap_or("").to_owned(),
                locked: s["locked"].as_bool().unwrap_or(false),
                official: s["official"].as_bool().unwrap_or(false),
            })
        })
        .collect();
    list.sort_by(|a, b| b.players.cmp(&a.players));
    Ok(list)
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
    fn the_config_has_the_password_and_no_public_list() {
        let c = config("Samy", "pw1", Rules { story: true, police: false, people: 50, traffic: 100, shared: true, pvp: false, map: true });
        assert!(c.contains("set sv_password \"pw1\""));
        assert!(c.contains("set sv_hostname \"Samy (Sunline)\""));
        assert!(!c.contains("sv_master"));
        assert!(c.contains("ensure spawnmanager"));
        assert!(c.contains("sets sunline_story \"1\""));
        assert!(c.contains("sets sunline_police \"0\""));
        assert!(c.contains("set vimp_npc_dense 50\r\nset vimp_traffic_dense 100\r\nset vimp_worldsync \"on\""));
        assert!(c.contains("set vimp_map_reveal \"on\""));
        assert!(c.contains("sets sunline_shared \"1\"") && c.contains("sets sunline_map \"1\""));
        assert!(c.contains("sets sunline_people \"50\"\r\nsets sunline_traffic \"100\""));
        assert!(c.contains("set vimp_pvp \"opt-in\""));
        assert!(c.contains("set vimp_jacking \"off\""));
    }

    #[test]
    fn no_people_and_no_cars_is_players_only() {
        let c = config("Samy", "", Rules { shared: true, ..Rules::default() });
        assert!(c.contains("set vimp_npc_dense 0\r\nset vimp_traffic_dense 0\r\nset vimp_worldsync \"off\""));
        assert!(c.contains("sets sunline_world \"0\""));
        assert!(!c.contains("vimp_map_reveal"));
    }

    #[test]
    fn the_public_list_is_read_busiest_first() {
        let t = r#"{"servers":[{"name":"A","ip":"1.2.3.4","port":7788,"players":0,"max_players":32,"version":"0.3.3","verified":true,"locked":false},{"name":"B","ip":"5.6.7.8","port":30140,"players":13,"max_players":64,"version":"0.3.3","locked":true},{"name":"bad"}]}"#;
        let l = public_parse(t).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].name.as_str(), l[0].addr.as_str(), l[0].players, l[0].locked), ("B", "5.6.7.8:30140", 13, true));
        assert_eq!(l[1].addr, "1.2.3.4:7788");
        assert!(public_parse("nope").is_err());
        // Its own version or an older one lets this Sunline in; a newer one does not.
        assert!(l[0].takes_us());
        let of = |v: &str| Public { version: v.into(), ..Default::default() }.takes_us();
        assert!(of(VERSION) && of("") && !of("0.10.0") && !of("99.0"));
    }

}

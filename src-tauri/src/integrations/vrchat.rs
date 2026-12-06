//! VRChat über OSC mit OSCQuery.
//!
//! Ablauf:
//! 1. Wir öffnen einen OSC-Empfangsport (UDP) und einen OSCQuery-HTTP-Server – beide auf freien Ports.
//! 2. Beide Dienste werden per mDNS (`_osc._udp` und `_oscjson._tcp`) im Netzwerk angekündigt.
//! 3. VRChat findet uns automatisch und schickt Avatar-Daten an unseren Port. Keine festen Ports 9000/9001.
//! 4. Umgekehrt suchen wir VRChats eigenen OSCQuery-Dienst, um z. B. Chatbox-Nachrichten zu senden.

use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use rosc::{OscMessage, OscPacket, OscType};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

#[derive(Default, Clone, Serialize)]
pub struct VrcInfo {
    pub active: bool,
    pub osc_port: u16,
    pub http_port: u16,
    pub last_msg: i64,
    pub msg_count: u64,
    pub avatar: String,
    pub params: BTreeMap<String, Value>,
    /// OSC-Eingangsport von VRChat (per OSCQuery gefunden)
    pub vrchat_port: Option<u16>,
    pub error: String,
}

#[derive(Default)]
pub struct VrcState {
    pub info: Mutex<VrcInfo>,
    started: AtomicBool,
}

impl VrcState {
    pub fn snapshot(&self) -> VrcInfo {
        self.info.lock().unwrap().clone()
    }
}

static MDNS: OnceLock<ServiceDaemon> = OnceLock::new();

pub fn host_info(osc_port: u16) -> Value {
    json!({
        "NAME": "Multi Link",
        "EXTENSIONS": {"ACCESS": true, "VALUE": true, "DESCRIPTION": true, "CONTENTS": true, "TYPE": true},
        "OSC_IP": "127.0.0.1",
        "OSC_PORT": osc_port,
        "OSC_TRANSPORT": "UDP"
    })
}

/// Adressbaum: Wir möchten alles unter /avatar empfangen.
pub fn root_tree() -> Value {
    json!({
        "DESCRIPTION": "Multi Link",
        "FULL_PATH": "/",
        "ACCESS": 0,
        "CONTENTS": {
            "avatar": {
                "FULL_PATH": "/avatar",
                "ACCESS": 0,
                "CONTENTS": {
                    "change": {"FULL_PATH": "/avatar/change", "ACCESS": 2, "TYPE": "s"},
                    "parameters": {"FULL_PATH": "/avatar/parameters", "ACCESS": 0}
                }
            }
        }
    })
}

pub fn start(app: AppHandle, vrc: Arc<VrcState>) {
    if vrc.started.swap(true, Ordering::SeqCst) {
        return;
    }
    if let Err(e) = start_inner(app, vrc.clone()) {
        vrc.info.lock().unwrap().error = e;
    }
}

fn start_inner(app: AppHandle, vrc: Arc<VrcState>) -> Result<(), String> {
    let sock = UdpSocket::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let osc_port = sock.local_addr().map_err(|e| e.to_string())?.port();
    let server = tiny_http::Server::http("127.0.0.1:0").map_err(|e| e.to_string())?;
    let http_port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(0);
    {
        let mut i = vrc.info.lock().unwrap();
        i.active = true;
        i.osc_port = osc_port;
        i.http_port = http_port;
    }

    // OSCQuery-HTTP-Server
    std::thread::spawn(move || {
        let header: tiny_http::Header = "Content-Type: application/json".parse().unwrap();
        for req in server.incoming_requests() {
            let body = if req.url().contains("HOST_INFO") { host_info(osc_port) } else { root_tree() };
            let _ = req.respond(tiny_http::Response::from_string(body.to_string()).with_header(header.clone()));
        }
    });

    // mDNS-Ankündigung
    let mdns = ServiceDaemon::new().map_err(|e| e.to_string())?;
    let instance = format!("MultiLink-{}", std::process::id());
    let host = format!("{instance}.local.");
    for (ty, port) in [("_oscjson._tcp.local.", http_port), ("_osc._udp.local.", osc_port)] {
        let info = ServiceInfo::new(ty, &instance, &host, "127.0.0.1", port, None::<std::collections::HashMap<String, String>>)
            .map_err(|e| e.to_string())?;
        mdns.register(info).map_err(|e| e.to_string())?;
    }

    // VRChats eigenen OSCQuery-Dienst suchen (für Senden an VRChat)
    if let Ok(rx) = mdns.browse("_oscjson._tcp.local.") {
        let vrc2 = vrc.clone();
        std::thread::spawn(move || {
            while let Ok(ev) = rx.recv() {
                if let ServiceEvent::ServiceResolved(info) = ev {
                    if info.get_fullname().starts_with("VRChat-Client") {
                        if let Some(port) = fetch_osc_port(info.get_port()) {
                            vrc2.info.lock().unwrap().vrchat_port = Some(port);
                        }
                    }
                }
            }
        });
    }
    let _ = MDNS.set(mdns);

    // OSC-Empfang
    std::thread::spawn(move || {
        let mut buf = [0u8; rosc::decoder::MTU];
        let mut last_emit = Instant::now() - Duration::from_secs(1);
        loop {
            let Ok((n, _)) = sock.recv_from(&mut buf) else { continue };
            let Ok((_, packet)) = rosc::decoder::decode_udp(&buf[..n]) else { continue };
            {
                let mut info = vrc.info.lock().unwrap();
                handle_packet(&mut info, packet);
                info.last_msg = crate::db::now();
            }
            if last_emit.elapsed() >= Duration::from_millis(250) {
                last_emit = Instant::now();
                let _ = app.emit("vrchat-osc", vrc.snapshot());
            }
        }
    });
    Ok(())
}

fn handle_packet(info: &mut VrcInfo, packet: OscPacket) {
    match packet {
        OscPacket::Message(m) => handle_message(info, m),
        OscPacket::Bundle(b) => b.content.into_iter().for_each(|p| handle_packet(info, p)),
    }
}

pub fn handle_message(info: &mut VrcInfo, m: OscMessage) {
    info.msg_count += 1;
    let value = m.args.first().map(osc_to_json).unwrap_or(Value::Null);
    if m.addr == "/avatar/change" {
        info.avatar = value.as_str().unwrap_or_default().to_string();
        info.params.clear();
    } else if let Some(name) = m.addr.strip_prefix("/avatar/parameters/") {
        if info.params.len() < 256 || info.params.contains_key(name) {
            info.params.insert(name.to_string(), value);
        }
    }
}

fn osc_to_json(a: &OscType) -> Value {
    match a {
        OscType::Int(i) => json!(i),
        OscType::Float(f) => json!((*f * 1000.0).round() / 1000.0),
        OscType::Bool(b) => json!(b),
        OscType::String(s) => json!(s),
        OscType::Long(l) => json!(l),
        OscType::Double(d) => json!(d),
        _ => Value::Null,
    }
}

/// Fragt VRChats OSCQuery-Server nach dessen OSC-Eingangsport.
fn fetch_osc_port(http_port: u16) -> Option<u16> {
    let mut s = TcpStream::connect_timeout(&([127, 0, 0, 1], http_port).into(), Duration::from_secs(2)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    write!(s, "GET /?HOST_INFO HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n").ok()?;
    let mut text = String::new();
    s.read_to_string(&mut text).ok()?;
    let body = text.split("\r\n\r\n").nth(1)?;
    let v: Value = serde_json::from_str(body).ok()?;
    v["OSC_PORT"].as_u64().map(|p| p as u16)
}

/// Schickt einen Text an die VRChat-Chatbox.
pub fn send_chatbox(vrc: &VrcState, text: &str) -> Result<(), String> {
    let port = vrc.snapshot().vrchat_port.unwrap_or(9000);
    let msg = OscPacket::Message(OscMessage {
        addr: "/chatbox/input".into(),
        args: vec![OscType::String(text.chars().take(144).collect()), OscType::Bool(true), OscType::Bool(false)],
    });
    let bytes = rosc::encoder::encode(&msg).map_err(|e| e.to_string())?;
    let sock = UdpSocket::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    sock.send_to(&bytes, ("127.0.0.1", port)).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_info_enthaelt_port() {
        let v = host_info(4321);
        assert_eq!(v["OSC_PORT"], 4321);
        assert_eq!(v["OSC_TRANSPORT"], "UDP");
    }

    #[test]
    fn avatar_parameter_werden_gespeichert() {
        let mut info = VrcInfo::default();
        handle_message(&mut info, OscMessage { addr: "/avatar/change".into(), args: vec![OscType::String("avtr_123".into())] });
        handle_message(&mut info, OscMessage { addr: "/avatar/parameters/VelocityZ".into(), args: vec![OscType::Float(1.5)] });
        assert_eq!(info.avatar, "avtr_123");
        assert_eq!(info.params["VelocityZ"], json!(1.5));
        assert_eq!(info.msg_count, 2);
    }

    #[test]
    fn oscquery_server_antwortet() {
        // Echter Rundlauf: Server starten und HOST_INFO abfragen
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let port = server.server_addr().to_ip().unwrap().port();
        std::thread::spawn(move || {
            if let Ok(req) = server.recv() {
                let _ = req.respond(tiny_http::Response::from_string(host_info(9999).to_string()));
            }
        });
        assert_eq!(fetch_osc_port(port), Some(9999));
    }
}

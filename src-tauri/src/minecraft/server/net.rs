//! Erreichbarkeit: LAN-Adresse, Portfreigabe per UPnP, und der Auto-Start-Wächter, der auf dem
//! Server-Port lauscht, solange der Server aus ist (Serverliste: „schläft“, Beitreten: startet).

use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Adresse im Heimnetz (ohne dass ein Paket verschickt wird).
pub fn lan_ip() -> Option<IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("8.8.8.8:80").ok()?;
    Some(s.local_addr().ok()?.ip())
}

fn search_opts(secs: u64) -> igd_next::SearchOptions {
    let mut o = igd_next::SearchOptions::default();
    o.timeout = Some(Duration::from_secs(secs));
    o
}

/// Port im Router per UPnP freigeben. Liefert die öffentliche Adresse.
pub fn upnp_open(port: u16) -> Result<IpAddr, String> {
    let ip = lan_ip().ok_or("Keine Netzwerkverbindung")?;
    let gw = igd_next::search_gateway(search_opts(4))
        .map_err(|_| "Kein UPnP-fähiger Router gefunden (oder UPnP ist im Router ausgeschaltet).".to_string())?;
    gw.add_port(igd_next::PortMappingProtocol::TCP, port, SocketAddr::new(ip, port), 0, "Multi Link Minecraft-Server")
        .map_err(|e| format!("Router hat die Freigabe abgelehnt: {e}"))?;
    gw.get_external_ip().map_err(|e| e.to_string())
}

pub fn upnp_close(port: u16) {
    if let Ok(gw) = igd_next::search_gateway(search_opts(3)) {
        let _ = gw.remove_port(igd_next::PortMappingProtocol::TCP, port);
    }
}

// ---------- Minecraft-Protokoll (nur Handshake, Status, Login-Abweisung) ----------

fn read_varint(s: &mut impl Read) -> std::io::Result<i32> {
    let mut v: i32 = 0;
    for i in 0..5 {
        let mut b = [0u8];
        s.read_exact(&mut b)?;
        v |= ((b[0] & 0x7f) as i32) << (7 * i);
        if b[0] & 0x80 == 0 {
            return Ok(v);
        }
    }
    Err(std::io::Error::other("VarInt zu lang"))
}

pub fn write_varint(out: &mut Vec<u8>, mut v: i32) {
    loop {
        let mut b = (v & 0x7f) as u8;
        v = ((v as u32) >> 7) as i32;
        if v != 0 {
            b |= 0x80;
        }
        out.push(b);
        if v == 0 {
            break;
        }
    }
}

fn packet(id: i32, body: &[u8]) -> Vec<u8> {
    let mut inner = vec![];
    write_varint(&mut inner, id);
    inner.extend_from_slice(body);
    let mut out = vec![];
    write_varint(&mut out, inner.len() as i32);
    out.extend(inner);
    out
}

fn string(s: &str) -> Vec<u8> {
    let mut out = vec![];
    write_varint(&mut out, s.len() as i32);
    out.extend_from_slice(s.as_bytes());
    out
}

/// Handshake lesen: (Protokollversion, nächster Zustand 1=Status 2=Login)
pub fn read_handshake(s: &mut impl Read) -> std::io::Result<(i32, i32)> {
    let len = read_varint(s)?;
    if !(3..=300).contains(&len) {
        return Err(std::io::Error::other("kein Handshake"));
    }
    let mut buf = vec![0u8; len as usize];
    s.read_exact(&mut buf)?;
    let mut c = std::io::Cursor::new(buf);
    if read_varint(&mut c)? != 0 {
        return Err(std::io::Error::other("kein Handshake"));
    }
    let proto = read_varint(&mut c)?;
    let alen = read_varint(&mut c)?;
    let mut skip = vec![0u8; alen.clamp(0, 255) as usize + 2];
    c.read_exact(&mut skip)?;
    let next = read_varint(&mut c)?;
    Ok((proto, next))
}

fn handle(mut s: TcpStream, motd: &str) -> Option<bool> {
    s.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    let (proto, next) = read_handshake(&mut s).ok()?;
    match next {
        1 => {
            // Status-Anfrage, dann Antwort, dann Ping/Pong
            let _ = read_varint(&mut s).ok()?;
            let _ = read_varint(&mut s).ok()?;
            let json = serde_json::json!({
                "version": { "name": "Multi Link", "protocol": proto },
                "players": { "max": 0, "online": 0 },
                "description": { "text": format!("💤 {motd}\n§7Server schläft – zum Starten beitreten") }
            })
            .to_string();
            s.write_all(&packet(0, &string(&json))).ok()?;
            let len = read_varint(&mut s).ok()?;
            let mut buf = vec![0u8; len.clamp(0, 64) as usize];
            s.read_exact(&mut buf).ok()?;
            s.write_all(&packet(1, &buf[1..])).ok()?;
            Some(false)
        }
        2 => {
            let msg = serde_json::json!({ "text": "Der Server startet gerade – bitte in etwa einer Minute erneut verbinden.", "color": "green" }).to_string();
            let _ = s.write_all(&packet(0, &string(&msg)));
            Some(true)
        }
        _ => None,
    }
}

/// Wächter starten: lauscht auf `port`, bis jemand beitreten will (dann `on_join`) oder `keep`
/// auf false gesetzt wird. Der Port wird vor `on_join` freigegeben.
pub fn listen(port: u16, motd: String, keep: Arc<AtomicBool>, on_join: impl FnOnce() + Send + 'static) -> Result<(), String> {
    let l = TcpListener::bind(("0.0.0.0", port)).map_err(|e| format!("Port {port} ist belegt: {e}"))?;
    l.set_nonblocking(true).map_err(|e| e.to_string())?;
    std::thread::spawn(move || {
        while keep.load(Ordering::SeqCst) {
            match l.accept() {
                Ok((s, _)) => {
                    let _ = s.set_nonblocking(false);
                    if handle(s, &motd) == Some(true) {
                        drop(l);
                        keep.store(false, Ordering::SeqCst);
                        on_join();
                        return;
                    }
                }
                Err(_) => std::thread::sleep(Duration::from_millis(250)),
            }
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varint() {
        for v in [0, 1, 127, 128, 255, 25565, 767, 2_097_151] {
            let mut b = vec![];
            write_varint(&mut b, v);
            assert_eq!(read_varint(&mut std::io::Cursor::new(b)).unwrap(), v);
        }
    }

    #[test]
    fn handshake() {
        let mut body = vec![];
        write_varint(&mut body, 767);
        body.extend(string("localhost"));
        body.extend(25565u16.to_be_bytes());
        write_varint(&mut body, 2);
        let p = packet(0, &body);
        assert_eq!(read_handshake(&mut std::io::Cursor::new(p)).unwrap(), (767, 2));
    }

    #[test]
    fn waechter_startet_bei_login() {
        let port = 25611;
        let keep = Arc::new(AtomicBool::new(true));
        let (tx, rx) = std::sync::mpsc::channel();
        listen(port, "Test".into(), keep.clone(), move || tx.send(()).unwrap()).unwrap();
        // Statusabfrage startet nicht
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let mut hs = vec![];
        write_varint(&mut hs, 767);
        hs.extend(string("localhost"));
        hs.extend(port.to_be_bytes());
        write_varint(&mut hs, 1);
        s.write_all(&packet(0, &hs)).unwrap();
        s.write_all(&packet(0, &[])).unwrap();
        let len = read_varint(&mut s).unwrap();
        let mut buf = vec![0u8; len as usize];
        s.read_exact(&mut buf).unwrap();
        assert!(String::from_utf8_lossy(&buf).contains("schläft"));
        s.write_all(&packet(1, &42i64.to_be_bytes())).unwrap();
        drop(s);
        assert!(rx.recv_timeout(Duration::from_millis(600)).is_err());
        // Login startet
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let mut hs = vec![];
        write_varint(&mut hs, 767);
        hs.extend(string("localhost"));
        hs.extend(port.to_be_bytes());
        write_varint(&mut hs, 2);
        s.write_all(&packet(0, &hs)).unwrap();
        assert!(rx.recv_timeout(Duration::from_secs(3)).is_ok());
        assert!(!keep.load(Ordering::SeqCst));
    }
}

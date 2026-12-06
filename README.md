# Multi Link

Windows-Desktop-App für deine Spiele: **Statistiken, Launcher, Spielzeit, Overlay, Discord-Status, Freunde und News** an einem Ort.

Unterstützte Spiele: Destiny 1 & 2 · World of Tanks · War Thunder · VRChat · Apex Legends · Rainbow Six Siege · Call of Duty · The Outlast Trials

> Multi Link nutzt nur offizielle Schnittstellen und greift **nicht** in Spiele ein (kein Speicherlesen, keine Injektion) – sicher für Anti-Cheat-Systeme.

## Funktionen

| Bereich | Was es kann |
|---|---|
| **Statistik-Zentrale** | Destiny 2 & 1 (Bungie-API), World of Tanks (Wargaming-API), Verlauf mit Diagrammen, Match-Liste (Destiny 2) |
| **Launcher & Hub** | Findet installierte Spiele (Steam, Epic, Wargaming, EA, Ubisoft …), Start per Klick, erfasst Spielzeit pro Tag/Spiel, News & Patchnotes |
| **Overlay** | Frei verschiebbare Widgets: FPS, Uhrzeit/Sitzung, CPU/GPU/RAM, War-Thunder-Live-Daten, VRChat-OSC-Status, Hinweise |
| **Social** | Discord Rich Presence, Steam-Freunde online, eigene Squads & Notizen, Benachrichtigungen |

### Datenquellen

| Spiel | Quelle |
|---|---|
| Destiny 1 & 2 | Bungie-API (kostenloser API-Schlüssel) |
| World of Tanks | Wargaming-API (kostenlose Application-ID) |
| War Thunder | Lokale Schnittstelle des Spiels `localhost:8111` (live) |
| VRChat | OSC über **OSCQuery** (mDNS, automatische Ports) |
| Apex, Rainbow Six, Call of Duty, Outlast Trials | Keine kostenlose offizielle API → Spielzeit, Start, News, Discord |
| News (alle) | Steam-News-API |

## Benutzung

1. Installer von der [Releases-Seite](https://github.com/DerAgent100/multi-link/releases) herunterladen und starten.
2. Der Einrichtungs-Assistent führt durch Sprache, Spiele, Konten und Overlay.
3. API-Schlüssel (alle kostenlos) – werden im **Windows-Anmeldeinformationsspeicher** abgelegt:
   - Bungie: <https://www.bungie.net/en/Application>
   - Wargaming: <https://developers.wargaming.net/applications/>
   - Steam (optional, für Freunde): <https://steamcommunity.com/dev/apikey>
   - Discord (optional, für Rich Presence): eigene App auf <https://discord.com/developers/applications>, deren *Application ID* eintragen

**Overlay:** Standard-Hotkeys `Strg+Shift+O` (an/aus) und `Strg+Shift+E` (Widgets anordnen). Das Overlay funktioniert im **randlosen Fenstermodus**, nicht im exklusiven Vollbild.

**FPS-Anzeige (optional):** [PresentMon](https://github.com/GameTechDev/PresentMon/releases) herunterladen und den Pfad zur `PresentMon.exe` unter *Einstellungen › Overlay* eintragen. PresentMon braucht Administratorrechte oder die Windows-Gruppe „Leistungsprotokollbenutzer“.

**VRChat:** Im Spiel OSC aktivieren (Action-Menü › Options › OSC › Enabled). Multi Link meldet sich per OSCQuery automatisch an.

Daten liegen in `%APPDATA%\MultiLink\multilink.db` (SQLite).

## Entwicklung

Voraussetzungen: [Rust](https://rustup.rs) (stable, MSVC), [Node.js](https://nodejs.org) ≥ 20, WebView2 (in Windows 10/11 enthalten), Visual Studio Build Tools (C++).

```powershell
npm install
npm run tauri dev      # App im Entwicklungsmodus starten
```

Tests und Prüfungen:

```powershell
cd src-tauri; cargo test; cd ..
npm run check          # Svelte/TypeScript-Prüfung
```

Installer bauen (`.msi` und `.exe` in `src-tauri/target/release/bundle/`):

```powershell
npm run tauri build
```

### Releases mit Auto-Update

Releases baut GitHub Actions (`.github/workflows/release.yml`), sobald ein Tag `v*` gepusht wird. Dafür im Repository unter *Settings › Secrets › Actions* hinterlegen:

- `TAURI_SIGNING_PRIVATE_KEY` – Inhalt der privaten Update-Schlüsseldatei
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` – nur nötig, wenn der Schlüssel ein Passwort hat (sonst weglassen)

Die App sucht Updates über `latest.json` im neuesten Release.

### Aufbau

```
src/                Oberfläche (Svelte 5 + TypeScript)
  routes/           Dashboard, Spiel, Statistiken, Freunde, News, Einstellungen, Einrichtung
  overlay/          Overlay-Fenster mit Widgets
  lib/              API-Aufrufe, Zustand, Übersetzungen (de/en), Komponenten, Stil
src-tauri/src/      Logik (Rust)
  db.rs             SQLite: Einstellungen, Spielzeit, Verlauf, News, Freunde
  detect.rs         Spiele finden & starten
  monitor.rs        Laufende Spiele erkennen, Spielzeit, Discord, Overlay
  sysstats.rs       CPU/GPU/RAM, FPS über PresentMon
  integrations/     Bungie, Wargaming, War Thunder, VRChat (OSCQuery)
  overlay.rs, tray.rs, hotkeys.rs, news.rs, friends.rs, notify.rs, secrets.rs
```

## Lizenz

MIT – siehe [LICENSE](LICENSE). Multi Link ist nicht mit Bungie, Wargaming, Gaijin, VRChat, EA, Ubisoft, Activision oder Valve verbunden.

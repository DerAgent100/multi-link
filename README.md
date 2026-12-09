# Multi Link

Windows-Desktop-App für deine Spiele: **Statistiken, Launcher, Spielzeit, Overlay, Discord-Status, Freunde und News** an einem Ort.

Unterstützte Spiele: Destiny 1 & 2 · World of Tanks · War Thunder · VRChat · Apex Legends · Rainbow Six Siege · Call of Duty · The Outlast Trials

> Multi Link nutzt nur offizielle Schnittstellen und greift **nicht** in Spiele ein (kein Speicherlesen, keine Injektion) – sicher für Anti-Cheat-Systeme.

## Funktionen

| Bereich | Was es kann |
|---|---|
| **Statistik-Zentrale** | Destiny 2 & 1 (Bungie-API), World of Tanks (Wargaming-API mit offiziellem Wargaming-Login), Verlauf mit Diagrammen, Match-Liste (Destiny 2) |
| **Launcher & Hub** | Findet installierte Spiele (Steam, Epic, Wargaming, EA, Ubisoft …), Start per Klick (mit eigenen Startoptionen pro Spiel), erfasst Spielzeit pro Tag/Spiel, News & Patchnotes |
| **Overlay** | Frei verschiebbare Widgets: FPS, Uhrzeit/Sitzung, CPU/GPU/RAM, War-Thunder-Live-Daten, VRChat-OSC-Status, Hinweise |
| **Social** | Discord Rich Presence, Steam-Freunde online, eigene Squads & Notizen, Benachrichtigungen |
| **Destiny-Inventar** (wie DIM) | Inventar aller Charaktere + Tresor, Verschieben/Ausrüsten per Ziehen, Suche (`is:weapon power:>2000 tag:junk is:dupe` …), Tags & Notizen, Loadouts (inkl. DIM-Import), God-Roll-Wunschlisten (voltron), Optimierer für Armor 3.0 (Werte bis 200), Fortschritt, Händler, Farming-Modus, Inventar-Panel im Spiel (`Strg+Shift+I`), Destiny 1 eingeschränkt |
| **Minecraft-Launcher** | Instanzen mit Vanilla, Fabric, Quilt, Forge und NeoForge, passendes Java automatisch, RAM pro Instanz; **Entdecken**: Mods, Modpacks, Ressourcenpakete und Shader von Modrinth und CurseForge mit Abhängigkeiten und Updates; **fehlende Mods werden vor dem Start und nach einem Absturz automatisch nachgeladen**; Import aus CurseForge-App und Modrinth App; Start über den offiziellen Launcher (danach zurückgesetzt) oder mit eigener Microsoft-Anmeldung; eigenes Log-Fenster mit Absturz-Hilfe und mclo.gs-Upload |
| **Minecraft-Server** | Fabric/Forge/NeoForge-Server oder Modrinth-Modpack als Server; Konsole, Spieler (OP, Kick, Bann, Whitelist), server.properties als Formular, Auto-Start beim Beitreten, Auto-Stopp, automatische Backups, Welten wechseln/übernehmen, Server-Mods, LAN-Adresse und UPnP-Portfreigabe |
| **Werkzeuge** | Eingebettete Rechner und Datenbanken pro Spiel: Minecraft (MCStacker, Misode, minecraft.tools; Chunkbase, Wiki, NameMC, Planet Minecraft im eigenen Fenster), War Thunder (PablitoEssasito), Apex (apexseasons.online), Rainbow Six (R6Calls, R6Maps, StratRoulette, r6roulette), Call of Duty (WZStats, WZHUB, TrueGameData, Sym), World of Tanks (Wotlytics, im eigenen Fenster); eingebauter Werbeblocker |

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

**Destiny-Inventar:** Im Spiel „Destiny 2“ › Inventar auf „Mit Bungie anmelden“ klicken – der Browser öffnet bungie.net, danach kehrt Multi Link automatisch zurück (`multilink://`). Die Spieldaten (Manifest) werden beim ersten Mal heruntergeladen.

Daten liegen in `%APPDATA%\MultiLink\multilink.db` (SQLite), das Manifest in `%APPDATA%\MultiLink\manifest\`.

## Entwicklung

Voraussetzungen: [Rust](https://rustup.rs) (stable, MSVC), [Node.js](https://nodejs.org) ≥ 20, WebView2 (in Windows 10/11 enthalten), Visual Studio Build Tools (C++).

```powershell
npm install
npm run tauri dev      # App im Entwicklungsmodus starten
```

Tests und Prüfungen:

```powershell
cd src-tauri; cargo test; cd ..
npm test               # Tests der Oberfläche (z. B. Inventar-Suche)
npm run check          # Svelte/TypeScript-Prüfung
```

Nur die EXE bauen (schnell, ca. 45 s nach kleinen Änderungen – `src-tauri/target/release/multi-link.exe`):

```powershell
npm run exe
```

Installer bauen (`.msi` und `.exe` in `src-tauri/target/release/bundle/`):

```powershell
npm run tauri build
```

### Bungie-OAuth-App (für den Destiny-Inventar-Manager)

1. Auf <https://www.bungie.net/en/Application> eine App anlegen:
   - OAuth Client Type: **Confidential**
   - Redirect URL: `https://deragent100.github.io/multi-link/auth/` (Weiterleitungsseite aus `docs/auth/`, GitHub Pages)
   - Scopes: *Read your Destiny vault and character inventory*, *Move or equip Destiny gear*
2. Lokal: `.env.example` nach `.env` kopieren und `BUNGIE_API_KEY`, `BUNGIE_CLIENT_ID`, `BUNGIE_CLIENT_SECRET` eintragen (wird nicht committet).
3. Für Releases dieselben drei Werte als GitHub-Geheimnisse hinterlegen.

Ohne eingebaute Werte lassen sie sich auch in der App unter *Einstellungen › Destiny* eintragen.

### Start über den offiziellen Minecraft Launcher

Ohne eigene Azure-App startet Multi Link Minecraft über den **offiziellen Minecraft Launcher**, der die Anmeldung übernimmt:

1. Multi Link lädt Version, Modloader und Java, sichert `launcher_profiles.json` (Ordner `official-backup` im Minecraft-Ordner von Multi Link, die letzten 10 Stände) und trägt die Instanz als Profil „Name (Multi Link)“ ein.
2. Der Launcher öffnet sich – dort **Spielen** drücken. Multi Link erkennt das Spiel am Spielordner, liest `logs/latest.log` ins Log-Fenster mit und wertet Abstürze aus.
3. Nach dem Spielen entfernt Multi Link das Profil und alle Dateien, die es im Launcher-Ordner angelegt hat; der Launcher ist wieder auf dem Stand von vorher. Welten, Mods und Einstellungen bleiben in der Instanz gespeichert. Reste einer unterbrochenen Sitzung werden beim nächsten Start von Multi Link entfernt.

Die Startart lässt sich unter *Minecraft › Einstellungen* wählen (Automatisch / Minecraft Launcher / Eigene Anmeldung).

### CurseForge (Mods und Modpacks)

Modrinth funktioniert ohne Schlüssel. Für CurseForge braucht jeder Nutzer einen eigenen, kostenlosen API-Schlüssel aus der [CurseForge-Konsole](https://console.curseforge.com/); er wird unter *Minecraft › Einstellungen* eingetragen und im Windows-Anmeldeinformationsspeicher abgelegt. Dateien, deren Autoren keinen Download über andere Programme erlauben, zeigt Multi Link als Liste zum Selbst-Laden an.

### Microsoft-Anmeldung für Minecraft

Der Minecraft-Launcher meldet sich wie jeder Drittanbieter-Launcher über eine **eigene Azure-App** an. Das ist kostenlos, braucht aber einmalig eine Freigabe von Mojang:

1. Im [Azure-Portal](https://portal.azure.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade) unter **App-Registrierungen › Neue Registrierung**:
   - Name: z. B. `Multi Link`
   - Unterstützte Kontotypen: **Nur persönliche Microsoft-Konten** (oder „… und persönliche Microsoft-Konten“)
   - Umleitungs-URI: leer lassen
2. In der neuen App unter **Authentifizierung** ganz unten **„Öffentliche Clientflows zulassen“ auf Ja** stellen und speichern.
3. Die **Anwendungs-ID (Client-ID)** kopieren und in Multi Link unter *Minecraft › Einstellungen › Azure-App-ID* eintragen (oder lokal als `MC_CLIENT_ID` in `.env`, für Releases als GitHub-Geheimnis).
4. Bei Mojang den Zugang zur Minecraft-Schnittstelle beantragen: Formular <https://aka.ms/mce-reviewappid>, dort die Client-ID angeben. Die Prüfung kann einige Tage dauern.

Bis die Freigabe da ist, meldet Multi Link beim Anmelden „Minecraft lehnt die Anmeldung über diese App ab“. Instanzen anlegen und Spieldateien laden funktioniert schon vorher.

### Konten: World of Tanks und War Thunder

- **World of Tanks:** *Mit Wargaming anmelden* (Spielseite oder Einstellungen › Konten). Die Anmeldung läuft auf der Wargaming-Seite im Browser; die Rückleitung geht an einen kurz geöffneten lokalen Port (127.0.0.1), das Zugangstoken bleibt im Windows-Anmeldeinformationsspeicher und wird automatisch verlängert. Voraussetzung: eigene Wargaming-Application-ID.
- **War Thunder:** Gaijin bietet keine öffentliche Schnittstelle. Konto, Community und Store öffnen sich in einem eigenen Multi-Link-Fenster; die Anmeldung bleibt dort gespeichert.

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

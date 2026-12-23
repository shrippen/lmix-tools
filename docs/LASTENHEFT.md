# Lastenheft: lmix tools (Werkzeuge für NDI und OMT unter Linux)

Stand 2026-10-28, Entwurf 2 (Entscheidungen des Users vom 28.10. in §6).
Vorbild sind die NDI Tools 6.3 (Windows und macOS); jedes Werkzeug ist hier
für **NDI und OMT** gedacht. Schwesterprojekt von lmix (Mischer und Show,
<https://github.com/shrippen/lmix>). IDs ohne T am Anfang (NFA, SRC, OUT,
PER, API, MCR, S-E) stehen in den Lastenheften von lmix
(`docs/LASTENHEFT.md`, `docs/LASTENHEFT-SHOW.md` dort). Offene Fragen in §6
zur Entscheidung, nicht stillschweigend.

Dieses Dokument beschreibt **was** die Werkzeuge können müssen, nicht **wie**.

**Leitlinie**: Unter Linux gibt es für NDI nur das SDK, den Discovery
Server und Kommandozeilenwerkzeuge (Ton-Brücke, Aufnahme); für OMT vom
Hersteller nur die Bibliotheken aus Quellcode, von der Community seit 2026
Monitor, Testbild und Discovery-Server (nur OMT). Es fehlen: Oberflächen für
NDI, ein Bildschirm-Sender, eine virtuelle Kamera, eine Netzübersicht und
Werkzeuge für beide Protokolle zugleich (Recherche 2026-10-28, OMT
2026-12-22, `LASTENHEFT-QUELLEN.md`). lmix tools schließt diese Lücke.
Die NDI Tools sind die Vorlage, kein Zwang: wo Linux etwas besser kann
(PipeWire, Portale, systemd), nutzt lmix tools das, und jede Abweichung steht
hier mit Grund.

---

## 0. Clean-Room-Regeln

Es gelten CR.1 bis CR.8 aus dem Lastenheft von lmix sinngemäß, mit den
NDI Tools statt vMix:

| # | Regel |
|---|---|
| TCR.1 | Quelle für Vorbild-Verhalten: nur die öffentliche NDI-Dokumentation (<https://docs.ndi.video/>, <https://ndi.video/tools/>) und für OMT die öffentlichen Repos und Seiten (<https://github.com/openmediatransport>, <https://www.openmediatransport.org>). Kein Zerlegen der NDI-Tools-Programme, kein Mitschnitt ihres internen Verkehrs. |
| TCR.2 | Das NDI-Protokoll wird nur über das NDI-SDK angesprochen; die Nutzung des SDK ist für Software in Ordnung (User 2026-10-28; vgl. das freie OBS-Plugin DistroAV). Die Laufzeit wird zur Laufzeit geladen und nicht mitgeliefert (NFA.9). OMT ist offen (MIT); eigene Umsetzung nach den Repos ist erlaubt. |
| TCR.3 | Eigene Worte. Kein Dokutext, keine Screenshots, keine Icons der Vorlage. Die Werkzeuge haben englische, gattungsmäßige Namen (§1); dass einige so heißen wie in den NDI Tools („Monitor“, „Router“), ist in Ordnung (User 2026-10-28). Produktnamen der Vorlage („Studio Monitor“, „Scan Converter“) nicht. NDI-Markenhinweis im Über-Dialog und in der README. |
| TCR.4 | Anforderungen ohne Vorbild in den NDI Tools sind mit **(lmix)** markiert. Zuordnung Anforderung → Quelle: `LASTENHEFT-QUELLEN.md`. |

---

## 1. Begriffe und Werkzeuge

| lmix tools | Aufgabe | Vorbild (NDI Tools) |
|---|---|---|
| **Monitor** | Eine Quelle ansehen und anhören, mit Tally, Hilfslinien, PTZ, Aufnahme | Studio Monitor / Video Monitor |
| **Test Patterns** | Testbilder und Testton als Quelle senden | Test Patterns |
| **Screen Capture** | Bildschirm, Fenster oder Bereich als Quelle, optional mit Fernbedienung (KVM) | Screen Capture (HX) / Scan Converter |
| **Virtual Camera** | Eine Quelle als Kamera für Videokonferenz-Programme | Webcam Input / Virtual Input |
| **Discovery** | Alle Sender und Empfänger im Netz, Discovery-Server, Empfänger fernsteuern | Discovery |
| **Analysis** | Datenrate, Bildtakt, Aussetzer, Fähigkeiten einer Quelle messen | Analysis |
| **Audio Bridge** | Soundkarte bzw. PipeWire-Knoten ↔ Netzquelle | Free Audio, Audio Direct |
| **Recorder** | Eine oder mehrere Quellen ohne Neukodierung aufnehmen | NDI Record (SDK) |
| **Converter** | NDI ↔ OMT ↔ SRT/RTMP/WebRTC/SDI/Kamera | — (lmix) |
| **Scopes** | Waveform, Vektorskop, Lautheit einer Quelle | — (lmix) |
| **Web Viewer** | Netzquellen als WebRTC im Browser anderer Geräte | — (lmix) |
| **Router** | Virtuelle Quellen auf echte Quellen schalten | Router (später) |
| **Access Manager** | Gruppen, Netzwerkkarte, Multicast, Discovery-Server je Rechner | Access Manager (später) |
| **Bridge** | Netzquellen über WAN verbinden | Bridge (später) |
| **Remote** | Kamera oder Bildschirm eines Gastes per Link als Quelle | Remote, eingestellt (später) |
| Quelle | Ein Sender im Netz (NDI oder OMT), Name `Rechner (Kanal)` | Source |
| Gruppe | NDI: Sendegruppe; OMT kennt keine Gruppen (§2.2) | Group |
| Proxy | Verkleinerter Zweitstrom zum Sparen (NDI: Low Bandwidth, OMT: Vorschaustrom 1/8) | Low Bandwidth |
| Discovery-Server | Zentrales Verzeichnis statt mDNS (NDI: TCP 5959, OMT: TCP 6399) | Discovery Server |

---

## 2. Systemmodell

### 2.1 Aufbau

```
                 ┌──────── lmix tools (Oberfläche, Kante) ─────────┐
                 │ Monitor · Test Patterns · Screen Capture ·      │
                 │ Virtual Camera · Discovery · Analysis · Audio … │
                 └───────────────┬─────────────────────────────────┘
                                 │ lmix-tools-API (HTTP/WS, CLI)
                 ┌───────────────▼─────────────────────────────────┐
                 │ lmix-toolsd (Dienst, ohne Oberfläche lauffähig) │
                 │ Sender, Empfänger, Router, Audio Bridge,        │
                 │ Recorder, Discovery-Server                      │
                 └──┬───────────────┬───────────────┬──────────────┘
                    ▼               ▼               ▼
              GStreamer-Elemente  PipeWire      Portale (Wayland)
              NDI: ndisrc/ndisink  Ton, Kamera   ScreenCast, RemoteDesktop
              OMT: omtsrc/omtsink  (Knoten)      (KVM über libei)
              (gemeinsam mit strom/lmix: SRC.10/11, OUT.6)
```

- Die Protokoll-Elemente (NDI und OMT als GStreamer-Elemente) sind dieselben,
  die lmix für SRC.10, SRC.11 und OUT.6 braucht. Das OMT-Element entsteht
  einmal und dient beiden (§6, T-E.3).
- Was dauerhaft laufen soll (Test Patterns auf einem Signal-Rechner, Audio
  Bridge, Router, Monitor als Bildschirm an der Wand), läuft ohne Oberfläche
  als Dienst mit systemd. Die Oberfläche ist ein Client wie in lmix (E.4).

### 2.2 NDI und OMT nebeneinander

Jedes Werkzeug zeigt beide Protokolle in einer Liste, mit Kennzeichen am
Namen. Wo ein Protokoll etwas nicht kann, ist die Bedienung dafür aus, mit
Hinweis warum.

| Merkmal | NDI | OMT |
|---|---|---|
| Finden | mDNS oder Discovery-Server, Gruppen | DNS-SD (mDNS) oder OMT-Discovery-Server, keine Gruppen |
| Bild | Full Bandwidth (SpeedHQ), HX (H.264/HEVC) | VMX (4:2:2, Intra), Qualität Niedrig/Mittel/Hoch auf Wunsch des Empfängers |
| Sparen | Low-Bandwidth-Proxy | Vorschaustrom 1/8 |
| Alpha, HDR | ja | ja (16 Bit P216/PA16) |
| Ton | bis viele Kanäle, Float | bis 32 Kanäle, Float, stumme Kanäle entfallen |
| Tally | Vorschau/Program | Vorschau/Program, alle Verbindungen zusammengefasst |
| PTZ | eingebaut | VISCA über IP (URL in Metadaten) oder VISCA in Metadaten |
| KVM | ja | nein (§6, T-E.4) |
| Weiterleiten | Empfänger auf andere Quelle umlenken | `setredirect` |
| Bibliothek | NDI-SDK, proprietär, nur zur Laufzeit | libomt/libvmx, MIT |

---

## 3. Funktionale Anforderungen

Priorität wie `LASTENHEFT.md`: **M** Muss, **S** Soll, **K** Kann, **L**
später (Entscheidung User 2026-10-28: Router, Access Manager, Bridge,
Remote), **X** ausgeschlossen (§5). **MS**: Meilenstein (§7). Stand: alle –
(neu); Bezug auf bestehende IDs in Klammern.

### 3.1 Gemeinsames (TGM)

| ID | Anforderung | Prio | MS |
|---|---|---|---|
| TGM.1 | Quellenliste für NDI und OMT zusammen: nach Rechner gruppiert, Kennzeichen des Protokolls, Suche, Vorschaubild beim Überfahren, manuell per Adresse hinzufügen (SRC.10) | M | T1 |
| TGM.2 | Discovery: mDNS und Discovery-Server je Protokoll, mehrere Server; Einstellung je Rechner, gemeinsam für alle Werkzeuge | M | T1 |
| TGM.3 | Fehlt die NDI-Laufzeit, sagt jedes Werkzeug das mit Weg zur Installation; OMT und alles andere laufen weiter | M | T1 |
| TGM.4 | Jedes Werkzeug auch ohne Oberfläche: Kommandozeile und Dienst (systemd-Unit), gleiche Optionen wie in der Oberfläche **(lmix)** | M | T1 |
| TGM.5 | API (HTTP/WS) für alles, was die Oberfläche kann; Companion-tauglich (API.9); Zugriffsschutz nach TGM.9 **(lmix)** | S | T2 |
| TGM.6 | Ein Werkzeug kann mehrfach laufen (zwei Monitore, drei Test Patterns), jedes mit eigenem Namen und eigener Einstellung | M | T1 |
| TGM.7 | Oberfläche aus Kante, de/en (NFA.11), Demo-Modus mit Demodaten für Screenshots (nur intern) | M | T1 |
| TGM.8 | Aus lmix heraus: Rechtsklick auf eine NDI/OMT-Quelle → „Open in Monitor“, „Analyze“ **(lmix)** | K | T2 |
| TGM.9 | Zugriffsschutz für API und Browser-Seiten: Voreinstellung nur Loopback (127.0.0.1, ::1); Freigabe ins LAN erst nach Einschalten und nur mit Passwort oder Token, nie ohne; Token widerrufbar. Gilt für lesende und steuernde Zugriffe; eine fremde Webseite im Browser darf die API nicht bedienen (Herkunft prüfen). Gilt ab dem ersten offenen Port (NFA.12) **(lmix)** | M | T1 |

### 3.2 Monitor (TMO)

| ID | Anforderung | Prio | MS |
|---|---|---|---|
| TMO.1 | Quelle wählen und mit Ton zeigen; Ton-Ausgang wählen, Pegel, stumm | M | T1 |
| TMO.2 | Fenster, Vollbild auf einem oder allen Bildschirmen, immer oben, ohne Rahmen; Fensterposition merken | M | T1 |
| TMO.3 | Alpha auf Schachbrett, Spiegeln; zweite Quelle als Bild im Bild oder mit Alpha darüber | S | T2 |
| TMO.4 | Hilfen: Mittelkreuz, Sicherheitsbereiche, 4:3- und 1:1-Maske, Pegelanzeige, Tally-Rahmen | M | T1 |
| TMO.5 | Modus geringste Latenz (ohne Bildtakt-Angleichung) und Proxy-Modus | S | T1 |
| TMO.6 | HDR (PQ/HLG) zeigen; Deinterlacing wählbar | S | T2 |
| TMO.7 | Die gezeigte Quelle erneut senden (unter eigenem Namen) | K | T2 |
| TMO.8 | PTZ: Schwenken, Neigen, Zoom, Fokus, Presets; Gamepad/Joystick über evdev (PER.2) | S | T2 |
| TMO.9 | Aufnahme der gezeigten Quelle (über TRC) | S | T2 |
| TMO.10 | Als Empfänger im Netz anmelden; Discovery kann die Quelle umstellen (TDI.4) | S | T2 |
| TMO.11 | Fernbedienung über Browser (Quelle wechseln, Hilfen), Link als QR-Code; Zugriffsschutz nach TGM.9, der QR-Link trägt ein Token | K | T2 |
| TMO.12 | Kiosk: startet beim Hochfahren ohne Desktop (DRM/KMS) mit fester Quelle, Rückfallbild bei Ausfall; tauglich für Raspberry Pi 5 **(lmix)** | S | T2 |
| TMO.13 | Werte der Quelle einblenden: Format, Bildrate, Datenrate, Aussetzer **(lmix)** | S | T1 |
| TMO.14 | Multiview: mehrere Quellen in einem Monitor, Raster 1, 2×2, 3×3, 4×4 oder frei; je Kachel Quelle wählbar, Ton von einer gewählten Kachel **(lmix)** | S | T2 |
| TMO.15 | Multiview: Kacheln empfangen standardmäßig den Proxy (NDI Low Bandwidth, OMT-Vorschaustrom), die vergrößerte Kachel den vollen Strom | S | T2 |
| TMO.16 | Multiview: je Kachel Name, Tally-Rahmen, Pegel, Warnung bei Signalverlust; Uhr | S | T2 |
| TMO.17 | Multiview als Quelle senden (für eine Bildschirmwand an einem anderen Rechner) | K | T3 |

### 3.3 Test Patterns (TTP)

| ID | Anforderung | Prio | MS |
|---|---|---|---|
| TTP.1 | Sendet beim Start sofort; Name, Auflösung (bis 2160p), Bildrate (NFA.8), Protokoll NDI, OMT oder beides | M | T1 |
| TTP.2 | Eigene Testbilder: Farbbalken (75 %/100 %), Graustufen, Raster, Kreis/Geometrie, Schärfe, Bewegung (Laufbalken, Zähler), Schwarz, Farbe **(eigene Gestaltung)** | M | T1 |
| TTP.3 | Eigenes Bild mit Alpha (PNG) als Testbild oder als Ebene darüber | S | T1 |
| TTP.4 | Testton 1 kHz in wählbarem Pegel (−18/−20 dBFS …), Kanal-Ansage oder Kanal-Pieps je Kanal zur Belegungsprüfung **(Kanal-Ansage: lmix)** | M | T1 |
| TTP.5 | HDR-Testbild (PQ/HLG) | K | T3 |
| TTP.6 | Lippensynchron-Test: Blitz und Klick im selben Bild, Gegenstück zur Messung in TAN.5 **(lmix)** | S | T2 |
| TTP.7 | Name, Uhrzeit und Bildzähler im Bild (erkennt eingefrorene Strecken) **(lmix)** | S | T1 |
| TTP.8 | Video-Datei in Schleife als Testsignal, mit Ton; echte Bewegung zeigt Kompressionsfehler, die ein Testbild nicht zeigt **(lmix)** | S | T2 |

### 3.4 Screen Capture (TSC)

| ID | Anforderung | Prio | MS |
|---|---|---|---|
| TSC.1 | Bildschirm, Fenster oder Bereich über das ScreenCast-Portal (Wayland und X11) **(Linux-Weg)** | M | T2 |
| TSC.2 | Bildrate wählbar, Mauszeiger an/aus, Größe nativ oder verkleinert | M | T2 |
| TSC.3 | Ton: Systemton, ein Programm oder ein Eingang (PipeWire-Knoten) mitsenden | S | T2 |
| TSC.4 | Kamera des Rechners zusätzlich als eigene Quelle mit eigenem Ton | K | T2 |
| TSC.5 | Fernbedienung (KVM): ein Empfänger steuert Maus und Tastatur, über das RemoteDesktop-Portal (libei), nur nach Freigabe am Rechner; nur NDI (T-E.4) | K | T3 |
| TSC.6 | Sparmodus: NDI HX (H.264/HEVC per GPU) bzw. OMT-Qualitätsstufe; bis 4K, hohe Bildraten | S | T2 |

### 3.5 Virtual Camera (TVC)

| ID | Anforderung | Prio | MS |
|---|---|---|---|
| TVC.1 | Eine Quelle als Kamera: als PipeWire-Kamera (Portal) und als v4l2loopback-Gerät, wenn das Modul da ist **(Linux-Weg)** | M | T2 |
| TVC.2 | Quelle aus dem Tray wählen, Vorschau beim Überfahren | S | T2 |
| TVC.3 | Ausgabeformat festlegen (480p/720p/1080p), bei fehlender Quelle ein Standbild | M | T2 |
| TVC.4 | Ton der Quelle als virtuelles Mikrofon (PipeWire-Quelle), Kanäle zusammenfassen, Pegel | S | T2 |

### 3.6 Discovery (TDI)

| ID | Anforderung | Prio | MS |
|---|---|---|---|
| TDI.1 | Alle Sender mit Rechner, Adresse, Format, Protokoll, Gruppen; alle Empfänger mit verbundener Quelle, Zustand, Empfangsart | M | T1 |
| TDI.2 | Discovery-Server für NDI und OMT als Dienst auf diesem Rechner starten, Adresse und Port wählen; Zustand der bekannten Server | S | T2 |
| TDI.3 | Fehlerbild erklären: Quelle per mDNS sichtbar, aber nicht verbindbar (Firewall, Ports NDI 5959 ff., OMT 6399–6600), mDNS blockiert, falsche Schnittstelle **(lmix)** | S | T2 |
| TDI.4 | Empfänger fernsteuern: verbundene Quelle umstellen (NDI über Discovery-Server, OMT über `setredirect` wo möglich) | K | T3 |
| TDI.5 | Firewall-Hilfe: nötige Regeln für firewalld/ufw anzeigen und auf Wunsch setzen **(lmix)** | K | T2 |

### 3.7 Analysis (TAN)

| ID | Anforderung | Prio | MS |
|---|---|---|---|
| TAN.1 | Je Quelle: Datenrate, Bildgröße, Bildtakt und Schwankung, verlorene Bilder, Formatwechsel, Fähigkeiten (PTZ, KVM, Aufnahme), Bittiefe | M | T2 |
| TAN.2 | Nur Bild, nur Ton oder beides; ohne Dekodierung, wo das Protokoll es erlaubt | S | T2 |
| TAN.3 | Verlauf als Diagramm (mit Achsen und Legende), Export als CSV | S | T2 |
| TAN.4 | Dauerüberwachung mehrerer Quellen mit Grenzwerten und Meldung; Messwerte für Prometheus **(lmix)** | K | T3 |
| TAN.5 | Laufzeit messen: Test Pattern TTP.6 senden, über eine Strecke zurück, Versatz Bild/Ton und Latenz anzeigen **(lmix)** | K | T3 |

### 3.8 Audio Bridge (TAU)

| ID | Anforderung | Prio | MS |
|---|---|---|---|
| TAU.1 | Eingang → Quelle: ein Gerät oder PipeWire-Knoten als Ton-Quelle senden; Name, Kanäle, Pegel in dB | M | T1 |
| TAU.2 | Quelle → Ausgang: eine Quelle auf einem Gerät oder Knoten abspielen | M | T1 |
| TAU.3 | Jede Netzquelle erscheint auf Wunsch als PipeWire-Knoten, jedes Programm kann sie aufnehmen; eine „Senke“ im Netz erscheint als PipeWire-Ausgang (Ersatz für das Audio-Direct-Plugin, für alle Programme statt nur für VST-Hosts) **(Linux-Weg)** | S | T2 |
| TAU.4 | Pufferlänge und Taktangleichung einstellbar; Aussetzer zählen | S | T2 |

### 3.9 Recorder (TRC)

| ID | Anforderung | Prio | MS |
|---|---|---|---|
| TRC.1 | Eine Quelle ohne Neukodierung aufnehmen (NDI im Original, OMT als VMX), Ton als Float (MCR.2) | M | T2 |
| TRC.2 | Mehrere Quellen gleichzeitig, gemeinsamer Start und Stopp, gemeinsamer Zeitcode | S | T2 |
| TRC.3 | Neue Datei ohne Bildverlust (Schnitt), automatisch bei Formatwechsel | S | T2 |
| TRC.4 | Absturzfest: ein Abbruch hinterlässt eine lesbare Datei (fragmentiertes MP4/MKV statt MOV-Index am Ende) **(lmix)** | M | T2 |
| TRC.5 | Steuerbar über API und Kommandozeile; Zustand mit Bildzahl, Zeitcode, Pegel | M | T2 |
| TRC.6 | Proxy-Datei (klein, H.264) neben der Originalaufnahme **(lmix)** | K | T3 |

### 3.10 Anbindung an andere Programme (TPL)

| ID | Anforderung | Prio | MS |
|---|---|---|---|
| TPL.1 | VLC: Ausgabemodul NDI/OMT (jede VLC-Instanz eine Quelle) | K | T3 |
| TPL.2 | Schnittprogramme unter Linux (Kdenlive/MLT): Zeitleiste als Quelle senden | K | T3 |
| TPL.3 | OBS: NDI über DistroAV (vorhanden); OMT-Plugin für Linux bauen und als Paket anbieten | K | T3 |
| TPL.4 | Ton-Plugins (LV2/VST3/CLAP) für Ein- und Ausgang, wenn TAU.3 nicht reicht | K | T3 |

### 3.11 Später (TLA)

Auf Wunsch des Users (2026-10-28) aufgenommen, aber zurückgestellt.

| ID | Anforderung | Prio |
|---|---|---|
| TLA.1 | **Router**: bis 64 virtuelle Ziele × beliebige Quellen; ein Ziel ist eine Quelle mit festem Namen, die auf eine echte umleitet (kein Bild läuft durch); Tasten mit Namen und Farbe, Presets, Vorschau; steuerbar über API, Companion, Tally zurück | L |
| TLA.2 | **Access Manager**: Sende- und Empfangsgruppen je Rechner, externe Quellen per IP, Netzwerkkarte, Multicast-Bereiche, Discovery-Server; schreibt die Konfigurationsdatei des NDI-SDK und `~/.OMT/settings.xml` | L |
| TLA.3 | **Bridge**: zwei Netze über WAN verbinden (Gastgeber, Beitreten, lokal), verschlüsselt, auf Wunsch umkodiert (H.264/HEVC, Alpha, HDR), Puffer, Statistik, Verbindungstest; für OMT über SRT/WebRTC statt eigenem Protokoll **(OMT-Weg: lmix)** | L |
| TLA.4 | **Remote**: Link für einen Gast, Kamera oder Bildschirm aus dem Browser (WHIP) wird zur Quelle; ersetzt auch die Handy-Apps (§5) | L |

### 3.12 Converter (TCV) (lmix)

Aus den Vorschlägen übernommen (User 2026-10-28).

| ID | Anforderung | Prio | MS |
|---|---|---|---|
| TCV.1 | NDI ↔ OMT in beide Richtungen, Name, Ton und Tally gehen mit; Alpha bleibt erhalten | S | T2 |
| TCV.2 | NDI/OMT → SRT, RTMP, WHIP; SRT, RTMP-Pull, WHEP, RTSP → NDI/OMT | S | T2 |
| TCV.3 | DeckLink-SDI/HDMI → NDI/OMT und zurück (Hardware-Wandler in Software); Ton bis 16 Kanäle | S | T2 |
| TCV.4 | V4L2-Kamera, Capture-Karte, PipeWire-Kamera → NDI/OMT | S | T2 |
| TCV.5 | Viele Wandlungen gleichzeitig im Dienst, je mit Zustand, Datenrate, Neustart bei Ausfall | S | T2 |
| TCV.6 | Skalieren und Bildrate angleichen auf Wunsch (z. B. 4K-Kamera → 1080p-Quelle) | K | T3 |

### 3.13 Scopes (TSP) (lmix)

Aus den Vorschlägen übernommen (User 2026-10-28).

| ID | Anforderung | Prio | MS |
|---|---|---|---|
| TSP.1 | Waveform (Luma, RGB-Parade), Vektorskop, Histogramm einer Quelle, mit Skalen und Grenzlinien (Legal-Bereich) | S | T3 |
| TSP.2 | Lautheit nach EBU R128 (Momentan, Kurzzeit, integriert, LRA, True Peak), Pegel je Kanal, Phasenkorrelation | S | T3 |
| TSP.3 | Neben dem Bild im Monitor oder als eigene Ansicht; mehrere Quellen nacheinander wählbar | S | T3 |
| TSP.4 | Lautheitsmessung über eine Sendung protokollieren (CSV) | K | T3 |

### 3.14 Web Viewer (TWV) (lmix)

Aus den Vorschlägen übernommen (User 2026-10-28). Der Dienst auf einem
Rechner empfängt Netzquellen und gibt sie als WebRTC an Browser auf
anderen Geräten weiter: ohne Installation, über VPN und andere Netze
(mDNS reicht nicht über Router), mit wenig Bandbreite.

| ID | Anforderung | Prio | MS |
|---|---|---|---|
| TWV.1 | Seite im Browser: Liste der Quellen, die der Dienst sieht; eine Quelle wählen und mit Ton ansehen (WHEP) | S | T2 |
| TWV.2 | Mehrere Zuschauer derselben Quelle teilen eine Kodierung; eine Quelle wird nur kodiert, solange jemand zusieht | S | T2 |
| TWV.3 | Kodierung per GPU, wo vorhanden; Auflösung und Datenrate je Quelle begrenzbar | S | T2 |
| TWV.4 | Tally und Name der Quelle auf der Seite | K | T3 |
| TWV.5 | Zugang nach TGM.9: Freigabe ins LAN nur mit Passwort oder Link mit Token | S | T2 |
| TWV.6 | Mehrere Quellen als Raster auf der Seite (wie TMO.14, mit Proxy) | K | T3 |

---

## 4. Nichtfunktionale Anforderungen (TNF)

| ID | Anforderung | Prio |
|---|---|---|
| TNF.1 | Plattform wie NFA.1; zusätzlich ARM64 (Raspberry Pi 5) für Monitor, Test Patterns, Audio Bridge und Discovery-Server | M |
| TNF.2 | Leicht: ein Werkzeug startet in unter 1 s und braucht kein lmix-core und kein strom | M |
| TNF.3 | Lizenz NFA.9: NDI-SDK nur zur Laufzeit, nie im Repo oder Paket; OMT (MIT) darf mit | M |
| TNF.4 | Dauerlauf: Monitor, Test Patterns und Audio Bridge 48 h ohne Drift und Speicherzuwachs | M |
| TNF.5 | Latenz: Monitor ≤ 2 Bilder über der Protokoll-Latenz; Audio Bridge mit Puffer ab 20 ms einstellbar | S |
| TNF.6 | Robust: Quelle fällt aus → Rückfallbild und Wiederverbinden; Netzwechsel ohne Neustart | M |
| TNF.7 | Prüfbarkeit wie NFA.13: Test Patterns → Monitor (Kennwerte TMO.13, ab T2 Analysis) als automatischer Kreistest für beide Protokolle | M |
| TNF.8 | Pakete: Flatpak und Distro-Pakete; Dienste als systemd-User- und System-Units | S |

---

## 5. Bewusst ausgeschlossen (TX)

| Was | Grund |
|---|---|
| Windows und macOS | Dort gibt es die NDI Tools; Fokus Linux (S-E.7) |
| Plugins für Premiere Pro, After Effects, Final Cut Pro | Nicht unter Linux; Ersatz TPL.2 |
| Eigene Handy-Apps (Kamera, Bildschirm) | Ersatz über den Browser (TLA.4, TCV.2 mit WHIP) |
| Tally-Anzeige, PTZ-Pult | Aufgabe von lmix (Web-Seite Tally WEB.3, Tally-Geräte PER.1, PTZ PER.2); User 2026-10-28 |
| Player (Datei als Quelle) | Zulieferung macht lmix; Testsignal aus Datei in Test Patterns (TTP.8); User 2026-10-28 |
| Graphics (HTML/Titel als Quelle) | Aufgabe einer zweiten lmix-Instanz; User 2026-10-28 |
| Delay (Quelle verzögert neu senden) | Gehört in lmix; User 2026-10-28 |
| Support Bundle | Vorerst nicht nötig; User 2026-10-28 |
| Eigene Umsetzung des NDI-Protokolls | Proprietär; nur über das SDK (TCR.2) |
| KVM für OMT über eigene Metadaten | Kein Standard in OMT; User 2026-10-28 (T-E.4) |

---

## 6. Entscheidungen

### 6.1 Entschieden (User 2026-10-28)

| # | Frage | Entscheidung |
|---|---|---|
| T-E.0 | Umfang | Alle NDI Tools für NDI und OMT; Router, Access Manager, Bridge, Remote als „später“ (TLA); Name des Pakets „lmix tools“ |
| T-E.1 | Ein Programm oder mehrere | **Eine Codebasis, beides**: ein Programm `lmix-tools` mit Seitenleiste wie lmix (Übersicht aller laufenden Werkzeuge); jede Ansicht auch einzeln (`lmix-tools monitor --source … --fullscreen`), mehrfach (TGM.6) und ohne Oberfläche als Dienst (TGM.4); Desktop-Einträge je Werkzeug. Grund: Monitore und Test Patterns laufen oft einzeln und mehrfach, an Wand und Kiosk; die Übersicht hilft am Arbeitsplatz |
| T-E.2 | Verhältnis zu lmix | Leichtgewichtig, **ohne lmix-core und ohne strom** (TNF.2); so viel Code wie sinnvoll gemeinsam mit lmix (§6.3). Aus lmix heraus aufrufbar (TGM.8) |
| T-E.3 | Engine | GStreamer direkt: NDI über `ndisrc`/`ndisink` (gst-plugins-rs), OMT über ein eigenes Element `omtsrc`/`omtsink` (§6.3) |
| T-E.5 | NDI-SDK und Marken | SDK-Nutzung in Software ist in Ordnung (wie DistroAV für OBS); Laufzeit nicht mitliefern; Markenhinweis in README und Über-Dialog; englische Namen, auch wenn einige wie in den NDI Tools heißen (TCR.3) |
| T-E.6 | Vorschläge aus der Analyse | Multiview als Option des Monitors (TMO.14–17); Converter, Scopes, Web Viewer als eigene Werkzeuge (§3.12–3.14); Video-Schleife in Test Patterns (TTP.8); Player, Graphics, Delay, Support Bundle nicht (§5); Tally, PTZ, Delay und Graphics gehören zu lmix |
| T-E.4 | KVM über OMT | Ausgeschlossen (TSC.5 nur NDI, §5) |
| T-E.8 | Gemeinsamer Code und Programme | Wie §6.3: gemeinsame Teile mit lmix, zwei Programme aus einer Codebasis (`lmix-toolsd` ohne Qt, `lmix-tools` mit Oberfläche) |
| T-E.7 | Repo | Eigenes Repo `lmix-tools` (Gitea, Spiegel auf GitHub); CI, Review und Regeln wie lmix |

### 6.2 Offen

| # | Frage | Vorschlag |
|---|---|---|
| T-E.9 | NDI im Original aufnehmen (TRC.1), NDI HX senden (TSC.6) und NDI in 16 Bit empfangen (TMO.6) und senden (TTP.5): `ndisrc`/`ndisink` können es heute nicht. Den Originalstrom gibt nur das Advanced SDK heraus, mit eigenen Lizenzbedingungen; HX-Senden und 16 Bit fehlen den Elementen selbst. Vor T2 zu entscheiden: einschränken, die Elemente erweitern oder das Advanced SDK nehmen | Für NDI einschränken (Aufnahme neu kodiert, kein HX-Senden, kein HDR); OMT kann alles außer HX. User 2026-12-22: vor T2 zuerst die Lizenz des Advanced SDK prüfen und mit Kosten und Pflichten vorlegen |

### 6.3 Gemeinsamer Code mit lmix und Programme (T-E.8)

Leitlinie: was beide brauchen, entsteht einmal, und zwar dort, wo es ohne
den anderen lebt. lmix tools ist das kleinere Projekt und hängt von nichts
in lmix ab; lmix nimmt die gemeinsamen Teile von hier.

```
 lmix-tools (dieses Repo, Cargo-Workspace)
 ├─ gst-omt            GStreamer-Plugin: omtsrc, omtsink, Geräteanbieter
 │                     (Discovery). lmix/strom laden es zur Laufzeit über
 │                     GST_PLUGIN_PATH, ohne Code-Abhängigkeit (SRC.11, OUT.6)
 ├─ lmix-netsource     Quellen im Netz (NDI + OMT): finden, Namen, Gruppen,
 │                     Fähigkeiten; über GstDeviceMonitor. lmix-core nutzt es
 │                     für die Quellenauswahl (SRC.10) als git-Abhängigkeit
 ├─ lmix-media-qt      Rust + QML (cxx-qt): Videofläche (qml6glsink), Pegel,
 │                     Quellenauswahl. Heute in lmix console-qt
 │                     (LiveView.qml, bridge.rs) und im Monitor (lmix-tools);
 │                     entsteht, sobald lmix die Teile von hier nimmt
 ├─ lmix-tools-core    Werkzeuge ohne Oberfläche: Pipelines, Dienst-API
 ├─ lmix-toolsd        Programm ohne Qt: Dienst, Kommandozeile, Kiosk-Monitor
 │                     (Bild direkt über KMS/GL), Weboberfläche
 └─ lmix-tools         Programm mit Oberfläche (Qt Quick, Kante): Ansichten,
                       spricht mit lmix-toolsd oder startet Werkzeuge selbst
 Kante                 alles Allgemeine der Oberfläche (Knöpfe, Meter, Stil)
```

- **GStreamer-Elemente** sind die natürliche Grenze: ein Plugin wird von
  strom wie von lmix tools geladen, ohne dass einer den anderen baut.
- **Rust-Crates** für Logik ohne Oberfläche (Quellen finden, Tally,
  PTZ/VISCA), als git-Abhängigkeit mit fester Revision in lmix.
- **QML-Bausteine**: Allgemeines nach Kante (Regel `RULES.md`);
  Medienspezifisches (Videofläche, Quellenauswahl) in `lmix-media-qt`.
- Teile von lmix ziehen erst um, wenn lmix tools sie braucht, je in einem
  PR in beiden Repos (lmix stellt im selben Zug um).
- **Zwei Programme** (TNF.2): was dauerhaft läuft (Test Patterns, Audio
  Bridge, Converter, Recorder, Web Viewer, Kiosk-Monitor), läuft in
  `lmix-toolsd` ohne Qt, als reiner GStreamer-Prozess. Die Oberfläche
  `lmix-tools` lädt Qt nur dort, wo jemand vor dem Bildschirm sitzt.
- Erwarteter Bedarf (Schätzung, in T1 messen): `lmix-toolsd` je Werkzeug
  etwa 20–50 MB Speicher, `lmix-tools` mit Qt Quick/Kirigami etwa
  80–150 MB, Start unter 1 s. Die Last hängt fast nur am Dekodieren; NDI HX
  (H.264) auf dem Raspberry Pi 5 ist eng (kein H.264-Decoder in Hardware).

---

## 7. Meilensteine

### T1 — Sehen und Senden

Discovery (Liste), Monitor mit Hilfen und Kennwerten, Test Patterns mit
Testton, Audio Bridge, alles für NDI und OMT; das OMT-Element. Abnahme:
Test Patterns auf Rechner A (NDI und OMT) → Monitor auf Rechner B zeigt
beide mit Ton, seine Kennwerte (TMO.13) zeigen keine Aussetzer über 1 h; derselbe Test als
automatischer Kreistest (TNF.7) und gegen vMix 29 (OMT) bzw. ein
NDI-Gerät (Hardware-Abnahme).

### T2 — Arbeitsplatz

Screen Capture, Virtual Camera, Recorder, Analysis, Monitor mit PTZ,
Kiosk, Fernbedienung und Multiview, Discovery-Server, API, Converter,
Web Viewer.

### T3 — Erweiterungen

KVM, HDR, Scopes, Anbindungen (TPL).

### Später

Router, Access Manager, Bridge, Remote (§3.11).

---

## 8. Quellen

`LASTENHEFT-QUELLEN.md`.

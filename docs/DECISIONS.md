# Entscheidungen

## 2026-10-28: Umfang, ein Programm, eigenes Repo

Kontext: Unter Linux fehlen die NDI Tools, und für OMT gibt es keinen
Betrachter. Der User wünscht ein Lastenheft nach dem Vorbild der NDI Tools
für NDI und OMT.

Optionen: getrennte Programme je Werkzeug, ein Programm mit Ansichten, eine
Seite in lmix.

Entscheidung (User): eine Codebasis, ein Programm mit Ansichten, jede auch
einzeln und als Dienst; leichtgewichtig ohne lmix-core; so viel Code wie
sinnvoll gemeinsam mit lmix; eigenes Repo. NDI-SDK-Nutzung ist in Ordnung.
Englische Namen der Werkzeuge. Router, Access Manager, Bridge und Remote
später. Einzelheiten: `LASTENHEFT.md` §6.

## 2026-10-28: Vorschläge aus der Analyse

Entscheidung (User): Multiview wird eine Option des Monitors. Converter,
Scopes und Web Viewer werden eigene Werkzeuge. Player entfällt; Test
Patterns spielt dafür auch ein Video in Schleife. Tally, PTZ, Delay und
Graphics sind Aufgaben von lmix (Graphics über eine zweite
lmix-Instanz). Support Bundle vorerst nicht. Einzelheiten:
`LASTENHEFT.md` §3.12–3.14, §5, T-E.6.

## 2026-12-22: OMT über die offizielle Bibliothek

Kontext: `omtsrc` und `omtsink` (T-E.3) brauchen das OMT-Protokoll und den
Codec VMX.

Optionen: `libomt` (C-Schnittstelle, offiziell, MIT, aus .NET vorab
übersetzt), das Protokoll selbst in Rust, ein Rust-Crate der Community.

Umsetzung: `libomt`, zur Laufzeit geladen. Es ist dieselbe Umsetzung, die
vMix spricht, und ohne sie laufen Plugin und Werkzeuge weiter. Fertige
Linux-Dateien gibt es nicht; `scripts/build-libomt.sh` baut festgelegte
Fassungen aus den offiziellen Repos. Zum Bauen braucht es das .NET-10-SDK,
zum Laufen nichts von .NET.

Eigenheiten von `libomt` 1.0.0.22, auf die der Code Rücksicht nimmt:

- Ohne laufenden Avahi-Dienst bricht es den ganzen Prozess ab. Das Plugin
  fragt vorher und meldet stattdessen einen Fehler.
- Es braucht IPv6-Sockets, auch für IPv4.
- Es schreibt von sich aus je Prozess eine Logdatei nach `~/.OMT/logs`; das
  Plugin leitet das Log nach GStreamer (`GST_DEBUG=omt:4`).
- Scheitert die Anmeldung einer Quelle im Netz, steht das nur in seinem
  Log. `omtsink` liest dort mit und meldet einen Fehler, ebenso bei einem
  zu langen Namen und einem, den der Prozess schon sendet.
- Lehnt `omtsink` einen Namen ab, den ein anderes Programm sendet, kann
  dessen Quelle aus der eigenen Suche fallen, bis das Programm neu
  startet: `libomt` streicht beim Schließen den Eintrag gleichen Namens.
  Der andere Sender läuft weiter (Grenze, dem Projekt noch zu melden).
- Startet Avahi neu, meldet es seine Quellen nicht wieder an und findet
  keine neuen; bestehende Verbindungen laufen weiter. Dagegen hilft nur ein
  Neustart des Programms (Grenze, dem Projekt noch zu melden).
- Quellen lassen sich nicht nach Halbbildern fragen; Interlaced gilt als
  „oberes Halbbild zuerst“.

## 2026-12-22: Tongeräte über PulseAudio-Elemente

- Geräte öffnen `pulsesrc` und `pulsesink`, also die PulseAudio-Seite von PipeWire, nicht
  `pipewiresrc` und `pipewiresink`. Letztere verloren in den Tests Ton: die Senke unter Last (1.0
  und 1.6), die Quelle (1.6) in manchen Läufen jeden dritten Block, bis sie neu startete.
- Preis: höchstens 18 Kanäle je Eingang, mehr nimmt die PulseAudio-Seite mit GStreamers Plätzen
  nicht an.
- Kanäle werden nicht gemischt (`stream.dont-remix`): Kanal 1 eines Interfaces bleibt Kanal 1.
  PipeWire verbindet nach Platz, wo ein Gerät Plätze nennt (`FL FR RL RR`); die Brücke fragt genau
  diese an und stellt danach die Reihenfolge des Geräts wieder her. Stehen Kanäle ohne Platz davor
  (`AUX0 AUX1 FL FR`), vertauscht PipeWire sie unvermeidlich; die Brücke lehnt so ein Gerät ab und
  nennt das Profil „Pro Audio“, das nur Nummern hat.
- Verschwindet das Gerät, endet die Ton-Brücke mit einem Fehler, auch wenn sie das vom System
  bevorzugte genommen hat; PipeWire setzte sonst ein anderes Mikrofon ein. Der Monitor zieht um,
  denn das Bild soll weiterlaufen, ebenso `audio play` ohne `--output`. Endet der Tondienst selbst,
  verbindet sich der Monitor neu (rund 2 s ohne Bild) und nimmt den bevorzugten Ausgang des Systems,
  wenn der gewählte nicht aufgeht; zum gewählten zurück geht es mit der nächsten Verbindung.
  Bekannte Grenze: Fehlt PipeWire dann noch ganz, bleibt der Ton bis dahin weg, ohne Hinweis im
  Fenster.

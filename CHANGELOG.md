# Changelog

Alle nennenswerten Änderungen. Format nach [Keep a Changelog](https://keepachangelog.com/de/1.1.0/),
Versionen nach [Semantic Versioning](https://semver.org/lang/de/).

## [0.4.0] – 2026-12-09

### Neu
- **Dockingstation-Seite** (Windows): zeigt angesteckte Docks und USB-Hubs mit Slot, Laden
  (Richtung, Leistung, EPR), Monitoren (Auflösung, Bildrate, Anschluss), Netzwerk
  (Link-Geschwindigkeit, IPv4, MAC), allen USB-Geräten mit Geschwindigkeit und dem Treiber
  jedes Geräts. Erkennt Thunderbolt-/USB4-Docks, USB-C-Docks und DisplayLink. Hinweise bei
  Treiberproblemen, langsamem Netzwerk, USB-3-Geräten im USB-2-Modus und Docks, die den
  Laptop nicht laden. „Bericht kopieren“ liefert einen Textbericht ohne MAC, IP und
  Seriennummern. Die Seite liest nur, solange sie offen ist. CLI: `fw-ams dock`
- **PD neu aushandeln** (experimentell, Ports & Karten, nur mit Zusatzfunktionen): setzt den
  PD-Controller eines USB-C-Ports zurück, damit Netzteil oder Dock den Vertrag neu aushandeln –
  wie Ab- und Anstecken. Ein Controller bedient zwei Ports, der Dialog nennt den mit
  betroffenen Nachbarport. Gesperrt, wenn der Laptop über diesen Controller versorgt wird und
  der Akku unter 20 % hat. Danach zeigt die Seite den neuen Vertrag (#8)
- **Leistung aufgeschlüsselt** in der Akku-Karte der Übersicht: APU, Ladeleistung in den Akku
  und Gesamt; im Akkubetrieb zusätzlich der Rest (Display, RAM, SSD, WLAN). Nur Messwerte: Die
  tatsächliche Eingangsleistung vom Netzteil misst der EC nicht (nur der Vertrag ist bekannt),
  das Display hat keinen eigenen Sensor. APU-Wert mit Zusatzfunktionen und Hilfsdienst

### Behoben
- „Einmalig auf 100 % laden“ hörte weiterhin am Ladelimit auf: Der EC löscht die Freigabe nicht
  nur beim Setzen, sondern auch bei jedem **Lesen** des Ladelimits – und fw-ams las es alle 2 s.
  Solange voll geladen wird, liest fw-ams das Limit jetzt nicht mehr, sendet die Freigabe
  zusätzlich alle 30 s erneut, und der Vorgang lässt sich abbrechen. Übersicht und
  Schnellansicht zeigen „einmalig bis 100 %“ und die Zeit bis voll (#5)
- Falsche Meldung „Akku kritisch – nur noch 0 %“ konnte weiterhin auftreten, wenn die
  Fehlmessung direkt nach dem Standby kam (dann gibt es keinen Vergleichswert). Akku-Warnungen
  und der automatische Sparmodus brauchen jetzt zwei Messungen in Folge unter der Schwelle (#6)
- Windows-Energiemodus ließ sich scheinbar nicht umschalten, wenn Windows-Energiesparen an ist
  (hält „Beste Energieeffizienz“, auch am Netzteil). fw-ams zeigt das jetzt an und erklärt es

## [0.3.0] – 2026-12-03

### Neu
- **Englische Oberfläche:** fw-ams gibt es jetzt auf Deutsch und Englisch – Oberfläche,
  Schnellansicht, Tray-Menü, Benachrichtigungen, Kartennamen und Hinweise, Fehlermeldungen,
  Rücksetz-Bericht und das Ereignisprotokoll des Tuners. Standard ist die Sprache des
  Betriebssystems (Deutsch bei deutschem Gebietsschema, sonst Englisch); umstellbar unter
  Einstellungen → Darstellung → Sprache. Zahlen, Uhrzeiten und Dezimaleingaben folgen der Sprache.
  Den Installer gibt es ebenfalls auf Deutsch und Englisch, die README zusätzlich auf Englisch.

### Geändert
- Live-Diagramme skalieren die y-Achse nach den angezeigten Werten: Temperatur und Takt beginnen
  nicht mehr bei 0, runde Schrittweiten statt Sprüngen auf 200 °C, weit entfernte Limits
  (z. B. Fast-Limit bei wenig Last) stauchen die Kurven nicht mehr, sie werden abgeschnitten (#7)

### Behoben
- „Einmalig auf 100 % laden“ wirkte nicht: fw-ams schrieb das Ladelimit beim Einstecken des
  Ladegeräts, nach dem Standby oder bei vermeintlicher Abweichung neu und löschte damit die
  Freigabe im EC. Jetzt bleibt das Limit unangetastet, bis der Akku voll ist (spätestens 12 h);
  nach Ab-/Anstecken oder Standby wird die Freigabe erneut gesendet (#5)
- Falsche Meldung „Akku kritisch – nur noch 0 %“, obwohl der Akku z. B. bei 60 % stand: Einzelne
  Fehlmessungen von EC oder Windows (0 mAh, Akku kurz weg) werden jetzt verworfen und durch den
  letzten gültigen Wert ersetzt; erst eine dauerhafte Änderung zählt (#6)

## [0.2.0] – 2026-11-12

### Neu
- Seite „System“ zeigt Betriebssystem (Windows-Edition, Version, Build bzw. Linux-Distribution
  und Kernel) und die fw-ams-Version (#2)

### Behoben
- Live-Diagramme zeigen einen festen Zeitraum statt einer festen Anzahl Messpunkte; Lücken
  (z. B. Ruhezustand) werden nicht mehr überbrückt. Zeitraum wählbar: 1, 5, 10 oder 30 min (#1)
- Linux ohne root: Framework-Laptops wurden nicht erkannt (Modell, BIOS, EC-Zugriff fehlten), weil
  die SMBIOS-Tabelle nur für root lesbar ist. Die Angaben kommen jetzt aus `/sys/class/dmi/id` (#3)
- Nach längerem Standby blieb die App ohne EC-Daten hängen, bis sie neu gestartet wurde, und
  das Ladelimit wurde nicht mehr gesetzt. Ursache war ein Fehler in `framework_lib`: ein einziger
  fehlgeschlagener Treiberaufruf legte den EC-Zugriff bis zum Neustart lahm. Jetzt verbindet sich
  fw-ams neu, erkennt das Aufwachen und setzt Ladelimit und Ladestrom erneut; meldet der EC ein
  anderes Ladelimit als eingestellt, wird es neu geschrieben (#4)

## [0.1.0] – 2026-10-20

Erste öffentliche Version.

### Überwachung
- Akku: Ladestand, Leistung, Restlaufzeit, Gesundheit, Ladezyklen, Temperatur
- USB-C Power Delivery je Port: Rolle, Spannung, Strom, Leistung, EPR, DisplayPort Alt Mode
- Expansion Cards je Slot mit Draufsicht, Slot-Fähigkeiten und Hinweisen; Kartengedächtnis für
  passive USB-A/USB-C-Karten, die sich nicht melden
- Thermik: Sensoren, Lüfter, Drosselung
- Tray-Schnellansicht beim Überfahren des Symbols (Linux: über das Tray-Menü)
- Benachrichtigungen: Akku fast leer/kritisch, Ladelimit, schwaches Ladegerät, Drosselung,
  hohe Temperatur, Kartenwechsel
- Hell/Dunkel/System, Autostart

### Erweiterte Funktionen (Windows, abschaltbar)
- Ladelimit und Ladestrom über den Embedded Controller, „einmalig voll laden“
- Automatischer Energiesparmodus bei niedrigem Akku
- CPU-Tuning für Ryzen AI 300 und Ryzen AI Max über den Hilfsdienst und PawnIO: Powerlimits,
  Tctl, Curve Optimizer (mit Absturzschutz), max. Takt, Boost, EPP – je Netzteil, Akku, Sparmodus
- Live-Analyse der letzten 10 Minuten
- Vollständiges Zurücksetzen: Erweiterte Funktionen aus, Werkseinstellungen und Deinstallation
  stellen alle Originalwerte wieder her

[0.4.0]: https://github.com/M-0-K/fw-ams/releases/tag/v0.4.0
[0.3.0]: https://github.com/M-0-K/fw-ams/releases/tag/v0.3.0
[0.2.0]: https://github.com/M-0-K/fw-ams/releases/tag/v0.2.0
[0.1.0]: https://github.com/M-0-K/fw-ams/releases/tag/v0.1.0

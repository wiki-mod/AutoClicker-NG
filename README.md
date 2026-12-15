# AutoClicker NG

Rust-Autoclicker mit deutscher und englischer Desktop-Oberfläche für Windows 10 und 11. Die Sprache lässt sich über **Optionen** wechseln.

## Projektstruktur

`AutoClicker-NG.rs` startet die passende Plattform. In `shared/` liegen das Aktionsmodell, der Skriptparser, die Zeiteinheiten und die Ablaufplanung. In `win/` liegen die Windows-Oberfläche und die Anbindung für Maus, Tastatur und Windows-Einstellungen. `lin/` enthält den Linux-Einstieg. Die Desktop-Anbindungen für X11 und Wayland sind geplant.

## Makros aufnehmen und abspielen

1. Im Tab **Skript** **Aufnehmen** oder **F8** drücken und bei Bedarf zum Zielfenster wechseln. Die Aktionen erscheinen während der Aufnahme im Editor. Die Aufnahme erfasst Maustasten, Mausrad und Tastatureingaben. Mit **Mausbewegungen aufnehmen** werden auch Bewegungen ohne Klick erfasst.
2. **F10** drücken, um die Aufnahme zu beenden.
3. Für mehrere Durchläufe **Schleife** aktivieren und die Anzahl eingeben. **Endlos** wiederholt das Skript bis zum Stopp. Mit **Verzögerung ändern** kannst du die Wartezeit vor jeder Aktion auf denselben Wert in Millisekunden setzen.
4. Zum Abspielen das Zielfenster fokussieren und **F9** drücken. **F10** bricht die Wiedergabe ab.
5. Mit **Speichern** und **Öffnen** lassen sich Makros als `.acng`-Dateien ablegen und wieder laden. Die Datei enthält die aufgezeichneten Tastencodes und Bildschirmkoordinaten.

## Skriptkürzel und Optionen

Unter **Tastenkürzel** wählst du die Belegung für Aufnahme, Wiedergabe, Stopp, Skript leeren, Cursoraufnahme, Schleife und direkte Mausklicks aus Dropdowns. Die Standardbelegung für Aufnahme, Wiedergabe und Stopp ist F8, F9 und F10. Unten im Dialog stellst du die Standardverzögerung ein.

Unter **Skriptkürzel** (**Auto Run Keys**) bis zu zehn gespeicherte Skripte mit **Strg+Umschalt** und einer Ziffer oder einem Buchstaben verbinden. Das Kürzel startet die zugewiesene Datei auch im Hintergrund, solange AutoClicker NG läuft. Der aktuelle Inhalt des Editors bleibt dabei erhalten.

Unter **Optionen** lassen sich Sprache, Start bei der Windows-Anmeldung und die Dateizuordnung für `.acng` ändern. Mit aktivierter Rückfrage wird ein über die Dateizuordnung geöffnetes Skript erst nach Bestätigung ausgeführt.

## Skripttext bearbeiten

Das Skriptfeld ist ein mehrzeiliger Editor. Beim Abspielen wird der aktuelle Text eingelesen. Leerzeilen und Kommentare mit `#` oder `//` sind erlaubt. Kommentare können auf einer eigenen Zeile oder hinter einer Aktion stehen. Bei einem Syntaxfehler meldet die Wiedergabe die betreffende Zeile. Öffnen und Speichern erhalten auch Kommentare und Entwürfe.

```text
AutoClicker NG Skript
# Die Taste W nach 100 Millisekunden drücken und 65 Millisekunden später loslassen
keyd,                  W,             100
keyu,                  W,              65  // W loslassen
# Linksklick bei X=300, Y=200 nach einer Sekunde
Linkstaste drücken,    X=300, Y=200,    1,s
Linkstaste loslassen,  X=300, Y=200,   30
```

`keyd` drückt die Taste, `keyu` lässt sie los. Der letzte Zahlenwert ist die Wartezeit vor der jeweiligen Aktion. Die Kopfzeile ist optional. Der Editor kann deutsche und englische Aktionsnamen abspielen. Beim Öffnen älterer `.acng`-Dateien werden deren Aktionszeilen lesbar angezeigt. Die Datei selbst wird beim Speichern aktualisiert.

Im Skript, im Feld **Verzögerung ändern** und beim **Klickintervall** gilt eine Zahl ohne Einheit als Millisekunden. Mit Komma kannst du die Einheit angeben, etwa `38,ms`, `39,s`, `1,m` oder `1,h`.

## Intervallklicks

Der Tab **Autoklicker** enthält den Klickmodus. Ziehe am Fensterrand, um das Hauptfenster zu vergrößern. Im Tab **Skript** wächst der Editor mit.

1. Klickintervall, Maustaste und Einfach- oder Doppelklick wählen.
2. Die Anzahl der Wiederholungen eingeben. Bei einem Doppelklick zählt jedes Paar als eine Wiederholung. Mit **Endlos** oder dem Wert `0` läuft der Autoclicker bis zum Stopp.
3. Für eine feste Position den Zeiger über das Ziel bewegen und **F7** drücken oder die X- und Y-Koordinaten von Hand eingeben und **Feste Klickposition** aktivieren. Andernfalls klickt der Autoclicker jeweils an der aktuellen Mausposition.
4. Die **globale Klicktaste** auswählen. Standardmäßig ist das **F6**. Im Modus **Halten** klickt die Taste sofort einmal und wiederholt den Klick im gewählten Intervall, solange sie gehalten wird. Im Modus **Umschalten** beginnt und endet die Klickfolge mit einem Tastendruck. Mit **Aus** bleibt die Bedienung über die Schaltflächen verfügbar.

Das kleinste einstellbare Intervall beträgt 10 ms. Der tatsächliche Abstand hängt vom Windows-Timer und der Systemlast ab.

## Unter Windows bauen

Vorausgesetzt werden Rust mit der Windows-MSVC-Toolchain, die Visual Studio Build Tools mit der C++-Desktop-Workload und `sccache` im PATH. Falls `sccache` fehlt, zuerst `cargo install sccache --locked` ausführen. Cargo verwendet den Wrapper automatisch über `.cargo/config.toml`. Falls systemweit `RUSTC_WRAPPER` gesetzt ist, muss der Wert auf eine funktionierende sccache-Installation zeigen.

```powershell
cargo build --release --locked
.\target\release\autoclicker-ng.exe
```


## Releases

Release Please erstellt auf `main` aus Conventional Commits wie `feat:` und `fix:` einen Release-PR. Dort werden `CHANGELOG.md` und die Paketversion aktualisiert. Beim Merge des Release-PRs erstellt der Workflow den Tag und das GitHub-Release. Ein Windows-Job baut den getaggten Stand mit sccache und hängt `AutoClicker-NG-windows-x86_64.exe` und `AutoClicker-NG-windows-x86_64.zip` an. Das ZIP enthält dieselbe EXE und `LICENSE`.

Lizenz: [AGPL-3.0-or-later](LICENSE).

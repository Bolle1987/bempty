<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/github/license/Bolle1987/bempty" alt="License" /></a>
  <a href="https://github.com/Bolle1987/bempty/releases/latest"><img src="https://img.shields.io/github/v/release/Bolle1987/bempty" alt="Latest release" /></a>
  <a href="https://github.com/Bolle1987/bempty/releases"><img src="https://img.shields.io/github/downloads/Bolle1987/bempty/total" alt="Downloads" /></a>
</p>

<p align="center"><img src="docs/images/banner.svg" alt="bempty" /></p>

[Deutsche Version ↓](#deutsch)

bempty finds empty folders below a base folder and moves the ones you check to the recycle bin.

<p align="center"><img src="docs/images/screenshot-en.png" width="560" alt="bempty with a list of empty folders" /></p>

## Download

Get the latest version from [Releases](https://github.com/Bolle1987/bempty/releases/latest). bempty runs on Windows 10 22H2 and Windows 11 (x64).

| Package | Use |
| --- | --- |
| `bempty-<version>-setup.exe` | Installs for the current user to `%LOCALAPPDATA%\Programs\bempty`, no administrator rights needed. |
| `bempty-<version>-portable.zip` | Unpack and run. Settings stay next to `bempty.exe`. The ZIP contains an empty `portable.dat`. When updating, do not replace an existing one, because it may hold chosen storage locations. |

## Features

- Finds empty folders, including folders that contain nothing but empty folders.
- Shows the results as a tree with checkboxes; right-click opens a folder in Explorer or copies its path.
- Moves checked folders to the recycle bin, or deletes them permanently if you turn on "Delete directly" in the gear menu.
- Checks every folder again right before it is removed; a folder that has gained content since the search stays.
- Runs search and deletion in the background, with pause and cancel.
- Treats hidden and system folders as content unless you include them in the search.
- Leaves folder links (junctions) alone and does not search behind them.
- Offers a second attempt with administrator rights when access is denied; that run permanently deletes empty folders only.
- Adds an optional entry to the folder context menu in Explorer; you choose its name.
- Checks for updates manually or automatically, verifies the signature of the version file and opens the download page on request.
- Runs installed or portable, in light or dark mode. "Data location…" in the gear menu switches between the program folder and `%LOCALAPPDATA%\bempty`.

> [!NOTE]
> If a folder's path is too long for the recycle bin, bempty leaves the folder in place and tells you why. It never switches to permanent deletion on its own.

## Quick start

1. Start bempty, choose a base folder and click "Find empty folders", or drop a folder onto the window.
2. Wait for the search to finish.
3. Uncheck any folders you want to keep.
4. Click "Delete checked" and confirm.

To start from Explorer, choose "Add to context menu…" in the gear menu. You can then right-click a folder and search it with bempty.

Everything else is in the [manual](https://boll.digital/bempty/manual/). The packages also contain it as a file for offline use.

## Languages

English and German. On first start bempty follows the Windows display language; the gear menu switches it. Further languages are not planned because the window layout is tuned to these two.

## Build

Requires Rust (stable, MSVC toolchain) and the Visual C++ Build Tools with a Windows SDK.

```
cargo build --release
```

The result is `target\release\bempty.exe`.

## Security

GitHub receives your IP address and installed version with each update check. If the signature identifies a key other than the built-in key, bempty fetches the public key `signing-key.asc` from `raw.githubusercontent.com`. If that key verifies the signature, bempty shows a warning with the fingerprint found on GitHub and offers no update. If automatic checks are on, a different key triggers a notification only for a newer version and at most once every 24 hours. Clicking it opens the warning instead of the download page.

Please report security issues privately as described in [SECURITY.md](SECURITY.md).

## License

GPL-3.0-only, see [LICENSE](LICENSE). The recycle bin code in `crates/windows-recycle` contains MIT-licensed parts, see [LICENSE-trash.txt](crates/windows-recycle/LICENSE-trash.txt).

## Support

If bempty is useful to you, you can [say thanks](https://chris-boll.de/donate).

<table><tr></tr><tr><td width="10000"></td></tr></table>

<a name="deutsch"></a>

<p align="center"><img src="docs/images/banner.svg" alt="bempty" /></p>

bempty findet leere Ordner unterhalb eines Basisordners und verschiebt die angehakten in den Papierkorb.

<p align="center"><img src="docs/images/screenshot-de.png" width="560" alt="bempty mit einer Liste leerer Ordner" /></p>

## Download

Die neueste Version gibt es unter [Releases](https://github.com/Bolle1987/bempty/releases/latest). bempty läuft unter Windows 10 22H2 und Windows 11 (x64).

| Paket | Verwendung |
| --- | --- |
| `bempty-<version>-setup.exe` | Installiert für den aktuellen Benutzer nach `%LOCALAPPDATA%\Programs\bempty`, ohne Administratorrechte. |
| `bempty-<version>-portable.zip` | Entpacken und starten. Die Einstellungen bleiben neben `bempty.exe`. Das ZIP enthält eine leere `portable.dat`. Eine vorhandene beim Aktualisieren nicht ersetzen, weil darin gewählte Speicherorte stehen können. |

## Funktionen

- Findet leere Ordner, auch solche, die nur leere Ordner enthalten.
- Zeigt die Treffer als Baum mit Häkchen; per Rechtsklick lässt sich ein Ordner im Explorer öffnen oder sein Pfad kopieren.
- Verschiebt angehakte Ordner in den Papierkorb oder löscht sie endgültig, wenn im Zahnradmenü "Direkt löschen" eingeschaltet ist.
- Prüft jeden Ordner direkt vor dem Entfernen erneut; ein Ordner, in dem seit der Suche etwas dazugekommen ist, bleibt stehen.
- Sucht und löscht im Hintergrund; beides lässt sich anhalten und abbrechen.
- Wertet versteckte und Systemordner als Inhalt, solange sie nicht mitgesucht werden.
- Lässt Ordnerverknüpfungen (Junctions) stehen und sucht nicht dahinter.
- Bietet bei verweigertem Zugriff einen zweiten Versuch mit Administratorrechten an; dieser Lauf löscht endgültig, aber nur leere Ordner.
- Trägt auf Wunsch einen Eintrag mit frei wählbarem Namen ins Kontextmenü von Ordnern im Explorer ein.
- Sucht manuell oder automatisch nach Updates, prüft die Signatur der Versionsdatei und öffnet auf Wunsch die Download-Seite.
- Läuft installiert oder portabel, hell oder dunkel. "Speicherort…" im Zahnradmenü wechselt zwischen Programmordner und `%LOCALAPPDATA%\bempty`.

> [!NOTE]
> Ist der Pfad eines Ordners zu lang für den Papierkorb, lässt bempty den Ordner stehen und nennt den Grund. Von sich aus löscht es nie endgültig.

## Schnellstart

1. bempty starten, einen Basisordner wählen und auf "Leere Ordner finden" klicken oder einen Ordner auf das Fenster ziehen.
2. Das Ende der Suche abwarten.
3. Bei Ordnern, die bleiben sollen, das Häkchen entfernen.
4. Auf "Markierte löschen" klicken und bestätigen.

Für den Start aus dem Explorer im Zahnradmenü "Ins Kontextmenü eintragen…" wählen. Danach lässt sich ein Ordner per Rechtsklick mit bempty durchsuchen.

Alles Weitere steht im [Handbuch](https://boll.digital/bempty/manual/). Den Paketen liegt es auch als Datei für die Nutzung ohne Internet bei.

## Sprachen

Deutsch und Englisch. Beim ersten Start folgt bempty der Anzeigesprache von Windows; das Zahnradmenü schaltet um. Weitere Sprachen sind nicht vorgesehen, weil das Fenster auf diese beiden abgestimmt ist.

## Bauen

Voraussetzung: Rust (stable, MSVC-Toolchain) und die Visual C++ Build Tools mit einem Windows SDK.

```
cargo build --release
```

Das Ergebnis ist `target\release\bempty.exe`.

## Sicherheit

Bei jeder Update-Suche sieht GitHub die IP-Adresse und die installierte Version. Nennt die Signatur einen anderen Schlüssel als den im Programm hinterlegten, ruft bempty zusätzlich den öffentlichen Schlüssel `signing-key.asc` von `raw.githubusercontent.com` ab. Ist die Signatur mit diesem Schlüssel gültig, zeigt bempty eine Warnung mit dem gefundenen Fingerabdruck und bietet kein Update an. Ist die automatische Suche eingeschaltet, meldet sie bei einem anderen Schlüssel nur eine neuere Version und höchstens einmal in 24 Stunden. Ein Klick öffnet die Warnung statt der Download-Seite.

Sicherheitslücken bitte vertraulich melden, wie in [SECURITY.md](SECURITY.md#sicherheit) beschrieben.

## Lizenz

GPL-3.0-only, siehe [LICENSE](LICENSE). Der Papierkorb-Code in `crates/windows-recycle` enthält Teile unter der MIT-Lizenz, siehe [LICENSE-trash.txt](crates/windows-recycle/LICENSE-trash.txt).

## Danke sagen

Wenn Ihnen bempty hilft, können Sie [Danke sagen](https://chris-boll.de/danke).

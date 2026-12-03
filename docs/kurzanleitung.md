# Entropy Lite – Kurzanleitung

Entropy Lite ist ein Programm zum Lesen und Bearbeiten von Markdown-Dateien
(`.md`). Diese Anleitung zeigt die Installation und was beim ersten Start zu
tun ist. Danach aktualisiert sich Entropy Lite selbst.

## 1 Herunterladen

Auf der Seite **Releases** des Projekts die neueste Version öffnen
(<https://github.com/foerderacer/Entropy/releases/latest>) und unter
**Assets** die passende Datei laden:

| System | Datei (Beispiel für Version 1.0.0) |
|---|---|
| Windows | `Entropy.Lite_1.0.0_x64-setup.exe` |
| Mac | `Entropy.Lite_1.0.0_universal.dmg` |
| Linux | `Entropy.Lite_1.0.0_amd64.AppImage` |

```
 ┌─ Assets ───────────────────────────────────────────┐
 │  Entropy.Lite_1.0.0_amd64.AppImage        ← Linux  │
 │  Entropy.Lite_1.0.0_universal.dmg         ← Mac    │
 │  Entropy.Lite_1.0.0_x64-setup.exe         ← Windows│
 │  ...  (.sig, latest.json: nicht nötig)             │
 └────────────────────────────────────────────────────┘
```

## 2 Windows

1. `…_x64-setup.exe` doppelklicken.
2. Beim ersten Mal erscheint eine blaue Warnung. Das liegt daran, dass
   Entropy Lite kein gekauftes Zertifikat hat. Das Programm ist trotzdem in
   Ordnung.

```
 ┌───────────────────────────────────────────────────┐
 │  Der Computer wurde durch Windows geschützt       │
 │                                                   │
 │  Microsoft Defender SmartScreen hat den Start     │
 │  einer unbekannten App verhindert. ...            │
 │                                                   │
 │  Weitere Informationen   ← 1. hier klicken        │
 │                                                   │
 │                [ Trotzdem ausführen ] ← 2. dann   │
 │                [ Nicht ausführen ]                │
 └───────────────────────────────────────────────────┘
```

3. Der Installer läuft ohne Administratorrechte durch. Entropy Lite steht
   danach im Startmenü.

## 3 Mac

1. `…_universal.dmg` doppelklicken und **Entropy Lite** in den Ordner
   **Programme** ziehen.
2. Entropy Lite aus **Programme** starten. Beim ersten Mal erscheint eine
   Warnung, weil Entropy Lite nicht bei Apple registriert ist:

```
 ┌───────────────────────────────────────────────────┐
 │  „Entropy Lite" wurde nicht geöffnet.             │
 │  Apple konnte nicht überprüfen, ob ...            │
 │                                                   │
 │        [ Fertig ]          [ In den Papierkorb ]  │
 └───────────────────────────────────────────────────┘
            ↑ „Fertig" klicken, NICHT Papierkorb
```

3. **Systemeinstellungen → Datenschutz & Sicherheit** öffnen, nach unten
   scrollen und bei Entropy Lite auf **Dennoch öffnen** klicken. Danach mit
   dem Passwort des Macs bestätigen.

```
 ┌─ Datenschutz & Sicherheit ────────────────────────┐
 │  Sicherheit                                       │
 │  „Entropy Lite" wurde blockiert, um deinen Mac    │
 │  zu schützen.               [ Dennoch öffnen ] ←  │
 └───────────────────────────────────────────────────┘
```

4. Meldet der Mac stattdessen „ist beschädigt und kann nicht geöffnet
   werden", einmal im Programm **Terminal** eingeben und danach neu starten:

```bash
xattr -cr "/Applications/Entropy Lite.app"
```

## 4 Linux

1. Die `.AppImage`-Datei an einen festen Ort legen, z. B. in einen Ordner
   `~/Programme`. Dort bleibt sie, denn Updates ersetzen genau diese Datei.
2. Ausführbar machen: Rechtsklick → **Eigenschaften** → **Als Programm
   ausführen** einschalten. Oder im Terminal:

```bash
chmod +x ~/Programme/Entropy.Lite_*_amd64.AppImage
```

3. Doppelklick startet Entropy Lite. Startet es unter Ubuntu nicht, fehlt
   meist das Paket `libfuse2`:

```bash
sudo apt install libfuse2t64
```

(Unter Ubuntu 22.04 heißt das Paket `libfuse2`.)

## 5 Updates

```
 Start ──► Entropy sieht leise nach ──► neue Version?
                                          │
                   ┌──────────────────────┴───────────────┐
             Auto-Update an                       Auto-Update aus
                   │                                      │
      lädt still im Hintergrund             fragt: „Neue Version
      gilt ab dem nächsten Start            verfügbar, jetzt
                                            aktualisieren?"
```

- Einstellung unter **Extras → Einstellungen → Auto-Update** (Standard: an).
- Von Hand: **Datei → Updates pruefen**.
- Unter Windows startet für das Update kurz der Installer; Entropy Lite
  schließt sich dabei und ist danach aktuell.

## 6 Bekannte Grenzen

- Entropy Lite ist bisher vor allem unter Linux getestet. Unter Windows und
  Mac kann es Abweichungen geben, am ehesten bei „Öffnen mit", Dateipfaden
  und Tastenkürzeln. Fehler bitte melden.

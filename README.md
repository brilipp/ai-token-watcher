# AI Token Watcher

Kleines Desktop-Fenster für Linux, macOS und Windows, das deinen Claude-Verbrauch anzeigt:

- **Abo:** verbrauchte Prozent der Sitzungs- und Wochenlimits, Zeitpunkt des Zurücksetzens und die Tokens, die Claude Code auf diesem Computer verbraucht hat
- **API:** Tokens und Kosten des laufenden Monats, aufgeteilt nach Modell
- **Warnungen:** eigene Schwellwerte in Prozent (Abo) und US-Dollar pro Monat (API), angezeigt im Fenster und als Desktop-Benachrichtigung

Getestet ist die App bisher nur unter Fedora.

## Einrichtung

Beim ersten Start führt dich ein Assistent durch alles. Über „Einstellungen“ öffnest du ihn später wieder.

**Für das Abo** brauchst du das Kommandozeilenprogramm [Claude Code](https://code.claude.com/docs/en/setup), angemeldet mit deinem Abo. Die VS-Code-Erweiterung allein reicht nicht.

**Für die API-Kosten** brauchst du einen [Admin-Key](https://platform.claude.com/docs/en/manage-claude/admin-api-keys) (`sk-ant-admin…`). Ein normaler API-Key funktioniert nicht. Einzelnutzer müssen in der Console zuerst eine [Organisation](https://platform.claude.com/settings/organization) einrichten. Ohne Key bleibt der API-Bereich leer, der Rest funktioniert trotzdem.

## Woher die Daten kommen

| Anzeige | Quelle | Aktualisierung |
| --- | --- | --- |
| Limits in Prozent | `claude -p /usage`, verbraucht keine Tokens | alle 5 Minuten |
| Tokens des Abos | Protokolle unter `~/.claude/projects` | alle 5 Minuten |
| API-Tokens und -Kosten | [Usage and Cost Analytics API](https://platform.claude.com/docs/en/manage-claude/usage-cost-analytics-api) (Beta) | alle 30 Minuten |

Kürzere Abstände bringen nichts: Die Abfrage der Abo-Limits ist selbst begrenzt, und die API-Kosten treffen meist erst nach bis zu 4, spätestens nach 24 Stunden ein.

### Einschränkungen

- Die Kostenwarnung kommt wegen dieser Verzögerung zu spät, um Ausgaben zu stoppen. Setze dafür ein Limit in der Console.
- Die Prozentwerte gelten für das ganze Abo, die Token-Zahlen nur für Claude Code auf diesem Computer. Hast du Claude Code zeitweise mit einem API-Key genutzt, sind diese Tokens mitgezählt.
- Das Format der Protokolle ist nicht dokumentiert, das der `/usage`-Ausgabe gilt als experimentell. Nach einem Update von Claude Code können Werte fehlen.
- Der Monat beginnt nach UTC.

## Sicherheit

- Der Admin-Key liegt im Schlüsselbund des Betriebssystems. Unter Linux ist dafür ein Secret Service nötig, zum Beispiel GNOME Keyring.
- Mit deinem Claude-Login kommt die App nicht in Berührung, das übernimmt Claude Code.
- Schwellwerte und Pfade stehen in einer `settings.json` im Konfigurationsordner der App, unter Linux `~/.config/io.github.ai-token-watcher/`.

## Entwicklung

Voraussetzungen: Node.js 22, Rust ab 1.95 und die [Systempakete für Tauri](https://v2.tauri.app/start/prerequisites/).

```sh
npm install
npm run tauri dev      # App mit Hot Reload starten
npm run tauri build    # Installationspakete für das aktuelle Betriebssystem bauen
```

Prüfungen:

```sh
npm test
npm run build
cd src-tauri && cargo fmt --check && cargo clippy --all-targets && cargo test
```

Bei jedem Push auf `main` und jedem Pull Request laufen diese Prüfungen [automatisch](.github/workflows/tests.yml), die Rust-Prüfungen unter Linux, macOS und Windows. Zusätzlich sucht [Gitleaks](.github/workflows/secrets.yml) bei jedem Push nach versehentlich eingecheckten Schlüsseln.

Die Oberfläche liegt in `src/` (TypeScript ohne Framework), Datenabfrage und Schlüsselbund in `src-tauri/src/` (Rust).

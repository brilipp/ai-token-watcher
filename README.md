# AI Token Watcher

Kleines Desktop-Fenster für Linux, macOS und Windows, das deinen KI-Verbrauch anzeigt:

- **Claude-Abo:** verbrauchte Prozent der Sitzungs- und Wochenlimits, Zeitpunkt des Zurücksetzens und die Tokens, die Claude Code auf diesem Computer verbraucht hat
- **API:** Kosten und Tokens des laufenden Monats bei Claude, OpenAI, Gemini, Mistral und Grok, soweit möglich aufgeteilt nach Modell
- **Warnungen:** eigene Schwellwerte in Prozent (Abo) und Kosten pro Monat (je API-Anbieter), angezeigt im Fenster und als Desktop-Benachrichtigung

Getestet ist die App bisher nur unter Fedora.

## Einrichtung

Beim ersten Start führt dich ein Assistent durch alles. Über „Einstellungen“ öffnest du ihn später wieder.

**Für das Abo** brauchst du das Kommandozeilenprogramm [Claude Code](https://code.claude.com/docs/en/setup), angemeldet mit deinem Abo. Die VS-Code-Erweiterung allein reicht nicht.

**Für die API-Kosten** verbindest du einen oder mehrere Anbieter. Normale API-Keys reichen meist nicht:

| Anbieter | Was du brauchst |
| --- | --- |
| Claude | [Admin-Key](https://platform.claude.com/docs/en/manage-claude/admin-api-keys) (`sk-ant-admin…`). Einzelnutzer müssen zuerst eine [Organisation](https://platform.claude.com/settings/organization) einrichten. |
| OpenAI | [Admin-Key](https://platform.openai.com/settings/organization/admin-keys) |
| Gemini | [Abrechnungsexport nach BigQuery](https://docs.cloud.google.com/billing/docs/how-to/export-data-bigquery-setup) und die angemeldete [Google Cloud CLI](https://docs.cloud.google.com/sdk/docs/install-sdk). Eine Kostenabfrage per Gemini-Key bietet Google nicht an. |
| Mistral | [API-Key](https://docs.mistral.ai/admin/identity-access/api-keys) eines Kontos, das die Nutzung der Organisation sehen darf |
| Grok | [Management-Key](https://docs.x.ai/developers/management-api-guide) mit Leserechten für Billing |

## Woher die Daten kommen

| Anzeige | Quelle | Aktualisierung |
| --- | --- | --- |
| Limits in Prozent | `claude -p /usage`, verbraucht keine Tokens | alle 5 Minuten |
| Tokens des Abos | Protokolle unter `~/.claude/projects` | alle 5 Minuten |
| Claude-API | [Usage and Cost Analytics API](https://platform.claude.com/docs/en/manage-claude/usage-cost-analytics-api) (Beta) | alle 30 Minuten |
| OpenAI | [`/v1/organization/costs`](https://developers.openai.com/api/reference/resources/organization/subresources/usage) | alle 30 Minuten |
| Gemini | Abrechnungsexport in BigQuery, Dienst „Gemini API“ (ohne Vertex AI) | alle 30 Minuten |
| Mistral | [`/v1/billing/budget`](https://docs.mistral.ai/api/endpoint/beta/billing) (Beta) | alle 30 Minuten |
| Grok | [Management API](https://docs.x.ai/developers/rest-api-reference/management/billing) | alle 30 Minuten |

Kürzere Abstände bringen nichts: Die Abfrage der Abo-Limits ist selbst begrenzt, und API-Kosten treffen verzögert ein, bei Claude meist nach bis zu 4, spätestens nach 24 Stunden.

### Einschränkungen

- Die Kostenwarnung kommt wegen dieser Verzögerung zu spät, um Ausgaben zu stoppen. Setze dafür ein Limit beim Anbieter.
- Die Anbindungen von OpenAI, Gemini, Mistral und Grok folgen der Dokumentation der Anbieter, sind aber noch nicht mit echten Konten getestet.
- Mistral meldet nur die Gesamtkosten, nicht Tokens oder Modelle. Diese gibt es nur über die Admin-API für Enterprise-Kunden.
- Gemini und Mistral rechnen in der Währung deines Kontos ab. Die App rechnet nichts um und bildet deshalb keine Summe über alle Anbieter.
- Jede Gemini-Abfrage zählt zum BigQuery-Kontingent deines Google-Projekts.
- Die Prozentwerte gelten für das ganze Abo, die Token-Zahlen nur für Claude Code auf diesem Computer. Hast du Claude Code zeitweise mit einem API-Key genutzt, sind diese Tokens mitgezählt.
- Das Format der Protokolle ist nicht dokumentiert, das der `/usage`-Ausgabe gilt als experimentell. Nach einem Update von Claude Code können Werte fehlen.
- Der Monat beginnt nach UTC.

## Sicherheit

- API-Keys liegen nur im Schlüsselbund des Betriebssystems. Unter Linux ist dafür ein Secret Service nötig, zum Beispiel GNOME Keyring.
- Gespeicherte Keys gibt das Backend nie an die Oberfläche zurück. Sie gehen nur über HTTPS an den jeweiligen Anbieter, Weiterleitungen werden nicht befolgt, und Fehlermeldungen enthalten keine Antworttexte der Anbieter.
- Für Gemini speichert die App nur den Tabellennamen. Das kurzlebige Zugriffstoken holt sie bei jeder Abfrage von der Google Cloud CLI.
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

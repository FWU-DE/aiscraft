# Was ist neu in AIS.ChatCraft

Ein Abschnitt pro Version, die neueste oben. AIS.ChatCraft zeigt nach einem Update den Abschnitt
der neuen Version in der App („Was ist neu“, auch ohne Internet).

## 0.6.2 (2026-12-10)

- **AIS.chat antwortet wieder:** Seit Ende November kam bei AIS.chat oft nur „Der Dienst
  schickte keinen Text zurück“ oder „Keine Antwort erhalten“. AIS.chat hatte das Format seiner
  Antworten geändert; AIS.ChatCraft versteht das neue Format jetzt.
- **„Namen schützen“ auch mit dem Claude-Abo:** Liest Claude über das Abo eine Datei, eine
  Webseite oder ein Ergebnis eines Konnektors, werden Namen und Kontaktdaten darin jetzt
  ebenfalls durch Platzhalter ersetzt, bevor sie hinausgehen. Bisher galt das nur für deine
  eigenen Nachrichten.
- **Eigene Verbote gelten auch nach einer Änderung:** Änderst du in einer Freigabe-Karte zum
  Beispiel den Empfänger, prüft AIS.ChatCraft die geänderte Aktion noch einmal gegen deine
  eigenen Regeln („nie …“).
- **Sicherer im Hintergrund:** Kleinere Verbesserungen bei sehr langen Werkzeug-Ergebnissen und
  beim Fenster-Wecken zwischen zwei gestarteten Kopien.
- **Erstmals für den Mac:** AIS.ChatCraft gibt es jetzt auch als Paket für macOS, für Macs mit
  Apple-Chip und mit Intel-Prozessor. Weil die App noch nicht von Apple beglaubigt ist, musst
  du sie beim ersten Öffnen einmal unter Systemeinstellungen › Datenschutz & Sicherheit mit
  „Trotzdem öffnen“ freigeben.
- **Update der portablen Windows-Fassung:** Der Hinweis auf eine neue Version verweist jetzt auf
  die portable ZIP-Datei statt auf das Installationspaket.

## 0.6.1 (2026-12-07)

- **Verständlichere Fehlermeldungen:** Scheitert eine Antwort an der Verbindung, nennt
  AIS.ChatCraft jetzt die wahrscheinliche Ursache und was du tun kannst, zum Beispiel
  fehlende Zertifikate (unter Ubuntu: `ca-certificates`), eine Firewall oder ein Proxy, ein
  Servername, der sich nicht auflösen lässt, oder eine abgebrochene Verbindung. Die technische
  Angabe steht dahinter. Auch „Keine Antwort erhalten“ sagt jetzt, was zu tun ist.
- **Fehlerprotokoll zum Weitergeben:** Unter Einstellungen › Nutzung siehst du, was bei
  fehlgeschlagenen Antworten schiefging: Zeit, Version, System, Art des Dienstes und die
  Meldung. Adressen, E-Mail-Adressen, Pfade, Schlüssel, Namen und Chat-Texte werden entfernt.
  Du kannst den Bericht lesen, kopieren, als Datei speichern oder löschen und ihn in ein Issue
  oder eine Mail einfügen. Es wird nichts automatisch gesendet. Am Fehler selbst gibt es
  dafür den Knopf „Fehlerbericht kopieren“.

## 0.6.0 (2026-12-06)

- **Anmelden mit AIS.chat unter Ubuntu:** Mit Chromium aus dem Snap-Paket (auf Ubuntu die
  übliche Installation) öffnet sich das Anmeldefenster jetzt. Bisher beendete sich der Browser
  sofort, ohne ein Fenster zu zeigen.
- **Anmelden mit Firefox:** Ist kein Chrome, Chromium, Edge, Brave oder Vivaldi installiert,
  öffnet AIS.ChatCraft die Anmeldung jetzt in Firefox. Das ist zum Beispiel auf einem frischen
  Ubuntu der Fall.
- **Klarere Meldung, wenn der Browser nicht startet:** Statt des Hinweises auf den Task-Manager
  sagt AIS.ChatCraft jetzt, welcher Browser sich sofort beendet hat und was du tun kannst.

## 0.5.0 (2026-11-30)

- **Weiterschreiben, während eine Antwort läuft:** Du kannst schon die nächste Nachricht
  schicken. Sie wird gesammelt und gleich danach beantwortet; eine Nachfrage wie „nimm doch
  lieber die 7b“ lenkt die laufende Arbeit.
- **Kleine Modelle auf dem eigenen Rechner kommen besser zurecht:** Lange Webseiten, Dateien und
  Konnektor-Ergebnisse werden passend gekürzt, damit Ollama oder LM Studio nicht überlaufen.
- **Bilder aus Konnektoren:** Liefert ein Konnektor ein Bild, sieht das Modell es. Modelle ohne
  Bildverständnis bekommen einen kurzen Hinweis.
- **Vor dem Ja noch ändern:** In einer Freigabe-Karte kannst du Empfänger, Betreff, Text,
  Dateinamen oder Termin anpassen. Freigegeben wird genau das, was du geändert hast.
- **Projekte:** Bündle Chats, z. B. „Mathe 7b“ oder „Projektwoche Klima“. Jedes Projekt hat
  eigene Anweisungen, Dateien und Klassenlisten, die in jedem Chat des Projekts gelten.
- **„Erneut versuchen“ direkt am Fehler:** Bricht eine Antwort ab, bevor etwas geschehen ist
  (Netz weg, Server überlastet), versuchst du es mit einem Klick noch einmal.
- **Gelernte Fähigkeiten mit Verlauf:** Unter Einstellungen › Fähigkeiten siehst du frühere Fassungen
  einer Fähigkeit und kannst eine wiederherstellen.
- **Läuft im Hintergrund weiter:** Zeitpläne und Hintergrundaufgaben laufen weiter, wenn du das
  Fenster schließt; AIS.ChatCraft bleibt im Infobereich. Auf Wunsch bleibt der Rechner wach,
  solange er am Strom hängt.
- **Antwort-Karten zum Antippen:** Listen, Vergleiche und Zeitpläne erscheinen als Karten. Bei
  einer kurzen Auswahl („Welche der drei Varianten?“) tippst du die passende an.
- **Dieses Fenster:** Nach einem Update zeigt AIS.ChatCraft, was neu ist. Du findest es jederzeit
  wieder in den Einstellungen unter „Über“ oder in der Befehlsliste (Strg+K) unter „Was ist neu“.

## 0.4.0 (2026-11-26)

- **Updates in der App:** AIS.ChatCraft sucht stündlich nach einer neuen Version. Nach deinem
  „Jetzt aktualisieren“ lädt es sie, prüft sie und startet neu; dein angefangener Text bleibt.
- **Claude-Abo mit Websuche:** Mit dem Claude-Abo kann das Modell im Netz suchen und Webseiten
  lesen, auch in Zeitplänen.
- **Chat-Menü:** Ein sichtbares „…“ an jedem Chat in der Seitenleiste und dasselbe Menü im
  offenen Chat (umbenennen, archivieren, löschen, teilen).
- **Anmeldung bei AIS.chat zuverlässiger:** Wer schon angemeldet ist, braucht kein Fenster mehr.

## 0.3.0 (2026-11-26)

- **Entdecken wie in AIS.chat:** Assistenten, Dialogpartner und Lernszenarien mit denselben
  Filtern und Sortierungen.
- **Dokumente als echte Word- und PDF-Dateien,** wie AIS.chat sie erstellt.
- **Programme auf diesem Rechner bedienen (Windows, ausgeschaltet bis du es willst):** Das Modell
  kann z. B. den Editor bedienen; jeder Schritt wird vorher geprüft.
- **Eigener Rechner (ausgeschaltet bis du es willst):** Ein abgeschotteter Rechner für Dateien,
  Umwandlungen und einen eigenen Browser, unter Windows und Linux. Ins Netz nur zu Seiten, die du
  erlaubst.
- **Zeitpläne in der Seitenleiste** und abwechslungsreichere Warte-Animationen.
- **Fenster schließen** mit dem Kreuz oben rechts, mit Esc oder einem Klick daneben.
- Erzeugte Bilder tragen die KI-Kennzeichnung wie in AIS.chat; viele Sicherheitsverbesserungen.

## 0.2.2 (2026-11-25)

- **Eigener Rechner (Vorschau, Windows):** optional und erst nach deinem Ja.

## 0.2.1 (2026-11-25)

- **Namen schützen** erkennt deutsche Namen besser.

## 0.2.0 (2026-11-25)

- **Namen schützen ohne Klassenliste:** Häufige Vornamen, Anreden, E-Mail-Adressen und
  Telefonnummern bleiben auf deinem Rechner.
- **Chats aus claude.ai und ChatGPT übernehmen.**
- **Google Vertex AI** als weiterer Dienst.
- **Sag es einmal:** AIS.ChatCraft merkt sich, was du ausdrücklich sagst, und deinen Schreibstil;
  Vorlagen und Ideen für Zeitpläne.
- Temporäre Chats, Whiteboard, Teilen, Archiv und Papierkorb, Chats in eigenen Fenstern,
  H5P-Inhalte.

## 0.1.0 (2026-11-25)

- Die erste Version: Chatten mit AIS.chat und anderen KI-Diensten, Assistenten, Dialogpartner und
  Lernszenarien, Dokumente, Lern-Apps und Arbeitsblätter, Konnektoren, Zeitpläne und Gedächtnis.

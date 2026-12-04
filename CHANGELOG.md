# Was ist neu in AIS.ChatCraft

Ein Abschnitt pro Version, die neueste oben. AIS.ChatCraft zeigt nach einem Update den Abschnitt
der neuen Version in der App („Was ist neu“, auch ohne Internet).

## Unveröffentlicht

- **AIS.chat bleibt nutzbar:** AIS.chat hat Ende November seine Server-Schnittstelle umgestellt.
  AIS.ChatCraft versteht die neue Form (und die alte), auch Fehlermeldungen mitten in einer
  Antwort.
- **Token-Punkte in Prozent:** AIS.chat zeigt die Token-Punkte jetzt als verbleibenden Anteil;
  AIS.ChatCraft auch. Sie werden zum Monatsanfang aufgefüllt. Sind sie aufgebraucht, sagt
  AIS.ChatCraft das deutlich, statt zum erneuten Versuch zu raten, und springt auf ein
  Ersatzmodell, wenn du eins eingestellt hast.
- **Chats umbenennen auch in AIS.chat:** Benennst du einen AIS.chat-Chat um, heißt er auch im
  Verlauf von AIS.chat so.
- **Modelle mit Anbieter und Denkmodus:** Die Modellwahl zeigt, von wem ein Modell stammt und ob es
  vor der Antwort nachdenkt.
- **Bilder aus Vorlagen und mit Stil:** In Bild-Chats kannst du ein Foto oder eine Skizze als
  Vorlage anhängen (bis zu vier) und einen Stil wählen: Fotorealistisch oder Cartoon – wie in
  AIS.chat.
- **Gestaltete Arbeitsblätter als PDF:** Arbeitsblatt und Lösungsblatt kommen mit Kopfzeile für
  Name, Klasse und Datum, echten Ankreuzkästchen, Schreiblinien passend zur Klassenstufe,
  Wörterkasten, Punktefeldern und Seitenzahlen. Formeln werden gesetzt, Lösungen stehen farbig in
  den Feldern.
- **Präsentationen wie in AIS.chat:** Erzeugt AIS.chat eine PowerPoint-Datei, wird sie mit Folien
  und Titeln gespeichert.
- **AIS.chat-API-Schlüssel:** Mit einem API-Schlüssel von AIS.chat zeigt die Startseite das
  restliche Guthaben in Euro; Werkzeugschritte gehen dort als Text mit.
- **Kleine Modelle mit vielen Werkzeugen:** Bei sehr kleinem Kontext (z. B. 4096 Tokens) schickt
  AIS.ChatCraft eine kürzere Werkzeugliste mit den Werkzeugen, die deine Anfrage braucht.
- **Freigaben warten, solange du änderst:** Die Frage läuft nicht ab, während du in einer
  Freigabe-Karte Werte anpasst. Auch geänderte Werte müssen deine eigenen Verbote einhalten.
- **„Namen schützen“ auch über die Claude-Anmeldung:** Ergebnisse von Konnektoren gehen auch beim
  Claude-Abo mit Platzhaltern statt Namen hinaus.
- **Portable Windows-Fassung:** Die Aktualisierung lädt wieder die portable ZIP-Datei statt des
  Installationspakets.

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

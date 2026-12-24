# Was ist neu in AIS.ChatCraft

Ein Abschnitt pro Version, die neueste oben. AIS.ChatCraft zeigt nach einem Update den Abschnitt
der neuen Version in der App („Was ist neu“, auch ohne Internet).

## 0.13.0 (2026-12-24)

- **Nur noch https://:** AIS.ChatCraft verbindet sich mit Diensten, Sprachdiensten, dem eigenen
  Suchserver und der Live-Zusammenarbeit nur noch verschlüsselt. **Ein Server im Schulnetz, der nur
  über http:// läuft (etwa Ollama), geht damit nicht mehr;** er braucht eine https://-Adresse. Der
  Eintrag bleibt in der Liste und nennt den Grund. Ausgenommen ist der eigene Rechner, etwa ein
  lokales Ollama.
- **Gelöschtes ist wirklich weg:** Endgültig gelöschte Chats und abgelaufene Werkzeug-Ergebnisse
  werden auch in der Datenbankdatei überschrieben. Kurz nach dem ersten Start räumt AIS.ChatCraft
  die bestehende Datei einmal auf; bei sehr vielen Chats kann es dabei kurz stocken. Ältere Backups
  bleiben, wie sie sind.
- **Bots mit @:** Ein Auftrag an einen Bot gilt nur noch für diesen Bot, nicht als Erlaubnis im
  Chat, aus dem du ihn schickst. Ein kurzes „ja, mach das“ gilt nur für die Antwort, die dort steht;
  im Zweifel fragt AIS.ChatCraft nach.
- **Konnektor entfernen:** Lässt sich die gespeicherte Anmeldung nicht löschen, sagt AIS.ChatCraft
  das und versucht es beim nächsten Start noch einmal. Das gilt auch für verbundene Apps wie Google.
- **Anmeldung an Konnektoren:** Weist sich ein Anmeldeserver nicht mit seiner eigenen Adresse aus,
  bricht AIS.ChatCraft ab, bevor sich der Browser öffnet.

## 0.12.0 (2026-12-24)

- **Ansichten:** „Büroalltag“, „Unterricht“ oder „Alles“ legt fest, was du zuerst siehst. Eine
  neue Installation fragt beim ersten Start; wer AIS.ChatCraft schon hat, behält „Alles“.
  Wechseln kannst du unter Einstellungen › Ansicht. Ausgeblendetes bleibt unter „Mehr Funktionen“
  und in der Suche.
- **Werkzeug-Ergebnisse nur noch 14 Tage:** Was Werkzeuge gelesen haben (Mails, Termine,
  Webseiten, Ansichten, Bilder), löscht AIS.ChatCraft 14 Tage nach dem Aufruf. Beim ersten Start
  dieser Version verschwindet alles Ältere. Nachrichten, Antworten und Dokumente bleiben.
- **Bots mit @ beauftragen:** „@Elternbriefe schreib die Einladung“ geht aus jedem Chat an diesen
  Bot. Er arbeitet in seinem eigenen Chat; Ergebnis oder Rückfrage erscheint dort, wo du
  geschrieben hast.
- **KI-CollabHub:** Skills aus CollabHub stehen dir hier zur Verfügung. Ein Projekt lässt sich mit
  einem CollabHub-Projekt verknüpfen; was du daraus teilst, landet dort.
- **Eigene Agenten als Dienst:** AIS.ChatCraft spricht mit Agenten, die das offene
  AG-UI-Protokoll anbieten, etwa aus LangGraph, CrewAI oder Mastra.
- **Gedächtnis:** Notizen lassen sich durchsuchen. Ist unklar, ob eine neue Notiz eine ältere
  ersetzt, entscheidest du unter Einstellungen › Gedächtnis. Frühere Chats werden auch über kurze
  Wörter wie „7b“ gefunden.
- **Freigaben und Konnektoren:** Die Karte sagt, warum sie fragt. Entfernst du einen Konnektor,
  widerruft AIS.ChatCraft den Zugang auch beim Dienst, soweit der Dienst das anbietet.
- **Zeitpläne:** Konnte ein Lauf nichts lesen, gilt er als gescheitert und nennt, was nicht
  erreichbar war.
- **Entwürfe und Nutzung:** Ein angefangener Text bleibt bei seinem Chat. Die Nutzung trennt deine
  Anfragen von Hintergrundarbeit.
- **Seitenleiste rechts:** Sie lässt sich auch leer öffnen und zeigt zuletzt bearbeitete Inhalte.

## 0.11.0 (2026-12-20)

- **Apps neben dem Chat:** Liefert ein Konnektor eine Ansicht (etwa ein KI-CollabHub-Dokument
  oder ein Whiteboard), öffnet sie sich als Seitenleiste rechts neben dem Chat. Du arbeitest
  darin direkt mit, und der Chat weiß, welches Dokument offen ist: „Schreib das ins Dokument“
  landet dort. Ändert das Werkzeug etwas, öffnet sich die Ansicht von selbst.
- **Übersichtlichere Konnektoren:** Deine Konnektoren und „Konnektor hinzufügen“ stehen jetzt
  oben, die Freigaben darunter. Neu: „Ohne Rückfrage erlauben“ für einen Konnektor, dem du
  vertraust. Löschendes und Aufrufe aus einer Ansicht fragen trotzdem.
- **Claude-Abo:** Laufende Werkzeugaufrufe sind sichtbar, und Claude kennt die Ergebnisse
  früherer Aufrufe im Chat. Claude und MCP-Konnektoren (npx, uvx) werden auch gefunden, wenn
  du AIS.ChatCraft aus dem Dock startest.
- **Ruhigere Antworten:** Unter einer Antwort stehen nur noch die häufigsten Aktionen;
  „Als Whiteboard“, „Links prüfen“ und „Lesbarkeit“ findest du unter „⋯“. „Neu erzeugen“ steht
  direkt neben „Kopieren“, und nach einem Werkzeugaufruf steht der Absender nur einmal da.
- **Dienste:** Ein nicht angemeldeter Dienst sagt das. Ist der ausgewählte Dienst nicht
  angemeldet, wählt AIS.ChatCraft einen angemeldeten.
- **Mac-Update:** Ist ein Update nicht signiert, warnt AIS.ChatCraft und lässt dich trotzdem
  installieren.

## 0.10.0 (2026-12-19)

- **KI-CollabHub verbinden:** In den Konnektoren gibt es die neue Kategorie „Zusammenarbeit“
  mit KI-CollabHub. Du meldest dich im Browser an, AIS.ChatCraft hält die Anmeldung frisch.
  Auch der Einrichtungsassistent beim ersten Start bietet CollabHub an.
- **Einrichtungsassistent:** Beim ersten Start wählst du die Dienste aus, die du nutzen willst,
  und richtest sie Schritt für Schritt ein.
- **Vorlesen wie in AIS.chat:** Unter Einstellungen › Dienste › Vorlesen wählst du eine Stimme
  und hörst eine Hörprobe. Assistenten und Figuren lesen mit ihrer eigenen Stimme vor. Mit
  „Nur Sprache“ werden Antworten und die Begrüßung einer Figur von selbst vorgelesen.
- **Aufgaben im Blick:** Die Zeile über dem Eingabefeld zeigt die wichtigste offene Aufgabe und
  ihren aktuellen Schritt. „+N“ öffnet die Liste aller Aufgaben.
- **Mehrere Antworten auf einmal:** Auf Auswahlkarten, die das erlauben, kreuzt du mehrere
  Optionen an und schickst sie mit „Auswahl senden“ zusammen.
- **Bots:** Stellt ein Bot bei einem geplanten Lauf eine Rückfrage, bleibt sie sichtbar („wartet
  auf dich“). „Entfernen“ sagt vorher, was gestoppt und gelöscht wird; Chat und Dateien bleiben.
- **Einstellungen über der Arbeit:** Strg+, (auf dem Mac Cmd+,) öffnet und schließt die
  Einstellungen; die Ansicht darunter bleibt, wie sie war.
- **Zeitpläne:** Ein Zeitplan mit leerem oder abgebrochenem Auftrag läuft nicht, sondern pausiert
  und sagt warum. Lange Antworten laufen weiter, solange das Modell etwas schickt.
- **Weniger Tokens in langen Chats:** Ältere Werkzeugergebnisse gehen gekürzt an das Modell, und
  jede Anfrage beginnt gleich. Lange Chats werden dadurch schneller und günstiger.
- **Luftigeres Layout:** Mehr Abstand zwischen Nachrichten, ruhigere Seitenleiste und eine
  Lesespalte, die auch in schmalen Fenstern Abstand zum Rand hält.

## 0.9.0 (2026-12-18)

- **Bilder aus dem AIS.chat-Chat:** Erzeugt AIS.chat in einem normalen Chat ein Bild, zeigt
  AIS.ChatCraft es jetzt unter der Antwort, mit KI-Kennzeichnung und „Bild speichern …“. Der
  Schritt heißt „Bild erstellen“, ein kaputter Bildlink im Text erscheint nicht mehr.
- **Installation auf dem Mac:** Das Installationsskript `install.sh` läuft jetzt auch unter macOS.

## 0.8.0 (2026-12-13)

- **Aufgebrauchtes Kontingent klar benannt:** Ist das Kontingent eines Modells aufgebraucht,
  sagt AIS.ChatCraft das in einem Satz und bietet „Anderes Modell wählen“ an statt „Erneut
  versuchen“, das erst nach dem Auffüllen hilft. Bei AIS.chat wird es zum Monatsanfang wieder
  aufgefüllt. Ersatzmodelle springen wie bisher ein.
- **Anmeldung im Flatpak:** Die Flatpak-Version startet für die AIS.chat-Anmeldung jetzt den
  Browser des Rechners. Unter Linux werden auch Browser gefunden, die selbst als Flatpak
  installiert sind (Chrome, Chromium, Edge, Brave, Vivaldi, Firefox).
- **Kleine Modelle mit Werkzeugen:** Hat ein Modell wenig Kontext, zum Beispiel 4.000 Token,
  belegt die Liste der Werkzeuge höchstens ein Viertel davon. Passende Werkzeuge behalten ihre
  volle Beschreibung, so bleiben auch kleine lokale Modelle nutzbar.
- **Freigabe in Ruhe bearbeiten:** Solange du auf einer Freigabe-Karte „Werte ändern“ offen hast,
  verfällt die Frage nicht.
- **Sicherheit:** AIS.ChatCraft nutzt für Datum und Uhrzeit eine gepflegte Bibliothek statt einer,
  die nicht mehr gepflegt wird. Zeitpläne verhalten sich wie bisher, auch bei der Zeitumstellung.

## 0.7.0 (2026-12-13)

- **Bots für getrennte Aufgaben:** Über „+“ im neuen Abschnitt „Bots“ der Seitenleiste legst du
  Helfer für eine Aufgabe an, zum Beispiel für Elternbriefe oder die Klassenfahrt. Jeder Bot hat
  Namen, Farbe, Modell, eigene Anweisungen und einen eigenen Chat. Mit „Senden an“ gibst du
  einen Text an einen anderen Bot weiter; „Namen schützen“ gilt dabei. Die AIS.chat-Assistenten
  bleiben, wie sie sind.
- **Alle Dokumente an einem Ort:** Die neue Seite „Dokumente“ zeigt alles, was AIS.ChatCraft für
  dich erstellt hat. Du kannst suchen, nach Art filtern, sortieren, frühere Fassungen
  wiederherstellen und in den Formaten herunterladen, die das Dokument wirklich hergibt.
- **Aufgaben zeigen, wo sie stehen:** In der Seitenleiste siehst du, ob eine Aufgabe läuft, auf
  dich wartet, gescheitert oder fertig ist. Ein Klick auf eine fertige Aufgabe springt zum
  Ergebnis. Eine Aufgabe antwortet in der Sprache deiner letzten Nachricht.
- **Zeitpläne sagen, was los ist:** Fällt ein Lauf aus, weil der Rechner schlief oder AIS.ChatCraft
  nicht lief, oder scheitert er, steht im Chat des Zeitplans in einem Satz, warum, mit „Jetzt
  ausführen“. Wacht der Rechner nur kurz auf, startet kein Lauf. Über der Monatsgrenze laufen
  Zeitpläne nicht mehr und sagen das.
- **Zeitpläne in Klartext und mit Kosten:** Schlägt AIS.ChatCraft einen Zeitplan vor, liest du
  „Werktags um 7:00“ statt einer Regel, dazu die Kosten pro Lauf und für 30 Tage. Ein Zeitplan
  darf lesen und Entwürfe schreiben; Senden braucht weiter deine Anweisung oder Regel.
- **Fehler in einem Satz:** Scheitert eine Antwort, steht die Ursache in einem Satz da, mit einem
  passenden Knopf: „Erneut versuchen“, „Anderes Modell wählen“, „Neu anmelden“ oder „Fehler
  melden“. Bei zu vielen Anfragen nennt AIS.ChatCraft das Limit und die Wartezeit. Unter
  Einstellungen › Dienste ist eine Verbindung mit Problem als „Braucht Aufmerksamkeit“ markiert.
- **Fähigkeiten gehen nicht mehr verloren:** Ab 40 gelernten Vorgehen wird das am längsten
  ungenutzte zurückgelegt statt gelöscht und lässt sich zurückholen. Selbst geschriebene oder
  bearbeitete Vorgehen bleiben immer und werden nicht vom Modell geändert. Unter Einstellungen ›
  Fähigkeiten kannst du ein Vorgehen einfügen, auch eines für einen anderen Assistenten, und
  siehst vorher, wie es gespeichert wird.
- **„Was kannst du?“:** AIS.ChatCraft antwortet mit einer kurzen Liste dessen, was bei dir
  eingerichtet ist, ohne das Modell zu fragen.
- **Ein Modell für Hintergrundarbeit:** Unter Einstellungen › Dienste wählst du, welches Modell
  Zeitpläne und Aufgaben nutzen.
- **Arabisch und Hebräisch:** Antworten in Schriften, die von rechts nach links laufen, stehen
  rechtsbündig und mit passender Schrift.
- **Weniger unnötige Rückfragen:** Die Sicherheitsprüfung hält eine Aktion nur noch auf, wenn ein
  abweichender Wert wirklich in der Aktion steht.
- **Weniger Schlüsselbund-Abfragen auf dem Mac:** Zugangsdaten liegen jetzt in einem Eintrag statt
  in mehreren, dadurch fragt macOS seltener nach.
- **Eigener Rechner:** Aktuelle Laufzeit von n8n Nod (v0.10.15).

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

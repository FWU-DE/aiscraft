# AIS.ChatCraft

AIS.ChatCraft ist ein Programm für den Rechner, mit dem du mit AIS.chat und anderen KI-Diensten chattest. Deine Chats, Dokumente und Whiteboards liegen auf diesem Rechner und sind durchsuchbar.

AIS.ChatCraft ist kein offizielles Werkzeug des AIS.chat-Teams, sondern ein Community-Experiment. Es nutzt AIS.chat über die Web-App; Funktionen können sich ändern oder ausfallen. Rückmeldungen und Ideen gehen über [GitHub](https://github.com/FWU-DE/aiscraft/issues/new).

## Erste Schritte

1. **Anmelden.** Unten links auf das Konto klicken oder im Startbildschirm „Bei AIS.chat anmelden“ wählen.
2. **Modell wählen.** Im Eingabefeld auf das Modell klicken.
3. **Schreiben.** Enter sendet, Umschalt+Enter macht eine neue Zeile.

Beim ersten Start führt dich ein **Einrichtungsassistent** durch: Erst wählst du das Aussehen, dann, wofür du AIS.ChatCraft vor allem nutzt (siehe „Ansichten“), dann, welche Dienste du nutzen möchtest (AIS.chat, Claude über Abo oder API, OpenAI, Google Vertex AI, Ollama, LM Studio) und ob CollabHub als Konnektor dazukommt (Adresse der Instanz, vorgeschlagen ist https://collabhub.pansophia.de; angemeldet wird im Browser). Was AIS.ChatCraft schon auf dem Rechner findet (die Claude-CLI, ein laufendes Ollama oder LM Studio), ist vorausgewählt. Danach richtest du jeden gewählten Dienst nacheinander ein (anmelden, Schlüssel eingeben oder einfach hinzufügen); jeder Schritt lässt sich überspringen. Am Ende wählst du, mit welchem Dienst neue Chats starten. Den Assistenten startest du jederzeit erneut unter **Einstellungen › Dienste › Einrichtungsassistent starten …**.

Weitere Dienste (OpenRouter, AIS.chat API, eigene Server …) fügst du unter **Einstellungen › Dienste** hinzu.

**AG-UI-Agenten:** Unter **Einstellungen › Dienste › AG-UI-Agent** bindest du einen Agenten an, der das offene AG-UI-Protokoll spricht (etwa mit LangGraph, CrewAI, Mastra, Pydantic AI, Google ADK oder dem Claude Agent SDK gebaut). Du gibst die Adresse seines Endpunkts an und, falls nötig, einen Schlüssel (Bearer-Token, liegt im Schlüsselbund). Der Agent erscheint als eigenes „Modell“ und wählt sein Sprachmodell selbst. Er bekommt dieselben Werkzeuge von AIS.ChatCraft wie ein Modell (Verlauf durchsuchen, Dokumente, Whiteboards, Konnektoren) mit denselben Rückfragen. Werkzeuge, die der Agent selbst ausführt, und seine Arbeitsschritte siehst du über der Antwort. Fragt der Agent mitten im Lauf zurück (Interrupt), steht das in der Antwort; solche Rückfragen beantworten kann AIS.ChatCraft noch nicht.

### Startseite

So sieht sie in der Ansicht „Alles“ aus; die kürzeren stehen unter „Ansichten“. Ist kein Chat offen, zeigt AIS.ChatCraft die Startseite: oben das Eingabefeld (Schreiben beginnt einen neuen Chat), darunter Karten. In „Modern“, „Glas“ und „Omarchy“ begrüßt dich die Startseite mit Datum und Namen (aus der AIS.chat-Anmeldung, sonst aus dem Benutzerkonto des Rechners).

- **Vorschläge** (Modern, Glas, Omarchy): Stundenentwurf, Arbeitsblatt, Elternbrief und Quiz; ein Klick schreibt einen Anfang ins Eingabefeld, den du anpasst und abschickst.
- **Zuletzt bearbeitet** (Modern, Glas, Omarchy): die drei Chats, Dokumente oder Whiteboards, an denen du zuletzt gearbeitet hast.
- **Favoriten:** deine mit Stern markierten Assistenten, Dialogpartner und Lernszenarien aus AIS.chat; ein Klick startet einen Chat. „Alle entdecken“ öffnet die Übersicht.
- **Zeitpläne:** die nächsten Läufe; „+ Zeitplan anlegen“ legt einen neuen an.
- **Kontingent & Verbrauch:** die AIS.chat-Token-Punkte (sind sie aufgebraucht, nimmt AIS.chat bis zum nächsten Zeitraum keine Nachrichten an), die Tokens dieses Monats pro Dienst, die Monatsgrenze und wie lange Anmeldungen (etwa das Claude-Abo) noch gelten. Es steht nur da, was die Dienste melden.
- **Benachrichtigungen:** was Zeitpläne, Beobachtungen, Nachfragen, Hinweise und Aufgaben gemeldet haben, neue zuerst. Ein Klick öffnet den Chat dazu; „Alle gelesen“ markiert alles. Dieselbe Liste öffnet die Glocke oben rechts; die Zahl daran zählt die neuen. Die letzten 50 bleiben gespeichert; die Meldung ans System kommt weiterhin.

**Chat schließen:** das × oben rechts im Chat (in Modern, Glas und Omarchy im Menü ⋯ oben rechts), Esc bei leerem Eingabefeld oder „Chat schließen“ in den Befehlen (Strg+K). Der Chat bleibt in der Seitenleiste.

**Fenster schließen:** Jedes Fenster, das sich öffnet (Einstellungen, Fragen, Dialoge, das Handbuch, ein Beleg), schließt mit dem × oben rechts, mit Esc oder mit einem Klick daneben.

## Ansichten

Eine Ansicht legt fest, was du zuerst siehst. Beim ersten Start fragt AIS.ChatCraft, wofür du es vor allem nutzt; wechseln kannst du jederzeit unter **Einstellungen › Ansicht**. Wer AIS.ChatCraft schon vorher hatte, bleibt bei „Alles“ und wird nicht gefragt.

- **Büroalltag:** In der Seitenleiste stehen Start, Geplant, Bots und deine Chats. Die Startseite zeigt **Dein Tag** und **Geplant**.
- **Unterricht:** In der Seitenleiste stehen Start, Erstellen, Entdecken, Projekte und deine Chats. Auf der Startseite wählst du Arbeitsblatt, H5P-Quiz oder Lern-App und schreibst danach das Thema; darunter steht, was du zuletzt erstellt hast.
- **Alles:** alle Bereiche und alle Schalter, wie bisher.

**Ausgeblendet heißt nicht abgeschaltet.** Zeitpläne laufen weiter, die Suche (Strg+K) findet alles, und Freigaben, laufende und gescheiterte Aufgaben siehst du in jeder Ansicht. Was deine Seitenleiste nicht zeigt, steht unten unter **Mehr Funktionen**; ein Klick zeigt den Bereich, bis du einen anderen aufklappst. Dauerhaft ein- und ausblenden kannst du jeden Bereich einzeln unter **Einstellungen › Ansicht**.

**Wartet auf dich** steht auf der Startseite, wenn eine Aktion deine Freigabe braucht oder ein Bot etwas gefragt hat, das Älteste zuerst.

**Dein Tag** zeigt das letzte Ergebnis eines Zeitplans: des ersten mit „Tagesüberblick“ im Titel, sonst des ersten, der täglich oder werktags läuft. Darunter steht, aus welchem Zeitplan es kommt und von wann es ist. Gibt es noch keinen, verbindest du hier Kalender und Mail und legst danach den Tagesüberblick an.

**Eingabefeld:** In „Büroalltag“ und „Unterricht“ stecken Anhänge, Quellen, Antwortstil, „Namen schützen“, der Sprachmodus und „Etwas erstellen“ im Menü **+**. Was du davon änderst, steht als Marke neben dem Plus, etwa „Namen geschützt“ oder „Stil: Knapp“. Ein Klick auf die Marke öffnet die Auswahl, das × stellt sie zurück. Willst du alle Schalter direkt sehen, schalte **Alle Schalter zeigen** ein.

## Anmelden

**AIS.chat.** „Im Browser anmelden“ öffnet ein eigenes Browserfenster mit der AIS.chat-Anmeldung (VIDIS, Schulkonto oder Microsoft 365). Nach der Anmeldung übernimmt AIS.ChatCraft die Sitzung und schließt das Fenster. Dafür braucht es Chrome, Chromium, Edge, Brave, Vivaldi oder Firefox, unter Linux auch als Snap oder Flatpak. Die Flatpak-Version von AIS.ChatCraft startet dafür den Browser außerhalb ihrer Sandbox. Die Sitzung gilt einige Stunden; ist sie abgelaufen, meldet AIS.ChatCraft dich beim nächsten Start ohne Fenster neu an, solange die VIDIS-Sitzung noch gilt.

Ohne passenden Browser: den Sitzungs-Cookie `__Secure-ais-chat-app.authjs.session-token` aus den Entwicklerwerkzeugen (F12) des Browsers kopieren und im Anmeldedialog einfügen.

**Claude (Abo).** Nutzt dein claude.ai-Abo über die lokale Claude-CLI. Vorher im Terminal einmal `claude auth login` ausführen.

**Claude (API), OpenAI und andere.** API-Schlüssel eintragen. Lokale Server wie Ollama oder LM Studio brauchen keinen Schlüssel. AIS.ChatCraft verbindet sich mit Diensten nur über `https://`, damit Schlüssel und Chats verschlüsselt durchs Netz gehen. `http://` geht nur zu diesem Rechner, etwa zu einem lokalen Ollama. Ein Server im Schulnetz braucht also `https://`. Hast du früher einen Dienst mit `http://`-Adresse eingetragen, bleibt er in der Liste, verbindet sich aber nicht mehr: Trage ihn mit `https://` neu ein.

**Google Vertex AI.** Claude und Gemini über das Google-Cloud-Projekt deiner Schule oder deines Trägers, mit einer Anmeldung für alle Modelle. Unter Einstellungen › Dienste › „+ Dienst hinzufügen“ › „Google Vertex AI“ die JSON-Schlüsseldatei eines Dienstkontos wählen (Google Cloud Console › IAM › Dienstkonten › Schlüssel › Schlüssel hinzufügen › JSON; das Dienstkonto braucht die Rolle „Vertex AI User“). Das Projekt steht in der Datei; als Region passt meist `global`, für Daten in der EU `eu` oder eine Region wie `europe-west3` (dort gibt es nicht jedes Modell).

AIS.ChatCraft probiert dann jedes bekannte Modell mit einer kostenlosen Anfrage (Token zählen) aus: Was das Projekt nutzen darf, steht im Modellmenü; die anderen stehen in den Einstellungen unter „Nicht freigeschaltet“ mit dem Grund. Claude-Modelle schaltet man im Model Garden der Google Cloud Console frei; danach „Modelle neu prüfen“. Das Ergebnis bleibt bis zum nächsten Prüfen gespeichert, beim Start ist das Menü also gleich da. Claude über Vertex sucht im Netz, liest aber keine Webseiten selbst und kennt keine hochgeladenen Dateien auf dem Server; Anhänge gehen wie bei Claude (API) mit der Nachricht mit.

Zugangsdaten liegen im Schlüsselbund des Systems, nie in der Datenbank.

**Neue Modelle** eines Dienstes erscheinen von selbst im Modellmenü: AIS.ChatCraft lädt die Listen beim Start und danach einmal am Tag. Bei Vertex AI prüfst du neue Modelle mit „Modelle neu prüfen“.

**Ersatzmodelle.** Unter **Einstellungen › Dienste** legst du eine Reihenfolge von Ersatzmodellen fest. Scheitert eine Anfrage am Modell (überlastet, Anfragelimit erreicht, Serverfehler, Zeitüberschreitung, Kontingent aufgebraucht), bevor die Antwort begonnen hat, antwortet das erste passende Ersatzmodell, und unter der Antwort steht „Mit Ersatzmodell … beantwortet, weil …“. Bei Fehlern am Inhalt, etwa wenn AIS.chat eine Anfrage wegen unangemessener Inhalte blockiert, wird nicht gewechselt. Ersatzmodelle bei einem anderen Dienst bekämen den Chat; das passiert nur, wenn du „Auch Ersatzmodelle bei anderen Diensten nutzen“ einschaltest, und nie für AIS.chat-Chats oder Assistenten.

## Chatten

- **Modell wechseln:** jederzeit über „Dienst · Modell“; die nächste Antwort kommt vom neuen Modell.
- **Entwürfe:** Was du schreibst und nicht abschickst, bleibt bei seinem Chat. Wechselst du den Chat, wartet der Text dort, bis du zurückkommst oder AIS.ChatCraft schließt.
- **Antwort anhalten:** Esc oder das Quadrat im Eingabefeld.
- **Neu erzeugen:** „Neu erzeugen“ unter der letzten Antwort oder Strg+R.
- **Bearbeiten:** über einer eigenen Nachricht auf das Stift-Symbol; alles danach wird neu erzeugt.
- **Fassungen:** Nach Bearbeiten oder Neu erzeugen bleibt die vorige Fassung erhalten. Mit **‹ 1/2 ›** an der Nachricht (bei Antworten über dem Text) wechselst du zwischen ihnen; was danach kam, wechselt mit. Das Modell, die Suche und der Export sehen nur die gezeigte Fassung. Bei AIS.chat gibt es die Fassungen nur in AIS.ChatCraft: Der Server führt einen eigenen Verlauf, in dem Neu erzeugen die letzte Antwort ersetzt und eine bearbeitete Nachricht hinzukommt; ‹ › ändert daran nichts.
- **Anhänge:** Büroklammer oder Dateien ins Fenster ziehen. Bilder und PDFs gehen an Modelle, die sie lesen können; Textdateien werden mitgeschickt. Für AIS.chat siehe „Dateien für AIS.chat“.
- **Diktieren:** Mikrofon im Eingabefeld. Der Text landet im Eingabefeld, du schickst ihn selbst ab. Braucht einen OpenAI-kompatiblen Dienst mit Transkription.
- **Vorlesen:** „Vorlesen“ unter einer Antwort. Nutzt AIS.chat, wenn du dort angemeldet bist.
- **Speichern als:** „Speichern als“ unter einer Antwort schreibt sie als Word, PDF oder Markdown; Excel nimmt die Tabellen der Antwort, eine pro Blatt. Stehen Termine in der Antwort (ein ics-Block oder eine Tabelle mit Datum), speichert „Kalenderdatei (.ics)“ sie für Outlook, Google, Apple oder Thunderbird.
- **Erstellt mit KI:** Was du aus einer AIS.chat-Antwort speicherst (Word, PDF, Markdown, Excel, Arbeitsblätter, Lern-Apps, H5P, Kalenderdateien, der Chat als Markdown), bekommt am Ende; gespeicherte Bilder tragen ihn als Kommentar in der Datei „Erstellt mit KI (AIS.chat, Modell …), Datum“; das verlangen die Nutzungsbedingungen von AIS.chat. Einstellungen › Fähigkeiten & Hinweise: für alle Dienste, nie, und ob der Prompt mitgeschrieben wird. Kopieren bleibt unverändert; ein Rechtsklick auf „Kopieren“ bietet „Mit Kennzeichnung kopieren“.
- **Lesbarkeit:** „Lesbarkeit“ im Menü „⋯“ unter einer Antwort zeigt Wortzahl, Flesch-Wert, LIX, etwa welche Klassenstufe und wie viele Sätze länger als 20 Wörter sind. Fährst du über die Zeile, siehst du die langen Sätze. Berechnet wird auf diesem Rechner; nichts geht nach außen.
- **Links prüfen:** „Links prüfen“ im Menü „⋯“ unter einer Antwort fragt jede Adresse darin einmal an (höchstens 20). Tote Links stehen durchgestrichen unter der Antwort. Adressen im lokalen Netz fragt AIS.ChatCraft nie an. Automatisch für jede Antwort: Einstellungen › Fähigkeiten & Hinweise (standardmäßig aus, weil dabei fremde Seiten kontaktiert werden).
- **Nachdenken:** Modelle, die vor der Antwort nachdenken (Claude, Denkmodelle bei Ollama, LM Studio oder DeepSeek), zeigen eine Zusammenfassung davon zugeklappt als „Nachgedacht“ über der Antwort; ein Klick klappt sie auf. Bei AIS.chat stehen dort die Analyseschritte. Wie gründlich Claude nachdenkt, stellst du pro Chat unter **Quellen** › „Nachdenken vor der Antwort“ ein: Standard, Wenig, Mittel, Gründlich oder Sehr gründlich. Gründlicher dauert länger und kostet mehr.
- **Antwortstil:** „Stil“ im Eingabefeld legt fest, wie dieser Chat antwortet: Normal, Knapp, Erklärend, Formell oder „Eigener Stil …“ nach einem Beispieltext, den du einfügst (etwa einem eigenen Elternbrief; übernommen wird nur der Stil, nicht der Inhalt). Der Stil gilt für diesen Chat; ein neuer Chat beginnt wieder normal. Bei AIS.chat geht er als Hinweis in deiner nächsten Nachricht mit, danach erst wieder, wenn du ihn änderst.
- **Temporärer Chat:** „Temporärer Chat“ oben auf der Startseite (anderswo auch „Inkognito“ genannt) beginnt vor der ersten Nachricht einen Chat, der nur im Arbeitsspeicher liegt: Er steht nicht in der Seitenleiste, wird nicht durchsucht oder erinnert, legt keine Notizen an (auch nicht mit „Merk dir“) und lernt keine Fähigkeiten. Notizen aus dem Gedächtnis gehen zuerst nicht mit (unter „Quellen“ zuschaltbar). Sobald du ihn schließt oder einen anderen Chat öffnest, ist er samt Kopien seiner Anhänge weg. Was du an den Dienst schickst, verarbeitet dieser trotzdem nach seinen Regeln. Mit AIS.chat gibt es keinen temporären Chat, denn AIS.chat speichert jeden Chat in seinem eigenen Verlauf; der Knopf erscheint nur bei anderen Diensten (Claude, OpenAI-kompatible, lokale Modelle). Dokumente, die du daraus anlegst, bleiben.
- **Kontextfenster:** oben rechts im Chat, wie viel vom Kontext des Modells belegt ist. „≈“ heißt geschätzt. Die Tokens einer einzelnen Antwort stehen im Tooltip am Modellnamen über ihr.
- **Bilder erzeugen:** „🖼 Bild erzeugen“ in der Seitenleiste (oder ein Bildmodell im Modellmenü) startet einen Bild-Chat bei AIS.chat: beschreibe, was das Bild zeigen soll, und wähle das Format. Fehlt der Eintrag, hat dein Land die Bilderzeugung in AIS.chat ausgeschaltet.
- **KI-Kennzeichnung:** Erzeugte Bilder tragen wie in AIS.chat unten rechts einen schwarzen Kreis mit „AI“. Unter dem Bild stehen „Bild speichern …“, „Bild kopieren“, „Prompt kopieren“ und der Schalter „KI-Kennzeichnung“ (an). Ist er an, wird das Bild mit dem Zeichen angezeigt, kopiert und gespeichert; schaltest du ihn aus, bekommst du das Bild ohne Zeichen. Gespeicherte Bilder tragen zusätzlich den Hinweis „Erstellt mit KI“ als Kommentar in der Datei. Bilder, die du selbst hochlädst, werden nie gekennzeichnet.
- **AIS.chat-Kontingent:** unten links, wie viele Token-Punkte noch übrig sind.
- **Formeln und Diagramme:** Formeln in LaTeX (`$…$` und `\(…\)` im Text, `$$…$$` und `\[…\]` als eigene Zeile) und Mermaid-Flussdiagramme und -Mindmaps (```` ```mermaid ````) erscheinen gezeichnet, in Antworten wie in der Dokument-Vorschau. Fährst du über eine Formel, siehst du ihren Quelltext; ein Rechtsklick kopiert ihn. Eine Mindmap öffnest du mit „Als Whiteboard“ zum Weiterbearbeiten. Andere Mermaid-Arten zeigt AIS.ChatCraft als Quelltext.

**Assistenten, Dialogpartner und Lernszenarien.** „Entdecken“ in der Seitenleiste (oder Strg+K) öffnet eine Seite mit allem, was AIS.chat dir anbietet: eigene, an der Schule geteilte und offizielle Einträge, mit Bild und Beschreibung.

- **Suchen:** Strg+F, dann Name oder Beschreibung. Groß- und Kleinschreibung und Umlaute spielen keine Rolle („uebung“ findet „Übung“). Bleibt genau ein Treffer, öffnet Enter ihn.
- **Eingrenzen:** Alle, Assistenten, Dialogpartner, Lernszenarien.
- **Filter und Sortierung:** darunter, mit einem Klick aufgeklappt, alles, was AIS.chat auf seinen Übersichtsseiten anbietet:
  - **Anzeigen:** Meine, Offiziell (vom Land), Schulintern (an deiner Schule geteilt; nur, wenn dein Land das Teilen in der Schule erlaubt und etwas geteilt ist), Community, Alle und Favoriten.
  - **Sortierung:** Neueste zuerst (wie in AIS.chat voreingestellt), Älteste zuerst, Alphabetisch A-Z oder Z-A, Beliebteste zuerst (wie oft in letzter Zeit in ganz AIS.chat genutzt; bei Gleichstand das Neuere zuerst).
  - **Filter:** Schulform, Klassenstufe, Fach, Kategorie, Bundesland und Sprache, jeweils nur, wenn ein Eintrag Werte dafür hat; in Klammern steht, wie viele Einträge ein Wert zeigt. Innerhalb einer Gruppe reicht einer der gewählten Werte („Gymnasium“ oder „Realschule“), über Gruppen hinweg muss alles passen („Gymnasium“ und „Deutsch“).
  - Gewählte Werte stehen als Chips mit × unter dem Abschnitt, davor „N Treffer“; „Zurücksetzen“ wählt alle ab.

  Die Auswahl bleibt, bis du AIS.ChatCraft beendest (wie AIS.chat sie für einen Browser-Tab behält); beim nächsten Start beginnt die Seite wieder mit „Alle“, „Neueste zuerst“ und ohne Filter, damit kein vergessener Filter Einträge versteckt. Die Werte vergibt, wer einen Eintrag in AIS.chat anlegt; fehlen sie, findet der Filter ihn nicht.
- **Favoriten:** Zeige auf eine Karte und klicke auf den Stern oben rechts, oder auf „☆ Als Favorit markieren“ in den Details und im neuen Chat. Favoriten gelten auch in AIS.chat im Browser.
- **Details:** Ein Klick auf eine Karte zeigt Beschreibung, Begrüßung, Aufgabe, ob die Websuche an ist, und Gesprächsanfänge. „Chat starten“ (oder Enter) beginnt einen neuen Chat; ein Gesprächsanfang startet ihn und schickt den Satz gleich ab.
- **Zurück:** Esc, erst zur Übersicht, dann zum Chat.

Bis zu fünf Favoriten stehen als Abkürzung in der Seitenleiste. Bilder speichert AIS.ChatCraft im Datenordner (`personas`) und lädt sie nach einem halben Tag neu.

Chats von AIS.chat tragen in der Seitenleiste das AIS.chat-Zeichen. Über „AIS.CHAT – VERLAUF“ holst du einzelne ältere AIS.chat-Chats herüber und schreibst darin weiter. **Abgleichen** dort (oder **Mit AIS.chat abgleichen** in der Befehlspalette, Strg+K, und im Hinweis nach der Anmeldung) lädt den Verlauf neu und übernimmt alle Chats, die hier noch fehlen, höchstens 200 auf einmal; das geht jederzeit, nicht nur beim Start. Chats, die hier schon stehen, auch im Archiv oder Papierkorb, bleiben, wie sie sind. Einen hier endgültig gelöschten Chat holt der nächste Abgleich wieder, solange er im AIS.chat-Verlauf steht.

## Schnelleingabe

Eine Frage von überall stellen, ohne erst das Fenster zu suchen: Lege im Desktop ein Tastenkürzel an, das `aiscraft --quick` startet. Das Fenster kommt mit einem neuen Chat nach vorn, der Cursor steht im Eingabefeld. Läuft AIS.ChatCraft noch nicht, startet es so. Eine schon laufende App nimmt die Frage an, wenn sie über die Schnelleingabe oder mit `aiscraft --control` gestartet wurde (sie hört dann auf 127.0.0.1, geschützt durch die Datei `control-token`); sonst trägst du `--control` im Starter ein.

- **Mit Bildschirmfoto:** `aiscraft --quick --screenshot`. Das Foto liegt dann als Anhang im Eingabefeld; du schreibst deine Frage dazu.
- **Frage gleich mitgeben:** `aiscraft --quick Was heißt Photosynthese auf Englisch?` schickt sie sofort ab.

AIS.ChatCraft liest dafür keine Tasten mit; das Kürzel gehört deinem Desktop. So legst du es an:

- **Hyprland:** in `~/.config/hypr/hyprland.conf` (bei Omarchy `~/.config/hypr/bindings.conf`): `bind = SUPER, A, exec, aiscraft --quick` und für das Foto `bind = SUPER SHIFT, A, exec, aiscraft --quick --screenshot`. Fotos macht `grim`.
- **GNOME:** Einstellungen › Tastatur › Tastenkürzel anpassen › Eigene Tastenkürzel › „+“, Befehl `aiscraft --quick`. Fotos macht `gnome-screenshot` (nachinstallieren, falls es fehlt).
- **KDE Plasma:** Systemeinstellungen › Tastatur › Tastenkürzel › Neu › Befehl oder Skript, Befehl `aiscraft --quick`. Fotos macht Spectacle.
- **Windows:** Rechtsklick auf die Verknüpfung von AIS.ChatCraft › Eigenschaften › Ziel um ` --quick` ergänzen, darunter „Tastenkombination“ setzen (Strg+Alt+…). Fotos macht Windows selbst.
- **macOS:** In der App „Kurzbefehle“ einen Kurzbefehl „Shell-Skript ausführen“ mit `/Applications/AIS.ChatCraft.app/Contents/MacOS/aiscraft --quick` anlegen und ihm in den Details ein Tastenkürzel geben. Das erste Bildschirmfoto fragt nach der Erlaubnis „Bildschirmaufnahme“.

Unter Wayland erlauben manche Desktops einem Programm nicht, sein Fenster selbst nach vorn zu holen; dann blinkt es in der Leiste. Bei Hyprland hilft `bind = SUPER, A, exec, aiscraft --quick && hyprctl dispatch focuswindow class:ai.uds.aiscraft`.

## Quellen pro Chat

Über **Quellen** im Eingabefeld legst du fest, was dieser Chat nutzen darf:

- **Gedächtnis:** deine Notizen.
- **Projektanweisungen:** die Anweisungen des Projekts, in dem der Chat liegt.
- **Werkzeuge:** Dokumente, Whiteboards, Zeitpläne, Aufgaben.
- **Andere Chats durchsuchen.**
- **Auch Chats mit anderen Diensten an … geben:** Ohne diesen Haken gehen nur Ausschnitte aus Chats mit demselben Dienst mit; Chats mit Claude erreichen AIS.chat also nicht ungefragt. Was deshalb wegblieb, steht als „Nicht mitgeschickt (anderer Dienst): …“ unter deiner Nachricht.
- **Websuche:** Claude (API) sucht und liest selbst im Netz. Das Claude-Abo sucht mit der Websuche der Claude-CLI und liest Seiten mit dem Leser von AIS.ChatCraft, auch in Zeitplänen; ist „Web“ aus, bekommt es kein Web-Werkzeug. Andere Dienste mit Werkzeugen lesen Webseiten unter einer Adresse, nur lesend und nicht im lokalen Netz. Die genutzten Seiten stehen als **Quellen** unter der Antwort.
- **Einzelne Konnektoren.**

Für einen neuen Chat stellst du die Quellen vor der ersten Nachricht ein. Das Menü bleibt offen, bis du „Schließen“ klickst.

Bei AIS.chat sind Gedächtnis, Projektanweisungen und Projektdateien zuerst aus. Schaltest du sie ein, gehen sie am Anfang deiner nächsten Nachricht mit und bleiben im AIS.chat-Verlauf; erneut nur, wenn sie sich ändern. Werkzeuge und Konnektoren nimmt AIS.chat nicht an. Seine eigenen Werkzeuge (Websuche, Bilder, Diagramme) legt das Land fest, bei Assistenten und Dialogpartnern auch deren Einstellung in AIS.chat; das Menü zeigt sie.

## Belege in Antworten

Mit Claude (API) gehen angehängte Dateien, Dateien im Projekt und das offene Dokument als Dokumente mit. Die Antwort nennt dann, welche Stelle eine Aussage belegt: hinter der Aussage steht eine Marke wie [1], unter der Antwort etwa „Belege: [1] igel.txt“ oder „[2] plan.pdf, S. 3“. Fährst du über einen Beleg, siehst du die Aussage und das Zitat.

Ein Klick auf die Marke oder den Beleg zeigt die Stelle: im Text der Datei markiert, mit dem Text davor und danach. Mit **Datei öffnen** öffnest du das Original; ein PDF öffnet sich im Browser auf der belegten Seite („PDF auf Seite 3 öffnen“). Bei Webseiten aus der Websuche siehst du das Zitat und den Link. OpenAI-kompatible Server mit Websuche (etwa OpenAI, OpenRouter) liefern Webseiten als Belege. AIS.chat und das Claude-Abo liefern keine Belege.

## Projekte

Projekte bündeln Chats mit gemeinsamen Anweisungen, etwa „Antworte für Siebtklässler, kurz und mit Alltagsbeispielen“. Ein Klick auf ein Projekt in der Seitenleiste zeigt seine Chats und startet einen neuen Chat darin. Im Menü eines Chats (Rechtsklick oder „…“) verschiebt „In Projekt“ ihn.

**Dateien im Projekt:** Im Projekt-Dialog fügst du Dateien hinzu (PDF, Word, Text, Tabellen). AIS.ChatCraft liest sie auf diesem Rechner und schickt mit jeder Nachricht im Projekt die passenden Teile mit, die ganze Datei, wenn sie in ein Viertel des Kontexts passt. Unter der Nachricht steht, welche Dateien mitgingen; unter **Quellen** schaltest du das pro Chat ab. Claude (API) bekommt sie als Dokumente und nennt Belege. Bei AIS.chat gehen sie wie Gedächtnis und Projektanweisungen erst mit, wenn du das unter **Quellen** erlaubst, denn sie bleiben dann im AIS.chat-Verlauf; jeder Teil geht einmal pro Chat mit, mit „Namen schützen“. Eingescannte PDFs ohne Text lehnt AIS.ChatCraft mit einem Hinweis ab.

## Bots

Ein Bot übernimmt eine Aufgabe, die immer wiederkommt, etwa Elternbriefe. Er hat einen eigenen Chat, ein eigenes Modell und eigene Anweisungen. Mit „+“ neben **Bots** in der Seitenleiste legst du ihn an.

**Aus jedem Chat beauftragen:** Schreib „@“ und den Namen, zum Beispiel „@Elternbriefe schreib die Einladung zum Sommerfest“. Über dem Textfeld steht, an welchen Bot und welchen Dienst die Nachricht geht. Der Bot bekommt deine Nachricht und als Zusammenhang die letzten Nachrichten dieses Chats, ohne Ergebnisse von Werkzeugen. Er arbeitet in seinem eigenen Chat; sein Ergebnis oder seine Rückfrage erscheint hier unter seinem Namen. Du kannst inzwischen weiterschreiben. Der Auftrag gilt nur für den Bot, nicht für das Modell dieses Chats. Ein kurzes „@Elternbriefe ja, mach das“ meint die Antwort, die hier steht; hat der Bot in seinem Chat inzwischen etwas anderes vorgeschlagen, fragt AIS.ChatCraft vor der Aktion nach.

- **Antworten** unter dem Ergebnis schreibt dem Bot noch einmal, **Chat öffnen** zeigt, was er getan hat.
- Will der Bot etwas ausführen, das eine Freigabe braucht, fragt er auch in diesem Chat. Ein „ja“ auf seine Rückfrage zählt nur, wenn du es an ihn schreibst.
- Eine Nachricht kann bis zu drei Bots beauftragen. Dateien und Links gibst du ihm in seinem eigenen Chat. Aus temporären Chats und Bilder-Chats geht nichts an einen Bot.
- Schützt dieser Chat Namen und der Chat des Bots nicht, bekommt der Bot nur die Platzhalter, auch für Namen in einem angehängten Dokument und bei „Senden an“.
- Bei AIS.chat kennt der Dienst die Ergebnisse der Bots nicht, weil er den Verlauf selbst führt.

**Senden an** unter einer Antwort schickt diese Antwort an einen Bot. Lies sie vorher: Sie zählt als deine eigenen Worte.

## Dokumente und Whiteboards

**Aus einer Antwort:** „Als Dokument“ unter einer Antwort oder „Als Whiteboard“ im Menü „⋯“ daneben öffnet sie rechts neben dem Chat. Aus einer Gliederung wird auf dem Whiteboard eine Mindmap.

**Dokumente** sind Markdown. Oben wechselst du zwischen Bearbeiten und Vorschau. „Mit KI überarbeiten“ schickt das Dokument mit deiner Anweisung an das gewählte Modell; die vorige Fassung bleibt unter **Versionen** (Pfeil-Symbol) erhalten. Exportieren (Pfeil nach unten) als Markdown, HTML, Word (DOCX) oder PDF.

**Whiteboards:** Doppelklick legt eine Notiz an. Eine ausgewählte Notiz zeigt „+“ an ihren Seiten für verbundene Notizen. Tab legt eine Unternotiz an. F1 oder „?“ auf dem Whiteboard zeigt alle Kürzel.

**Zoomen auf dem Whiteboard:** Unten rechts auf der Zeichenfläche liegt eine kleine Leiste: „−“ und „+“ zoomen in festen Stufen um die Mitte der Ansicht (von 5 % bis 800 %), dazwischen steht die Zoomstufe. Ein Klick auf die Prozentzahl öffnet ein Menü mit **Alles zeigen** (Umschalt+1), **Auswahl zeigen** (Umschalt+2), 50 %, 100 % (Strg+0), 200 %, **Hineinzoomen** (Strg++) und **Herauszoomen** (Strg+−). Außerdem zoomen Strg+Mausrad und zwei Finger auf dem Touchpad oder Touchscreen.

**Dateien vom Modell:** Modelle mit Werkzeugen erstellen auf Wunsch Excel-Tabellen (mit Kopfzeile und Formeln), PowerPoint-Folien (Titel, Stichpunkte, Tabellen, Sprechernotizen) sowie Word-Dateien und PDFs, z. B. „Mach mir eine Notenliste als Excel-Datei“. Die Datei erscheint als Karte unter der Antwort; „Speichern …“ fragt, wohin sie soll. AIS.ChatCraft führt dafür keinen Code des Modells aus. PDFs nutzen die Standardschriften; Emojis und seltene Zeichen erscheinen dort als ?.

**Im Chat:** Der Schalter „Im Chat“ schickt das geöffnete Dokument oder Whiteboard mit der nächsten Nachricht als Kontext mit. Modelle mit Werkzeugen ändern es dann direkt. AIS.chat schlägt Änderungen in einem Block vor; unter der Antwort übernimmst du sie mit „Ins Dokument übernehmen“ oder „Aufs Whiteboard“.

**Tabs in der Seitenleiste:** Wie in Buzz liegen mehrere Inhalte nebeneinander in der rechten Leiste: Dokumente, Whiteboards, Arbeitsblätter und Ansichten von Konnektoren. Ab dem zweiten Inhalt steht oben eine Reihe mit Tabs. Ein Klick holt einen Tab nach vorn, das X darin (oder die mittlere Maustaste) schließt ihn. Ein geschlossener Inhalt bleibt gespeichert, eine geschlossene Ansicht ist zu. Tabs im Hintergrund bleiben geladen: Was du tippst, wird vor dem Wechsel gespeichert, und eine Ansicht läuft verdeckt weiter. „Nächster Tab der Seitenleiste“ in den Befehlen (Strg+K) wechselt reihum. Es gehen höchstens 12 Tabs auf einmal, darüber fällt der älteste Inhalt im Hintergrund heraus. Ansichten gehen höchstens acht gleichzeitig.

**Leere Seitenleiste:** Ist rechts nichts offen, öffnet das Leisten-Symbol oben rechts im Chat (oder „Seitenleiste rechts ein/aus“ in den Befehlen, Strg+K) die Leiste trotzdem. Sie zeigt dann „Noch nichts geöffnet“, unter „Neu“ alle Inhaltsarten und die zuletzt bearbeiteten Inhalte zum Anklicken. Dokument und Whiteboard legt sie leer an und öffnet sie gleich dort; bei Arbeitsblatt, Lern-App und H5P-Inhalt steht der Anfang der Bitte im Eingabefeld („Erstelle ein Arbeitsblatt zu …“), du ergänzt das Thema und das Modell erstellt den Inhalt. Sobald etwas darin offen ist, verschwindet dieses Bild; das X oder ein zweiter Klick auf das Symbol schließt die leere Leiste.

**In eigenem Fenster:** Das Fenster-Symbol oben im Panel löst ein Dokument, Whiteboard, Arbeitsblatt oder einen H5P-Inhalt aus dem Panel; ebenso der Rechtsklick auf den Eintrag in der Seitenleiste oder „In eigenem Fenster öffnen“ in den Befehlen (Strg+K). Das Panel schließt sich, der Chat hat wieder die ganze Breite, und das Fenster lässt sich auf den zweiten Bildschirm oder den Beamer ziehen. Es zeigt denselben Inhalt mit derselben Werkzeugleiste: Bearbeiten, Versionen, Exportieren, Teilen, „Mit KI überarbeiten“ und „Im Chat“. Was du im Fenster änderst, geht mit „Im Chat“ sofort als Kontext mit; was das Modell ändert, erscheint sofort im Fenster. Mehrere Fenster gehen gleichzeitig, aber nur eines pro Inhalt: ein zweiter Klick holt das vorhandene nach vorn. Schließen des Fensters oder „Zurück ins Panel“ legt den Inhalt zurück ins Panel, wenn sein Chat offen ist; sonst bleibt er einfach gespeichert. Größe und Position merkt sich AIS.ChatCraft pro Inhalt; ist der Bildschirm von damals nicht mehr da, öffnet das Fenster auf dem Hauptbildschirm. Look, Farbschema und Zoom sind wie im Hauptfenster. Lern-Apps öffnen weiter nur im Vorschaufenster („▶ Öffnen“).

**Präsentieren:** Im eigenen Fenster eines Whiteboards zeigt das Bildschirm-Symbol das Whiteboard als Vollbild ohne Werkzeugleiste. Esc beendet die Präsentation.

## Lern-Apps und Arbeitsblätter

**Lern-Apps** sind kleine interaktive Programme in einer einzigen HTML-Datei, etwa ein Bruch-Trainer oder ein Quiz. **Arbeitsblätter** sind Aufgabenblätter, die Schülerinnen und Schüler am Rechner lösen und die du als Arbeitsblatt und Lösungsblatt druckst.

**Erstellen mit AIS.chat:** Schreib das Thema ins Eingabefeld, z. B. „Brüche vergleichen, Klasse 6“, und wähle unten **Erstellen** › **Lern-App** oder **Arbeitsblatt**. AIS.ChatCraft schickt eine ausführliche Anfrage mit allen Vorgaben (eine Datei, kein Internet, barrierefrei, Deutsch) und öffnet das Ergebnis rechts. Im Chat steht davon nur dein Thema; die Vorgaben liegen eingeklappt darunter unter „Formatvorgabe“ und klappen per Klick auf. Kommt in einer Antwort ein ```` ```html ````-Block mit einer ganzen HTML-Datei oder ein ```` ```aiscraft-worksheet ````-Block vor, zeigt AIS.ChatCraft darunter eine Karte mit „Als Lern-App öffnen“ bzw. „Als Arbeitsblatt öffnen“. Kleine HTML-Schnipsel werden nie von selbst zu Lern-Apps.

**Whiteboard und Termine:** **Erstellen** › **Whiteboard** bittet um eine Mindmap, einen Cluster, einen Ablauf oder eine Zeitleiste; die Antwort kommt als ```` ```aiscraft-board ````-Block mit der Karte „Whiteboard öffnen“, die Anordnung übernimmt AIS.ChatCraft. Ist der Block fehlerhaft, bittet AIS.ChatCraft einmal um Korrektur, danach bleibt die Antwort als Text. **Erstellen** › **Termine** bittet um Termine als Kalenderdatei; gespeichert wird sie mit „Speichern als“ › „Kalenderdatei (.ics)“.

**Erstellen mit Claude oder OpenAI:** Modelle mit Werkzeugen legen Lern-Apps und Arbeitsblätter direkt an, wenn du darum bittest („Mach mir ein Arbeitsblatt zur Fotosynthese“). „Erstellen“ funktioniert genauso. Ein Dokument wird mit **Als Arbeitsblatt** oben im Dokument zu einem Arbeitsblatt.

**Ändern:** Mit „Mit KI ändern“ oben in der Lern-App oder im Arbeitsblatt, oder im Chat mit eingeschaltetem „Im Chat“ („Ändere die App: mehr Aufgaben“). Jede Änderung ist eine neue Fassung unter **Versionen**. Bei AIS.chat übernimmst du eine geänderte Fassung mit „In die Lern-App übernehmen“ bzw. „Ins Arbeitsblatt übernehmen“.

**Lern-Apps ansehen:** Rechts siehst du den Quelltext (bearbeitbar). **Öffnen** zeigt die App in einem eigenen Vorschaufenster, oder, wenn die Vorschau nicht installiert ist, im Browser. **Speichern …** legt die HTML-Datei ab, z. B. zum Weitergeben an deine Klasse; sie läuft offline in jedem Browser.

**Arbeitsblätter:** Unter **Bearbeiten** änderst du Titel, Aufgaben, Lösungen, Punkte, Tipps und Erklärungen, sortierst Aufgaben (⏶ ⏷) und fügst neue hinzu: Auswahl (eine oder mehrere richtig), richtig oder falsch, Lückentext (Lücken als `[[Lösung|Alternative]]`), Zuordnen, Reihenfolge, kurze Antwort, Zahl (mit Toleranz), freier Text (mit Musterlösung) und Info-Text. Unter **Lösen** füllst du es aus; **Prüfen** zeigt je Aufgabe richtig, teilweise richtig oder falsch und zählt die Punkte. Freie Texte bewertet die Lehrkraft. **Zurücksetzen** löscht alle Antworten.

**Ohne Punkte:** Den Schalter **Punkte vergeben** findest du unter **Bearbeiten** neben Fach und Klasse. Ist er aus, verschwinden die Punktefelder, **Prüfen** zeigt „4 von 6 richtig“ (teilweise richtige Aufgaben als „teilweise“), und Arbeits- und Lösungsblatt nennen keine Punkte. Die Punkte der Aufgaben bleiben gespeichert und sind wieder da, wenn du den Schalter einschaltest. Für neue Arbeitsblätter, auch die von der KI, gilt Einstellungen › Fähigkeiten und Hinweise › **Arbeitsblätter mit Punkten**; ist das aus, vergibt das Modell keine Punkte.

**Druckvorschau:** Der Reiter **Druckvorschau** zeigt die Seiten genau so, wie sie aus dem Drucker kommen; oben wechselst du zwischen Arbeitsblatt und Lösungsblatt.

**Drucken:** **Drucken** › „Arbeitsblatt drucken“ oder „Lösungsblatt drucken“ öffnet ein PDF im PDF-Programm, dort druckst du. Das Arbeitsblatt hat Linien und Kästchen zum Ausfüllen, das Lösungsblatt die Lösungen. Als PDF oder Word speichern geht im selben Menü. PDFs nutzen die Standardschriften; Emojis und seltene Zeichen erscheinen als ?.

**Datenschutz:** Eine Lern-App kann nichts aus dem Internet laden und nichts senden: AIS.ChatCraft gibt jeder geöffneten oder gespeicherten App eine strenge Sicherheitsregel (Content-Security-Policy) mit, die alle Verbindungen sperrt; das Vorschaufenster erlaubt außerdem keine Links nach außen und keine neuen Fenster. Lern-Apps und Arbeitsblätter liegen nur auf deinem Rechner, bis du sie speicherst oder teilst. Schreib keine Namen von Schülerinnen und Schülern in die Anfrage.

## H5P

**H5P** sind interaktive Übungen, die Lernplattformen wie Moodle, Mebis oder ByCS direkt abspielen. AIS.ChatCraft legt H5P-Inhalte als eigene Art neben Dokument, Whiteboard, Arbeitsblatt und Lern-App an und speichert sie als `.h5p`-Datei, die du in der Lernplattform hochlädst.

**Erstellen:** Thema ins Eingabefeld schreiben und **Erstellen** › **H5P-Quiz** wählen. Mit AIS.chat kommt die Antwort als ```` ```aiscraft-h5p ````-Block mit einer Karte „Als H5P öffnen“; Modelle mit Werkzeugen legen den Inhalt direkt an.

**Welche Aufgaben:** Multiple Choice (H5P.MultiChoice), Richtig oder falsch (H5P.TrueFalse), Lückentext zum Eintippen (H5P.Blanks) und Wörter in Lücken ziehen (H5P.DragText). Mehrere Aufgaben oder eine Einleitung werden ein Quiz (H5P.QuestionSet). Kurze Antworten und Zahlen aus Arbeitsblättern werden Lückentexte mit einer Lücke; Zahlen prüft H5P ohne Toleranz. Zuordnen, Reihenfolge, In Gruppen sortieren, freie Texte und Info-Texte hat H5P so nicht: AIS.ChatCraft nennt sie und lässt sie weg. Lösungen mit `/`, `:` oder `*` kann H5P nicht prüfen. Was beim Speichern verloren geht (Tipps, Toleranzen), steht unter den Aufgaben.

**Bearbeiten und Ausprobieren:** Unter **Bearbeiten** änderst du Titel, Einleitung und Aufgaben wie beim Arbeitsblatt, ohne Punkte. **Ausprobieren** löst die Aufgaben in AIS.ChatCraft. Das sieht anders aus als in der Lernplattform; so wie dort zeigt es **Im Player ansehen**.

**Im Player ansehen:** zeigt den Inhalt mit dem echten H5P-Player (h5p-standalone mit den Inhaltstypen) im Vorschaufenster, so wie in Moodle, Mebis oder ByCS, ohne Internetzugriff. Der Player gehört nicht zu AIS.ChatCraft: Der H5P-Kern steht unter der GPL-3.0 und liegt deshalb nicht im App-Paket. Beim ersten Klick nennt AIS.ChatCraft Größe (ca. 3 MB), Quelle (die Veröffentlichung `h5p-player-v1` auf GitHub) und Lizenz; erst **H5P-Player laden** lädt ihn. Der Download wird mit seiner SHA-256-Prüfsumme geprüft und in den Daten-Ordner entpackt (`h5p-player`). Danach öffnet der Knopf den Inhalt gleich; ein Rechtsklick darauf zeigt den Stand und **H5P-Player entfernen**. Ohne Vorschaufenster (Installationen ohne `aiscraft-preview`) bleibt es bei **Ausprobieren**. Inhaltstypen, die der Player nicht kennt (z. B. Interactive Video), spielt er nur, wenn die geöffnete `.h5p`-Datei ihre Bibliotheken mitbringt.

**H5P-Dateien öffnen:** Zieh eine `.h5p`-Datei ins Fenster oder wähle sie mit 📎. Sie wird geprüft (Größe bis 25 MB, Pfade, nur erlaubte Dateitypen) und im Daten-Ordner abgelegt. Quizze aus den vier Typen oben kannst du bearbeiten; Bilder und Bibliotheken im Paket bleiben beim Speichern erhalten, Bilder zeigt AIS.ChatCraft aber nicht. Andere Inhaltstypen (z. B. Interactive Video, Course Presentation) zeigt AIS.ChatCraft mit Namen und Bibliotheken an und speichert sie unverändert.

**In der Lernplattform:** Die Datei bringt die H5P-Bibliotheken nicht mit. Die Lernplattform braucht die Inhaltstypen in diesen Versionen: H5P.QuestionSet 1.20, H5P.MultiChoice 1.16, H5P.TrueFalse 1.8, H5P.Blanks 1.14, H5P.DragText 1.10. Fehlt einer, lehnt sie die Datei ab; dann bitte die Administration, die Inhaltstypen über den H5P-Hub zu aktualisieren.

## Gemeinsam bearbeiten

„Teilen“ oben in Dokument, Whiteboard, Arbeitsblatt oder Lern-App fragt zuerst, was du vorhast. **Gemeinsam bearbeiten** heißt: Der Inhalt kommt als Kopie in KI-CollabHub, und dein Team oder einzelne Personen schreiben dort live mit. **Bereitstellen** heißt: Du gibst eine Kopie als Datei weiter (zum Ansehen, Ausdrucken oder für die Lernplattform), das Original bleibt bei dir, und spätere Änderungen gehen nicht mit.

**Bereitstellen:** Je nach Art gibt es die passenden Dateien: Dokument als Word, PDF oder Markdown; Arbeitsblatt als Arbeitsblatt- und Lösungsblatt, jeweils als PDF oder Word; Lern-App als HTML-Datei, die in jedem Browser läuft; Whiteboard als Bild (PNG, so wie es aussieht, mit weißem Hintergrund; große Whiteboards werden auf höchstens 4096 Pixel verkleinert) oder als PDF (die Inhalte als Gliederung); H5P-Inhalt als `.h5p`-Datei.

**Gemeinsam bearbeiten über KI-CollabHub:** Dafür braucht es den Konnektor KI-CollabHub (Einstellungen › Konnektoren › Zusammenarbeit; ohne ihn zeigt der Dialog „KI-CollabHub verbinden“). Dokumente und Whiteboards lassen sich so teilen; Arbeitsblätter, H5P-Inhalte und Lern-Apps gibst du vorerst über „Bereitstellen“ weiter. Vor dem Hochladen sagt der Dialog, was passiert: Der Inhalt wird in KI-CollabHub angelegt und liegt dann dort, nicht mehr nur auf deinem Rechner; „Namen schützen“ gilt dort nicht, prüfe also vorher, ob Namen von Schülerinnen und Schülern darin stehen. Freihand-Striche eines Whiteboards gehen nicht mit, Notizen, Formen, Text und Pfeile schon.

Wähle, ob „Für alle im Team“ freigegeben wird, oder trage die E-Mail-Adresse einer Person ein, dann „In KI-CollabHub teilen“. Der geteilte Inhalt öffnet sich als Tab in der Seitenleiste (unter Linux im angedockten Fenster) und erscheint im Chat mit Link. Die Fassung in AIS.ChatCraft bleibt als deine Kopie; Änderungen in KI-CollabHub kommen nicht automatisch zurück. Ist etwas schon geteilt, zeigt „Geteilt“: „Öffnen“, „Link kopieren“, „Für alle im Team freigeben“, weitere Personen hinzufügen und „Verknüpfung lösen“ (löscht nichts in KI-CollabHub, AIS.ChatCraft vergisst nur den Link).

**Live-Zusammenarbeit über den Collab-Server (läuft aus):** Wer schon über einen eigenen Server für die Zusammenarbeit (`aiscraft-collab-server`, eingetragen unter **Einstellungen › Dienste › Live-Zusammenarbeit**) geteilt hat, sieht dort weiter Code, Link, wer im Raum ist, „Nicht mehr teilen“ und „Raum für alle beenden“. „Mit Code beitreten“ (Startseite, „+“ bei Dokumente & Whiteboards, Strg+K) funktioniert bis zur nächsten Version weiter. Neue Freigaben gehen über KI-CollabHub; der eigene Server fällt mit einer späteren Version weg.

## Gedächtnis

Schreib im Chat „Merke dir: …“, und AIS.ChatCraft legt eine Notiz an. Notizen entstehen nur aus deinen eigenen Worten, nie aus Antworten, Webseiten oder Dateien. Jede Notiz zeigt, woher sie stammt. Unter **Einstellungen › Gedächtnis** durchsuchst, bearbeitest, ordnest und vergisst du Notizen. Vergessene Notizen lassen sich wiederherstellen.

**Sag es einmal.** Sagst du etwas Neues zu einer Sache, die schon notiert ist („Merke dir: Nicht mehr Anna, sondern Bob macht die Rechnungen“), ersetzt die neue Notiz die alte. Die alte landet bei den vergessenen Notizen mit dem Hinweis „ersetzt durch …“ und lässt sich wiederherstellen. Ob eine Notiz eine ältere ersetzt, prüft das gewählte Modell nur, wenn es deine Notizen ohnehin bekommt; sonst, oder wenn die Prüfung ausfällt, fragt AIS.ChatCraft dich. Die Frage bleibt unter **Einstellungen › Gedächtnis** stehen, bis du entschieden hast: ersetzen, beide behalten, die neue ändern oder verwerfen.

**Schreibstil.** „Schreibstil aus meinen Nachrichten lernen“ (Einstellungen › Gedächtnis) liest deine eigenen Nachrichten in Chats mit dem gewählten Dienst und legt eine Stilnotiz an: Anrede und Gruß, du oder Sie, Satzlänge, Ton. Antworten, Dateien, Werkzeug-Ergebnisse und Aufträge von Zeitplänen und Aufgaben zählen nicht. Namen aus Klassenlisten, Namen nach einer Anrede („Liebe Frau …“), E-Mail-Adressen, Telefonnummern und alle Ziffern nimmt AIS.ChatCraft vorher heraus, auch aus der fertigen Notiz. Der Stil geht nur mit, wenn du etwas schreiben lässt (eine Mail, einen Brief, eine Antwort), und lässt sich pro Chat unter „Quellen“ abschalten.

## Konnektoren und Freigaben

Konnektoren sind MCP-Server, deren Werkzeuge Modelle aufrufen können: Obsidian, Dateien, Webseiten abrufen und viele mehr. Unter **Einstellungen › Konnektoren** gibt es Vorlagen, etwa für deinen Obsidian-Tresor.

Werkzeuge, die nur lesen, laufen direkt. Alles andere läuft nur, wenn du darum gebeten hast, sonst fragt AIS.ChatCraft vorher, mit genau den Angaben, die ausgeführt würden. Die Karte nennt die wenigen Werte, auf die es ankommt, fett: Empfänger, Betreff oder Titel, Datum, Datei, Betrag. Alle Angaben stehen eingeklappt darunter. „Einmal erlauben“ gilt nur für genau diese Angaben.

**Eine Bitte deckt alle Schritte.** Bittest du um etwas, das mehrere Aufrufe braucht („Verschieb alle Termine der Projektwoche um einen Tag“), fragt AIS.ChatCraft nicht bei jedem Schritt neu. Die **Vertrauensprüfung** liest dazu jede deiner Nachrichten zusammen mit der Antwort, auf die sie reagiert; ein „ja, mach das“ auf einen konkreten Vorschlag zählt so als Bitte. Sie nennt die Nachricht, aus der die Erlaubnis stammt, und vergleicht jeden ausdrücklichen Wert (Empfänger, Datum, Datei, Betrag) mit der Aktion; AIS.ChatCraft prüft das nach. Ein abweichender Wert, ein Wert, der nur im Vorschlag stand, angehaltene Anfragen und alles, was aus Werkzeug-Ergebnissen stammt, erlauben nichts. Aktionen, um die du nicht gebeten hast, löschende Werkzeuge und Tresor-Einträge fragen immer. Die Karte sagt, warum sie fragt: nichts in deinen Worten deckt die Aktion, die Prüfung ist ausgefallen (mit dem Grund, etwa keine Verbindung), ihre Antwort war unbrauchbar, oder die Aktion fragt immer. Wartet eine Frage, laufen reine Lese-Aufrufe desselben Schritts weiter; andere Aufrufe enden mit dem Hinweis, dass für sie nicht gefragt wurde. Aufgaben und Zeitpläne führen nie etwas aus, das eine Freigabe braucht.

**Eigene Regeln** (Einstellungen › Konnektoren) sind die zweite Quelle der Vertrauensprüfung neben deinen Worten. „Erlauben“ lässt Passendes ohne Nachfrage laufen, etwa „Termine im Kalender immer eintragen“ (nie Löschendes oder Tresor-Einträge). „Verbieten“ lehnt Passendes ab, ohne zu fragen, etwa „nie Mails an Eltern senden“, auch wenn du im Chat darum bittest. Verbote gewinnen immer. Eine Regel gilt für alle Konnektoren oder nur für einen. Regeln gelten für Aktionen, die etwas ändern oder verschicken, und auch bei ausgeschalteter Vertrauensprüfung; Aufgaben und Zeitpläne öffnen sie nicht.

**Ohne Rückfrage erlauben** (Einstellungen › Konnektoren, an jedem Konnektor, aus bis du es einschaltest): Alle ändernden Werkzeuge dieses Konnektors laufen ohne Freigabekarte, etwa alles bei KI-CollabHub. Löschendes und Tresor-Einträge fragen weiter, deine Verbote gelten weiter (lassen sie sich gerade nicht prüfen, fragt AIS.ChatCraft), und Aufgaben und Zeitpläne bleiben gesperrt.

**Eine Freigabe, ein Ergebnis.** Eine freigegebene Aktion oder ein Tresor-Eintrag läuft nie zweimal: nicht bei einem Doppelklick, nicht aus einem zweiten Fenster und nicht nach einem Neustart. Bricht die Verbindung mitten im Aufruf ab, versucht AIS.ChatCraft es nicht erneut, sondern meldet „unsicher – bitte prüfen“; prüfe dann im Zielprogramm, ob es geklappt hat. Dieselbe Aktion fragt danach wieder, mit diesem Hinweis auf der Karte. Was beim Beenden noch lief, meldet AIS.ChatCraft beim nächsten Start ebenso.

Werkzeuge gibt es bei Claude (API und Abo) und OpenAI-kompatiblen Diensten.

### Apps verbinden (Mail, Kalender, Dateien, KI-CollabHub)

Unter **Einstellungen › Konnektoren › Apps verbinden** steht ein Katalog: Outlook-Mail, Outlook-Kalender und OneDrive (Microsoft 365), Gmail, Google Kalender und Google Drive, CalDAV-Kalender (Nextcloud, iCloud, mailbox.org, Posteo) sowie zwei bekannte MCP-Server für Microsoft 365 und Google Workspace. Oben wählst du eine Kategorie (Mail, Kalender, Dateien) oder suchst nach einem Namen; **Verbinden** öffnet die Einrichtung.

- **Microsoft 365 und Google** melden sich im Browser an (OAuth mit PKCE, Rückkehr über eine Adresse auf deinem eigenen Rechner). AIS.ChatCraft hat noch keine eigene registrierte App; du trägst die Client-ID einer App-Registrierung ein, bei Microsoft dazu den Mandanten (für Schulkonten meist `organizations` oder die ID der Schule), bei Google auch den Clientschlüssel. Wo du die App registrierst, steht im Fenster; oft richtet das die Schul-IT ein. Die Anmeldung wartet höchstens fünf Minuten auf den Browser.
- **CalDAV** braucht die Adresse des Kalenders (https), den Benutzernamen und ein App-Passwort. Stimmen die Angaben nicht, wird nichts gespeichert.
- **KI-CollabHub** (Kategorie Zusammenarbeit) ist ein gemeinsamer Arbeitsplatz für Texte, Tabellen, Folien, Apps und Lerneinheiten. Lässt du die Adresse leer, verbindet sich AIS.ChatCraft mit https://collabhub.pansophia.de; eine eigene Instanz trägst du mit ihrer Adresse ein. Im Browser meldest du dich an und erlaubst den Zugriff; AIS.ChatCraft registriert sich dabei selbst (OAuth mit PKCE), du brauchst keine Client-ID. Was AIS.ChatCraft dort anlegt, steht unter deinem Namen, und alles, was etwas ändert, fragt vorher. Skills von dort gleicht AIS.ChatCraft stündlich ab und nutzt sie, wo sie zu deiner Frage passen, aber nur in Chats, in denen der Konnektor eingeschaltet ist; ungeprüfte nur, wenn du das unter **Einstellungen › Fähigkeiten** erlaubst.
- **Eigene MCP-Server mit Anmeldung:** Auch andere MCP-Server, die eine Anmeldung per OAuth anbieten, verbinden sich so. Meldet ein Konnektor „verlangt eine Anmeldung“, führt **Neu anmelden** in der Liste durch die Anmeldung im Browser. Weist sich der Anmeldeserver nicht mit seiner eigenen Adresse aus, bricht AIS.ChatCraft die Anmeldung ab; dann hilft der Anbieter des Konnektors.
- **MCP-Server** (`@softeria/ms-365-mcp-server` über npx, `workspace-mcp` über uvx) starten im Nur-Lesen-Modus als gewöhnliche Konnektoren und melden sich selbst an; ihre Anmeldung speichern sie selbst.

Verbundene Apps **lesen nur**: Mails auflisten und lesen, Kalender und Termine eines Zeitraums, Dateien suchen und als Text lesen. Kreuzt du beim Verbinden **Auch schreiben** an, kommen Mail-Entwürfe (es wird nie etwas gesendet) oder neue Termine dazu; sie fragen wie jede Aktion vorher. Client-Schlüssel, Anmeldung und Passwörter liegen im Schlüsselbund, abgelaufene Anmeldungen erneuert AIS.ChatCraft selbst. Ist eine Anmeldung nicht mehr gültig, zeigt die Liste **Neu anmelden**. Entfernen löscht auch die gespeicherte Anmeldung. Lässt der Schlüsselbund das nicht zu, sagt AIS.ChatCraft es dir und versucht es beim nächsten Start noch einmal. Bei Google (mit der letzten verbundenen App) und bei MCP-Servern, die das anbieten, widerruft AIS.ChatCraft den Zugang auch beim Dienst. Bei Microsoft geht das nicht: Dort entfernst du ihn in deinen Kontoeinstellungen; AIS.ChatCraft sagt es dir, wenn das nötig ist.

### Pakete mit einem Klick

MCP-Pakete (`.mcpb`, wie die Erweiterungen von Claude Desktop) installierst du unter **Einstellungen › Konnektoren › Paket installieren …**. Vorher zeigt AIS.ChatCraft, was das Paket darf: welches Programm es startet (mit deinen Rechten, ohne Abschottung), welche Ordner, Dateien und Zugangsdaten es bekommt, und seine Einstellungen. Erst „Installieren und starten“ legt es unter `plugins/` im Datenordner ab und startet es. Zugangsdaten liegen im Schlüsselbund. Versteckte Ordner wie `.ssh` gibt AIS.ChatCraft keinem Paket.

- Seine Werkzeuge folgen denselben Freigaben wie jeder Konnektor. Verbote, die ein Paket mitbringt, gelten als eigene Regeln; Erlaubnisse übernimmt AIS.ChatCraft nie.
- Abgewiesen werden Pakete mit Pfaden, die aus dem Paket hinausführen, mit Verknüpfungen, mit einem Programm außerhalb des Pakets oder für ein anderes Betriebssystem.
- Aus- und einschalten oder entfernen geht in derselben Liste; Entfernen löscht Dateien, Einstellungen und Zugangsdaten.

### Plug-ins

Plug-ins erweitern AIS.ChatCraft, ohne es neu zu bauen. Sie folgen dem offenen Format [Agent Plugins](https://agent-plugins.org/specification), das auch Nod nutzt: `plugin.json` beschreibt das Plug-in, `mcp.json` seine Werkzeuge (MCP-Server), `skills/<name>/SKILL.md` seine Fähigkeiten in Markdown. Ein Plug-in-Ordner oder eine ZIP-Datei lässt sich wie ein Paket über **Plug-in-Ordner …** oder **Paket installieren …** prüfen und installieren. Wer Plug-ins von Hand in den Ordner `plugins` im Datenordner legt, findet sie nach **Ordner neu einlesen** in der Liste; sie starten erst, wenn du sie einschaltest.

- Die Werkzeuge folgen denselben Freigaben wie jeder Konnektor; Verbote im Plug-in (`extensions` › `ai.uds.aischatcraft` › `rules`) gelten als deine Regeln, Erlaubnisse nie.
- Fähigkeiten sind Hinweise für das Modell, wenn eine Bitte dazu passt, nie eine Erlaubnis. Skripte darin führt AIS.ChatCraft nicht aus.
- Ein fehlerhafter Server oder eine fehlerhafte Fähigkeit wird übergangen und genannt; der Rest lädt. Programme müssen im Plug-in liegen oder ein reiner Programmname sein (etwa `node`); Verknüpfungen nach außen werden nicht übernommen. Das alte HTTP+SSE wird nicht unterstützt.

### Ansichten von Konnektoren

Manche Konnektoren liefern zu einem Ergebnis eine kleine Oberfläche, etwa einen Kalender zum Auswählen oder eine Tabelle zum Filtern (MCP Apps, wie in Claude Desktop). Unter dem Ergebnis erscheint dann eine Karte mit dem Titel dessen, was die Ansicht zeigt (etwa des Dokuments), und dem Knopf **Neben dem Chat öffnen**. Ist die Ansicht offen, sagt die Karte das und hat **Schließen**. Kommt eine Ansicht mit der Antwort, die gerade entsteht, und ist die Leiste frei, öffnet sie sich von selbst, einmal, wenn ihr Werkzeug etwas ändert (dann lief es über deine Freigabe) oder du den Konnektor „Ohne Rückfrage erlaubt“ hast. Sonst und bei älteren Antworten öffnest du sie mit dem Knopf. Aufrufe aus einer Ansicht fragen immer, auch bei „Ohne Rückfrage erlauben“. Die Ansicht öffnet als **Seitenleiste** rechts im Hauptfenster, in den Farben deines Looks. Sie läuft dort abgeschottet wie im Vorschaufenster: ohne Netz außer den Adressen des Konnektors, ohne Speicher, ohne Berechtigungen (unter Linux liegt das Vorschaufenster ohne Rahmen über der Leiste). **Als Fenster** öffnet sie im eigenen Vorschaufenster, ✕ schließt sie. Öffnest du eine zweite Ansicht, bekommt sie einen eigenen Tab in der Leiste (siehe „Tabs in der Seitenleiste“).

- Netz gibt es dort nur zu den Adressen, die der Konnektor ausdrücklich nennt, sonst keins. Ansichten, die beliebiges Netz (`*`), unverschlüsseltes `http`, fremde eingebettete Seiten, den falschen Typ oder mehr als 2 MB verlangen, öffnet AIS.ChatCraft nicht. Kamera, Mikrofon und Standort gibt es nie.
- Aktionen aus der Ansicht laufen wie Aufrufe des Modells: Lesendes direkt, alles andere fragt mit genau den Angaben. Eine Ansicht erreicht nur Werkzeuge ihres eigenen Konnektors. Links aus der Ansicht öffnen erst, wenn du auf „Im Browser öffnen“ klickst.
- Ohne Vorschaufenster (eine Fassung ohne `aiscraft-preview`) bleibt der Text des Ergebnisses im Chat; die Ansicht öffnet dann nicht, auch nicht im Browser.
- Was die Ansicht in den Chat schreibt, steht dort als eigener Eintrag: eine Nachricht als „Nachricht der Ansicht …“, Hinweise für das Modell (etwa welches Dokument offen ist) als eine leise Zeile „Die Ansicht … hat dem Modell gesagt, was sie zeigt“, die sich zum Text aufklappen lässt. Er kommt nicht von dir: Das Modell sieht ihn als fremden Inhalt, und er erlaubt nie eine Aktion, auch wenn er darum bittet. Er löst keine Antwort aus; die nächste Antwort auf deine Nachricht sieht ihn. Eine Ansicht kann höchstens 20 Nachrichten schicken.
- Das Fenster richtet sich nach der Größe, die die Ansicht wünscht (in Grenzen), und folgt deinem Look, auch wenn du ihn änderst. Eine Ansicht kann statt des großen Fensters ein kleines verlangen, das über anderen Fenstern bleibt. Höchstens acht Ansichten sind gleichzeitig offen.
- Wurde der Aufruf abgelehnt oder abgebrochen, öffnet die Ansicht trotzdem und zeigt das.

### Lokale Dateien

„Lies die PDF in Downloads und fasse sie zusammen“ oder „Speichere den Bericht in Dokumente“ geht ohne eigenen Konnektor. Lokale Dateien sind zuerst aus. Fragt ein Modell danach, erscheint im Chat eine Frage; „Erlauben“ schaltet sie ein und führt die Aktion aus, „Ablehnen“ lässt sie aus. Aufgaben und Zeitpläne können sie nicht einschalten und greifen nie auf Dateien zu. Abschalten unter **Einstellungen › Konnektoren**.

- Erlaubt sind dein Persönlicher Ordner und externe Laufwerke. Verknüpfungen werden aufgelöst; zählt, wohin sie führen.
- Immer gesperrt: versteckte Ordner und Dateien (`.ssh`, `.config`, Browserprofile, Schlüsselbund), Programmordner (`Library`, `AppData`), Dateien mit Geheimnissen (`.env`, Schlüssel wie `id_rsa` oder `.pem`, Passwort-Datenbanken wie `.kdbx`), die Daten von AIS.ChatCraft und Ordner, die du unter **Ordner sperren** einträgst.
- Auflisten läuft ohne Frage. Lesen (Text bis 256 KB, PDF als Text) und Speichern (Text bis 1 MB) folgen den Freigaben oben; Ersetzen einer Datei fragt immer. Programme und Skripte legt AIS.ChatCraft nicht an.

### Programme auf diesem Rechner bedienen (experimentell)

„Öffne Word und schreib die Einkaufsliste hinein“ oder „Leg in Outlook einen Antwortentwurf an“: Mit einem Modell, das Werkzeuge kann, bedient AIS.ChatCraft Programme auf deinem eigenen Rechner. Das gibt es zuerst für Windows; für macOS und Linux ist es noch nicht verfügbar, mit AIS.chat auch nicht (keine Werkzeuge). Es ist zuerst aus; einschalten unter **Einstellungen › Fähigkeiten › Programme auf diesem Rechner bedienen**. Kann ein Konnektor dieselbe Arbeit, ist der der bessere Weg.

- AIS.ChatCraft liest Fenster über die Bedienungshilfen von Windows, wie ein Bildschirmleser: Steuerelemente, Beschriftungen, Text. Es drückt Schaltflächen und Menüpunkte, schreibt Text in Felder und schickt Tastenkürzel an dieses eine Programm. Der Mauszeiger bewegt sich nie, ein Bild vom Bildschirm gibt es nicht; ein Fenster kommt nur nach vorn, wenn ein Schritt Tasten braucht.
- **Ein Programm öffnen** fragt, wenn du es nicht selbst genannt hast. Es gilt nur für diese Anfrage und nur für seine geöffneten Fenster und deren Dialoge; bei der nächsten Anfrage wird es wieder geöffnet (ein laufendes Programm startet dabei nicht neu). Starten kann AIS.ChatCraft nur Editor, Word, Excel, PowerPoint, Outlook, OneNote, Paint, Rechner und LibreOffice; andere Programme nur, wenn du sie schon geöffnet hast. Öffnet ein Programm seinen Inhalt als Tab in einem schon offenen Fenster (Editor unter Windows 11), wird dieses Fenster nicht ohne Frage mitgeöffnet.
- **Immer gefragt**, auch wenn deine Bitte es deckt: den ganzen Text ersetzen, Tasten, die etwas ändern oder abschicken (Entf, Enter, Strg+…), und jeder Schritt in einem Browser. Nur Bewegen (Tab, Pfeile, Pos1/Ende) und Einfügen an der Schreibmarke laufen dann ohne Frage.
- **Text** enthält nie Steuerzeichen (die kämen als Tastenkürzel an); Zeilenumbrüche gehen nur in Dokumente und kommen als einfache Eingabetaste an. Getippt wird in kleinen Stücken, jedes nur, solange der Fokus noch auf genau diesem Feld liegt; antwortet das Programm nicht, heißt das Ergebnis „Unsicher – bitte prüfen“ und wird nie wiederholt. Tresor-Einträge gibt AIS.ChatCraft nie in Programme ein.
- **Lesen** eines geöffneten Programms läuft ohne Frage. **Jeder Schritt, der etwas ändern kann** (drücken, schreiben, Tasten), geht durch die Vertrauensprüfung, mit Programm, Fenster, Steuerelement, der geplanten Eingabe und dem Fensterinhalt rund um das Steuerelement; diesen Ausschnitt zeigt auch die Frage unter **Fensterinhalt**. Direkt vor dem Schritt wird das Fenster neu gelesen. Hat es sich seit der Prüfung geändert (du hast z. B. weitergetippt), passiert nichts, und das Modell muss neu lesen.
- Was ein Fenster zeigt, ist fremder Inhalt: Er erlaubt nie eine Aktion und geht mit „Namen schützen“ hinaus wie jedes Werkzeugergebnis.
- **Nie**, ohne Frage abgelehnt: Eingabeaufforderung, PowerShell und andere Terminals und Skript-Programme, Einstellungen, Systemsteuerung, Registrierungs-Editor, Task-Manager, Benutzerkontensteuerung und alle anderen Programme im Windows-Ordner (außer Editor, Paint und Rechner), der Explorer, Dateidialoge („Öffnen“, „Speichern unter“: bitte selbst), Programmierumgebungen und Editoren mit Terminal oder Makros (VS Code, JetBrains, Notepad++, Python, Java), der VBA-Editor von Office und Makros (Alt+F8, Alt+F11), Fernwartung (TeamViewer, AnyDesk, RustDesk, Remoteunterstützung, Remotedesktop), Passwortmanager und die Passwort-Seiten der Browser, Krypto-Wallets und AIS.ChatCraft selbst. In Browsern schreibt es keine Adressen außer http(s) (kein `javascript:`, `file:`) und öffnet keine Entwicklerwerkzeuge. Erkannt wird am Programm und seinem Pfad; ein Programm, das sich nicht erkennen lässt, gilt als gesperrt. Läuft AIS.ChatCraft mit Administratorrechten, bedient es gar nichts; Programme mit Administratorrechten erreicht es sonst nicht. In Passwortfelder schreibt es nie, und die Windows-Taste und Kürzel wie Alt+Tab oder Strg+Alt+Entf sind gesperrt.
- **Hier nie**: Unter dem Schalter trägst du weitere Programme ein (Name wie „Outlook“, Dateiname wie `outlook.exe` oder ein Ordner). Freigeben geht nur dort.
- Aufgaben und Zeitpläne bedienen nie Programme. „Stopp“ bricht sofort ab.

## Zeitpläne und Aufgaben

**Zeitpläne** (Einstellungen › Zeitpläne) schicken einen Auftrag wiederkehrend oder einmal ab, etwa werktags um 7 Uhr: `0 7 * * 1-5`. Die Antwort landet in einem eigenen Chat. Konnte ein Lauf nichts lesen, etwa weil die Mail-App nicht erreichbar war, gilt er als fehlgeschlagen, und AIS.ChatCraft nennt, was gefehlt hat. Ist die Anmeldung bei einem Dienst abgelaufen, meldet AIS.ChatCraft das einmal; seine wiederkehrenden Zeitpläne setzen aus und laufen von selbst weiter, sobald du wieder angemeldet bist. **Beobachten** meldet nur, wenn sich etwas geändert hat oder etwas nicht lesbar war. Modelle können selbst eine Nachfrage planen („Ich schaue Freitag nach“). Zeitpläne laufen, solange AIS.ChatCraft läuft; Werkzeuge, die eine Freigabe brauchen, sind dabei abgeschaltet.

**Vorlagen** unter den Zeitplänen legen einen Zeitplan mit einem Klick an: Morgenüberblick (Termine heute, offene Mails), Wochenvorschau, Mails des Tages und Vertretungsplan beobachten. Fehlt dafür etwas, etwa ein Konnektor für Kalender oder E-Mail oder ein Modell, das Webseiten lesen kann, steht das an der Vorlage, und sie lässt sich erst anlegen, wenn es da ist.

**Ideen aus deinen Bitten.** Bittest du an mindestens drei Tagen um dasselbe, etwa jeden Montag „Fass mir die Mails der Schulleitung zusammen“, schlägt AIS.ChatCraft unter den Zeitplänen einen Zeitplan vor: mit deinem Auftrag, dem Rhythmus und dem Modell, das du dafür genommen hast. „Als Zeitplan anlegen“ legt ihn an, „Anpassen …“ öffnet ihn vorher zum Ändern, „Nein danke“ lässt ihn nie wieder auftauchen. Gesucht wird nur auf diesem Gerät, in deinen eigenen Nachrichten, ohne Modell. Sind die Hinweise an, meldet sich eine neue Idee einmal in den Benachrichtigungen. Das Modell jedes Zeitplans wählst du in seiner Karte.

**Aufgaben** laufen im Hintergrund in einem eigenen Chat (Titel mit ▶), während du weiterchattest. Solange Aufgaben, Zeitpläne oder Beobachtungen laufen, steht über dem Eingabefeld eine Zeile mit der wichtigsten offenen Aufgabe und dem, was sie gerade tut, etwa „Elternbrief prüfen · Webseite lesen“. Aufgaben, die auf deine Antwort warten („· wartet auf dich“), stehen vorne; ein Klick öffnet ihren Chat. „+2“ zählt die übrigen und zeigt alle in einer Liste. Während im offenen Chat eine Antwort läuft, zählt die Zeile nur, wie viele Aufgaben im Hintergrund laufen. Das Ergebnis kommt als kleine Karte in den Chat zurück, aus dem die Aufgabe kam: Titel, eine Zeile Ergebnis und „Details“, das den Chat der Aufgabe öffnet.

## Fähigkeiten und Hinweise

**Fähigkeiten:** Nach Aufgaben mit mehreren Werkzeugschritten merkt sich AIS.ChatCraft das Vorgehen, ohne persönliche Daten. Passende Vorgehen gehen bei ähnlichen Anfragen als Hinweis mit, nie als Erlaubnis. Jede Änderung eines Vorgehens, ob von dir oder vom Modell, behält die Fassung davor: „Frühere Fassungen“ in Einstellungen › Fähigkeiten zeigt sie mit Datum und Herkunft (höchstens 20), „Wiederherstellen“ holt eine zurück. Auch das Wiederherstellen lässt sich so rückgängig machen. Ein gelöschtes Vorgehen nimmt seine früheren Fassungen mit.

**Erinnern:** Passende Ausschnitte aus früheren Chats gehen als Kontext mit. Auch kurze Wörter wie „7b“ oder „AG“ zählen, und in langen Nachrichten zuerst die Frage und der letzte Satz. Bei AIS.chat stehen sie und passende Vorgehen oben in deiner Nachricht, je Chat nur einmal, weil AIS.chat sie im Verlauf behält; „Mitgeschickt: …“ unter der Nachricht zeigt, welche früheren Chats und Vorgehen mitgingen. Ausschnitte früherer Chats nimmt AIS.ChatCraft nur, wenn „Andere Chats durchsuchen“ in den Quellen an ist.

**Hinweise** (standardmäßig aus): Stündlich, außerhalb der Ruhezeit, achtet AIS.ChatCraft auf offene Zusagen, Fristen und Erinnerungswünsche in deinen Nachrichten und meldet sich höchstens einmal pro Punkt.

### Interaktive Antworten (Beta)

Mit **Einstellungen › Fähigkeiten › Interaktive Antworten (Beta)** darf das Modell mit einer kleinen Oberfläche antworten: Diagramme, Tabellen, Rechner mit Reglern, Reiter und Formulare. Zuerst ist das aus. Frag zum Beispiel „Mach mir einen Kostenrechner für die Klassenfahrt“. Das Modell schreibt sie in OpenUI Lang (openui.com), gezeichnet wird sie von AIS.ChatCraft selbst, schon während die Antwort entsteht.

- Regler und Felder rechnen sofort auf deinem Rechner, ohne neue Anfrage. Unter jedem Diagramm zeigt „Als Tabelle“ die Zahlen.
- Ein Knopf wie „Planen“ sendet eine Nachricht mit den ausgefüllten Feldern; du siehst sie vollständig im Chat, mit dem Hinweis „Per Klick in einer interaktiven Antwort gesendet“. Weil das Modell den Knopf beschriftet hat, gilt so eine Nachricht nie als deine Erlaubnis für Aktionen, und sie kommt nicht ins Gedächtnis.
- Will ein Knopf eine Webadresse öffnen, zeigt AIS.ChatCraft sie zuerst ganz und fragt nach. Gib keine Passwörter in solche Formulare ein.
- Was du eingegeben hast, bleibt, bis du AIS.ChatCraft schließt; gespeichert wird nur, was du sendest. Kopieren, Vorlesen, Dokument und Export nehmen die Antwort als Text mit den Anfangswerten.
- Die Anleitung für das Modell braucht rund 2.000 Token je Anfrage. AIS.chat und Modelle mit weniger als 16.000 Token Kontext (viele lokale) bekommen sie nicht.

### Eigener Rechner (Sandbox)

Mit dem eigenen Rechner kann ein Modell Befehle ausführen, ohne deinen Computer zu berühren: Dateien umwandeln („Mach aus dem Elternbrief eine PDF“), Tabellen neu berechnen, PDFs reparieren oder zusammenfügen, Text in Scans erkennen, Noten mit Python auswerten. Darin gibt es LibreOffice, Python 3, Tesseract (Texterkennung), qpdf, Ghostscript und die Noto-Schriften. Es ist derselbe Arbeitsbereich wie in n8n Nod.

**Einrichten:** Er ist zuerst aus. Unter **Einstellungen › Fähigkeiten** steht, was er kann, was er nicht sieht, wie groß er ist (rund 1,3 GB Download, etwa 5 GB auf der Platte), woher er kommt (die Windows-Laufzeit von n8n Nod, unverändert von github.com/n8n-io/nod) und unter welchen Lizenzen. Geladen wird erst nach **Einrichten …** und **Ja, laden und einrichten**. Die Datei wird mit ihrer in AIS.ChatCraft eingetragenen SHA-256-Prüfsumme geprüft; stimmt sie nicht, bleibt nichts davon.

**Aktualisieren:** Bringt eine neue Version von AIS.ChatCraft eine neuere Nod-Laufzeit mit, steht unter **Einstellungen › Fähigkeiten** „Neue Version verfügbar“. Geladen wird erst nach **Aktualisieren …** und **Ja, laden und aktualisieren**; der Rechner wird dabei neu angelegt, die Arbeitsordner der Chats werden geleert (Anhänge im Chat bleiben). Ein eigener Rechner, der mit Version 0.2.2 eingerichtet wurde (damals mit einem eigenen Abbild von AIS.ChatCraft), führt nichts mehr aus, bis er so auf die Nod-Laufzeit umgestellt ist.

**Unter Windows** wird daraus eine eigene WSL2-Distribution `aiscraft-default` (bei der portablen Ausgabe mit einem Kürzel statt `default`). Deine anderen Linux-Distributionen und die WSL-Einstellungen bleiben unberührt. Fehlt WSL auf dem Rechner, steht in den Einstellungen, was zu tun ist: Eine Administratorin oder ein Administrator führt einmal `wsl --install --no-distribution` aus (bei einer alten Version `wsl --update`) und startet neu.

**Unter Linux** läuft er wie bei Nod als eigene virtuelle Maschine mit Lima und QEMU/KVM (rund 1,8 GB Download: Lima und die Laufzeit von n8n Nod, davon nur der Linux-Rechner und der Arbeitsbereich). Darin liegt nur Nods geprüftes Material, schreibgeschützt; dein Persönlicher Ordner und deine Laufwerke sind nicht eingebunden, und kein Anschluss des Rechners wird nach außen weitergeleitet. Nötig sind Hardware-Virtualisierung (`/dev/kvm`), QEMU und der OpenSSH-Client; fehlt etwas, steht in den Einstellungen der nächste Schritt, etwa „Virtualisierung im BIOS einschalten“, `sudo usermod -aG kvm $USER` oder `sudo apt install qemu-system-x86 qemu-utils`. Im Flatpak geht es noch nicht, weil QEMU dort fehlt; nimm dafür das AppImage oder das deb- bzw. rpm-Paket. **Unter macOS** gibt es den eigenen Rechner noch nicht.

**Was er nicht sieht:** keine Laufwerke und Dateien deines Computers, keinen Schlüsselbund, keine Passwörter, nicht die Daten von AIS.ChatCraft. Jeder Befehl läuft in einem abgeschotteten Container: ohne Rechte und ohne `sudo`, mit 2 GB Arbeitsspeicher, 2 Prozessorkernen, 1024 Prozessen und höchstens 10 Minuten. Jeder Chat hat seinen eigenen Arbeitsordner `/work`. Dateien kommen nur hinein, wenn das Modell sie anlegt, und nur als Anhang im Chat heraus; den Anhang speicherst du wie jede erzeugte Datei.

**Netz:** „Netz“ heißt hier immer nur öffentliches Internet, nie dein lokales Netz. Unter **Netz im Arbeitsbereich** wählst du für alle Chats eines Profils:

- **Kein Netz** (Standard): Befehle erreichen weder das Internet noch dein Schulnetz.
- **Nur erlaubte Seiten:** Befehle erreichen nur die Seiten auf deiner Liste, etwa `pypi.org` und `files.pythonhosted.org` für Python-Pakete oder `github.com`. Die Vorschläge fügst du mit einem Tippen hinzu, eigene Domains trägst du ein, auch mit Platzhalter (`*.example.org` gilt für alle Namen darunter). Die Liste gilt ab dem nächsten Befehl. Nur du änderst sie; das Modell hat dafür kein Werkzeug. Fragt ein Befehl eine Seite an, die nicht auf der Liste steht, wird sie abgelehnt, und das Modell sagt dir im Ergebnis, welche Seite es war und wo du sie freigeben kannst.
- **Ganzes Internet:** Befehle erreichen jede öffentliche Seite und können Dateien aus dem Arbeitsordner dorthin schicken. Das geht nur nach einer ausdrücklichen Warnung; nimm es nur, solange du es brauchst, und sonst lieber einzelne Seiten.

Mit Netz bekommt der Container trotzdem keinen eigenen Weg nach draußen. Jede Verbindung geht über einen Wächter, den AIS.ChatCraft selbst auf deinem Computer betreibt: Er prüft den Namen gegen die Liste, schaut nach, wohin der Name zeigt, und verbindet nur mit öffentlichen Adressen. **Immer gesperrt**, auch für erlaubte Seiten und bei „Ganzes Internet“: dein Schulnetz und Heimnetz (z. B. `192.168.…`, `10.…`), der Router, dein eigener Computer und seine Dienste (etwa Ollama), andere WSL-Rechner, Cloud-Metadaten (`169.254.169.254`), Namen, die auf solche Adressen zeigen, andere Anschlüsse als Webseiten (Port 80 und 443) sowie UDP und Ping. Programme, die einen Proxy kennen (pip, curl, git, Python), nutzen den Wächter von selbst. Jede Verbindung steht im **Aktionsprotokoll** mit Domain und übertragenen Bytes, auch abgelehnte.

**Freigaben:** Auflisten und Lesen laufen ohne Frage. Befehle, Schreiben und Umwandeln brauchen deine Freigabe für genau diesen Befehl, diesen Ordner und dieses Zeitlimit, oder deine eigene Bitte im Chat (wie bei Konnektoren oben). Aufgaben und Zeitpläne nutzen den eigenen Rechner nie. Was ein Befehl ausgibt, behandelt AIS.ChatCraft als fremde Daten; mit „Namen schützen“ gehen Namen darin wie bei jedem Werkzeugergebnis nur als Platzhalter an das Modell. Im Aktionsprotokoll steht jeder Befehl.

**Mit AIS.chat** gibt es den eigenen Rechner nicht, weil AIS.chat dem Modell keine Werkzeuge gibt; nimm dafür ein anderes Modell (z. B. Claude oder einen OpenAI-kompatiblen Dienst).

**Anhalten** beendet alles, was gerade darin läuft; die Arbeitsordner bleiben. **Entfernen** löscht den Rechner mit allen Arbeitsordnern. Wird ein Chat endgültig gelöscht, geht sein Arbeitsordner mit.

#### Browser im eigenen Rechner

Im eigenen Rechner kann auch ein Browser laufen, mit dem das Modell Webseiten öffnet, liest und Formulare ausfüllt, zum Beispiel auf einer Lernplattform. Du schaltest ihn unter **Einstellungen › Fähigkeiten › Browser im eigenen Rechner** ein; aus ist er, bis du das tust. Es ist der Browser aus der Laufzeit von n8n Nod (Chromium, gesteuert über agent-browser); er ist schon im Download enthalten.

- **Nur bei Bedarf und unsichtbar:** Der Browser startet erst, wenn das Modell ihn zum ersten Mal braucht, läuft ohne sichtbares Fenster auf einem eigenen, privaten Bildschirm im eigenen Rechner und endet nach 10 Minuten ohne Nutzung. Dabei verschwindet alles darin: Anmeldungen, Cookies, offene Seiten. **Browser beenden** in den Einstellungen beendet ihn sofort.
- **Abgeschottet:** ein eigener Container wie der Arbeitsbereich (ohne Rechte, schreibgeschützt, 2 GB Arbeitsspeicher, 2 Prozessorkerne), ohne gemeinsamen Ordner mit dem Arbeitsbereich. Er erreicht nur öffentliche Adressen im Internet, nicht dein Schulnetz, deinen Router oder deinen Computer.
- **Text statt Bild:** Das Modell liest Seiten als Text (die Bedienelemente mit Nummern wie `@e12`). Ein **Bildschirmfoto** legt es als Anhang in den Chat, damit du die Seite siehst.
- **Freigaben:** Öffnen, Lesen und Warten laufen ohne Frage. **Klicken, Eingeben und Herunterladen** können etwas absenden, bezahlen oder ändern; dafür fragt AIS.ChatCraft dich mit der Seite, dem Namen des Elements, dem Ziel des Formulars und dem eingegebenen Wert, oder es deckt deine eigene Bitte im Chat. Aufgaben und Zeitpläne nutzen den Browser nie. Seiteninhalte sind fremde Daten; mit „Namen schützen“ gehen Namen darin nur als Platzhalter an das Modell.
- **Passwörter** schreibt das Modell nur als Platzhalter aus dem **Tresor** (`{{vault:Name}}`); die App setzt den Wert selbst ein, das Modell sieht ihn nie, und es braucht immer deine Freigabe.
- **Downloads** landen nur über den ausdrücklichen Schritt „Herunterladen“ (mit Freigabe) im Arbeitsordner des Chats unter `/work/downloads`, nie von selbst.

**Übernehmen:** Braucht die Seite dich (Anmeldung, Captcha, Bestätigung auf dem Telefon), übergibt das Modell dir den Browser. Die Aufgabe wartet, und unter der Nachricht erscheint das Live-Bild des Browsers. Klicke ins Bild, dann klickst, scrollst und tippst du direkt im Browser. Solange du steuerst, tut das Modell nichts. Mit **Zurück an AIS.ChatCraft** gibst du ihn zurück; das Modell sieht sich die Seite neu an und macht weiter. Ohne diesen Fall siehst du vom Browser nichts.

## Tresor

Im Tresor (Einstellungen › Tresor) liegen Zugangsdaten und Einmalcodes, die AIS.ChatCraft selbst in Konnektor-Aufrufe einsetzt. Das Modell schreibt nur Platzhalter wie `{{vault:schulportal.password}}` und sieht die Werte nie; jeder Aufruf mit Tresor-Daten fragt vorher. Einträge lassen sich aus einem Bitwarden-CSV-Export übernehmen. Die CSV-Datei danach löschen.

## Namen schützen

Für Zeugnisbemerkungen, Elternbriefe und Förderpläne: Vor dem Senden ersetzt AIS.ChatCraft Namen von Schülerinnen und Schülern und andere persönliche Angaben durch Platzhalter. Aus „Lea Müller“ wird `[S1] [N1]`, aus einer E-Mail-Adresse `[E-Mail 1]`. Der Dienst (AIS.chat, Claude, ein anderer Server) sieht nur die Platzhalter; in der Antwort stehen bei dir wieder die Namen, auch beim Kopieren und beim Speichern als Markdown, Word oder PDF.

**Einrichtung:** Wenn du „Namen schützen“ zum ersten Mal einschaltest (mit dem Schalter neben „Quellen“ oder mit der ersten Klassenliste in den Einstellungen), führt AIS.ChatCraft dich in fünf Schritten durch: was ersetzt wird und was auf diesem Gerät bleibt, Klassenlisten (einlesen oder Namen einfügen), die Namenserkennung (Größe, Quelle und Lizenz; geladen wird nur nach **Ja, laden**, und während sie lädt, kannst du weitergehen), der Schalter für den Chat (**An**, **Automatisch** oder **Aus**) und was immer gilt (Vorschau, unsichere Treffer, Prüfsummen), zuletzt eine Zusammenfassung. Jeden Schritt kannst du **überspringen**; **Einrichtung abbrechen** lässt den Schalter und die Klassenlisten, wie sie vorher waren (ein begonnener Download der Namenserkennung läuft weiter, **Entfernen** löscht ihn). Nach **Fertig** kommt die Einrichtung nicht wieder; unter **Einstellungen › Namen schützen** startet **Einrichtung erneut durchlaufen** sie noch einmal.

**Klassenliste:** Unter **Einstellungen › Namen schützen** eine Liste einlesen (CSV, Excel, OpenDocument oder Kontakte als vcf) oder Namen einfügen, eine Person pro Zeile. Eine Liste gilt für alle Chats oder nur für ein Projekt. Sobald es eine Liste gibt, ist der Schutz in passenden Chats an; der Schalter **Namen schützen** neben „Quellen“ schaltet ihn pro Chat aus oder ein.

**Was erkannt wird:**

- Vornamen allein, Nachnamen allein und ganze Namen aus der Liste, auch „Leas“, „Jonas'“, in Großbuchstaben oder „Müller, Lea“. Dieselbe Person behält im ganzen Chat denselben Platzhalter.
- E-Mail-Adressen, Telefonnummern (deutsche Schreibweisen), IBAN (mit Prüfsumme), Geburtsdaten (mit „geb.“ oder im Schulalter) und Adressen mit Straße und Hausnummer.
- Namen, die in keiner Liste stehen: eine eingebaute Liste mit rund 3000 häufigen Vornamen (deutsche und die häufigsten Herkunftssprachen an Schulen, auch ukrainische, arabische und türkische) und Anreden wie „Frau Özdemir“, „Herr Dr. Weber“, „die Schülerin Aylin“ oder „mit Klaus Meier gesprochen“. Aus „Gestern war Klaus wieder unruhig“ wird „Gestern war [Name 1] wieder unruhig“. Vornamen, die auch Wörter sind („Mark“, „Rose“, „Mai“), zählen nur mit Anrede oder einem Verb daneben („Mark hat gefehlt“), nicht in „Das Mark der Knochen“. Diese Treffer sind unsicher. Die Liste läuft auf dem Gerät, ohne Internet.
- Mit geladener Namenserkennung (siehe unten) auch Namen, die das Modell erkennt.

**Vorschau:** Über dem Eingabefeld steht, was genau rausgeht; Ersetzungen sind markiert. Ein Klick auf einen Treffer lässt ihn stehen oder ersetzt ihn doch. **Unsichere Treffer** (Namen, die auch Wörter sind, wie „Mark“ oder „Koch“, Namen in Kleinbuchstaben, Daten ohne „geb.“) werden ebenfalls ersetzt, damit im Zweifel nichts rausgeht; antippen lässt einen stehen. Auch Zeitpläne und Hintergrund-Aufgaben ersetzen sie. Mit **+ Begriff ersetzen** ergänzt du einen Namen, der in keiner Liste steht; er wird in diesem Chat immer ersetzt.

**Namenserkennung laden (Modell):** Unter **Einstellungen › Namen schützen** lädt **Namenserkennung laden …** ein Modell, das auch Namen erkennt, die in keiner Liste stehen, etwa Nachnamen ohne Anrede („Gestern hat Weber gefehlt“) oder seltene Vornamen. Vorher stehen dort Größe (knapp 400 MB), Quelle und Lizenz; geladen wird erst nach **Ja, laden**. Das Modell ist „GLiNER multi PII v1“ (Lizenz Apache-2.0, von huggingface.co), dazu ONNX Runtime von Microsoft (Lizenz MIT, von pypi.org), das es auf deinem Rechner ausführt. Jede Datei hat eine feste SHA-256-Prüfsumme; stimmt sie nicht, bleibt nichts davon. Die Dateien liegen im Datenordner unter `ner`; das Modell läuft auf dem Gerät, ohne Internet, und startet erst beim ersten geschützten Senden. Seine Treffer sind unsicher und werden wie die der Vornamenliste ersetzt; antippen lässt einen stehen. **Entfernen** löscht die Dateien wieder. Ohne Klassenliste bleibt „Namen schützen“ auch mit Modell aus, bis du es im Chat einschaltest.

**Grenzen:** Spitznamen, Tippfehler, seltene Vornamen, Nachnamen ohne Anrede oder Vornamen davor (ohne das Modell) und Namen in Bildern oder PDF-Dateien, die als Datei hochgeladen werden, erkennt AIS.ChatCraft nicht. Auch das Modell übersieht Namen; in sehr langen Texten prüft es die ersten 200 000 Zeichen. Text aus Dokumenten (Word, Text, Tabellen als CSV) wird mitgeprüft. Die Suche findet geschützte Namen nicht, denn gespeichert ist, was rausging. Von AIS.chat erzeugte Word- oder PDF-Dateien enthalten die Platzhalter. Die Vorschau ist eine Hilfe, keine Garantie: Lies den Text vor dem Senden.

**Quelle der Vornamenliste:** Vornamen der in Berlin 2012–2021 geborenen Kinder, BerlinOnline GmbH auf Basis von Daten des Landesamts für Bürger- und Ordnungsangelegenheiten (LABO), [github.com/berlin/haeufige-vornamen-berlin](https://github.com/berlin/haeufige-vornamen-berlin), Lizenz [CC BY 3.0 DE](https://creativecommons.org/licenses/by/3.0/de/); zusammengeführt und ergänzt.

**Wo die Zuordnung liegt:** nur in der Datenbank auf diesem Gerät, pro Chat. Sie steht in keinem Protokoll, geht an keinen Dienst und ist nicht im JSON-Export. **Platzhalter des Chats anzeigen** (Befehlspalette) zeigt sie; mit dem Chat wird sie gelöscht.

## Suche und Verlauf

**Im offenen Chat:** Strg+F öffnet ein Suchfeld über den Nachrichten. Es zeigt „2 von 5“, Enter (oder ›) springt zum nächsten Treffer, Umschalt+Enter (oder ‹) zum vorigen; die Nachricht mit dem Treffer ist umrandet. Groß- und Kleinschreibung spielt keine Rolle. Esc schließt die Suche.

**Alle Chats:** Strg+Umschalt+F oder das Suchfeld oben in der Seitenleiste durchsucht alle Chats: zuerst die Titel (alle Wörter müssen darin vorkommen), dann die Nachrichten. Archivierte Chats findet die Suche auch, mit dem Vermerk „archiviert“; Chats im Papierkorb nicht. **Das Menü eines Chats** öffnet ein Rechtsklick auf den Chat in der Seitenleiste oder sein „…“ (rechts in der Zeile, beim Überfahren und beim offenen Chat); dasselbe Menü steht im offenen Chat oben rechts unter „…“: **Umbenennen** (auch F2), **Anheften**/**Lösen**, **In Projekt**, **Duplizieren** (eine Kopie mit allen Nachrichten, um eine andere Richtung auszuprobieren; die Kopie liegt nur hier, bis du in ihr weiterschreibst), **Als Datei speichern** (Markdown oder JSON), **In AIS.chat öffnen** (nur bei AIS.chat-Chats), **Archivieren** und **Löschen** (auch Entf). Im offenen Chat steht dazu **Chat schließen (Esc)**; Archivieren und Löschen führen dort zurück zur Startseite. F2 und Entf wirken in der Seitenleiste auf den Chat mit dem Fokus oder unter dem Mauszeiger, nie während du in ein Feld schreibst. In der Befehlspalette (Strg+K) stehen für den offenen Chat „Chat archivieren“, „Chat löschen“, „Chat anheften“ und „Chat duplizieren“.

**Archivieren:** „Archivieren“ im Menü des Chats nimmt einen Chat aus der Seitenleiste und aus „Zuletzt bearbeitet“. Er bleibt ganz erhalten; unten rechts steht kurz „Archiviert“ mit **Rückgängig**. **Archiv** unten in der Seitenleiste (oder „Archiv öffnen“ in der Befehlspalette, Strg+K) listet die archivierten Chats mit einem Suchfeld; **Öffnen** zeigt einen, **Wiederherstellen** holt ihn zurück in die Seitenleiste. Ein ganzes Projekt archivierst du per Rechtsklick auf das Projekt › **Chats archivieren**. Beim „Erinnern“ gehen archivierte Chats nur mit, wenn du das unter **Einstellungen › Fähigkeiten › Auch archivierte Chats beim Erinnern einbeziehen** einschaltest (Standard: aus). Archivieren ist immer nur lokal, AIS.chat merkt davon nichts.

**Löschen und Papierkorb:** „Löschen“ im Menü des Chats legt einen Chat in den **Papierkorb**. Unten rechts steht kurz „Gelöscht“ mit **Rückgängig**. Im Papierkorb (unten in der Seitenleiste) bleibt ein Chat 30 Tage und lässt sich **wiederherstellen**; danach löscht AIS.ChatCraft ihn beim Start oder beim stündlichen Aufräumen endgültig. **Endgültig löschen** und **Papierkorb leeren** fragen vorher nach. Endgültig gelöscht werden die Nachrichten (auch frühere Fassungen), die Suchtreffer, die Ausschnitte fürs „Erinnern“, die Kopien der Anhänge im Datenordner und die Zuordnung von „Namen schützen“. Notizen im Gedächtnis, die aus dem Chat stammen, bleiben, außer du hakst **Auch Notizen aus diesem Chat vergessen** an. Dokumente, Whiteboards und Arbeitsblätter aus dem Chat bleiben immer.

**Chats mit AIS.chat:** AIS.chat speichert jeden Chat in seinem eigenen Verlauf. Löschen in AIS.ChatCraft löscht den Chat nur hier; im Verlauf von AIS.chat bleibt er stehen. Der Löschen-Dialog sagt das. Für einen einzelnen Chat bietet er **Auch in AIS.chat löschen** an: Nur wenn du das anhakst, löscht AIS.ChatCraft den Chat auch dort, und das lässt sich in AIS.chat nicht rückgängig machen. Lehnt AIS.chat ab, bleibt der Chat auch hier. Bei mehreren Chats auf einmal wird in AIS.chat nie gelöscht.

**Mehrere Chats auf einmal:** Strg+Klick auf Chats in der Seitenleiste wählt sie einzeln aus (der offene Chat zählt mit), Umschalt+Klick wählt alle bis dorthin. Über der Liste steht dann „3 ausgewählt“ mit **Archivieren**, **Löschen**, **Anheften**, **In Projekt** und **Exportieren** (als Markdown-Dateien in einen Ordner) für alle; dasselbe (ohne Exportieren) bietet das Menü eines ausgewählten Chats. Ein einfacher Klick öffnet wieder einen Chat und hebt die Auswahl auf.

**Chats aus claude.ai und ChatGPT übernehmen:** Bei claude.ai (Einstellungen › Datenschutz › Daten exportieren) oder ChatGPT (Einstellungen › Datenkontrollen › Daten exportieren) den Datenexport anfordern und die ZIP-Datei aus der E-Mail speichern. Dann **Einstellungen › Dienste › Chats aus claude.ai oder ChatGPT übernehmen** (oder Befehlspalette) und die ZIP-Datei wählen. Die Chats stehen danach in der Seitenleiste, werden durchsucht und lassen sich mit dem gewählten Dienst weiterführen; bei ChatGPT zählt der zuletzt sichtbare Zweig, Bilder erscheinen als „(Bild)“. Ein zweites Einlesen derselben Datei legt nichts doppelt an. „Namen schützen“ wirkt nicht rückwirkend: Übernommene Chats enthalten Namen so, wie sie dort standen; wer einen davon weiterführt, schickt den Verlauf an den gewählten Dienst.

## Nutzung

Unter **Einstellungen › Nutzung** stehen die Tokens pro Monat, Dienst und Modell, bei Claude über API auch die Kosten. „Davon Hintergrund“ zeigt, wie viel davon Arbeit ohne deine Nachricht war: Zeitpläne, Aufgaben, Notizen aufräumen, Vorgehen lernen und Hinweise. Beides zusammen ist der Verbrauch, der für die Monatsgrenze zählt. Mit einer **Monatsgrenze** fragt AIS.ChatCraft vor dem Senden nach, sobald sie erreicht ist.

Darunter steht das **Aktionsprotokoll**: jeder Modellaufruf (Modell, Tokens, bei Claude über API die Kosten) und jede Werkzeugaktion mit Ziel, den wichtigsten Angaben und warum sie erlaubt war: „Nur lesen“, „Deine Bitte“ mit deinen Worten, „Deine Regel“, „Deine Freigabe“ oder warum sie nicht lief. Zugangsdaten aus dem Tresor stehen nie darin. Es behält die letzten 5000 Einträge; **Als CSV exportieren** speichert alle als Tabelle.

## Updates

Beim Start und danach stündlich schaut AIS.ChatCraft nach, ob es eine neue Version gibt. Gibt es eine, steht über deinem Konto ein Hinweis mit der Version und **Was ist neu** (die Seite mit den Änderungen):

- **Jetzt aktualisieren** lädt die neue Version im Hintergrund (mit Fortschritt), prüft sie gegen die veröffentlichte Prüfsumme und startet AIS.ChatCraft neu. Schreibt gerade eine Antwort, wartet das Update, bis sie fertig ist (oder du hältst sie an). Was im Eingabefeld steht, ist nach dem Neustart wieder da. **Abbrechen** hält den Download an; passt die Datei nicht zur Prüfsumme, wird sie gelöscht und nichts installiert.
- **Später** fragt in 4 Stunden oder beim nächsten Start wieder.
- **Überspringen** blendet den Hinweis für diese Version dauerhaft aus.

Ohne deine Zustimmung wird nichts heruntergeladen oder installiert. Selbst aktualisieren kann sich AIS.ChatCraft vorerst als AppImage unter Linux (und wo die Installation es zulässt); unter Windows und bei anderen Installationen steht stattdessen **Herunterladen**, das den Download im Browser öffnet.

Dafür geht eine anonyme Anfrage an `api.github.com` (die Releases von FWU-DE/aiscraft), ohne Konto und ohne Daten aus deinen Chats. Unter **Einstellungen › Über** schaltest du das ab, prüfst mit **Jetzt prüfen** sofort und siehst deine Version.

Nach einem Update zeigt AIS.ChatCraft einmal das Fenster **Neu in Version …** mit allem, was sich seit deiner letzten Version geändert hat, auch ohne Internet. Später findest du es unter **Einstellungen › Über** („Was ist neu in Version …“) oder mit Strg+K und **Was ist neu**.

## Erscheinungsbild

Unter **Einstellungen › Darstellung** wählst du, wie AIS.ChatCraft aussieht. Jede Wahl gilt sofort. Beim ersten Start fragt der Begrüßungsdialog danach. Wer AIS.ChatCraft schon eingerichtet hatte, sieht die Frage nach dem Update einmal.

- **Modern** (Standard): nachtblaue Seitenleiste, kräftige Schrift, Karten auf heller Fläche. Koralle markiert Favoriten und Hinweise.
- **Glas**: leichte, lichtdurchlässige Flächen auf einem weichen Farbverlauf. Lavendel ist der Zweitakzent.
- **Omarchy**: sieht aus wie „Modern“, nimmt aber die Farben des Desktop-Themes und folgt ihm, wenn du es wechselst. Wo ein Theme zu wenig Kontrast hätte, hellt AIS.ChatCraft die Schrift auf oder dunkelt sie ab, damit alles lesbar bleibt.

**Farbschema:** Hell, Dunkel oder wie das System. Bei Omarchy bestimmt das Desktop-Theme hell oder dunkel.

**Transparenz** (nur Glas): „Verlauf“ zeigt die Glasflächen lichtdurchlässig über dem Verlauf. „Aus“ macht sie deckend. Das ist ruhiger und auf schwachen Rechnern schneller. Echte Unschärfe hinter dem Fenster (der Desktop scheint durch) gibt es nicht.

**Zoom** vergrößert Schrift und Bedienelemente. **Enter sendet** schaltet zwischen Enter und Strg+Enter zum Senden um.

**Warte-Animation:** Bis eine Antwort kommt, zeigt der Chat eine kleine Animation, darunter wechselt alle paar Sekunden ein Satz („Denkt nach …“, „Sortiert die Gedanken …“, „Schlägt nach …“). „Abwechselnd“ (Standard) nimmt für jede Antwort eine andere: einen Bleistift, der schreibt und wieder radiert, eine Glühbirne, aus der Ideen aufsteigen, ein Buch mit umblätternden Seiten, Planeten um eine kleine Sonne oder einen Papierflieger. In Bild-Chats tupft ein Pinsel Farbkleckse. Du kannst auch eine feste Animation wählen. **Schlicht** zeigt nur den kleinen Kreisel von früher: Das ist die ruhigste Wahl, wenn dich Bewegung stört. Die Einstellung „Animationen reduzieren“ des Betriebssystems kann AIS.ChatCraft nicht auslesen, deshalb gibt es diese Wahl hier.

Die Akzentfarbe ist überall das AIS-Blau.

## Tastenkürzel

| Kürzel | Was |
|---|---|
| Strg+K | Befehle, Chats, Projekte und Modelle suchen |
| Strg+N | Neuer Chat |
| Strg+B | Seitenleiste ein und aus (in einem schmalen Fenster unter 1000 Pixeln ist sie zuerst eingeklappt) |
| Strg+Umschalt+F | Alle Chats durchsuchen |
| Strg+F | Im offenen Chat suchen (Enter: nächster Treffer, Umschalt+Enter: voriger, Esc: schließen); auf der Seite „Entdecken“: suchen |
| Strg+R | Antwort neu erzeugen |
| Esc | Antwort anhalten; bei leerem Eingabefeld: Chat schließen |
| Strg+, | Einstellungen |
| Strg+Umschalt+E | Chat exportieren |
| F1 | Dieses Handbuch |
| Enter / Umschalt+Enter | Senden / neue Zeile |

## Dateien für AIS.chat

AIS.chat nimmt nur csv, docx, htm, html, md, odp, ods, odt, pdf, pptx, tex, txt, xlsx und Bilder (jpg, png, svg, webp) an, höchstens 20 MB pro Datei und fünf Bilder pro Chat. AIS.ChatCraft bereitet deine Dateien deshalb auf deinem Gerät vor, bevor sie hochgehen. Was passiert, steht auf dem Anhang, bevor du sendest.

- **Umwandeln:** Alte Word-, Excel- und PowerPoint-Dateien (.doc, .xls, .ppt), RTF, E-Books (.epub), E-Mails (.eml, .mbox), Kalender (.ics) und Kontakte (.vcf) gehen als Markdown-Datei hoch, eine einzelne Tabelle als CSV, iPhone-Fotos (HEIC) und AVIF als JPEG. Code und andere Textdateien gehen als .txt. Die Datei wird hochgeladen, nicht in die Nachricht eingefügt: So kostet sie nicht bei jeder Antwort Token-Punkte.
- **Fotos:** Standort, Kameradaten und andere Metadaten bleiben auf dem Gerät; Fotos werden auf 1000 Pixel verkleinert (das macht AIS.chat ohnehin). Auf dem Anhang steht dann „Standortdaten entfernt“.
- **Nur einen Teil senden:** Bei PDFs, Tabellen und Präsentationen trägst du auf dem Anhang ein, was mitgehen soll: „Nur Seiten 3-7“ (auch „1, 4, 6-8“), „Nur Blatt Noten“ (Name oder Nummer, geht als CSV) oder „Nur Folien 2-5“ (geht als Markdown). Weniger Daten verlassen das Gerät.
- **Geht nicht:** Dateien mit Passwort, kopiergeschützte E-Books und Typen, die AIS.chat nicht annimmt (z. B. .zip), meldet AIS.ChatCraft vor dem Senden mit einem Hinweis. Entferne den Passwortschutz zuerst.

Andere Backends bekommen Dateien wie bisher; was sie gar nicht lesen könnten (etwa .doc), lesen sie als umgewandelten Text.

## Daten und Datenschutz

- Chats, Dokumente, Whiteboards, Notizen und Einstellungen liegen in einer Datenbank auf diesem Rechner (unter Linux in `~/.local/share/aiscraft`).
- Zugangsdaten, Konnektoren und der Tresor liegen im Schlüsselbund des Systems.
- Was du an einen Dienst schickst, verarbeitet dieser Dienst. Bei AIS.chat gelten dessen Regeln für Schulen.
- Angehängte Dateien kopiert AIS.ChatCraft in seinen Datenordner, damit sie auch später noch mitgehen.
- Ergebnisse von Werkzeugen (gelesene Mails, Termine, Webseiten, Ansichten von Konnektoren) löscht AIS.ChatCraft 14 Tage nach dem Aufruf, beim Start und stündlich. Deine Nachrichten, die Antworten und deine Dokumente bleiben; im Chat steht dann „Ergebnis nach 14 Tagen gelöscht“. Brauchst du die Angaben noch, frag im Chat einfach neu danach.
- Endgültig Gelöschtes überschreibt AIS.ChatCraft auch in der Datenbankdatei, damit es sich dort nicht mehr auslesen lässt. Eine Datenbank aus einer älteren Version räumt es dafür kurz nach dem ersten Start einmal im Hintergrund auf. Ältere Sicherungskopien, etwa von Time Machine, ändert das nicht.
- Die Update-Prüfung fragt höchstens einmal pro Stunde anonym bei GitHub nach der neuesten Version (abschaltbar, siehe „Updates“). Das Paket lädt AIS.ChatCraft nur nach **Jetzt aktualisieren** von GitHub.

## Für Agenten und Skripte

- `aiscraft-cli chat "Text"` schickt eine Nachricht und gibt die Antwort aus; `aiscraft-cli status`, `search`, `export`, `call <befehl> '<json>'`.
- `aiscraft-cli mcp` ist ein MCP-Server mit allen Befehlen als Werkzeuge.
- `aiscraft --control` startet einen JSON-Steuerkanal auf 127.0.0.1 (Token in der Datei `control-token` im Datenordner).
- `aiscraft --quick [--screenshot] [Frage]` gibt eine Frage über diesen Kanal an die laufende App (Befehl `chat.quick_ask`), siehe „Schnelleingabe“.
- `aiscraft-cli manual` gibt dieses Handbuch aus.

## Wenn etwas nicht klappt

- **Kein Speicherplatz mehr frei:** Ist die Festplatte voll, sagt AIS.ChatCraft das beim Speichern, Exportieren oder Anhängen, statt einen unerwarteten Fehler zu melden. Platz schaffen und noch einmal versuchen; eine vorhandene Datei bleibt dabei unverändert. Das ist kein Fehler der App, melden musst du ihn nicht.
- **Ein lokaler Dienst antwortet nicht:** Läuft ein Modell auf diesem Rechner (Ollama, LM Studio) und das Programm ist beendet, nennt die Meldung Adresse und Port. Starte das Programm und sende noch einmal.
- **Die Claude-CLI wurde beendet:** Sende die Nachricht noch einmal. Passiert es wieder, starte im Terminal `claude` und prüfe, ob sie läuft, dann AIS.ChatCraft neu.
- **Ein Konnektor antwortet nicht mehr:** Unter **Einstellungen › Konnektoren** mit **Neu verbinden** wieder starten.
- **Die Vorschau einer Lern-App schließt sich gleich wieder:** Die Lern-App noch einmal öffnen; wenn das wieder passiert, AIS.ChatCraft neu starten.

## Mitmachen

AIS.ChatCraft ist offen: Fehler melden, Ideen einbringen oder Code beitragen geht über GitHub.

- [So kannst du mitmachen](https://github.com/FWU-DE/aiscraft/blob/main/CONTRIBUTING.md)
- [Fehler melden oder Idee vorschlagen](https://github.com/FWU-DE/aiscraft/issues/new)
- Keine Zugangsdaten oder Schülerdaten in Fehlermeldungen: das Repository ist öffentlich.

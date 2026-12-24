# Ansichten: Büroalltag, Unterricht, Alles

Übergabe zu [#303](https://github.com/FWU-DE/aiscraft/issues/303). Wer AIS.ChatCraft als Assistenten im Büro nutzt, soll das Erstellen von Material nicht ständig vor sich haben. Es bleibt erreichbar, liegt aber weiter weg.

`ansichten.figcraft` enthält alle Bildschirme auf drei Seiten (Bildschirme, Zustände, Dunkel). Gebaut wird mit `./build.sh`. Bausteine und Farben kommen aus `design/build` (Entwurf „Modern“).

## Was jede Ansicht zeigt

| Bereich | Büroalltag | Unterricht | Alles |
|---|---|---|---|
| Seitenleiste | Start, Geplant, Bots, Chats | Start, Erstellen, Entdecken, Projekte, Chats | wie heute |
| Startseite | Wartet auf dich, Dein Tag, Geplant | Arbeitsblatt, H5P-Quiz, Lern-App, Zuletzt bearbeitet | wie heute |
| Eingabefeld | Plus, Modell, Mikrofon, Senden | wie Büroalltag | wie heute, „Alle Schalter zeigen“ ist an |
| Mehr Funktionen | alles Ausgeblendete | alles Ausgeblendete | entfällt |

Die Schalter Geplant, Bots, Projekte, Erstellen und Entdecken gelten nur für die Seitenleiste. Eine Ansicht zu wählen setzt sie auf deren Vorgabe. Einzelne Schalter lassen sich danach ändern, ohne dass die Ansicht wechselt.

## Regeln

1. **Ausblenden schaltet nichts ab.** Suche (Strg K), Plus-Menü, Bitten im Chat und Befehle funktionieren in jeder Ansicht gleich.
2. **Immer sichtbar:** offene Freigaben, Dienst und Modell, laufende und gescheiterte Aufgaben, „Namen schützen“ sobald es an ist, der Punkt für „Braucht Aufmerksamkeit“ an den Einstellungen und das AIS.chat-Kontingent, sobald es knapp wird (ab 80 % verbraucht).
3. **Wer die App schon nutzt**, bleibt auf „Alles“ und wird nicht gefragt. Gefragt wird nur beim ersten Start, nach der Wahl des Aussehens und vor den Diensten. „Später entscheiden“ setzt „Alles“.
4. **Wartet etwas in einem ausgeblendeten Bereich**, etwa die Rückfrage eines Bots, steht es trotzdem unter „Wartet auf dich“.

## Bildschirme

| Datei | Was wichtig ist |
|---|---|
| `01`, `03` Start | „Wartet auf dich“ erscheint nur, wenn etwas wartet, das Älteste zuerst. Bei mehreren steht „und 2 weitere“ daneben und öffnet die Liste. |
| `02` Erster Start | Eine Auswahl aus dreien. „Büroalltag“ ist nur in der Zeichnung gewählt. In der App ist nichts vorgewählt und „Weiter“ erst nach der Wahl aktiv. |
| `04` Plus-Menü | Hier liegen auch der Sprachmodus und „Etwas erstellen“ (Untermenü mit den Einträgen von heute). |
| `05` Erstellen im Chat | Das Angebot, „Erstellen“ in die Seitenleiste zu holen, kommt einmal, nach dem ersten so erstellten Ergebnis. „Nein danke“ gilt für immer. |
| `06` Einstellungen | „Ansicht“ ist der erste Bereich. Unter „Erweitert“ stehen Fähigkeiten, Tresor und Nutzung, in „Alles“ ist es aufgeklappt. Zeitpläne erreicht man über „Geplant“ und die Suche. |
| `07` Mehr Funktionen | Listet nur, was gerade ausgeblendet ist, dazu Archiv und Papierkorb. |
| `08` Leer, `09` Lädt, `10` Fehler | Ein Satz sagt, was los ist, ein Knopf hilft weiter. |
| `11` Eingabefeld | Siehe unten. |
| `12` Schmal | Unter 1000 px klappt die Seitenleiste ein wie heute. Karten stehen untereinander, „Geplant“ folgt unter „Dein Tag“. |
| `13` bis `17` Dunkel | Gleiche Anatomie, dunkle Farben aus `design/build/themes.py`. |

## „Dein Tag“

Die Karte zeigt das letzte Ergebnis eines Zeitplans, sie fragt selbst keinen Kalender ab. Vorschlag für die erste Fassung: Der Knopf „Kalender verbinden“ führt zu den Konnektoren und bietet danach den Zeitplan „Tagesüberblick“ an (werktags um 7:00). Enthält die Antwort eine Ablauf-Karte (`aiscraft-card`, Typ `schedule`), zeigt „Dein Tag“ deren erste drei Zeilen, sonst die ersten drei Textzeilen. „Öffnen“ springt in den Chat des Zeitplans. Ist das Ergebnis nicht von heute, steht das Datum dabei.

## Eingabefeld

- Was die Person gegenüber der Vorgabe geändert hat, steht als Marke neben dem Plus: „Namen geschützt“, „Quellen 2 von 4“, „Stil: Einfach“. Das x setzt auf die Vorgabe zurück, ein Klick auf die Marke öffnet die Auswahl.
- Kann ein Dienst Quellen von sich aus nicht nutzen (AIS.chat ohne Zustimmung), ist das keine Änderung und bekommt keine Marke.
- „Etwas erstellen“ setzt eine Marke wie „H5P-Quiz“, der Platzhalter fragt nach dem Thema.
- Der Sprachmodus startet im Plus-Menü. Solange er läuft, ersetzt „Sprachmodus beenden“ Modell, Mikrofon und Senden.
- Reicht die Breite nicht, rutschen die Marken in eine eigene Zeile über den Knöpfen.

## Barrierefreiheit

- Textfarben erreichen hell und dunkel mindestens 4,5:1, Ränder von Auswahlfeldern und Schaltern mindestens 3:1. `build/ansichten.py` rechnet das bei jedem Bau für die verwendeten Farbpaare nach.
- Neue Farbe: `#74869A` für den Rand von Auswahlkarten und für ausgeschaltete Schalter, hell und dunkel.
- Fokus: 2 px in der Akzentfarbe mit 2 px Abstand, in der Seitenleiste in Weiß. Nicht gezeichnet.
- Tastatur: Auswahlkarten und Umschalter mit den Pfeiltasten, Menüs mit Pfeiltasten und Enter, Esc schließt und gibt den Fokus an den Auslöser zurück.
- Die Knöpfe sind 40 px hoch. In der App bleiben sie mindestens so groß.

## Offen

- „Glas“ und „Omarchy“ sind nicht gezeichnet. Dort gelten dieselbe Anatomie und die Farben des jeweiligen Aussehens.
- Mit Nutzenden getestet ist nichts davon.
- Das Handbuch (`crates/ui/manual/de.md`) braucht einen Abschnitt „Ansichten“.

"""AIS.ChatCraft aufgeraeumt v2: Richtung A mit allen Zustaenden. Bausteine aus aiscraft/design/build (Entwurf Modern)."""
import json, os, sys
sys.path.insert(0, os.environ.get("KIT", os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../build")))
import app
from app import W, H, pill, icon_button, avatar, accent_fill, screen, main_area, logo_tile, kbd, segmented, user_msg, para, ai_head
from kit import B, C, ICONS, contrast
from themes import MUTIG, MUTIG_DARK
T = MUTIG

ICONS.update({
    "home": ["M4 11 L12 4 L20 11 L20 20 L14.5 20 L14.5 14 L9.5 14 L9.5 20 L4 20 Z"],
    "bot": ["M6.5 8 L17.5 8 C18.6 8 19.5 8.9 19.5 10 L19.5 17 C19.5 18.1 18.6 19 17.5 19 L6.5 19 C5.4 19 4.5 18.1 4.5 17 L4.5 10 C4.5 8.9 5.4 8 6.5 8 Z M12 8 L12 4.5", ("d", 9, 13, 1.3), ("d", 15, 13, 1.3)],
    "shield": ["M12 3 L19.5 6 L19.5 11.5 C19.5 16 16.2 19.5 12 21 C7.8 19.5 4.5 16 4.5 11.5 L4.5 6 Z M9 12 L11.2 14.2 L15.2 10"],
    "grid": ["M4.5 4.5 L10 4.5 L10 10 L4.5 10 Z M14 4.5 L19.5 4.5 L19.5 10 L14 10 Z M4.5 14 L10 14 L10 19.5 L4.5 19.5 Z M14 14 L19.5 14 L19.5 19.5 L14 19.5 Z"],
    "compass": [("c", 12, 12, 8.5), "M15.5 8.5 L13.5 13.5 L8.5 15.5 L10.5 10.5 Z"],
    "image": ["M4 5 L20 5 L20 19 L4 19 Z M4 16 L9 11.5 L13 15 L15.5 13 L20 16.5", ("c", 15.5, 9, 1.4)],
    "layers": ["M12 4 L20.5 8.5 L12 13 L3.5 8.5 Z M4 12.5 L12 17 L20 12.5 M4 16.5 L12 21 L20 16.5"],
})
CHATS = ["Antwort an Druckerei Lindner", "Tagesordnung Jour fixe", "Reise nach Leipzig", "Zusammenfassung Förderrichtlinie", "Rückfragen zur Ausschreibung"]
WORKS = [("sheet", "Arbeitsblatt Brüche", "Arbeitsblatt, gestern"), ("note", "Ideen Themenwoche Wasser", "Whiteboard, Freitag"), ("file", "Handreichung Medienbildung", "Dokument, 5. Januar")]
CREATE = [("sheet", "Arbeitsblatt", "Am Rechner oder auf Papier"), ("quiz", "H5P-Quiz", "Für Moodle, Mebis und ByCS"), ("grid", "Lern-App", "Interaktiv, läuft im Browser"),
          ("note", "Whiteboard", "Mindmap, Ablauf oder Zeitleiste"), ("file", "Dokument", "Brief, Konzept oder Handreichung"), ("image", "Bild", "Zeichnung, Foto oder Grafik")]

def toggle(b, p, on=True):
    t = b.row(p, "Schalter an" if on else "Schalter aus", w=46, h=26, radius=13, pad=3, main="max" if on else "min", fill=C["accent"] if on else "#74869A")
    b.ellipse(t, 20, C["on_accent"] if on else "#FFFFFF"); return t

# ---------------------------------------------------------------- Seitenleiste
def item(b, p, icon, label, on=False, count=None, wait=False):
    r = b.row(p, f"Eintrag {label}", gap=11, pad=[0, 10, 0, 12], h=38, radius=12, sizingH="fill", fill=C["side_active"] if on else None)
    if icon: b.icon(r, icon, 18, C["side_active_ink"] if on else C["side_ink2"])
    b.txt(r, label, 15, "SemiBold" if on else "Regular", C["side_active_ink"] if on else C["side_ink2"], fillW=True, maxLines=1)
    if count: b.txt(r, count, 13, "SemiBold", C["side_ink2"])
    return r

def side(b, a, nav, chats=CHATS, more="Mehr Funktionen", rooms=None, label="Chats", icons=None):
    s = b.col(a, "Seitenleiste", w=268, sizingV="fill", pad=[18, 14, 14, 14], gap=8, fills=C["side_fills"], clip=True)
    br = b.row(s, "Marke", gap=10, pad=[0, 4, 6, 4], sizingH="fill"); logo_tile(b, br, 34)
    b.txt(br, "AIS.ChatCraft", 19, "Bold", C["side_ink"], ls=-0.2); b.spacer(br); b.icon(br, "panel", 19, C["side_muted"])
    if rooms:
        sw = b.row(s, "Räume", gap=2, pad=4, radius=16, fill=C["side_search"], sizingH="fill")
        for ic, l in (("home", "Assistent"), ("layers", "Werkstatt")):
            on = l == rooms
            t = b.row(sw, f"Raum {l}", gap=7, h=40, radius=12, sizingH="fill", main="center", fill=C["surface"] if on else None)
            b.icon(t, ic, 17, "#0C2E4E" if on else C["side_ink2"]); b.txt(t, l, 14.5, "SemiBold", "#0C2E4E" if on else C["side_ink2"])
    n = b.row(s, "Neu", gap=8, h=42, radius=999, sizingH="fill", main="center", fill=C["side_new_fill"])
    b.icon(n, "plus", 18, C["on_accent"], weight=2.2); b.txt(n, "Neuer Chat" if rooms != "Werkstatt" else "Neues Material", 15, "SemiBold", C["on_accent"])
    sr = b.row(s, "Suche", gap=8, pad=[0, 8, 0, 12], h=38, radius=999, fill=C["side_search"], sizingH="fill")
    b.icon(sr, "search", 17, C["side_search_ink"]); b.txt(sr, "Suchen", 14.5, "Regular", C["side_search_ink"]); b.spacer(sr); kbd(b, sr, "Strg K", C["side_ink2"], C["side_line"])
    nv = b.col(s, "Bereiche", gap=2, sizingH="fill", pad=[6, 0, 0, 0])
    for x in nav: item(b, nv, *x)
    b.spacer(s, "v", 6)
    h = b.row(s, "Kopf Chats", pad=[0, 10, 0, 12], h=24, sizingH="fill"); b.txt(h, label, 13, "SemiBold", C["side_muted"])
    l = b.col(s, "Verlauf", gap=2, sizingH="fill")
    for i, c in enumerate(chats): item(b, l, icons[i] if icons else None, c)
    b.spacer(s, "v")
    if more: 
        m = item(b, s, "grid", more); b.icon(m, "chevr", 15, C["side_muted"])
    ft = b.row(s, "Konto", gap=10, pad=[10, 6, 2, 6], sizingH="fill", stroke=C["side_line"], sides=[1, 0, 0, 0])
    avatar(b, ft, "JB", 36); b.txt(ft, "Julia Berger", 14.5, "SemiBold", C["side_ink"]); b.spacer(ft); icon_button(b, ft, "sliders", C["side_ink2"], 19, 36)
    return s

# ---------------------------------------------------------------- Bausteine
def eingabe(b, p, w, ph="Schreib, was du brauchst …", hoch=True, plus_on=False, raum=26, chips=(), sprache=False):
    c = b.col(p, "Eingabe", w=w, gap=10, pad=[18, 12, 12, 18], radius=22, fill=C["surface"], stroke=C["composer_stroke"], effects=C["composer_effects"])
    b.txt(c, ph, 17, "Regular", C["muted"])
    if hoch: b.spacer(c, "v", raum)
    r = b.row(c, "Werkzeuge", gap=8, sizingH="fill")
    icon_button(b, r, "plus", C["accent_ink"] if plus_on else C["ink2"], 21, 40, fill=C["accent_soft"] if plus_on else C["chip_fill"], name="Hinzufügen")
    for ic, l in chips:
        k = b.row(r, l, gap=7, pad=[0, 8, 0, 12], h=40, radius=999, fill=C["accent_soft"]); b.icon(k, ic, 17, C["accent_ink"]); b.txt(k, l, 14, "SemiBold", C["accent_ink"]); b.icon(k, "x", 15, C["accent_ink"])
    b.spacer(r)
    if sprache: pill(b, r, "Sprachmodus beenden", "accent2", icon="speaker", size=14, pad=(10, 16, 10, 14)); return c
    m = b.row(r, "Modell", gap=5, pad=[0, 8, 0, 8], h=40); b.txt(m, "AIS.chat, GPT-5", 13.5, "Medium", C["muted"]); b.icon(m, "chev", 14, C["muted"])
    icon_button(b, r, "mic", C["ink2"], 20, 40)
    s = b.row(r, "Senden", w=40, h=40, radius=20, main="center", **accent_fill()); b.icon(s, "up", 20, C["on_accent"], weight=2.4)
    return c

def gruss(b, col, titel="Guten Morgen, Julia.", sub="Montag, 11. Januar"):
    b.txt(col, sub, 15, "Medium", C["muted"]); b.spacer(col, "v", 2); b.txt(col, titel, 40, "Bold", C["ink"], ls=-0.8); b.spacer(col, "v", 20)

def karte(b, p, name, **kw):
    kw = {**dict(gap=0, pad=[16, 18, 16, 18], radius=16, sizingH="fill", fill=C["surface"], stroke=C["surface_stroke"]), **kw}
    return b.col(p, name, **kw)

def kopf(b, p, t, link=None):
    r = b.row(p, f"Kopf {t}", sizingH="fill", gap=8); b.txt(r, t, 17, "Bold", C["ink"]); b.spacer(r)
    if link: b.txt(r, link, 14, "SemiBold", C["link"])

def wartet(b, col):
    k = b.row(col, "Wartet auf dich", gap=14, pad=[14, 14, 14, 16], radius=16, sizingH="fill", fill=C["accent2_soft"], stroke=("#F3C4B3" if not C["dark"] else "#6B3A28"))
    b.icon(k, "mail", 21, C["accent2_ink"]); t = b.col(k, "Text", gap=1, sizingH="fill")
    b.txt(t, "Wartet auf dich: Antwort an Druckerei Lindner", 15.5, "Bold", C["ink"], fillW=True)
    b.txt(t, "Entwurf steht. Gesendet wird erst, wenn du ihn freigibst.", 14, "Regular", C["ink2"], fillW=True)
    pill(b, k, "Entwurf prüfen", "primary", size=14, pad=(10, 16, 10, 16))

def heute(b, col):
    r = b.row(col, "Karten", gap=14, sizingH="fill", cross="stretch" if False else "min")
    k = karte(b, r, "Tagesüberblick", h=214, gap=11); kopf(b, k, "Dein Tag", "Öffnen")
    for z, t in (("10:00", "Jour fixe Redaktion, Unterlagen liegen bereit"), ("13:30", "Abstimmung mit der Druckerei"), ("15:00", "Durchsicht Ausschreibung")):
        q = b.row(k, z, gap=12, sizingH="fill", cross="min"); b.txt(q, z, 14.5, "SemiBold", C["accent_ink"], w=42, lh=20); b.txt(q, t, 14.5, "Regular", C["ink"], fillW=True, lh=20)
    b.spacer(k, "v"); b.txt(k, "Aus Kalender und Mail, heute um 7:00", 13, "Regular", C["muted"])
    k = karte(b, r, "Geplant", h=214, gap=11); kopf(b, k, "Geplant", "Alle")
    for t, z in (("Tagesüberblick", "Werktags um 7:00"), ("Förderportal prüfen", "Montags um 8:00"), ("Wochenbericht entwerfen", "Freitags um 14:00")):
        q = b.col(k, t, gap=0, sizingH="fill"); b.txt(q, t, 14.5, "SemiBold", C["ink"]); b.txt(q, z, 13.5, "Regular", C["muted"])

def buehne(b, m, w=760, oben=56):
    body = b.col(m, "Start", sizingH="fill", sizingV="fill", cross="center", pad=[oben, 24, 24, 24]); return b.col(body, "Spalte", w=w)

NAV_A = [("home", "Start", True), ("calendar", "Geplant", False, "3"), ("bot", "Bots", False, "2")]

def a_start(b, x, y, n, plus=False):
    root, a = screen(b, n, x, y, T); side(b, a, NAV_A); m = main_area(b, a); c = buehne(b, m); gruss(b, c); eingabe(b, c, 760, plus_on=plus)
    b.spacer(c, "v", 18); wartet(b, c); b.spacer(c, "v", 14); heute(b, c)
    return root

def a_unterricht(b, x, y, n):
    root, a = screen(b, n, x, y, T)
    side(b, a, [("home", "Start", True), ("pen", "Erstellen"), ("compass", "Entdecken"), ("folder", "Projekte", False, "3")], ["Erkläre Photosynthese", "Bewertungsraster Referat", "Quiz: Zellbestandteile", "Elternbrief zur Klassenfahrt"])
    m = main_area(b, a); c = buehne(b, m); gruss(b, c); eingabe(b, c, 760); b.spacer(c, "v", 22); kacheln(b, c, CREATE[:3]); b.spacer(c, "v", 24); kopf(b, c, "Zuletzt bearbeitet", "Alle"); b.spacer(c, "v", 10); werke(b, c)

def kacheln(b, c, items):
    for i in range(0, len(items), 3):
        if i: b.spacer(c, "v", 14)
        r = b.row(c, "Kacheln", gap=14, sizingH="fill")
        for ic, t, s in items[i:i + 3]:
            k = karte(b, r, t, h=126, gap=8); b.icon(k, ic, 24, C["accent_ink"]); b.spacer(k, "v"); b.txt(k, t, 16.5, "Bold", C["ink"]); b.txt(k, s, 13.5, "Regular", C["muted"], fillW=True, lh=18)

def werke(b, c):
    k = karte(b, c, "Liste", pad=[4, 18, 4, 18])
    for i, (ic, t, s) in enumerate(WORKS):
        r = b.row(k, t, gap=12, h=50, sizingH="fill", stroke=C["line"] if i else None, sides=[1, 0, 0, 0] if i else None)
        b.icon(r, ic, 19, C["ink2"]); b.txt(r, t, 15, "SemiBold", C["ink"]); b.spacer(r); b.txt(r, s, 13.5, "Regular", C["muted"])

def dimm(b, root): b.node("rectangle", root, name="Abdunkeln", x=0, y=0, w=W, h=H, fill=C["overlay"])
def menue(b, root, x, y, w):
    return b.col(root, "Menü", x=x, y=y, w=w, gap=2, pad=8, radius=18, fill=C["surface"], stroke=C["surface_stroke"], effects=C["modal_effects"])
def mzeile(b, m, ic, t, rechts=None, on=False, h=42):
    r = b.row(m, t, gap=12, h=h, pad=[0, 12, 0, 12], radius=12, sizingH="fill", fill=C["accent_soft"] if on else None)
    b.icon(r, ic, 19, C["ink2"]); b.txt(r, t, 15, "Medium", C["ink"]); b.spacer(r)
    if rechts: rechts(r)
    return r

def a_plus(b, x, y, n):
    root = a_start(b, x, y, n, plus=True); m = menue(b, root, 412, 276, 372); chev = lambda r: b.icon(r, "chevr", 16, C["muted"])
    wert = lambda s: (lambda r: (b.txt(r, s, 14, "Regular", C["muted"]), b.icon(r, "chevr", 16, C["muted"])))
    mzeile(b, m, "clip", "Datei anhängen"); mzeile(b, m, "globe", "Webseite anhängen")
    b.box(m, "Linie", h=1, fill=C["line"], sizingH="fill")
    mzeile(b, m, "book", "Quellen", wert("Alle")); mzeile(b, m, "pen", "Antwortstil", wert("Normal")); mzeile(b, m, "shield", "Namen schützen", lambda r: toggle(b, r, False))
    b.box(m, "Linie", h=1, fill=C["line"], sizingH="fill")
    mzeile(b, m, "speaker", "Sprachmodus starten")
    mzeile(b, m, "layers", "Etwas erstellen", wert("Dokument, Quiz, Bild"))

def a_chat(b, x, y, n):
    root, a = screen(b, n, x, y, T); side(b, a, [("home", "Start"), *NAV_A[1:]], ["Themenwoche Wasser", *CHATS[:4]]); m = main_area(b, a)
    h = b.row(m, "Kopfzeile", pad=[16, 20, 12, 28], sizingH="fill"); b.txt(h, "Themenwoche Wasser", 20, "Bold", C["ink"]); b.spacer(h); icon_button(b, h, "more", C["ink2"], 20, 40)
    body = b.col(m, "Verlauf", sizingH="fill", sizingV="fill", cross="center", pad=[20, 24, 20, 24]); c = b.col(body, "Spalte", w=720, gap=20, sizingV="fill")
    user_msg(b, c, "Ordne die Ideen aus der Redaktionsrunde bitte als Mindmap.", 440)
    q = b.col(c, "Antwort", gap=14, sizingH="fill"); ai_head(b, q, "GPT-5")
    para(b, q, "Ich habe die 14 Ideen in vier Gruppen sortiert: Trinkwasser, Meere, Klima und Technik. Das Whiteboard kannst du direkt weiter bearbeiten.")
    k = b.row(q, "Ergebnis", gap=14, pad=[14, 14, 14, 16], radius=16, sizingH="fill", fill=C["surface"], stroke=C["surface_stroke"]); b.icon(k, "note", 24, C["accent_ink"])
    t = b.col(k, "Text", gap=1, sizingH="fill"); b.txt(t, "Ideen Themenwoche Wasser", 16, "Bold", C["ink"]); b.txt(t, "Whiteboard mit 14 Karten", 14, "Regular", C["muted"]); pill(b, k, "Öffnen", "primary", size=14, pad=(10, 18, 10, 18))
    v = b.row(q, "Angebot", gap=8, sizingH="fill", pad=[0, 0, 0, 2]); b.txt(v, "Brauchst du das öfter? „Erstellen“ kann in der Seitenleiste stehen.", 14, "Regular", C["ink2"]); b.spacer(v)
    pill(b, v, "Anzeigen", "ghost", size=13.5, pad=(8, 14, 8, 14)); pill(b, v, "Nein danke", "plain", size=13.5, pad=(8, 10, 8, 10))
    b.spacer(c, "v"); eingabe(b, c, 720, "Schreib eine Nachricht …", hoch=False)

def umschalter(b, p, items, active, size):
    sg = b.row(p, "Umschalter", gap=2, pad=3, radius=999, fill=C["sunken"])
    for l, ic in items:
        on = l == active; q = b.row(sg, l, gap=7, h=40, pad=[0, 16, 0, 14], radius=999, fill=(C["accent"] if on else None))
        b.icon(q, ic, 17, C["on_accent"] if on else C["ink2"]); b.txt(q, l, size, "SemiBold", C["on_accent"] if on else C["ink2"])

def wahl(b, p, ic, t, s, punkte, on):
    k = b.col(p, f"Ansicht {t}", gap=10, pad=20, radius=18, sizingH="fill", h=292, fill=C["surface"] if not on else C["accent_soft"], stroke=C["accent"] if on else "#74869A", sw=2 if on else 1)
    r = b.row(k, "Kopf", sizingH="fill"); b.icon(r, ic, 28, C["accent_ink"]); b.spacer(r)
    if on:
        q = b.row(r, "Gewählt", w=24, h=24, radius=12, main="center", **accent_fill()); b.icon(q, "check", 15, C["on_accent"], weight=2.4)
    else: b.ellipse(r, 24, C["surface"], stroke="#74869A", strokeWeight=1.5)
    b.txt(k, t, 20, "Bold", C["ink"]); b.txt(k, s, 14.5, "Regular", C["ink2"], fillW=True, lh=20); b.spacer(k, "v")
    for z in punkte:
        q = b.row(k, z, gap=9, sizingH="fill"); b.icon(q, "check", 15, C["accent_ink"]); b.txt(q, z, 14, "Medium", C["ink2"], fillW=True)

def a_erst(b, x, y, n):
    root, a = screen(b, n, x, y, T); m = main_area(b, a); body = b.col(m, "Mitte", sizingH="fill", sizingV="fill", cross="center", main="center"); c = b.col(body, "Spalte", w=900)
    logo_tile(b, c, 44); b.spacer(c, "v", 20); b.txt(c, "Wofür nutzt du AIS.ChatCraft vor allem?", 36, "Bold", C["ink"], ls=-0.6); b.spacer(c, "v", 6)
    b.txt(c, "Danach richtet sich, was du zuerst siehst. Alles andere bleibt erreichbar, und du kannst jederzeit wechseln.", 16.5, "Regular", C["ink2"], fillW=True, lh=24); b.spacer(c, "v", 26)
    r = b.row(c, "Auswahl", gap=16, sizingH="fill")
    wahl(b, r, "home", "Für den Büroalltag", "Mail, Termine und wiederkehrende Aufgaben.", ["Dein Tag auf einen Blick", "Zeitpläne und Bots", "Freigaben vor dem Senden"], True)
    wahl(b, r, "book", "Für den Unterricht", "Material erstellen und mit Klassen arbeiten.", ["Arbeitsblätter, Quiz, Lern-Apps", "Assistenten aus AIS.chat", "Projekte je Klasse"], False)
    wahl(b, r, "layers", "Für alles", "Du willst alle Funktionen gleich sehen.", ["Beide Bereiche zusammen", "Modell und Quellen immer sichtbar"], False)
    b.spacer(c, "v", 26); f = b.row(c, "Fuß", sizingH="fill"); pill(b, f, "Später entscheiden", "plain", size=15, pad=(12, 4, 12, 0)); b.spacer(f); pill(b, f, "Weiter", "primary", size=15, pad=(12, 28, 12, 28))

def a_einst(b, x, y, n):
    root = a_start(b, x, y, n); dimm(b, root); mw, mh = 960, 680
    m = b.row(root, "Einstellungen", x=(W - mw) / 2, y=(H - mh) / 2, w=mw, h=mh, radius=24, cross="min", fill=C["surface"], stroke=C["surface_stroke"], effects=C["modal_effects"], clip=True)
    rail = b.col(m, "Bereiche", w=236, sizingV="fill", gap=2, pad=[22, 12, 16, 14], fill=C["sunken"]); b.txt(rail, "Einstellungen", 22, "Bold", C["ink"]); b.spacer(rail, "v", 12)
    for ic, l in (("grid", "Ansicht"), ("cloud", "Dienste"), ("plug", "Konnektoren"), ("memory", "Gedächtnis"), ("shield", "Namen schützen"), ("palette", "Darstellung"), ("info", "Über")):
        on = l == "Ansicht"; r = b.row(rail, l, gap=11, h=40, pad=[0, 12, 0, 12], radius=12, sizingH="fill", fill=C["accent"] if on else None)
        b.icon(r, ic, 18, C["on_accent"] if on else C["ink2"]); b.txt(r, l, 15, "SemiBold" if on else "Regular", C["on_accent"] if on else C["ink2"])
    b.spacer(rail, "v", 10); r = b.row(rail, "Erweitert", gap=11, h=40, pad=[0, 12, 0, 12], sizingH="fill"); b.icon(r, "chevr", 18, C["ink2"]); b.txt(r, "Erweitert", 15, "Regular", C["ink2"])
    q = b.row(rail, "Hinweis", pad=[0, 0, 0, 41]); b.txt(q, "Fähigkeiten, Tresor, Nutzung", 13, "Regular", C["muted"], w=150, lh=17)
    c = b.col(m, "Inhalt", sizingH="fill", sizingV="fill", pad=[22, 28, 20, 32]); hr = b.row(c, "Kopf", sizingH="fill"); b.txt(hr, "Ansicht", 28, "Bold", C["ink"]); b.spacer(hr); icon_button(b, hr, "x", C["ink2"], 20, 40, fill=C["chip_fill"])
    b.txt(c, "Was du ausblendest, bleibt unter „Mehr Funktionen“ und in der Suche. Gelöscht wird nichts.", 15, "Regular", C["ink2"], fillW=True, lh=21); b.spacer(c, "v", 16)
    umschalter(b, c, [("Büroalltag", "home"), ("Unterricht", "book"), ("Alles", "layers")], "Büroalltag", 15); b.spacer(c, "v", 14)
    b.txt(c, "In der Seitenleiste zeigen", 16, "Bold", C["ink"]); b.spacer(c, "v", 2)
    def zeile(t, s, on, last=False): app.setting_row(b, c, t, s, lambda r: toggle(b, r, on), last=last)
    zeile("Geplant", "Zeitpläne und Aufgaben im Hintergrund", True); zeile("Bots", "Helfer mit eigenem Chat und eigenen Anweisungen", True)
    zeile("Projekte", "Chats mit gemeinsamen Dateien und Anweisungen", False); zeile("Erstellen", "Dokumente, Arbeitsblätter, Quiz, Lern-Apps, Bilder", False); zeile("Entdecken", "Assistenten und Lernszenarien aus AIS.chat", False, True)
    b.spacer(c, "v", 8); b.txt(c, "Im Eingabefeld", 16, "Bold", C["ink"]); zeile("Alle Schalter zeigen", "Quellen, Antwortstil und Erstellen direkt statt im Plus-Menü", False, True)


def leerzeile(b, k, t, s, knopf):
    b.txt(k, t, 14.5, "Regular", C["ink2"], fillW=True, lh=21); b.spacer(k, "v"); r = b.row(k, "Knopf"); pill(b, r, knopf, "ghost", size=14, pad=(10, 16, 10, 16))

def z_leer(b, x, y, n):
    root, a = screen(b, n, x, y, T); s = side(b, a, [("home", "Start", True), ("calendar", "Geplant"), ("bot", "Bots")], [], label="Noch keine Chats"); m = main_area(b, a); c = buehne(b, m); gruss(b, c, "Willkommen, Julia."); eingabe(b, c, 760); b.spacer(c, "v", 18)
    r = b.row(c, "Karten", gap=14, sizingH="fill", cross="min")
    k = karte(b, r, "Dein Tag", h=186, gap=8); kopf(b, k, "Dein Tag"); leerzeile(b, k, "Verbinde Kalender und Mail. Dann steht hier jeden Morgen, was ansteht.", "", "Kalender verbinden")
    k = karte(b, r, "Geplant", h=186, gap=8); kopf(b, k, "Geplant"); leerzeile(b, k, "Lass einen Auftrag regelmäßig laufen, etwa freitags den Wochenbericht.", "", "Zeitplan anlegen")

def z_fehler(b, x, y, n):
    root, a = screen(b, n, x, y, T); side(b, a, NAV_A); m = main_area(b, a); c = buehne(b, m); gruss(b, c)
    k = b.row(c, "Nicht angemeldet", gap=14, pad=[14, 14, 14, 16], radius=16, sizingH="fill", fill=C["surface"], stroke="#74869A"); b.icon(k, "info", 21, C["accent2_ink"]); t = b.col(k, "Text", gap=1, sizingH="fill")
    b.txt(t, "Du bist bei AIS.chat abgemeldet", 15.5, "Bold", C["ink"]); b.txt(t, "Dein Text bleibt stehen. Zum Senden meldest du dich neu an.", 14, "Regular", C["ink2"], fillW=True); pill(b, k, "Neu anmelden", "primary", size=14, pad=(10, 16, 10, 16)); b.spacer(c, "v", 14)
    eingabe(b, c, 760); b.spacer(c, "v", 18); r = b.row(c, "Karten", gap=14, sizingH="fill", cross="min")
    k = karte(b, r, "Dein Tag", h=186, gap=8); kopf(b, k, "Dein Tag"); leerzeile(b, k, "Der Überblick von 7:00 ist gescheitert: Der Kalender war nicht erreichbar.", "", "Jetzt ausführen")
    k = karte(b, r, "Geplant", h=186, gap=11); kopf(b, k, "Geplant", "Alle")
    for t, z, f in (("Tagesüberblick", "Gescheitert, heute um 7:00", 1), ("Förderportal prüfen", "Montags um 8:00", 0), ("Wochenbericht entwerfen", "Freitags um 14:00", 0)):
        q = b.row(k, t, gap=8, sizingH="fill"); b.txt(q, t, 14.5, "SemiBold", C["ink"]); b.spacer(q)
        if f: b.icon(q, "info", 15, C["accent2_ink"])
        b.txt(q, z, 13, "Medium" if f else "Regular", C["accent2_ink"] if f else C["muted"])

def z_laden(b, x, y, n):
    root, a = screen(b, n, x, y, T); side(b, a, NAV_A); m = main_area(b, a); c = buehne(b, m); gruss(b, c); eingabe(b, c, 760); b.spacer(c, "v", 18); r = b.row(c, "Karten", gap=14, sizingH="fill", cross="min")
    k = karte(b, r, "Dein Tag", h=214, gap=14); kopf(b, k, "Dein Tag"); b.txt(k, "Überblick wird erstellt: Kalender lesen", 14.5, "Regular", C["ink2"])
    for w in (270, 220, 180): b.rect(k, w, 12, C["sunken"], radius=6, name="Platzhalter")
    k = karte(b, r, "Geplant", h=214, gap=11); kopf(b, k, "Geplant", "Alle")
    for t, z in (("Tagesüberblick", "Läuft gerade"), ("Förderportal prüfen", "Montags um 8:00"), ("Wochenbericht entwerfen", "Freitags um 14:00")):
        q = b.col(k, t, gap=0, sizingH="fill"); b.txt(q, t, 14.5, "SemiBold", C["ink"]); b.txt(q, z, 13.5, "Regular", C["muted"])

def z_mehr(b, x, y, n):
    root = a_start(b, x, y, n); m = menue(b, root, 262, 392, 330); chev = None
    b.txt(b.row(m, "Kopf", pad=[8, 12, 6, 12]), "In deiner Seitenleiste ausgeblendet", 14, "SemiBold", C["muted"])
    mzeile(b, m, "layers", "Erstellen", lambda r: b.icon(r, "chevr", 16, C["muted"])); mzeile(b, m, "folder", "Projekte"); mzeile(b, m, "file", "Dokumente"); mzeile(b, m, "compass", "Entdecken"); mzeile(b, m, "history", "Archiv und Papierkorb")
    b.box(m, "Linie", h=1, fill=C["line"], sizingH="fill"); mzeile(b, m, "sliders", "Seitenleiste anpassen")

def z_eingabe(b, x, y, n):
    root, a = screen(b, n, x, y, T); m = main_area(b, a); c = buehne(b, m, 820, 44)
    for t, kw in (("Standard: nichts weicht ab", {}), ("Abweichungen stehen sichtbar im Feld", {"chips": [("shield", "Namen geschützt"), ("book", "Quellen 2 von 4")]}), ("Auftrag zum Erstellen gewählt", {"chips": [("quiz", "H5P-Quiz")], "ph": "Zu welchem Thema?"}), ("Sprachmodus läuft", {"sprache": True, "ph": "Ich höre zu …"})):
        b.txt(c, t, 15, "SemiBold", C["ink2"]); b.spacer(c, "v", 8); eingabe(b, c, 820, hoch=False, **kw); b.spacer(c, "v", 30)

def z_schmal(b, x, y, n):
    app.W = 640
    try: root, a = screen(b, n, x, y, T)
    finally: app.W = 1280
    m = main_area(b, a); h = b.row(m, "Oben", pad=[14, 16, 0, 16], gap=6, sizingH="fill"); icon_button(b, h, "panel", C["ink2"], 20, 44, name="Seitenleiste zeigen"); b.spacer(h); icon_button(b, h, "plus", C["ink2"], 21, 44, name="Neuer Chat")
    body = b.col(m, "Start", sizingH="fill", sizingV="fill", pad=[14, 24, 24, 24]); c = b.col(body, "Spalte", w=592); gruss(b, c); eingabe(b, c, 592); b.spacer(c, "v", 16)
    k = b.col(c, "Wartet auf dich", gap=12, pad=16, radius=16, sizingH="fill", fill=C["accent2_soft"], stroke="#F3C4B3"); b.txt(k, "Wartet auf dich: Antwort an Druckerei Lindner", 15.5, "Bold", C["ink"], fillW=True); b.txt(k, "Entwurf steht. Gesendet wird erst, wenn du ihn freigibst.", 14, "Regular", C["ink2"], fillW=True); pill(b, k, "Entwurf prüfen", "primary", size=14, pad=(12, 18, 12, 18)); b.spacer(c, "v", 14)
    k = karte(b, c, "Dein Tag", gap=11); kopf(b, k, "Dein Tag", "Öffnen")
    for z, t in (("10:00", "Jour fixe Redaktion, Unterlagen liegen bereit"), ("13:30", "Abstimmung mit der Druckerei"), ("15:00", "Durchsicht Ausschreibung")):
        q = b.row(k, z, gap=12, sizingH="fill", cross="min"); b.txt(q, z, 14.5, "SemiBold", C["accent_ink"], w=42, lh=20); b.txt(q, t, 14.5, "Regular", C["ink"], fillW=True, lh=20)

HELL = [("01-start-buero", a_start), ("02-erster-start", a_erst), ("03-start-unterricht", a_unterricht), ("04-plus-menue", a_plus), ("05-erstellen-im-chat", a_chat), ("06-einstellungen-ansicht", a_einst), ("07-mehr-funktionen", z_mehr)]
ZUST = [("08-leer", z_leer), ("09-laedt", z_laden), ("10-fehler", z_fehler), ("11-eingabe-zustaende", z_eingabe), ("12-schmal", z_schmal)]
DUNKEL = [("13-dunkel-start-buero", a_start), ("14-dunkel-erster-start", a_erst), ("15-dunkel-einstellungen", a_einst), ("16-dunkel-fehler", z_fehler), ("17-dunkel-eingabe", z_eingabe)]
if __name__ == "__main__":
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); cmds = []; i = 0
    for pi, (pn, tok, scr) in enumerate([("1 Bildschirme", MUTIG, HELL), ("2 Zustände", MUTIG, ZUST), ("3 Dunkel", MUTIG_DARK, DUNKEL)]):
        T = tok; cmds.append({"command": "page.rename" if pi == 0 else "page.add", "params": {"name": pn}})
        for k, (n, fn) in enumerate(scr):
            i += 1; b = B(f"s{i}_"); fn(b, (k % 3) * 1380, (k // 3) * 900, n); cmds += b.cmds
            cmds.append({"command": "file.export", "params": {"ids": [{"$ref": b.named["screen"]}], "format": "png", "scale": 1.5, "path": f"{root}/screens/{n}.png"}})
    cmds.append({"command": "text.missingFonts"}); json.dump(cmds, open(f"{root}/build/script.json", "w"))
    schlecht = 0
    for nm, t in (("hell", MUTIG), ("dunkel", MUTIG_DARK)):
        g = lambda k: t.get(k, k)
        for f, h, mn in [("ink", "surface", 4.5), ("ink2", "surface", 4.5), ("muted", "surface", 4.5), ("muted", "main_fill", 4.5), ("ink2", "accent2_soft", 4.5), ("ink2", "accent_soft", 4.5), ("accent_ink", "accent_soft", 4.5), ("accent_ink", "surface", 4.5), ("accent2_ink", "surface", 4.5), ("accent2_ink", "accent2_soft", 4.5), ("link", "surface", 4.5), ("on_accent", "accent", 4.5), ("ink2", "sunken", 4.5), ("muted", "sunken", 4.5), ("#74869A", "surface", 3), ("#74869A", "main_fill", 3), ("accent", "surface", 3)]:
            v = contrast(g(f), g(h))
            if v < mn: print("ZU WENIG", nm, f, h, round(v, 2)); schlecht += 1
    print("Kontrast geprüft, zu wenig:", schlecht)

#!/usr/bin/env python3
"""Regenerate the original right-aligned mascots and postcard landscapes."""
from pathlib import Path
from xml.sax.saxutils import escape

ASSETS = Path(__file__).resolve().parents[1] / "assets"
INK = "#334157"
FAMILIES = (
    "clear", "fair", "cloud", "fog", "drizzle", "rain", "showers", "sleet",
    "snow", "storm", "hail",
)


def p(d, fill, stroke="", sw=3, extra=""):
    line = f' stroke="{stroke}" stroke-width="{sw}" stroke-linecap="round" stroke-linejoin="round"' if stroke else ""
    return f'<path d="{d}" fill="{fill}"{line}{extra}/>'


def circle(x, y, r, fill, stroke="", sw=3):
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{fill}"' + (f' stroke="{stroke}" stroke-width="{sw}"' if stroke else "") + "/>"


def oval(x, y, rx, ry, fill):
    return f'<ellipse cx="{x}" cy="{y}" rx="{rx}" ry="{ry}" fill="{fill}"/>'


def rect(x, y, w, h, r, fill):
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{fill}"/>'


def group(body, t=""):
    return "<g" + (f' transform="{t}"' if t else "") + ">\n" + body + "\n</g>"


def move(body, dx, dy, secs, sway=True, bounds=""):
    end = ";0 0" if sway else ""
    a = f'<animateTransform attributeName="transform" type="translate" values="0 0;{dx} {dy}{end}" dur="{secs}s" repeatCount="indefinite"/>'
    return group(a+"\n"+body) if not bounds else f'<g data-bounds="{bounds}">\n{a}\n{body}\n</g>'


def face(x, y, mood="smile"):
    cheek = oval(x-19, y+5, 6, 3.2, "#f29bac")+oval(x+19, y+5, 6, 3.2, "#f29bac")
    eyes = circle(x-11, y-1, 2.9, INK)+circle(x+11, y-1, 2.9, INK)
    mouths = {
        "smile": "M-4 3q4 6 8 0",
        "sleep": "M-3 5q3 -2 6 0",
        "surprise": "M-2 5a2 2 0 1 0 4 0a2 2 0 1 0 -4 0",
        "shy": "M-4 4q4 3 8 0",
    }
    if mood == "sleep":
        eyes = group(p("M-15 -1q4 4 8 0m14 0q4 4 8 0", "none", INK, 2.4), f"translate({x} {y})")
    return cheek+eyes+group(p(mouths[mood], "none", INK, 2.4), f"translate({x} {y})")


def star(x, y, color, size=1):
    return group(p("M0 -8Q2 -2 8 0Q2 2 0 8Q-2 2 -8 0Q-2 -2 0 -8Z", color), f"translate({x} {y}) scale({size})")


def sun():
    rays = p("M82 13v11m0 118v-11m-65-53h11m108 0h11m-111-44 8 8m76 76 8 8m0-92-8 8m-76 76-8 8", "none", "#cc8b52", 4)
    return rays+circle(82, 78, 42, "#ffda85", INK, 4)+p("M57 55q11-12 24-12", "none", "#ffedba", 4)+face(82, 81)


def moon():
    return (p("M103 25C82 28 68 45 68 65c0 25 24 44 49 37 10-3 18-11 24-20-2 28-23 50-52 50-33 0-58-25-58-56 0-34 29-59 61-55 4 1 8 2 11 4Z", "#f7e3ae", INK, 4)
            +p("M48 53q5-10 14-16", "none", "#fff4d5", 3)
            +face(86, 108, "sleep")+star(123, 47, "#eee8ff", 1.1)+star(147, 63, "#c4d2f3", .65))


def cloud(paint, mood, high=False):
    if high:
        shape = "M33 106C14 106 9 88 16 75c5-10 15-15 26-15 5-24 24-39 47-37 23 1 42 21 43 47 15 0 25 9 25 19 0 10-8 17-22 17Z"
    else:
        shape = "M33 109C14 109 10 92 14 81c4-11 14-16 27-16 8-20 23-32 44-31 22 0 36 14 40 33 18-1 30 8 31 21 0 12-10 21-25 21Z"
    return p(shape, paint, INK, 4)+p("M56 59q10-12 23-12", "none", "#ffffff", 3.7, ' opacity=".62"')+face(85, 82, mood)


def drops():
    def d(x, y):
        return group(p("M0-8c3 5 6 7 6 11a6 6 0 0 1-12 0c0-4 3-6 6-11Z", "#a9d8f6", INK, 2.6), f"translate({x} {y})")
    return d(60, 127)+d(85, 139)+d(110, 127)


def bolt():
    return p("m90 101-26 35h18l-7 22 31-37H89l10-20Z", "#ffc867", INK, 3.7)


def flake(x, y, color, s=1):
    return group(p("M-6 0H6M-3-5l6 10m0-10-6 10", "none", color, 2.5), f"translate({x} {y}) scale({s})")


def mascot(k, day, glyph=False):
    if k == "clear":
        return sun() if day else moon()
    if k == "fair":
        lamp = group(sun() if day else moon(), "translate(61 -1) scale(.66)")
        return lamp+group(cloud("#fff8ee" if day else "#e2e8fc", "smile"), "translate(1 34) scale(.9)")
    kind = {
        "cloud": ("#f2eee9", "#c8d3e6", "sleep"),
        "fog": ("#e6f4f3", "#cbd8e9", "sleep"),
        "drizzle": ("#d5e9fb", "#c6d9f6", "shy"),
        "rain": ("#d5e8fd", "#bdcdef", "shy"),
        "showers": ("#e5edfc", "#c6d7f0", "surprise"),
        "sleet": ("#d9f1f4", "#bcdef0", "shy"),
        "snow": ("#f6fbff", "#d9eaff", "smile"),
        "storm": ("#d8c9f0", "#cbb9ef", "surprise"),
        "hail": ("#dde0fa", "#c6c8ef", "surprise"),
    }
    light, dark, mood = kind[k]
    front = cloud(light if day else dark, mood, k in ("rain","cloud","storm","hail"))
    if k == "cloud":
        front = group(cloud("#dae5e7" if day else "#a5b6d2", "sleep"), "translate(60 -2) scale(.56)")+group(front,"translate(1 15) scale(.94)")
    if k == "fog":
        front += p("M46 123h50m15 0h14m-68 13h63", "none", INK, 3.1)
    if k == "storm":
        front += bolt()
    if k == "snow":
        front += flake(66,128,INK,1.1)+flake(111,128,INK,1.1)+flake(88,144,INK)
    if k == "hail":
        front += "".join(p(f"M{x} {y-5}l5 3v6l-5 3-5-3v-6Z","#eaf6ff",INK,2.4) for x,y in [(60,127),(89,142),(118,126)])
    if glyph and k in ("drizzle","rain","showers","sleet"):
        front += drops()
    return front


# The left sky is deliberately open for legible live text. The shore rises only on
# the illustration side. Colors are matte, with no gradients or specular streaks.
# sky, back ridge, near ridge, water, near bank, detail
DAY = {
    "clear": ("#ffe9d4","#edbb98","#81a68c","#91c5b7","#64947d","#3f7367"),
    "fair": ("#eef2dc","#c7d7a4","#92b491","#a9d4c8","#759e7a","#51785f"),
    "cloud": ("#e9edf0","#bdced6","#8aaba8","#b1c9ca","#728f9a","#537482"),
    "fog": ("#edf0e7","#c7d6cf","#a7beb6","#c0d0cb","#8ca8a1","#677f7b"),
    "drizzle": ("#e6eef7","#c1cfe3","#8fafa9","#a5c7d4","#73999b","#527c89"),
    "rain": ("#e3edf8","#b7c8df","#7195a4","#8fb7ca","#62899c","#487583"),
    "showers": ("#e1f0ee","#b6d9d4","#7daaa7","#83bbca","#629b89","#427c76"),
    "sleet": ("#e4f0f3","#c3d9e3","#9ebac7","#b1ced9","#87abbc","#6b94a6"),
    "snow": ("#edf3fc","#c9daf1","#adc7df","#c2def1","#e1edf9","#86a9c8"),
    "storm": ("#ebe6f4","#bbb1d5","#918cb6","#9998ba","#817aa4","#655f83"),
    "hail": ("#edf0f7","#cbcbe6","#a1a1bd","#a8bfd3","#8b99b7","#6d7b97"),
}
NIGHT = {
    "clear": ("#263449","#334760","#496475","#3e6b79","#345b68","#6595a0"),
    "fair": ("#29384d","#3e536a","#516f78","#496e7b","#3c6269","#7ba29c"),
    "cloud": ("#2d3747","#49586d","#5a697d","#596e81","#4e6072","#8da4ad"),
    "fog": ("#2f424a","#536a73","#657b80","#617e82","#5d777a","#91aaa8"),
    "drizzle": ("#2a3950","#435a75","#5f7c88","#416c82","#455f76","#80abbe"),
    "rain": ("#25354e","#354e74","#4b6884","#466b8a","#3e5b70","#729bb2"),
    "showers": ("#283b52","#385d73","#507c7f","#3d748a","#34666d","#81adb5"),
    "sleet": ("#2d3f53","#496681","#678497","#54809b","#62849a","#88b1c7"),
    "snow": ("#293953","#465d80","#6d87a7","#7396b7","#b1cadf","#a4c4e3"),
    "storm": ("#302d46","#493e62","#594e79","#5b567b","#514768","#8b7bad"),
    "hail": ("#30394e","#444762","#65708b","#54728d","#626d86","#9aaad0"),
}
RIDGE = {
    "clear":"M350 288Q440 197 499 188q39-8 74 13 54-84 99-84 45 0 88 52V340H350Z",
    "fair":"M336 309q66-86 132-84 44-64 103-71 69-12 98 50 42-18 91 2v134H336Z",
    "cloud":"M325 306Q448 217 480 218q52 1 88 18 98-59 192-41v145H325Z",
    "fog":"M335 318q88-81 167-83 62-2 107 8 76-22 151-38v135H335Z",
    "drizzle":"M337 300q121-76 181-69 83 11 133-58 52 6 109 30v137H337Z",
    "rain":"M333 305Q445 215 525 203l32 18 113-49 90 23v145H333Z",
    "showers":"M324 320q89-92 148-110 69-16 121 18 69-56 167-57v169H324Z",
    "sleet":"M338 319l109-79 54-24 45-54q7-7 15 0l44 46 66-34 89 47v119H338Z",
    "snow":"M316 328l107-80 81-54 42-60q7-9 13-1l38 52 56-23 74-56q8-10 16 2l17 26v206H316Z",
    "storm":"M335 306l90-62 64-15 57-44 34 9 67-52 113 26v172H335Z",
    "hail":"M348 318q57-63 116-70l47 6 51-62 33-16 49 39 116-32v157H348Z",
}


def tree(x,y,s,ink,snow=False):
    canopy = p("M0-62q4 1 19 28h-8l13 17H7v10H-7v-10h-17l13-17h-8Q-4-61 0-62Z",ink)
    if snow:
        canopy += p("M0-61Q9-54 18-36l-9-2-4 4-5-6-5 6-4-4-9 2Q-8-56 0-61Zm-15 31q7 1 10-2l5 5 5-5q3 3 10 2l8 13h-46Z","#f1f7ff")
    return group(canopy,f"translate({x} {y}) scale({s})")


def hut(x,y,size,day,snow):
    roof="#986b65" if day else "#51465e"
    body="#e5aa8b" if day else "#a47d77"
    return group(p("M-24 0v-24l20-21 25 20V0Z",body)
        +p("M-30-23-8-49H8l22 24h-8L-5-42l-19 19Z","#f5f9ff" if snow else roof)
        +rect(-15,-19,10,9,2,"#ffe2a1")+rect(3,-15,8,15,2,roof),f"translate({x} {y}) scale({size})")


def shore(k, day):
    sky, back, near, water, bank, ink = (DAY if day else NIGHT)[k]
    art = rect(0,0,760,340,0,sky) + p(RIDGE[k],back)
    if k=="snow":
        art += p("M504 194l42-60q8-10 14 1l41 55-22-9-9 7-14-13-15 13-10-1Zm163-43 60-45q8-10 16 2l17 26v35l-20-18-13 10-9-11-15 6-13-1Z","#edf6ff" if day else "#abbfdb")
    art += p("M359 311Q448 242 507 242q90 0 138-18 45-21 115-19v135H359Z",near)
    art += p("M0 316q107-17 230-16 129 1 252-43 107-38 278-27v110H0Z",water)
    art += p("M0 334Q143 317 292 322q77 4 176-27 93-30 118-29-43 18-79 42 65 21 253-17v49H0Z",bank)
    if k=="snow":
        art += p("M30 331q139-16 253-11 68 4 125-14 40-12 83-19-24 30-58 36 155 17 327-27v44H0Z","#eef6ff" if day else "#adc6e0")
        art += p("M561 302l30-8 29 5-27 8Z M636 262l38-5 34 4-37 8Z","#e5f4fc" if day else "#9cb6cf")
        art += tree(738,274,.98,ink,True)+tree(691,272,.72,ink,True)+hut(639,277,.91,day,True)
    elif k=="fog":
        art += p("M369 253q77-15 203-9 112 6 188-19v13q-94 24-199 17-106-4-192 7Z",sky,extra=' opacity=".79"')
        art += p("M441 275q56-14 158-9 73 4 161-16v10q-77 19-163 17-83-4-156 7Z",sky,extra=' opacity=".64"')
        art += tree(706,272,.57,ink)
    elif k in {"clear","fair","cloud","showers"}:
        art += tree(726,265,1.03,ink)+tree(680,264,.68,ink)
        if k != "cloud":
            art += hut(631,266, .82 if k=="clear" else 1.01,day,False)
        if k=="clear":
            art += p("M467 290q20-6 42-2m50 6q14-5 31-3m50 6q18-6 31-3","none",ink,2.4, ' opacity=".52"')
        else:
            art += p("M467 291h32m53 3h47m36-12h29","none",ink,2.2, ' opacity=".42"')
    elif k in {"sleet","hail"}:
        art += p("M473 301l23-10 32 2-17 8-28 4ZM570 281l24-12 21 8-18 8ZM650 303l32-12 38 1-32 11Z",sky, extra=' opacity=".74"')
        art += tree(746,260,.84,ink)+tree(714,262,.62,ink)
    else:
        art += p("M600 265h120v8H600zm11 8h6v22h-6zm86 0h6v17h-6Z",ink)
        art += tree(730,262,.92,ink)+tree(708,260,.57,ink)
        art += p("M522 299q13-7 28-4m34 12q14-6 23-5m57-14h28","none",sky,2.1, ' opacity=".51"')
    return art


def weather_particles(k, day):
    if k not in {"rain","drizzle","showers","sleet","snow","storm","hail"}:
        return ""
    ice = k in {"snow","hail","sleet"}
    paint = "#f4fbff" if ice else "#397899" if day else "#b1d8f0"
    if k=="snow":
        dx,dy,sec = 8,72,8
    elif k=="drizzle":
        dx,dy,sec = -8,77,2.7
    else:
        dx,dy,sec = -19,84,1.8 if k in {"rain","storm","showers"} else 2.6
    track = [(475,6),(510,48),(549,14),(575,63),(605,30),(649,8),(674,59),(712,25),(751,56)]
    if k=="drizzle":
        track=track[::2]
    cycle = ""
    for n in range(-2,4):
        for i,(x,y) in enumerate(track):
            x=x+n*dx
            y=y+n*dy+135
            if k=="snow":
                cycle += circle(x,y,1.45+(i%3)*.65, paint)
            elif ice and (i%2==0 or k=="hail"):
                cycle += circle(x,y,2+(i%3)*.5, paint)
            else:
                ln = 9 if k=="drizzle" else 15+(i%3)*4
                cycle += p(f"M{x} {y}l{-round(ln*.26)} {ln}","none",paint,2.0 if k=="drizzle" else 2.8)
    return '<g clip-path="url(#shower)">\n'+move(f'<g opacity="{.54 if day else .61}">{cycle}</g>',dx,dy,sec,False)+'</g>'


def scene(k, day):
    deco = (star(465,98,"#f7dfa3",.65)+star(699,50,"#f3d9a1",.9)+star(733,98,"#f7dfa3",.51)
            if not day else circle(681,62,3.8,"#f8f6e8")+circle(715,84,3.2,"#faf7ed"))
    if k in {"cloud","fog"} and day:
        deco += p("M383 171h55m-14-13h26m223-24h52","none","#ffffff",3.3, ' opacity=".56"')
    if k=="snow":
        deco += star(470,75,"#ffffff",.7)+flake(708,149,"#ffffff",.9)
    core = group(mascot(k,day), "translate(478 41) scale(1.43)")
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" width="760" height="340" viewBox="0 0 760 340">\n'
        f'<title>Coast friends · {escape(k)} · {"day" if day else "night"}</title>\n'
        '<defs><clipPath id="edge"><rect width="760" height="340" rx="34"/></clipPath>'
        '<clipPath id="shower"><rect x="430" y="146" width="330" height="127"/></clipPath></defs>\n'
        '<g clip-path="url(#edge)">\n'
        + shore(k, day) + "\n"
        + deco + "\n"
        + weather_particles(k, day) + "\n"
        + move(core, 0, -6 if k not in {"cloud","fog"} else -5, 5 if k not in {"clear","fair"} else 7, bounds="475 28 240 246")
        + "\n</g></svg>\n"
    )


def glyph(k, day):
    return ('<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 164 160">'
         f'<title>{escape(k)} {"day" if day else "night"}</title>'+mascot(k,day,True)+'</svg>\n')


def main():
    for k in FAMILIES:
        for day in (False, True):
            name = k+("-day.svg" if day else "-night.svg")
            (ASSETS/"scenes"/name).write_text(scene(k, day), encoding="utf-8")
            (ASSETS/"glyphs"/name).write_text(glyph(k, day), encoding="utf-8")


if __name__ == "__main__":
    main()

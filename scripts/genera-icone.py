#!/usr/bin/env python3
"""Rigenera crates/core/src/icons.rs dalle icone in assets/phosphor.

Le icone sono di Phosphor (@phosphor-icons/core 2.1.1, licenza MIT in assets/phosphor/LICENSE).
Per aggiungerne una: copia il file da `assets/regular/` del pacchetto e mettilo in ICONS.
Un nome già usato non si toglie: è salvato nei profili di chi usa l'app.
"""
import pathlib
import re

root = pathlib.Path(__file__).resolve().parent.parent
source = root / "assets" / "phosphor"
target = root / "crates" / "core" / "src" / "icons.rs"

# nome nell'app -> file di Phosphor
ICONS = """
folder=folder-simple terminal=terminal-window chat=chat-circle-dots film music=music-notes headphones speaker=speaker-simple-high
speakerx=speaker-simple-x code branch=git-branch orbit=planet server=hard-drives spark=sparkle back=arrow-u-up-left mic=microphone
micoff=microphone-slash camera=video-camera layers=stack brush=paint-brush eraser undo=arrow-counter-clockwise redo=arrow-u-up-right
zoom=magnifying-glass-plus export plus box=package rocket=rocket-launch refresh=arrows-clockwise clock sun keyboard type=text-t globe
sliders heart shuffle search=magnifying-glass prev=skip-back next=skip-forward playpause=play-pause play pause list=list-bullets moon
calc=calculator shot=scan bold=text-b italic=text-italic comment=chat-text save=floppy-disk mail=envelope-simple calendar=calendar-blank
rotate=arrow-clockwise press=record hold=timer double mouse monitor user grid=squares-four plug device=devices flow=flow-arrow
lock=lock-simple x close=x-square image up=caret-up down=caret-down copy trash check note obs=broadcast home=house gear=gear-six
bluetooth wifi=wifi-high gamepad=game-controller accessibility=person-arms-spread
openapp=app-window pencil=pencil-line shortcut=command password switch=toggle-right stopall=stop-circle outswitch=arrows-left-right
mediakey=play-circle click=mouse-left-click rclick=mouse-right-click mclick=mouse-middle-click dclick=cursor-click
wheelup=caret-double-up wheeldown=caret-double-down pointer=arrows-out-cardinal pageprev=arrow-square-left pagenext=arrow-square-right
goto=hash pages=files profiles=user-switch power wmin=minus-square wmax=arrows-out-simple wclose=x-circle wcloseall=stack-minus
fmin=arrow-square-down fmax=frame-corners fclose=x-square fcloseall=browsers laptop wave=waveform mixer=faders apps=dots-nine
shield=shield-check datetime=calendar-dots scroll=mouse
""".split()

# disegni nostri a tratto, che restano com'erano
OWN = {
    "film": '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M7 4v16M17 4v16M3 9h4M3 15h4M17 9h4M17 15h4"/>',
    "double": '<circle cx="8" cy="12" r="4"/><circle cx="16" cy="12" r="4"/>',
}


def markup(name, file):
    if name in OWN:
        return OWN[name]
    svg = (source / f"{file}.svg").read_text(encoding="utf-8")
    inner = re.fullmatch(r"\s*<svg [^>]*>(.*)</svg>\s*", svg, re.S).group(1)
    # le icone di Phosphor sono forme piene su 256 punti: il resto dell'app lavora su 24
    return f'<g transform="scale(0.09375)" fill="currentColor" stroke="none">{inner}</g>'


def used_by_the_code():
    """I nomi di icona scritti nel codice: devono esistere tutti."""
    def read(path):
        return (root / path).read_text(encoding="utf-8")

    def cut(path, start, end):
        text = read(path)
        return text[text.index(start):].split(end)[0]

    names = set(re.findall(r'icon: "(\w+)"', read("app/src/actions.ts")))
    names |= set(re.findall(r'=> "(\w+)"', cut("crates/core/src/model.rs", "pub fn icon(self)", "\n    }\n")))
    names |= set(re.findall(r'=> Some\("(\w+)"\)', cut("crates/core/src/edit.rs", "fn settings_icon", "\n}")))
    names |= set(re.findall(r'\("(\w+)", "#', cut("crates/core/src/view.rs", "pub fn knob_look", "\n}")))
    names |= set(re.findall(r'"([a-z]+)", "#[0-9A-Fa-f]{6}"', read("crates/core/src/example.rs")))
    names |= set(re.findall(r'"(\w+)"', cut("app/src/components/ActionPicker.tsx", "const OUTPUT_ICONS", "\n")))
    return names


entries = [(item.split("=") + [item])[:2] for item in ICONS]
names = [name for name, _ in entries]
assert len(names) == len(set(names)), "nomi doppi"
before = re.findall(r'"(\w+)"', target.read_text(encoding="utf-8").split("pub const NAMES")[1].split("= &[")[1])
missing = (set(before) | used_by_the_code()) - set(names)
if missing:
    raise SystemExit(f"nomi usati ma senza disegno: {sorted(missing)}")

lines = [
    "//! Icone integrate, in un riquadro 24×24. File generato da `scripts/genera-icone.py`: non",
    "//! modificarlo a mano. Disegni di Phosphor (MIT, `assets/phosphor/LICENSE`), forme piene;",
    "//! `film` e `double` sono nostri, a tratto.",
    "",
    "/// Contenuto SVG dell'icona `name`.",
    "pub fn markup(name: &str) -> Option<&'static str> {",
    "    Some(match name {",
]
lines += [f'        "{name}" => r##"{markup(name, file)}"##,' for name, file in entries]
lines += ["        _ => return None,", "    })", "}", "", "pub const NAMES: &[&str] = &["]
lines += ["    " + " ".join(f'"{n}",' for n in names[i:i + 8]) for i in range(0, len(names), 8)]
lines += ["];", ""]
target.write_text("\n".join(lines), encoding="utf-8")
print(f"{len(names)} icone")

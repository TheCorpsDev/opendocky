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
discordmic discorddeaf discordcam claude orbital spotify discord
""".split()

def logo(name):
    """Il tracciato di un logo, dallo stesso file che lo disegna nell'interfaccia."""
    text = (root / "app/src/components/PluginLogo.tsx").read_text(encoding="utf-8")
    return re.search(rf'\b{name}: "([^"]+)"', text).group(1)


def phosphor(file):
    svg = (source / f"{file}.svg").read_text(encoding="utf-8")
    return re.fullmatch(r"\s*<svg [^>]*>(.*)</svg>\s*", svg, re.S).group(1)


# il logo di Discord, appena visibile dietro i tasti dei suoi comandi
MARK = f'<path transform="translate(-0.5 7) scale(1.05)" fill-opacity="0.22" d="{logo("discord")}"/>'
HEADSET = '<path d="M17.2 6.2a6.3 6.3 0 0 1 0 11.6" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/><rect x="15.6" y="13.2" width="3.6" height="5.8" rx="1.8"/>'
SLASH = '<mask id="dcm" maskUnits="userSpaceOnUse" x="0" y="0" width="24" height="24"><rect width="24" height="24" fill="white" stroke="none"/><path d="M3.5 21.5 21.5 2.5" stroke="black" stroke-width="4.6" fill="none"/></mask>'

# disegni nostri, che restano com'erano: a tratto i primi due, pieni i loghi e quelli di Discord
OWN = {
    "film": '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M7 4v16M17 4v16M3 9h4M3 15h4M17 9h4M17 15h4"/>',
    "double": '<circle cx="8" cy="12" r="4"/><circle cx="16" cy="12" r="4"/>',
    "claude": f'<g fill="currentColor" stroke="none"><path d="{logo("claude")}"/></g>',
    "spotify": f'<g fill="currentColor" stroke="none"><path d="{logo("spotify")}"/></g>',
    "discord": f'<g fill="currentColor" stroke="none"><path d="{logo("discord")}"/></g>',
    "orbital": '<g transform="scale(0.5)" fill="currentColor" stroke="none"><circle cx="24" cy="24" r="19" fill="none" stroke="currentColor" stroke-width="2.5" opacity="0.55"/><circle cx="24" cy="24" r="11.5" fill="none" stroke="currentColor" stroke-width="2.5"/><circle cx="24" cy="24" r="5.5"/><circle cx="32.8" cy="16.6" r="3.2" fill="#F2B95B"/><circle cx="11.8" cy="38.6" r="3"/></g>',
    "discordmic": f'<g fill="currentColor" stroke="none">{MARK}<g transform="translate(3.2 1.6) scale(0.07)">{phosphor("microphone")}</g></g>',
    "discorddeaf": f'<g fill="currentColor" stroke="none">{MARK}<g transform="translate(0.6 2.2) scale(0.0625)">{phosphor("microphone")}</g>{HEADSET}</g>',
    "discordcam": f'<g fill="currentColor" stroke="none">{MARK}{SLASH}<g mask="url(#dcm)"><rect x="2.5" y="6" width="14" height="12" rx="2.6"/><path d="M17.6 10.4 21.4 8v8l-3.8-2.4z"/></g><path d="M4 21 21 3" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"/></g>',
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
lines += ["        _ => return crate::devices::markup(name),", "    })", "}", "", "pub const NAMES: &[&str] = &["]
lines += ["    " + " ".join(f'"{n}",' for n in names[i:i + 8]) for i in range(0, len(names), 8)]
lines += ["];", ""]
target.write_text("\n".join(lines), encoding="utf-8")
print(f"{len(names)} icone")

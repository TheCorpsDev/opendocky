#!/bin/sh
# Dice a OpenDocky in che stato è una sessione di Claude Code. Lo chiamano gli hook di Claude Code:
#
#   opendocky-claude.sh working|waiting|end [cartella]
#
# La cartella è «claude» dentro i dati di OpenDocky (%APPDATA%\OpenDocky\claude). Ci finisce un file
# per sessione, col suo identificativo come nome e solo lo stato come contenuto: niente messaggi,
# cartelle di lavoro o altro. Non scrive mai a schermo ed esce sempre con 0, per non toccare Claude.

{
    state=$1
    folder=${2:-${APPDATA:+$APPDATA/OpenDocky/claude}}
    # di quello che arriva serve solo l'identificativo della sessione
    id=$(grep -o '"session_id" *: *"[A-Za-z0-9_-]*"' | head -n 1 | sed 's/.*: *"//; s/"$//')
    # senza i dati di OpenDocky non c'è niente da fare
    [ -n "$id" ] && [ -n "$folder" ] && [ -d "$(dirname "$folder")" ] || exit 0
    case $state in
        working | waiting)
            mkdir -p "$folder" && printf '%s\n' "$state" > "$folder/.$id.tmp" && mv -f "$folder/.$id.tmp" "$folder/$id"
            ;;
        end)
            rm -f "$folder/$id"
            ;;
    esac
} > /dev/null 2>&1
exit 0

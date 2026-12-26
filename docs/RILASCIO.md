# Pubblicare una versione

Le app installate leggono `latest.json` dall'ultima versione pubblicata su GitHub e installano solo file
firmati con la chiave del progetto.

**La chiave privata** sta in `%USERPROFILE%\\.tauri\\opendocky.key`, fuori dal repo. Va tenuta una copia al
sicuro: persa quella, le app già installate non possono più aggiornarsi e vanno reinstallate a mano.

1. Alza il numero di versione in `app/src-tauri/tauri.conf.json`, `app/package.json`,
   `app/src-tauri/Cargo.toml` e `crates/engine/Cargo.toml` (è quello scritto nel registro).
2. `./scripts/build-windows.sh`: con la chiave presente produce in `dist/windows` l'installer e `latest.json`.
3. Dopo il merge in `main`, pubblica la versione con i due file (i nomi non vanno cambiati):

   ```sh
   gh release create vX.Y.Z dist/windows/OpenDocky-installa.exe dist/windows/latest.json \
     --title "OpenDocky X.Y.Z" --notes "Cosa cambia"
   ```

4. Per il Microsoft Store vedi [STORE.md](STORE.md): stesso programma, altro pacchetto.

Non va segnata come «pre-release» né lasciata in bozza, altrimenti le app non la vedono.

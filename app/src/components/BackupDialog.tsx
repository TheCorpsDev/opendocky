import { useEffect, useRef, useState, type FormEvent } from "react";

import { PasswordInput } from "./PasswordInput";

/* Il minimo che vuole il motore. */
const MIN = 8;

/** Cosa si sta chiedendo: come esportare delle password, o la password di un file protetto. */
export type Ask =
  | { kind: "export"; secrets: number; done: (password: string | null) => Promise<void> }
  | { kind: "password"; done: (password: string) => Promise<void> }
  | { kind: "preview"; preview: Preview; done: (replace: boolean) => Promise<void> };

/** Quello che c'è in un file, accanto a quello che c'è adesso. */
export type Preview = {
  here: string[];
  untouched: boolean;
  secrets: number;
  profiles: { name: string; pages: number; keys: number; passwords: number; status: "new" | "same" | "changed" }[];
};

const STATUS = { new: "nuovo", same: "ce l'hai già, uguale", changed: "diverso dal tuo" };
const count = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** La domanda prima di esportare o importare. `done` che fallisce lascia aperto, con l'errore. */
export function BackupDialog({ ask, onClose }: { ask: Ask; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [keep, setKeep] = useState(false);
  const [password, setPassword] = useState("");
  const [again, setAgain] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [sure, setSure] = useState(false);
  useEffect(() => dialog.current?.showModal(), []);
  // la conferma vale per pochi secondi
  useEffect(() => {
    if (!sure) return;
    const timer = window.setTimeout(() => setSure(false), 4000);
    return () => window.clearTimeout(timer);
  }, [sure]);

  const run = async (job: () => Promise<void>) => {
    setBusy(true);
    setError("");
    try {
      await job();
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  };
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (busy || ask.kind === "preview") return;
    if (ask.kind === "password") return void run(() => ask.done(password));
    if (password.length < MIN) return setError(`Almeno ${MIN} caratteri.`);
    if (password !== again) return setError("Le due password non sono uguali.");
    void run(() => ask.done(password));
  };

  const field = (label: string, value: string, set: (v: string) => void, first = false) => (
    <label className="field">
      <span>{label}</span>
      <PasswordInput
        value={value}
        autoFocus={first}
        onChange={(e) => {
          set(e.target.value);
          setError("");
        }}
      />
    </label>
  );
  const many = ask.kind === "export" && ask.secrets > 1;
  const cancel = (
    <button type="button" className="btn" disabled={busy} onClick={() => dialog.current?.close()}>
      Annulla
    </button>
  );
  const failure = error && (
    <p className="bad" role="alert">
      {error}
    </p>
  );

  if (ask.kind === "preview") {
    const { here, untouched, secrets, profiles } = ask.preview;
    const nothing = profiles.every((p) => p.status === "same");
    const blank = secrets > 0 && profiles.every((p) => p.passwords === 0);
    return (
      <dialog ref={dialog} className="ask" onClose={onClose} aria-labelledby="ask-title">
        <form onSubmit={submit}>
          <h2 id="ask-title">Nel file {profiles.length === 1 ? "c'è un profilo" : `ci sono ${profiles.length} profili`}</h2>
          <ul>
            {profiles.map((p, i) => (
              <li key={i}>
                <b>{p.name}</b>
                <span>
                  {count(p.pages, "pagina", "pagine")}, {count(p.keys, "tasto", "tasti")}
                  {p.passwords > 0 && `, ${count(p.passwords, "password", "password")}`}
                </span>
                {!untouched && <small>{STATUS[p.status]}</small>}
              </li>
            ))}
          </ul>
          {untouched ? (
            <p>Qui ci sono solo i profili di esempio, mai modificati: al loro posto arrivano questi.</p>
          ) : (
            <>
              <p>
                <b>Attenzione, qui hai già dei profili:</b> {here.join(", ")}.
              </p>
              <p>
                <b>Unisci</b>: i tuoi restano e si aggiungono quelli del file. Quelli uguali non si ripetono, quelli diversi con lo stesso nome arrivano come copia.
              </p>
              <p>
                <b>Sostituisci</b>: i tuoi vengono eliminati e restano solo quelli del file. Non si annulla; di ognuno resta una copia nella cartella dei dati.
                {blank && " Il file non porta password: quelle che hai salvato andranno rimesse."}
              </p>
            </>
          )}
          {failure}
          <div className="choices">
            {cancel}
            {untouched ? (
              <button type="button" className="btn primary" disabled={busy} onClick={() => void run(() => ask.done(true))}>
                Importa
              </button>
            ) : (
              <>
                <button type="button" className="btn danger" disabled={busy} onClick={() => (sure ? void run(() => ask.done(true)) : setSure(true))}>
                  {sure ? "Sicuro? Elimina i miei" : "Sostituisci"}
                </button>
                <button type="button" className="btn primary" disabled={busy || nothing} title={nothing ? "Li hai già tutti" : undefined} onClick={() => void run(() => ask.done(false))}>
                  Unisci
                </button>
              </>
            )}
          </div>
        </form>
      </dialog>
    );
  }

  return (
    <dialog ref={dialog} className="ask" onClose={onClose} aria-labelledby="ask-title">
      <form onSubmit={submit}>
        {ask.kind === "export" ? (
          <>
            <h2 id="ask-title">Nel file ci sono delle password</h2>
            <p>
              {many ? `Quello che esporti contiene ${ask.secrets} password salvate` : "Quello che esporti contiene una password salvata"}. Vuoi portarl{many ? "e" : "a"} con te o toglierl{many ? "e" : "a"} dal file? Nel tuo profilo resta comunque.
            </p>
            {keep && (
              <>
                {field("Password del file", password, setPassword, true)}
                {field("Ripetila", again, setAgain)}
                <p className="muted">Tutto il file viene cifrato e per importarlo servirà questa password. Almeno {MIN} caratteri: se la dimentichi non si recupera.</p>
              </>
            )}
          </>
        ) : (
          <>
            <h2 id="ask-title">Questo file è protetto</h2>
            <p>Scrivi la password scelta quando è stato esportato.</p>
            {field("Password del file", password, setPassword, true)}
          </>
        )}
        {failure}
        <div className="choices">
          {cancel}
          {ask.kind === "export" && (
            <button type="button" className="btn" disabled={busy} onClick={() => void run(() => ask.done(null))}>
              Esporta senza password
            </button>
          )}
          {ask.kind === "export" && !keep ? (
            <button type="button" className="btn primary" disabled={busy} onClick={() => setKeep(true)}>
              Tieni le password
            </button>
          ) : (
            <button type="submit" className="btn primary" disabled={busy || !password}>
              {busy ? "Un momento…" : ask.kind === "export" ? "Esporta protetto" : "Avanti"}
            </button>
          )}
        </div>
      </form>
    </dialog>
  );
}

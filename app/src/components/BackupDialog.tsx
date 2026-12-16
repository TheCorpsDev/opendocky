import { useEffect, useRef, useState, type FormEvent } from "react";

import { PasswordInput } from "./PasswordInput";
import { t } from "../i18n";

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

const STATUS = { new: "new", same: "you already have it, identical", changed: "different from yours" } as const;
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
    if (password.length < MIN) return setError(t("At least {0} characters.", MIN));
    if (password !== again) return setError(t("The two passwords do not match."));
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
      {t("Cancel")}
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
          <h2 id="ask-title">{profiles.length === 1 ? t("The file holds one profile") : t("The file holds {0} profiles", profiles.length)}</h2>
          <ul>
            {profiles.map((p, i) => (
              <li key={i}>
                <b>{p.name}</b>
                <span>
                  {count(p.pages, t("page"), t("pages"))}, {count(p.keys, t("key"), t("keys"))}
                  {p.passwords > 0 && `, ${count(p.passwords, t("password"), t("passwords"))}`}
                </span>
                {!untouched && <small>{t(STATUS[p.status])}</small>}
              </li>
            ))}
          </ul>
          {untouched ? (
            <p>{t("Here there are only the example profiles, never edited: these take their place.")}</p>
          ) : (
            <>
              <p>
                <b>{t("Careful, you already have profiles here:")}</b> {here.join(", ")}.
              </p>
              <p>
                <b>{t("Merge")}</b>{t(": yours stay and the ones in the file are added. Identical ones are not repeated, different ones with the same name arrive as a copy.")}
              </p>
              <p>
                <b>{t("Replace")}</b>{t(": yours are deleted and only the ones in the file remain. It cannot be undone; a copy of each one stays in the data folder.")}
                {blank && t(" The file carries no passwords: the ones you saved will have to be typed again.")}
              </p>
            </>
          )}
          {failure}
          <div className="choices">
            {cancel}
            {untouched ? (
              <button type="button" className="btn primary" disabled={busy} onClick={() => void run(() => ask.done(true))}>
                {t("Import")}
              </button>
            ) : (
              <>
                <button type="button" className="btn danger" disabled={busy} onClick={() => (sure ? void run(() => ask.done(true)) : setSure(true))}>
                  {sure ? t("Sure? Delete mine") : t("Replace")}
                </button>
                <button type="button" className="btn primary" disabled={busy || nothing} title={nothing ? t("You already have them all") : undefined} onClick={() => void run(() => ask.done(false))}>
                  {t("Merge")}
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
            <h2 id="ask-title">{t("There are passwords in the file")}</h2>
            <p>
              {many
                ? t("What you are exporting holds {0} saved passwords. Do you want to take them with you or remove them from the file? They stay in your profile either way.", ask.secrets)
                : t("What you are exporting holds one saved password. Do you want to take it with you or remove it from the file? It stays in your profile either way.")}
            </p>
            {keep && (
              <>
                {field(t("File password"), password, setPassword, true)}
                {field(t("Repeat it"), again, setAgain)}
                <p className="muted">{t("The whole file is encrypted and this password will be needed to import it. At least {0} characters: if you forget it, it cannot be recovered.", MIN)}</p>
              </>
            )}
          </>
        ) : (
          <>
            <h2 id="ask-title">{t("This file is protected")}</h2>
            <p>{t("Type the password chosen when it was exported.")}</p>
            {field(t("File password"), password, setPassword, true)}
          </>
        )}
        {failure}
        <div className="choices">
          {cancel}
          {ask.kind === "export" && (
            <button type="button" className="btn" disabled={busy} onClick={() => void run(() => ask.done(null))}>
              {t("Export without passwords")}
            </button>
          )}
          {ask.kind === "export" && !keep ? (
            <button type="button" className="btn primary" disabled={busy} onClick={() => setKeep(true)}>
              {t("Keep the passwords")}
            </button>
          ) : (
            <button type="submit" className="btn primary" disabled={busy || !password}>
              {busy ? t("One moment") : ask.kind === "export" ? t("Export protected") : t("Next")}
            </button>
          )}
        </div>
      </form>
    </dialog>
  );
}

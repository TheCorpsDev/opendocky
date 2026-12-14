import { useEffect, useRef, useState } from "react";

const PAUSE = 250;

interface Props {
  value: string;
  onCommit: (value: string) => void;
  multiline?: boolean;
  maxLength?: number;
  placeholder?: string;
  /** Nome per chi non vede il campo. */
  label?: string;
  /** Lasciato vuoto, torna al valore di prima. */
  required?: boolean;
}

/** Campo di testo che si salva da solo mentre si scrive, dopo una breve pausa. */
export function Draft({ value, onCommit, multiline, maxLength, placeholder, label, required }: Props) {
  const [text, setText] = useState(value);
  const focused = useRef(false);
  const pending = useRef<{ timer: number; value: string } | null>(null);
  const commit = useRef(onCommit);
  commit.current = onCommit;

  const flush = () => {
    if (!pending.current) return;
    window.clearTimeout(pending.current.timer);
    commit.current(pending.current.value);
    pending.current = null;
  };
  // cambiando controllo non si perde quello che si stava scrivendo
  useEffect(() => () => flush(), []);
  // annulla e ripristina cambiano il valore da fuori; mentre si scrive comanda il campo
  useEffect(() => {
    if (!focused.current) setText(value);
  }, [value]);

  const props = {
    value: text,
    maxLength,
    placeholder,
    "aria-label": label,
    onChange: (e: { target: { value: string } }) => {
      const next = e.target.value;
      setText(next);
      if (pending.current) window.clearTimeout(pending.current.timer);
      pending.current = { value: next, timer: window.setTimeout(flush, PAUSE) };
    },
    onFocus: () => {
      focused.current = true;
    },
    onBlur: () => {
      focused.current = false;
      flush();
      if (required && !text.trim()) setText(value);
    },
  };
  return multiline ? <textarea {...props} /> : <input {...props} />;
}

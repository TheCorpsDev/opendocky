import { createContext, type ReactNode } from "react";

import type { Entry } from "../actions";

/** Un posto del menu dove si può lasciare un'azione del catalogo. */
export interface Into {
  accepts: (entry: Entry) => boolean;
  put: (entry: Entry) => void;
}

export const Icons = createContext(new Map<string, string>());

export function DropZone({ into, className, children }: { into: Into; className: string; children: ReactNode }) {
  return (
    <div
      className={className}
      data-into=""
      ref={(node) => {
        if (node) (node as HTMLDivElement & { into?: Into }).into = into;
      }}
    >
      {children}
    </div>
  );
}

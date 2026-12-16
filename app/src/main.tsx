import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./App";
import { setLang } from "./i18n";
import "./styles.css";
import "./layout.css";
import "./forms.css";

// finché il motore non dice la sua, quella del sistema
setLang(navigator.language.startsWith("it") ? "it" : "en");

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);

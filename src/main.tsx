import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import TitleBar from "./components/TitleBar";
import { I18nProvider } from "./i18n";
import { applySaved } from "./theme";
import "./styles.css";

applySaved();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <I18nProvider>
      <TitleBar />
      <div className="app-frame">
        <App />
      </div>
    </I18nProvider>
  </React.StrictMode>,
);

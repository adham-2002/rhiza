import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { BoomProbe, ErrorBoundary } from "./lib/ErrorBoundary";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <ErrorBoundary>
      {new URLSearchParams(window.location.search).get("boom") === "1" ? <BoomProbe /> : null}
      <App />
    </ErrorBoundary>
  </React.StrictMode>,
);

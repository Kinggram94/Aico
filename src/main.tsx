import "@fontsource-variable/inter";
import "@fontsource-variable/jetbrains-mono";
import "katex/dist/katex.min.css";
import "./index.css";
import { createRoot } from "react-dom/client";
import App from "./App";
import { installWebChrome } from "./lib/chrome";

const container = document.getElementById("root");
if (!container) throw new Error("root element not found");

installWebChrome();
createRoot(container).render(<App />);

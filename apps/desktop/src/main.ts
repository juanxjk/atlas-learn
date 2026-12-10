import "katex/dist/katex.min.css";
import { mount } from "svelte";
import App from "./App.svelte";
import { initLocale } from "./lib/i18n.svelte";
import { currentTheme, matchWindow } from "./lib/theme";
import "./themes.css";
import "./tailwind.css";
import "./editor.css";

initLocale();
void matchWindow(currentTheme());
mount(App, { target: document.getElementById("app")! });

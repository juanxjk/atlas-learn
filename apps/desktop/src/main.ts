import "katex/dist/katex.min.css";
import { mount } from "svelte";
import App from "./App.svelte";
import { currentTheme, matchWindow } from "./lib/theme";
import "./themes.css";
import "./tailwind.css";
import "./editor.css";

void matchWindow(currentTheme());
mount(App, { target: document.getElementById("app")! });

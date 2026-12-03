// Runs first: moves preferences saved under the former name before any store reads them.
import "./lib/legacyStorage";
import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";

const app = mount(App, {
  target: document.getElementById("app")!,
});

export default app;

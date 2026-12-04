// The keyboard window for apps in boxes (osk.rs). Its own entry, so it loads none of the
// console's state.
import { mount } from "svelte";
import "./app.css";
import OskWindow from "./lib/components/osk/OskWindow.svelte";

export default mount(OskWindow, { target: document.getElementById("osk")! });

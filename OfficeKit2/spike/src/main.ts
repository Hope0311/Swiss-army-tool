import { mount } from "svelte";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App.svelte";
import Popup from "./Popup.svelte";

const root = getCurrentWindow().label === "popup" ? Popup : App;
mount(root, { target: document.getElementById("app")! });

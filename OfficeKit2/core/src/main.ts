import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import Popup from "./Popup.svelte";

// The same page serves both shell windows; the pop-up window is created with ?view=popup.
const isPopup = new URLSearchParams(location.search).get("view") === "popup";
document.documentElement.dataset.theme = "system";
mount(isPopup ? Popup : App, { target: document.getElementById("app")! });

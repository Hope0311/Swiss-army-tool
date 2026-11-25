import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";
import Popup from "./Popup.svelte";
import Alert from "./Alert.svelte";

// The same page serves both shell windows; the pop-up window is created with ?view=popup.
const isPopup = new URLSearchParams(location.search).get("view") === "popup";
const isAlert = new URLSearchParams(location.search).get("view") === "alert";
document.documentElement.dataset.theme = "system";
mount(isAlert ? Alert : isPopup ? Popup : App, { target: document.getElementById("app")! });

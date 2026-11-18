import "./app.css";
import { mount } from "svelte";
import { getCurrentWindow } from "@tauri-apps/api/window";
import MainWindow from "./windows/MainWindow.svelte";
import PopupWindow from "./windows/PopupWindow.svelte";
import AlertWindow from "./windows/AlertWindow.svelte";

// Static imports keep each window's CSS in the entry stylesheet; the heavy tools stay lazy-loaded inside the main window.
const label = getCurrentWindow().label;
const root = label === "popup" ? PopupWindow : label === "alert" ? AlertWindow : MainWindow;
mount(root, { target: document.getElementById("app")! });

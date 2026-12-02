import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "./components/App.vue";
import "./style.css";
import "tippy.js/dist/tippy.css";

import { initSession } from "./session";

createApp(App).use(createPinia()).mount("#app");

// restore the last session's ranges, board and tree settings
initSession();

// disable the right click menu
document.addEventListener("contextmenu", (e) => e.preventDefault());

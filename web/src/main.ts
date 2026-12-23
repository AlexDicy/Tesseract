import "./style.css"

import { VueQueryPlugin } from "@tanstack/vue-query"
import { createApp } from "vue"
import { createWebHistory } from "vue-router"

import App from "./App.vue"
import { createQueryClient } from "./query-client"
import { createAppRouter } from "./router"

const router = createAppRouter(createWebHistory())
const queryClient = createQueryClient({ onSignedOut: () => void router.replace("/sign-in") })

createApp(App).use(router).use(VueQueryPlugin, { queryClient }).mount("#app")

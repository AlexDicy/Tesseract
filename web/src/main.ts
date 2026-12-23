import "./style.css"

import { VueQueryPlugin } from "@tanstack/vue-query"
import { createApp } from "vue"
import { createWebHistory } from "vue-router"

import App from "./App.vue"
import { createQueryClient } from "./query-client"
import { createAppRouter } from "./router"
import { askToSignIn } from "./sign-in/return"

const router = createAppRouter(createWebHistory())
const queryClient = createQueryClient({ onSignedOut: () => void askToSignIn(router) })

createApp(App).use(router).use(VueQueryPlugin, { queryClient }).mount("#app")

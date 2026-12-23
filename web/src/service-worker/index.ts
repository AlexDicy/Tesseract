import { receive } from "@/sharing/inbox"

declare const self: ServiceWorkerGlobalScope

/** Set by build-service-worker.ts. */
declare const PAGE_VERSION: string
declare const PAGE_ASSETS: string[]

const PAGE = "/"
const CACHES = "page-"
const CACHE = CACHES + PAGE_VERSION
const FROM_THE_SERVER = /^\/(api|mcp|\.well-known)\//
/** For a connection that exists but doesn't work, in milliseconds. */
const TIME_LIMIT = 5000

self.addEventListener("install", (event) => event.waitUntil(storePage()))
self.addEventListener("activate", (event) => event.waitUntil(self.clients.claim()))
self.addEventListener("fetch", (event) => {
  const { request } = event
  const { origin, pathname } = new URL(request.url)
  if (origin !== self.location.origin) return
  if (request.method === "POST" && pathname === "/share") {
    event.respondWith(receiveShared(request))
  } else if (request.mode === "navigate" && request.method === "GET") {
    if (!FROM_THE_SERVER.test(pathname)) event.respondWith(openPage(request))
  } else if (PAGE_ASSETS.includes(pathname)) {
    event.respondWith(stored(pathname).then((asset) => asset ?? fetch(request)))
  }
})

async function storePage() {
  const cache = await caches.open(CACHE)
  await cache.addAll([PAGE, ...PAGE_ASSETS])
  // Before this worker takes over, because then the page checks which version is stored.
  const old = (await caches.keys()).filter((name) => name.startsWith(CACHES) && name !== CACHE)
  await Promise.all(old.map((name) => caches.delete(name)))
  await self.skipWaiting()
}

/** The stored page is only for when the server can't be reached, so nobody stays on an old one. */
async function openPage(request: Request) {
  const answer = await Promise.race([fetch(request), timeLimit()]).catch(() => undefined)
  if (answer && answer.status < 500) return answer
  return (await stored(PAGE)) ?? answer ?? Response.error()
}

async function receiveShared(request: Request) {
  try {
    const id = await receive(await request.formData())
    return Response.redirect(`/shared/${id}`, 303)
  } catch {
    return Response.redirect("/share", 303)
  }
}

const stored = (path: string) => caches.match(path, { cacheName: CACHE })
const timeLimit = () =>
  new Promise<undefined>((resolve) => setTimeout(() => resolve(undefined), TIME_LIMIT))

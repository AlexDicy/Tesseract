import { clear, createStore, del, get, set, values } from "idb-keyval"
import { v7 as uuidv7 } from "uuid"

/** What someone shared from another app, until it is saved or discarded. */
export interface Shared {
  /** Also that of the note or item it becomes, so that it can't be saved twice. */
  id: string
  /** The name, if there are photos. */
  text: string
  context: string
  photos: { id: string; file: File }[]
}

const store = createStore("sharing", "inbox")

/** Runs in the service worker, before the page opens. The fields are named in manifest.webmanifest. */
export async function receive(form: FormData): Promise<string> {
  const [title, text, url] = ["title", "text", "url"].map((name) => {
    const value = form.get(name)
    return typeof value === "string" ? value.trim() : ""
  }) as [string, string, string]
  const photos = form
    .getAll("photos")
    .filter((file) => file instanceof File && file.size > 0)
    .map((file) => ({ id: uuidv7(), file: file as File }))
  const words =
    photos.length > 0
      ? { text: title, context: join(text, url) }
      : { text: join(title, text, url), context: "" }
  if (photos.length === 0 && !words.text) throw new Error("nothing to save")
  const id = uuidv7()
  await set(id, { id, ...words, photos } satisfies Shared, store)
  return id
}

export const readShared = async (id: string) => (await get<Shared>(id, store)) ?? null
/** The oldest first. */
export const listShared = () => values<Shared>(store)
export const removeShared = (id: string) => del(id, store)
export const clearShared = () => clear(store)

/** Many apps send the same in several fields, such as a link that is also in the text. */
const join = (...parts: string[]) =>
  parts.reduce((all, part) => {
    if (all.includes(part)) return all
    return part.includes(all) ? part : `${all}\n${part}`
  }, "")

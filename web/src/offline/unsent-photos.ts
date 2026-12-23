import { clear, createStore, del, get, keys, set } from "idb-keyval"

const store = createStore("unsent-photos", "files")

export const keepPhoto = (id: string, file: File) => set(id, file, store)
export const findUnsentPhoto = (id: string) => get<File>(id, store)
export const forgetPhoto = (id: string) => del(id, store)
export const forgetPhotos = () => clear(store)

/** Such as those of a new item that the person discarded. */
export async function forgetUnusedPhotos(used: string[]) {
  const unused = (await keys<string>(store)).filter((id) => !used.includes(id))
  await Promise.all(unused.map(forgetPhoto))
}

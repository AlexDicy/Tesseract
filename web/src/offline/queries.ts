import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query"
import type { Ref } from "vue"

import { readCopy } from "./copy"
import { ON_THIS_DEVICE, WITHOUT_CONNECTION } from "./or-from-copy"
import { forgetNote, readUnsent } from "./unsent"

export const UNSENT = ["unsent"]

export function useUnsentNotes() {
  return useQuery({
    queryKey: UNSENT,
    queryFn: readUnsent,
    select: ({ notes }) => notes,
    ...ON_THIS_DEVICE,
  })
}

export function useUnsentNote(id: string) {
  return useQuery({
    queryKey: UNSENT,
    queryFn: readUnsent,
    select: ({ notes }) => notes.find((note) => note.id === id) ?? null,
    ...ON_THIS_DEVICE,
  })
}

export function useForgetUnsentNote() {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: forgetNote,
    ...WITHOUT_CONNECTION,
    onSuccess: () => queryClient.invalidateQueries(),
  })
}

/** When the copy on this device was made, or null if there is none. */
export function useCopyTime(enabled: Ref<boolean>) {
  return useQuery({
    queryKey: ["copy time"],
    queryFn: async () => (await readCopy())?.updatedAt ?? null,
    enabled,
    ...ON_THIS_DEVICE,
  })
}

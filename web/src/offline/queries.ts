import { useMutation, useQuery, useQueryClient } from "@tanstack/vue-query"
import type { Ref } from "vue"

import { readCopy } from "./copy"
import { WITHOUT_CONNECTION } from "./or-from-copy"
import { forgetNote, readUnsent } from "./unsent"

export const UNSENT = ["unsent"]
/** It is on this device, so it can be read at any time. */
const LOCAL = { ...WITHOUT_CONNECTION, staleTime: 0, gcTime: 0 } as const

export function useUnsentNotes() {
  return useQuery({
    queryKey: UNSENT,
    queryFn: readUnsent,
    select: ({ notes }) => notes,
    ...LOCAL,
  })
}

export function useUnsentNote(id: string) {
  return useQuery({
    queryKey: UNSENT,
    queryFn: readUnsent,
    select: ({ notes }) => notes.find((note) => note.id === id) ?? null,
    ...LOCAL,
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
    ...LOCAL,
  })
}

import { useLocalStorage } from "@vueuse/core"
import { computed, inject, type InjectionKey, provide, type Ref } from "vue"

import type { Workspace } from "@/api/types"

const CURRENT: InjectionKey<Ref<Workspace | undefined>> = Symbol("current workspace")

/** The workspace that this browser used last, or the oldest one. Assign another one to switch. */
export function provideWorkspace(workspaces: Ref<Workspace[] | undefined>) {
  const lastId = useLocalStorage("workspace", "", { listenToStorageChanges: false })
  const current = computed({
    get: () => workspaces.value?.find(({ id }) => id === lastId.value) ?? workspaces.value?.[0],
    set: (workspace) => (lastId.value = workspace?.id ?? ""),
  })
  provide(CURRENT, current)
  return current
}

/** Only for pages inside `SignedInLayout`, which waits until there is a workspace. */
export function useWorkspace() {
  return inject(CURRENT) as Ref<Workspace>
}

export const canEdit = (workspace: Workspace) => workspace.role !== "reader"

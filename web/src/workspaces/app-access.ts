import { ref } from "vue"

import type { AppRights, Workspace } from "@/api/types"

import { canEdit, useWorkspace } from "./current-workspace"
import { useWorkspaces } from "./queries"

/** What an AI app may use. */
export interface AppAccess {
  /** Where the app saves, unless it names another one. Empty if no workspace is chosen. */
  workspaceId: string
  otherWorkspaceIds: string[]
  rights: AppRights
}

const EVERYTHING: AppRights = {
  read_only: false,
  can_change_texts: true,
  can_see_photos: true,
  can_delete_and_restore: true,
  can_move: true,
}

/** Everything that the person can use themselves. New notes go to the current workspace. */
export function useAppAccess() {
  const { data: workspaces } = useWorkspaces()
  const ids = workspaces.value?.map(({ id }) => id) ?? []
  const access = {
    workspaceId: useWorkspace().value.id,
    otherWorkspaceIds: [],
    rights: EVERYTHING,
  }
  return ref<AppAccess>(chooseWorkspaces(access, ids, workspaces.value ?? []))
}

/** Keeps the workspace where the app saves if it is still chosen and can be changed. */
export function chooseWorkspaces(
  access: AppAccess,
  ids: string[],
  workspaces: Workspace[],
): AppAccess {
  const editable = savable(workspaces, ids).map(({ id }) => id)
  const main = [access.workspaceId, ...editable].find((id) => editable.includes(id))
  const workspaceId = main ?? ids[0] ?? ""
  return { ...access, workspaceId, otherWorkspaceIds: ids.filter((id) => id !== workspaceId) }
}

/** The chosen workspaces in which the person can save. */
export const savable = (workspaces: Workspace[], ids: string[]) =>
  workspaces.filter((workspace) => ids.includes(workspace.id) && canEdit(workspace))

import type { ImportContents, Workspace } from "@/api/types"

/** What a person can choose for a workspace in the file, next to the ids of their own. */
export const NEW = "new"
export const NONE = "none"

/** The same workspace, or else one with the same name. */
export function suggestDestination(
  { id, name }: ImportContents["workspaces"][number],
  own: Workspace[],
): string {
  const isSameName = (other: Workspace) => other.name.toLowerCase() === name.toLowerCase()
  const found = own.find((other) => other.id === id) ?? own.find(isSameName)
  return found?.id ?? NEW
}

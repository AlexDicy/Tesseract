import type { Note } from "@/api/types"

/** With the workspace, because search results come from all of them. */
export const addressOf = ({ id, workspace_id }: Pick<Note, "id" | "workspace_id">) =>
  `/workspaces/${workspace_id}/notes/${id}`

export const editorOf = (note: Pick<Note, "id" | "workspace_id">) => `${addressOf(note)}/edit`

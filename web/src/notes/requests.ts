import { api, dataOf } from "@/api/client"
import type { Note } from "@/api/types"

import { type Fields, isSaved } from "./fields"

const at = (workspaceId: string, noteId: string) => ({
  params: { path: { workspace_id: workspaceId, record_id: noteId } },
})

export const readNote = (workspaceId: string, noteId: string) =>
  dataOf(api.GET("/api/workspaces/{workspace_id}/records/{record_id}", at(workspaceId, noteId)))

export async function createNote(workspaceId: string, id: string, fields: Fields): Promise<Note> {
  const saved = await dataOf(
    api.POST("/api/workspaces/{workspace_id}/records", {
      params: { path: { workspace_id: workspaceId } },
      body: { id, ...bodyOf(fields) },
    }),
  )
  // An earlier attempt may have worked without an answer, and the text was changed since.
  return isSaved(saved, fields) ? saved : updateNote(workspaceId, id, fields)
}

export const updateNote = (workspaceId: string, id: string, fields: Fields) =>
  dataOf(
    api.PUT("/api/workspaces/{workspace_id}/records/{record_id}", {
      ...at(workspaceId, id),
      body: bodyOf(fields),
    }),
  )

const bodyOf = ({ text, context, stock, photoIds }: Fields) => ({
  text,
  context,
  stock,
  photo_ids: photoIds,
})

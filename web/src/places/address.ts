/** Printed on labels, so it has to keep working. */
export const labelAddress = (placeId: string) => `${location.origin}/places/${placeId}`

export const labelsPage = (workspaceId: string, placeId?: string) => ({
  path: `/workspaces/${workspaceId}/labels`,
  query: { place: placeId },
})

export const placeAddress = (workspaceId: string, placeId: string) =>
  `/workspaces/${workspaceId}/places/${placeId}`

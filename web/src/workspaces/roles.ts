import type { Role } from "@/api/types"

export const ROLES: Record<Role, { name: string; yours: string }> = {
  reader: { name: "Can look", yours: "You can look" },
  editor: { name: "Can edit", yours: "You can edit" },
  owner: { name: "Owner", yours: "You're an owner" },
}

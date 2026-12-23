import type { components } from "./schema"

type Schemas = components["schemas"]

export type AccessToken = Schemas["AccessToken"]
export type Invitation = Schemas["Invitation"]
export type Member = Schemas["Member"]
export type NewAccessToken = Schemas["NewAccessToken"]
export type Note = Schemas["Record"]
export type Role = Schemas["Role"]
export type Session = Schemas["Session"]
export type SignIn = Schemas["SignIn"]
export type Workspace = Schemas["Workspace"]

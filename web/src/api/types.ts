import type { components, paths } from "./schema"

type Schemas = components["schemas"]

export type AccessToken = Schemas["AccessToken"]
export type AppRights = Schemas["AppRights"]
export type AskingApp = Schemas["AskingApp"]
export type AuthorizationRequest = paths["/api/authorization"]["get"]["parameters"]["query"]
/** A note or item in the trash. */
export type DeletedNote = Schemas["DeletedRecord"]
export type Invitation = Schemas["Invitation"]
export type InvitationLink = Schemas["InvitationLink"]
export type Me = Schemas["Me"]
export type Member = Schemas["Member"]
export type NewAccessToken = Schemas["NewAccessToken"]
export type Export = Schemas["Export"]
export type Import = Schemas["Import"]
export type ImportContents = Schemas["ImportContents"]
export type Location = Schemas["Location"]
/** A note, or an item if it has stock. */
export type Note = Schemas["Record"]
export type PastStock = Schemas["PastStock"]
export type Person = Schemas["Person"]
export type Place = Schemas["Place"]
export type Role = Schemas["Role"]
export type Session = Schemas["Session"]
export type SignIn = Schemas["SignIn"]
/** How many of an item are in one place. */
export type Stock = Schemas["Stock"]
export type Workspace = Schemas["Workspace"]

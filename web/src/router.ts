import { createRouter, type RouteRecordRaw, type RouterHistory } from "vue-router"

import AuthorizePage from "./authorize/AuthorizePage.vue"
import LabelsPage from "./labels/LabelsPage.vue"
import NotFoundPage from "./NotFoundPage.vue"
import HomePage from "./notes/HomePage.vue"
import NewItemPage from "./notes/NewItemPage.vue"
import NewNotePage from "./notes/NewNotePage.vue"
import NotePage from "./notes/NotePage.vue"
import VersionsPage from "./notes/VersionsPage.vue"
import FindPlacePage from "./places/FindPlacePage.vue"
import PlacePage from "./places/PlacePage.vue"
import PlacesPage from "./places/PlacesPage.vue"
import SettingsPage from "./settings/SettingsPage.vue"
import { takePageAfterSignIn } from "./sign-in/return"
import NothingArrivedPage from "./sharing/NothingArrivedPage.vue"
import SharedPage from "./sharing/SharedPage.vue"
import SignInPage from "./sign-in/SignInPage.vue"
import WelcomePage from "./sign-in/WelcomePage.vue"
import SignedInLayout from "./SignedInLayout.vue"
import TransferPage from "./transfer/TransferPage.vue"
import TrashPage from "./trash/TrashPage.vue"
import WorkspacePage from "./workspaces/WorkspacePage.vue"

/** Apps send people to `/authorize`, and the server to `/`, `/sign-in`, `/welcome` and `/settings`. See docs/api.md. */
const routes: RouteRecordRaw[] = [
  { path: "/sign-in", component: SignInPage },
  { path: "/welcome", component: WelcomePage },
  { path: "/share", component: NothingArrivedPage },
  {
    path: "/",
    component: SignedInLayout,
    children: [
      { path: "", component: HomePage, beforeEnter: () => takePageAfterSignIn() ?? true },
      { path: "authorize", component: AuthorizePage },
      { path: "notes/new", component: NewNotePage },
      { path: "items/new", component: NewItemPage },
      { path: "workspaces/:workspaceId/notes/:noteId", component: NotePage, props: true },
      {
        path: "workspaces/:workspaceId/notes/:noteId/edit",
        component: NotePage,
        props: ({ params }) => ({ ...params, editing: true }),
      },
      {
        path: "workspaces/:workspaceId/notes/:noteId/versions",
        component: VersionsPage,
        props: true,
      },
      { path: "places", component: PlacesPage },
      // Printed on labels.
      { path: "places/:placeId", component: FindPlacePage, props: true },
      { path: "workspaces/:workspaceId/places/:placeId", component: PlacePage, props: true },
      {
        path: "workspaces/:workspaceId/places/:placeId/new-item",
        component: NewItemPage,
        props: true,
      },
      {
        path: "workspaces/:workspaceId/labels",
        component: LabelsPage,
        props: ({ params, query }) => ({ ...params, placeId: query.place }),
      },
      { path: "settings", component: SettingsPage },
      { path: "trash", component: TrashPage },
      { path: "export-and-import", component: TransferPage },
      { path: "shared/:sharedId", component: SharedPage, props: true },
      { path: "workspaces/:workspaceId", component: WorkspacePage, props: true },
    ],
  },
  { path: "/:path(.*)*", component: NotFoundPage },
]

export function createAppRouter(history: RouterHistory) {
  return createRouter({
    history,
    routes,
    scrollBehavior: (_to, _from, savedPosition) => savedPosition ?? { top: 0 },
  })
}

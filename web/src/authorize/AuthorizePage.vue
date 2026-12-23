<script setup lang="ts">
import { useRoute } from "vue-router"

import { hasCode } from "@/api/errors"
import AppButton from "@/components/AppButton.vue"
import EntrancePage from "@/components/EntrancePage.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import QueryStatus from "@/components/QueryStatus.vue"
import { useAppAccess } from "@/workspaces/app-access"
import AppAccessFields from "@/workspaces/AppAccessFields.vue"

import { useAllowApp, useAskingApp } from "./queries"

const { query } = useRoute()
const { data: app, ...asking } = useAskingApp(query)
const allow = useAllowApp(query)
const access = useAppAccess()

const refuse = (url: string) => location.assign(url)
</script>

<template>
  <EntrancePage v-if="app && allow.isSuccess.value" title="Connected">
    <p>You can go back to {{ app.name }}.</p>
  </EntrancePage>

  <EntrancePage v-else-if="app" :title="`Let ${app.name} use your notes?`">
    <p>
      <strong class="wrap-anywhere">{{ app.website }}</strong> asks for this. It could search your
      notes and items, save new ones, and change how many items are where. It can't change texts or
      delete anything. What it finds is sent to the company that runs it.
    </p>
    <p v-if="app.is_local" class="text-danger">
      This gives access to a program on this computer ({{ app.redirect_host }}). Only allow it if
      you just started this yourself.
    </p>
    <p v-else-if="app.redirect_host !== app.website" class="text-danger">
      This gives access to another website, <strong>{{ app.redirect_host }}</strong>. Only allow it
      if you trust both.
    </p>
    <form class="space-y-3" @submit.prevent="allow.mutate(access)">
      <AppAccessFields v-model="access" />
      <MutationStatus :mutation="allow" />
      <div class="grid gap-3">
        <AppButton
          kind="primary"
          type="submit"
          :pending="allow.isPending.value"
          :disabled="allow.isPending.value || !access.workspaceId"
        >
          Allow
        </AppButton>
        <AppButton @click="refuse(app.refuse_url)">Don't allow</AppButton>
      </div>
    </form>
    <p class="text-sm text-muted">
      You can take this back at any time, under “AI apps” in the settings.
    </p>
  </EntrancePage>

  <EntrancePage v-else-if="hasCode(asking.error.value, 'invalid')" title="This app can't connect">
    <p>Its request is incomplete, or Tesseract doesn't support it. Try again from the app.</p>
  </EntrancePage>

  <EntrancePage v-else title="Tesseract">
    <QueryStatus :query="asking" />
  </EntrancePage>
</template>

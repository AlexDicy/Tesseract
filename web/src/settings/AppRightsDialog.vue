<script setup lang="ts">
import { ref } from "vue"

import type { AccessToken, AppRights } from "@/api/types"
import AppButton from "@/components/AppButton.vue"
import AppDialog from "@/components/AppDialog.vue"
import MutationStatus from "@/components/MutationStatus.vue"
import AppRightsFields from "@/workspaces/AppRightsFields.vue"

import { useSetAppRights } from "./queries"

const { token } = defineProps<{ token: AccessToken }>()
const emit = defineEmits<{ close: [] }>()

const { read_only, can_change_texts, can_see_photos, can_delete_and_restore, can_move } = token
const rights = ref<AppRights>({
  read_only,
  can_change_texts,
  can_see_photos,
  can_delete_and_restore,
  can_move,
})
const save = useSetAppRights(token.id)
</script>

<template>
  <AppDialog open :label="`What ${token.name} can do`" @update:open="emit('close')">
    <form @submit.prevent="save.mutate(rights, { onSuccess: () => emit('close') })">
      <h2 class="font-semibold wrap-anywhere">What {{ token.name }} can do</h2>
      <AppRightsFields
        v-model="rights"
        :can-move="token.other_workspace_names.length > 0"
        class="mt-3"
      />
      <MutationStatus :mutation="save" class="mt-3" />
      <div class="mt-5 flex justify-end gap-2">
        <AppButton kind="quiet" @click="emit('close')">Cancel</AppButton>
        <AppButton type="submit" :pending="save.isPending.value">Save</AppButton>
      </div>
    </form>
  </AppDialog>
</template>

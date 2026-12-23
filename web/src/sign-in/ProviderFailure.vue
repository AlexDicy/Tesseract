<script setup lang="ts">
import { computed } from "vue"
import { useRoute } from "vue-router"

import { describeProviderFailure, useProviderName } from "./provider"

const route = useRoute()
const provider = useProviderName()
const error = computed(() => route.query.error?.toString())
</script>

<template>
  <p v-if="error" role="alert" class="text-danger">
    {{ describeProviderFailure(error, provider) }}
  </p>
</template>

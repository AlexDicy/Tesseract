<script lang="ts">
const KINDS = {
  primary: "bg-ink text-page hover:opacity-85",
  plain: "bg-raised hover:bg-line",
  quiet: "text-muted hover:text-ink hover:bg-raised",
  danger: "text-danger hover:bg-raised",
}

export type ButtonKind = keyof typeof KINDS
</script>

<script setup lang="ts">
const {
  kind = "plain",
  type = "button",
  pending = false,
  download = undefined,
} = defineProps<{
  kind?: ButtonKind
  type?: "button" | "submit"
  /** Waits for an answer. A second press would do nothing. */
  pending?: boolean
  /** The address of a file to download instead. */
  download?: string
}>()
</script>

<template>
  <component
    :is="download ? 'a' : 'button'"
    v-bind="download ? { href: download, download: '' } : { type, disabled: pending }"
    :aria-busy="pending"
    :class="KINDS[kind]"
    class="inline-flex min-h-11 items-center justify-center gap-2 rounded-lg px-4 font-medium whitespace-nowrap transition-opacity disabled:opacity-50"
  >
    <slot />
  </component>
</template>

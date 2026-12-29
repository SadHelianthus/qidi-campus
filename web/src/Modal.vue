<script setup lang="ts">
import { onMounted, onBeforeUnmount, ref } from 'vue'
import { X } from '@lucide/vue'
defineProps<{ title: string; width?: number }>()
const emit = defineEmits<{ close: [] }>()
const dialog = ref<HTMLDialogElement>()
onMounted(() => {
  const anchor = document.activeElement
  const rect =
    anchor instanceof HTMLElement && anchor !== document.body ? anchor.getBoundingClientRect() : null
  dialog.value?.showModal()
  if (rect && dialog.value) {
    const box = dialog.value.getBoundingClientRect()
    dialog.value.style.transformOrigin =
      rect.left + rect.width / 2 - box.left + 'px ' + (rect.top + rect.height / 2 - box.top) + 'px'
  }
  dialog.value
    ?.querySelector<HTMLElement>('input:not([disabled]):not([hidden]):not([type=checkbox]), textarea')
    ?.focus()
})
onBeforeUnmount(() => dialog.value?.close())
</script>
<template>
  <Teleport to="body">
    <dialog
      ref="dialog"
      :aria-label="title"
      :style="{ width: (width || 480) + 'px' }"
      @cancel.prevent="emit('close')"
      @click.self="emit('close')"
    >
      <div>
        <header class="modal-title">
          <h2>{{ title }}</h2>
          <button type="button" class="icon-btn" aria-label="关闭" @click="emit('close')">
            <X :size="19" />
          </button>
        </header>
        <div class="modal-body"><slot /></div>
        <footer v-if="$slots.footer" class="modal-actions"><slot name="footer" /></footer>
      </div>
    </dialog>
  </Teleport>
</template>
<style scoped>
dialog {
  border: 0;
  border-radius: 26px;
  max-width: calc(100% - 28px);
  max-height: 90dvh;
  padding: 0;
  color: var(--ink);
  box-shadow:
    var(--glass-shadow),
    0 28px 98px -28px #0f182e52;
  background: var(--glass-sheet);
  backdrop-filter: var(--frost);
  overscroll-behavior: contain;
}
dialog[open] {
  animation: lift 0.23s cubic-bezier(0.18, 0.8, 0.3, 1);
}
@keyframes lift {
  from {
    opacity: 0;
    transform: translateY(6px) scale(0.91);
  }
}
dialog::backdrop {
  background: #08081046;
  backdrop-filter: blur(6px);
  animation: fade-in 0.27s ease;
}
@keyframes fade-in {
  from {
    opacity: 0;
  }
}
.modal-title,
.modal-actions {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 16px 24px;
}
.modal-title {
  justify-content: space-between;
  padding-block: 19px;
}
.modal-title button {
  margin-right: -5px;
  background: var(--tint);
  border-radius: 50%;
}
.modal-body {
  padding: 2px 24px 24px;
}
.modal-actions {
  justify-content: flex-end;
  flex-wrap: wrap;
  border-top: 1px solid var(--line);
}
@media (max-width: 560px) {
  dialog {
    margin: auto auto 0;
    width: 100% !important;
    max-width: 100%;
    border-radius: 23px 23px 0 0;
    max-height: 93dvh;
    padding-bottom: env(safe-area-inset-bottom);
  }
  dialog[open] {
    animation: sheet 0.27s cubic-bezier(0.2, 0.78, 0.22, 1);
  }
  @keyframes sheet {
    from {
      transform: translateY(60px);
      opacity: 0.6;
    }
  }
  .modal-title,
  .modal-actions {
    position: sticky;
    z-index: 2;
    background: var(--paper);
    padding-block: 14px;
  }
  .modal-actions {
    bottom: 0;
  }
  .modal-title {
    top: 0;
  }

  .modal-title,
  .modal-body,
  .modal-actions {
    padding-inline: 18px;
  }
}
</style>

<template>
  <div class="ui-preview" :class="themeClass">
    <div class="preview-window" :style="windowStyle">
      <!-- Simulated titlebar -->
      <div class="pw-titlebar">
        <span class="pw-title">{{ parseResult.appTitle || '龙界面预览' }}</span>
        <div class="pw-controls">
          <span class="pw-btn">−</span>
          <span class="pw-btn">□</span>
          <span class="pw-btn pw-close">×</span>
        </div>
      </div>
      <!-- Widget tree -->
      <div class="pw-body">
        <WidgetNode
          v-for="w in parseResult.widgets"
          :key="w.id"
          :widget="w"
          :selected="selectedId"
          @select="onSelect"
          @move-up="$emit('move-up', $event)"
          @move-down="$emit('move-down', $event)"
          @delete="$emit('delete-widget', $event)"
          @toggle-layout="$emit('toggle-layout', $event)"
        />
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { ParseResult, UIWidget } from '../longui-parser';
import WidgetNode from './WidgetNode.vue';

const props = defineProps<{
  parseResult: ParseResult;
  selectedId: string;
}>();

const emit = defineEmits<{
  select: [id: string];
  'move-up': [id: string];
  'move-down': [id: string];
  'delete-widget': [id: string];
  'toggle-layout': [id: string];
}>();

const themeClass = computed(() => `theme-${props.parseResult.theme || 'dark'}`);

const windowStyle = computed(() => ({
  maxWidth: '100%',
  aspectRatio: `${props.parseResult.appWidth}/${props.parseResult.appHeight}`,
}));

function onSelect(id: string) {
  emit('select', id);
}
</script>

<style scoped>
.ui-preview {
  height: 100%;
  overflow: auto;
  padding: 12px;
  background: #0a0a12;
}
.preview-window {
  background: #12121c;
  border-radius: 8px;
  overflow: hidden;
  border: 1px solid #2a2a3c;
  min-height: 300px;
  display: flex;
  flex-direction: column;
}
.pw-titlebar {
  height: 32px;
  background: #1e1e2e;
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 10px;
  user-select: none;
}
.pw-title {
  font-size: 12px;
  color: #888aaa;
}
.pw-controls {
  display: flex;
  gap: 8px;
}
.pw-btn {
  font-size: 13px;
  color: #888;
  cursor: default;
  width: 20px;
  text-align: center;
}
.pw-close { color: #e74c3c; }
.pw-body {
  padding: 0;
  min-height: 100px;
  display: flex;
  flex-direction: column;
  flex: 1;
}

/* Light theme */
.theme-light .preview-window { background: #f5f5f8; border-color: #ddd; }
.theme-light .pw-titlebar { background: #fff; }
.theme-light .pw-title { color: #555; }

/* Purple theme */
.theme-purple .preview-window { background: #140e1e; border-color: #46375f; }
.theme-purple .pw-titlebar { background: #201830; }
</style>

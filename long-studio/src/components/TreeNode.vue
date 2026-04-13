<template>
  <div>
    <div
      class="tree-item"
      :style="{ paddingLeft: depth * 16 + 8 + 'px' }"
      @click="onClick"
      @contextmenu.prevent="showContextMenu"
    >
      <span class="icon" v-if="item.is_dir">{{ expanded ? '▼' : '▶' }}</span>
      <span class="icon" v-else>{{ fileIcon(item.name) }}</span>
      <span class="name" :class="{ 'name-dir': item.is_dir, 'name-project-config': item.name === '龙项目.toml' }">{{ item.name === '龙项目.toml' ? '项目属性' : item.name }}</span>
    </div>
    <div v-if="contextMenuVisible" class="context-menu" :style="contextMenuStyle" ref="menuRef">
      <template v-if="item.is_dir">
        <div class="ctx-item" @click="doNewFile">新建文件</div>
        <div class="ctx-item" @click="doNewFolder">新建文件夹</div>
        <div class="ctx-sep"></div>
      </template>
      <div class="ctx-item" @click="doRename">重命名</div>
      <div class="ctx-item ctx-danger" @click="doDelete">删除</div>
    </div>
    <template v-if="item.is_dir && expanded && item.children">
      <TreeNode
        v-for="child in sortedChildren"
        :key="child.name"
        :item="child"
        :depth="depth + 1"
        @select="$emit('select', $event)"
        @file-action="$emit('file-action', $event)"
      />
    </template>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onBeforeUnmount } from 'vue';

const props = defineProps<{
  item: any;
  depth: number;
}>();

const emit = defineEmits<{
  select: [file: any];
  'file-action': [action: { type: string; path: string; name?: string; currentName?: string }];
}>();

const expanded = ref(props.depth < 2);
const contextMenuVisible = ref(false);
const contextMenuStyle = ref({ top: '0px', left: '0px' });
const menuRef = ref<HTMLElement>();

const sortedChildren = computed(() => {
  if (!props.item.children) return [];
  return [...props.item.children].sort((a: any, b: any) => {
    if (a.name === '龙项目.toml') return -1;
    if (b.name === '龙项目.toml') return 1;
    if (a.is_dir && !b.is_dir) return -1;
    if (!a.is_dir && b.is_dir) return 1;
    return a.name.localeCompare(b.name);
  });
});

function fileIcon(name: string): string {
  if (name === '龙项目.toml') return '🧩';
  if (name.endsWith('.long')) return '📜';
  if (name.endsWith('.toml')) return '⚙';
  return '📄';
}

function onClick() {
  if (props.item.is_dir) {
    expanded.value = !expanded.value;
  } else {
    emit('select', props.item);
  }
}

function showContextMenu(e: MouseEvent) {
  contextMenuStyle.value = { top: `${e.clientY}px`, left: `${e.clientX}px` };
  contextMenuVisible.value = true;
}

function hideMenu() { contextMenuVisible.value = false; }

function onDocClick(e: MouseEvent) {
  if (menuRef.value && !menuRef.value.contains(e.target as Node)) {
    hideMenu();
  }
}
onMounted(() => document.addEventListener('click', onDocClick));
onBeforeUnmount(() => document.removeEventListener('click', onDocClick));

function doNewFile() {
  hideMenu();
  emit('file-action', { type: 'prompt-new-file', path: props.item.path });
}

function doNewFolder() {
  hideMenu();
  emit('file-action', { type: 'prompt-new-folder', path: props.item.path });
}

function doRename() {
  hideMenu();
  emit('file-action', { type: 'prompt-rename', path: props.item.path, currentName: props.item.name });
}

function doDelete() {
  hideMenu();
  if (!confirm(`确认删除 "${props.item.name}" ?`)) return;
  emit('file-action', { type: 'delete', path: props.item.path });
}
</script>

<style scoped>
.tree-item {
  display: flex; align-items: center; gap: 6px;
  padding: 3px 8px; cursor: pointer; font-size: 13px; user-select: none;
}
.tree-item:hover { background: var(--border); }
.icon { font-size: 11px; width: 14px; text-align: center; color: var(--text-secondary); }
.name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.name-dir { font-weight: 500; }
.name-project-config { color: #89b4fa; font-weight: 600; }
.context-menu {
  position: fixed; z-index: 3000;
  background: var(--bg-secondary); border: 1px solid var(--border);
  border-radius: 6px; box-shadow: 0 4px 16px rgba(0,0,0,0.3);
  padding: 4px 0; min-width: 140px;
}
.ctx-item {
  padding: 6px 14px; cursor: pointer; font-size: 12px;
}
.ctx-item:hover { background: var(--border); }
.ctx-danger { color: var(--error); }
.ctx-sep { height: 1px; background: var(--border); margin: 4px 0; }
</style>

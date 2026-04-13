<template>
  <div class="file-tree">
    <div class="tree-header">项目文件</div>
    <div class="tree-content">
      <TreeNode
        v-for="item in files"
        :key="item.name"
        :item="item"
        :depth="0"
        @select="$emit('select', $event)"
        @file-action="$emit('file-action', $event)"
      />
    </div>
  </div>
</template>

<script setup lang="ts">
import TreeNode from './TreeNode.vue';

defineProps<{
  files: any[];
}>();

defineEmits<{
  select: [file: any];
  'file-action': [action: { type: string; path: string; name?: string; currentName?: string }];
}>();
</script>

<style scoped>
.file-tree { height: 100%; display: flex; flex-direction: column; }
.tree-header {
  padding: 8px 12px;
  font-weight: bold;
  font-size: 11px;
  text-transform: uppercase;
  color: var(--text-secondary);
  letter-spacing: 1px;
}
.tree-content { flex: 1; overflow-y: auto; }
</style>

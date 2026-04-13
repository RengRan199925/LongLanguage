<template>
  <div class="project-config-editor">
    <div class="pce-header">
      <div>
        <h3>项目属性</h3>
        <p>{{ config.project.name || '未命名项目' }}</p>
      </div>
      <button class="btn-primary" @click="emitSave">保存配置</button>
    </div>

    <div class="pce-body">
      <section class="pce-section">
        <h4>项目信息</h4>
        <label>名称<input v-model="local.project.name" /></label>
        <label>版本<input v-model="local.project.version" /></label>
        <label>类型<input v-model="local.project.type" /></label>
        <label>入口<input v-model="local.project.entry" /></label>
      </section>

      <section class="pce-section">
        <h4>构建设置</h4>
        <label>优化等级<input type="number" min="0" max="2" v-model.number="local.build.optimizationLevel" /></label>
        <label>输出目录<input v-model="local.build.outputDir" /></label>
        <label class="checkbox-row">
          <input type="checkbox" v-model="local.build.debugInfo" />
          生成调试信息
        </label>
      </section>

      <section class="pce-section">
        <h4>动态库引用</h4>
        <div class="dll-list" v-if="local.refs.dlls.length > 0">
          <div class="dll-item" v-for="(dll, idx) in local.refs.dlls" :key="idx">
            <input :value="dll" @input="updateDll(idx, ($event.target as HTMLInputElement).value)" />
            <div class="dll-item-actions">
              <button @click="browseDll(idx)">浏览</button>
              <button class="btn-danger" @click="removeDll(idx)">删除</button>
            </div>
          </div>
        </div>
        <div class="dll-empty" v-else>暂无动态库引用</div>
        <div class="dll-actions">
          <button @click="addDll">添加 DLL 路径</button>
          <button @click="addAndBrowseDll">添加并浏览</button>
        </div>
      </section>
    </div>
  </div>
</template>

<script setup lang="ts">
import { reactive, watch } from 'vue';
import { open } from '@tauri-apps/plugin-dialog';
import type { ProjectConfig } from '../project-config';

const props = defineProps<{
  config: ProjectConfig;
}>();

const emit = defineEmits<{
  save: [config: ProjectConfig];
  dirty: [changed: boolean];
}>();

const local = reactive<ProjectConfig>(JSON.parse(JSON.stringify(props.config)));

watch(() => props.config, (next) => {
  Object.assign(local.project, next.project);
  Object.assign(local.build, next.build);
  local.refs.dlls = [...next.refs.dlls];
}, { deep: true });

watch(local, () => {
  emit('dirty', true);
}, { deep: true });

function addDll() {
  local.refs.dlls.push('');
}

async function addAndBrowseDll() {
  addDll();
  await browseDll(local.refs.dlls.length - 1);
}

function updateDll(index: number, value: string) {
  local.refs.dlls[index] = value;
}

function removeDll(index: number) {
  local.refs.dlls.splice(index, 1);
}

async function browseDll(index: number) {
  try {
    const path = await open({
      multiple: false,
      directory: false,
      filters: [
        { name: '动态库', extensions: ['dll', 'so', 'dylib'] },
        { name: '全部文件', extensions: ['*'] },
      ],
    });
    if (!path || Array.isArray(path)) return;
    local.refs.dlls[index] = path;
  } catch {}
}

function emitSave() {
  emit('save', JSON.parse(JSON.stringify(local)));
}
</script>

<style scoped>
.project-config-editor {
  height: 100%;
  display: flex;
  flex-direction: column;
  background: var(--bg-primary);
  color: var(--text-primary);
}
.pce-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 16px 18px;
  border-bottom: 1px solid var(--border);
}
.pce-header h3 {
  margin: 0;
  font-size: 18px;
}
.pce-header p {
  margin: 4px 0 0 0;
  color: var(--text-secondary);
  font-size: 12px;
}
.pce-body {
  padding: 18px;
  overflow: auto;
  display: grid;
  gap: 18px;
}
.pce-section {
  background: var(--bg-secondary);
  border: 1px solid var(--border);
  border-radius: 8px;
  padding: 14px;
  display: grid;
  gap: 10px;
}
.pce-section h4 {
  margin: 0 0 4px 0;
  font-size: 14px;
}
.pce-section label {
  display: grid;
  gap: 6px;
  font-size: 12px;
  color: var(--text-secondary);
}
.pce-section input {
  width: 100%;
  padding: 8px 10px;
  background: var(--bg-primary);
  border: 1px solid var(--border);
  border-radius: 6px;
  color: var(--text-primary);
}
.checkbox-row {
  display: flex !important;
  align-items: center;
  gap: 8px;
}
.checkbox-row input {
  width: auto;
}
.dll-list {
  display: grid;
  gap: 8px;
}
.dll-item {
  display: grid;
  grid-template-columns: 1fr auto;
  gap: 8px;
}
.dll-item-actions {
  display: flex;
  gap: 6px;
}
.dll-empty {
  color: var(--text-secondary);
  font-size: 12px;
}
.dll-actions {
  display: flex;
  gap: 8px;
}
.btn-primary {
  padding: 8px 12px;
  border: 1px solid var(--accent);
  background: var(--accent);
  color: #1e1e2e;
  border-radius: 6px;
  cursor: pointer;
}
.btn-danger {
  padding: 8px 12px;
  border: 1px solid #8b3a46;
  background: transparent;
  color: #f38ba8;
  border-radius: 6px;
  cursor: pointer;
}
button {
  padding: 8px 12px;
  border: 1px solid var(--border);
  background: var(--bg-primary);
  color: var(--text-primary);
  border-radius: 6px;
  cursor: pointer;
}
</style>

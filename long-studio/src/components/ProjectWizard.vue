<template>
  <div class="overlay" @click.self="$emit('close')">
    <div class="wizard">
      <div class="wizard-header">
        <h2>新建项目</h2>
        <button class="close-btn" @click="$emit('close')">&times;</button>
      </div>

      <div class="wizard-body">
        <div class="form-group">
          <label>项目名称</label>
          <input v-model="name" placeholder="我的程序" />
        </div>

        <div class="form-group">
          <label>项目类型</label>
          <div class="type-grid">
            <div
              v-for="t in projectTypes"
              :key="t.id"
              :class="['type-card', { selected: selectedType === t.id }]"
              @click="selectedType = t.id"
            >
              <div class="type-icon">{{ t.icon }}</div>
              <div class="type-name">{{ t.name }}</div>
              <div class="type-desc">{{ t.desc }}</div>
            </div>
          </div>
        </div>

        <div class="form-group">
          <label>保存路径</label>
          <input v-model="path" placeholder="D:\项目\我的程序" />
        </div>
      </div>

      <div class="wizard-footer">
        <button @click="$emit('close')">取消</button>
        <button class="btn-primary" @click="create">创建项目</button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, onMounted } from 'vue';
import { API_BASE } from '../config';

const emit = defineEmits<{
  close: [];
  create: [config: { name: string; type: string; path: string }];
}>();

const name = ref('我的程序');
const selectedType = ref('win-控制台-x64');
const path = ref('');

interface TemplateItem {
  id: string;
  name: string;
  desc: string;
  icon: string;
}

const ICON_MAP: Record<string, string> = {
  '控制台': '\u{1F4BB}',
  '窗口': '\u{1FA9F}',
  '动态库': '\u{1F4E6}',
  '共享库': '\u{1F4E6}',
  '静态库': '\u{1F4DA}',
  'android': '\u{1F4F1}',
  'Android': '\u{1F4F1}',
  'linux': '\u{1F427}',
  'Linux': '\u{1F427}',
  '跨平台': '\u{1F310}',
};

function guessIcon(id: string, name: string): string {
  for (const [key, icon] of Object.entries(ICON_MAP)) {
    if (id.includes(key) || name.includes(key)) return icon;
  }
  return '\u{1F4BB}';
}

const fallbackTypes: TemplateItem[] = [
  { id: 'win-控制台-x64', name: 'Win 控制台 x64', desc: 'Windows 64位控制台程序', icon: '\u{1F4BB}' },
  { id: 'win-窗口-x64', name: 'Win 窗口 x64', desc: 'Windows 64位窗口程序(龙界面)', icon: '\u{1FA9F}' },
  { id: 'win-动态库-x64', name: 'Win DLL x64', desc: '64位动态链接库', icon: '\u{1F4E6}' },
  { id: 'linux-控制台-x64', name: 'Linux 控制台 x64', desc: 'Linux 64位控制台', icon: '\u{1F427}' },
  { id: '跨平台-控制台', name: '跨平台控制台', desc: '自适应目标平台', icon: '\u{1F310}' },
];

const projectTypes = ref<TemplateItem[]>(fallbackTypes);

onMounted(async () => {
  try {
    const resp = await fetch(`${API_BASE}/api/templates`);
    if (resp.ok) {
      const data: { id: string; name: string; description: string }[] = await resp.json();
      if (data && data.length > 0) {
        projectTypes.value = data.map(t => ({
          id: t.id,
          name: t.name,
          desc: t.description,
          icon: guessIcon(t.id, t.name),
        }));
      }
    }
  } catch {
    // keep fallback
  }
});

function create() {
  emit('create', {
    name: name.value,
    type: selectedType.value,
    path: path.value,
  });
}
</script>

<style scoped>
.overlay {
  position: fixed;
  top: 0; left: 0; right: 0; bottom: 0;
  background: rgba(0,0,0,0.6);
  display: flex;
  justify-content: center;
  align-items: center;
  z-index: 1000;
}
.wizard {
  background: var(--bg-primary);
  border: 1px solid var(--border);
  border-radius: 8px;
  width: 720px;
  max-height: 80vh;
  display: flex;
  flex-direction: column;
}
.wizard-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 16px 20px;
  border-bottom: 1px solid var(--border);
}
.wizard-header h2 { font-size: 18px; margin: 0; }
.close-btn {
  font-size: 20px;
  background: none;
  border: none;
  color: var(--text-secondary);
  cursor: pointer;
}
.wizard-body {
  padding: 20px;
  overflow-y: auto;
  flex: 1;
}
.form-group {
  margin-bottom: 16px;
}
.form-group label {
  display: block;
  margin-bottom: 6px;
  font-weight: bold;
  font-size: 13px;
}
.form-group input {
  width: 100%;
  padding: 8px 12px;
  background: var(--bg-secondary);
  border: 1px solid var(--border);
  border-radius: 4px;
  color: var(--text-primary);
  font-size: 13px;
}
.type-grid {
  display: grid;
  grid-template-columns: repeat(3, 1fr);
  gap: 8px;
  max-height: 300px;
  overflow-y: auto;
}
.type-card {
  padding: 10px;
  border: 2px solid var(--border);
  border-radius: 6px;
  cursor: pointer;
  text-align: center;
  transition: border-color 0.2s;
}
.type-card:hover { border-color: var(--text-secondary); }
.type-card.selected { border-color: var(--accent); background: var(--bg-secondary); }
.type-icon { font-size: 24px; margin-bottom: 4px; }
.type-name { font-size: 12px; font-weight: bold; }
.type-desc { font-size: 10px; color: var(--text-secondary); margin-top: 2px; }
.wizard-footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding: 12px 20px;
  border-top: 1px solid var(--border);
}
</style>

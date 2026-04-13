<template>
  <div class="overlay" @click.self="$emit('close')">
    <div class="settings-dialog">
      <div class="settings-header">
        <h2>设置</h2>
        <button class="close-btn" @click="$emit('close')">&times;</button>
      </div>

      <div class="settings-body">
        <div class="settings-nav">
          <button
            v-for="section in sections"
            :key="section.id"
            :class="{ active: currentSection === section.id }"
            @click="currentSection = section.id"
          >{{ section.name }}</button>
        </div>

        <div class="settings-content">
          <!-- AI 设置 -->
          <div v-if="currentSection === 'ai'">
            <h3>AI 助手设置</h3>
            <div class="form-group">
              <label>提供商</label>
              <select v-model="settings.aiProvider">
                <option value="openai">OpenAI</option>
                <option value="deepseek">DeepSeek</option>
                <option value="wenxin">百度文心一言</option>
                <option value="tongyi">阿里通义千问</option>
                <option value="spark">讯飞星火</option>
                <option value="custom">自定义 (OpenAI 兼容)</option>
              </select>
            </div>
            <div class="form-group">
              <label>API 密钥</label>
              <input v-model="settings.aiApiKey" type="password" placeholder="sk-xxxxxxxx" />
            </div>
            <div class="form-group" v-if="settings.aiProvider === 'custom'">
              <label>自定义 API 地址</label>
              <input v-model="settings.aiBaseUrl" placeholder="https://api.example.com/v1" />
            </div>
            <div class="form-group">
              <label>模型</label>
              <input v-model="settings.aiModel" placeholder="gpt-4" />
            </div>
            <div class="form-group">
              <label>
                <input type="checkbox" v-model="settings.aiAutoComplete" />
                启用代码自动补全
              </label>
            </div>
            <div class="form-group">
              <label>最大 Token: {{ settings.aiMaxTokens }}</label>
              <input type="range" v-model.number="settings.aiMaxTokens" min="512" max="8192" step="256" />
            </div>
          </div>

          <!-- 编辑器设置 -->
          <div v-if="currentSection === 'editor'">
            <h3>编辑器设置</h3>
            <div class="form-group">
              <label>字体大小: {{ settings.fontSize }}px</label>
              <input type="range" v-model.number="settings.fontSize" min="10" max="24" />
            </div>
            <div class="form-group">
              <label>Tab 大小: {{ settings.tabSize }}</label>
              <input type="range" v-model.number="settings.tabSize" min="2" max="8" />
            </div>
            <div class="form-group">
              <label>
                <input type="checkbox" v-model="settings.wordWrap" />
                自动换行
              </label>
            </div>
            <div class="form-group">
              <label>
                <input type="checkbox" v-model="settings.minimap" />
                显示缩略图
              </label>
            </div>
          </div>

          <!-- 编译器设置 -->
          <div v-if="currentSection === 'compiler'">
            <h3>编译器设置</h3>
            <div class="form-group">
              <label>默认目标平台</label>
              <select v-model="settings.defaultTarget">
                <option value="x86_64-windows">Windows x64</option>
                <option value="x86-windows">Windows x86</option>
                <option value="x86_64-linux">Linux x64</option>
                <option value="x86-linux">Linux x86</option>
                <option value="arm64-android">Android ARM64</option>
              </select>
            </div>
            <div class="form-group">
              <label>优化等级</label>
              <select v-model.number="settings.optimizationLevel">
                <option :value="0">0 - 无优化 (调试)</option>
                <option :value="1">1 - 基本优化</option>
                <option :value="2">2 - 完全优化</option>
              </select>
            </div>
            <div class="form-group">
              <label>
                <input type="checkbox" v-model="settings.debugInfo" />
                生成调试信息
              </label>
            </div>
          </div>

          <!-- 外观设置 -->
          <div v-if="currentSection === 'appearance'">
            <h3>外观设置</h3>
            <div class="form-group">
              <label>主题</label>
              <select v-model="settings.theme">
                <option value="dark">暗色主题</option>
                <option value="light">亮色主题</option>
              </select>
            </div>
            <div class="form-group">
              <label>界面语言</label>
              <select v-model="settings.language">
                <option value="zh-CN">简体中文</option>
              </select>
            </div>
          </div>
        </div>
      </div>

      <div class="settings-footer">
        <button @click="$emit('close')">取消</button>
        <button class="btn-primary" @click="saveSettings">保存</button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, reactive, onMounted } from 'vue';

const emit = defineEmits<{
  close: [];
  'settings-changed': [settings: any];
}>();

const currentSection = ref('ai');

const sections = [
  { id: 'ai', name: 'AI 助手' },
  { id: 'editor', name: '编辑器' },
  { id: 'compiler', name: '编译器' },
  { id: 'appearance', name: '外观' },
];

const defaults = {
  aiProvider: 'openai',
  aiApiKey: '',
  aiBaseUrl: '',
  aiModel: 'gpt-4',
  aiAutoComplete: true,
  aiMaxTokens: 4096,
  fontSize: 14,
  tabSize: 4,
  wordWrap: true,
  minimap: true,
  defaultTarget: 'x86_64-windows',
  optimizationLevel: 0,
  debugInfo: true,
  theme: 'dark',
  language: 'zh-CN',
};

const settings = reactive({ ...defaults });

onMounted(() => {
  try {
    const saved = localStorage.getItem('longstudio-settings');
    if (saved) {
      const parsed = JSON.parse(saved);
      Object.assign(settings, parsed);
    }
  } catch {}
});

function saveSettings() {
  localStorage.setItem('longstudio-settings', JSON.stringify(settings));
  emit('settings-changed', { ...settings });
  emit('close');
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
.settings-dialog {
  background: var(--bg-primary);
  border: 1px solid var(--border);
  border-radius: 8px;
  width: 640px;
  max-height: 80vh;
  display: flex;
  flex-direction: column;
}
.settings-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 16px 20px;
  border-bottom: 1px solid var(--border);
}
.settings-header h2 { font-size: 18px; margin: 0; }
.close-btn { font-size: 20px; background: none; border: none; color: var(--text-secondary); cursor: pointer; }
.settings-body {
  display: flex;
  flex: 1;
  overflow: hidden;
}
.settings-nav {
  width: 140px;
  border-right: 1px solid var(--border);
  padding: 8px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.settings-nav button {
  text-align: left;
  background: transparent;
  border: none;
  padding: 8px 12px;
  border-radius: 4px;
  color: var(--text-primary);
  font-size: 13px;
}
.settings-nav button.active { background: var(--border); color: var(--accent); }
.settings-content {
  flex: 1;
  padding: 16px 20px;
  overflow-y: auto;
}
.settings-content h3 { margin: 0 0 16px 0; font-size: 15px; }
.form-group { margin-bottom: 14px; }
.form-group label {
  display: block;
  margin-bottom: 4px;
  font-size: 13px;
}
.form-group select, .form-group input[type="text"], .form-group input[type="password"] {
  width: 100%;
  padding: 6px 10px;
  background: var(--bg-secondary);
  border: 1px solid var(--border);
  border-radius: 4px;
  color: var(--text-primary);
  font-size: 13px;
}
.form-group input[type="range"] { width: 100%; }
.form-group input[type="checkbox"] { margin-right: 6px; }
.settings-footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding: 12px 20px;
  border-top: 1px solid var(--border);
}
</style>

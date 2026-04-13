<template>
  <div class="app" :class="theme" @keydown="onKeyDown">
    <header class="titlebar">
      <div
        class="titlebar-drag"
        @mousedown.left="startWindowDrag"
        @dblclick="toggleWindowMaximize"
      >
        <div class="titlebar-brand">
          <span class="titlebar-dot"></span>
          <span class="titlebar-title">龙工坊 IDE</span>
        </div>
        <div class="titlebar-caption">
          {{ currentFile ? currentFile.split(/[\\/]/).pop() : '未打开文件' }}
        </div>
      </div>
      <div class="titlebar-controls">
        <button class="window-btn" @click.stop="minimizeWindow" title="最小化">-</button>
        <button class="window-btn" @click.stop="toggleWindowMaximize" :title="isWindowMaximized ? '还原' : '最大化'">
          {{ isWindowMaximized ? '❐' : '□' }}
        </button>
        <button class="window-btn window-btn-close" @click.stop="closeWindow" title="关闭">×</button>
      </div>
    </header>

    <header class="toolbar">
      <div class="toolbar-left">
        <span class="logo">龙工坊</span>
        <button @click="showNewProject = true">新建项目</button>
        <button @click="openProject">打开项目</button>
        <div class="dropdown" ref="dropdownRef">
          <button @mousedown.stop.prevent="toggleRecentMenu">最近项目 ▾</button>
          <div class="dropdown-menu" v-if="showRecentMenu" :style="recentMenuStyle">
            <template v-if="recentProjects.length > 0">
              <div class="dropdown-header">最近项目</div>
              <div
                v-for="proj in recentProjects"
                :key="proj.path"
                class="dropdown-item"
                @mousedown.stop.prevent="openRecentProject(proj.path)"
              >
                <span class="dropdown-name">{{ proj.name }}</span>
                <span class="dropdown-path">{{ proj.path }}</span>
              </div>
            </template>
            <div v-else class="dropdown-empty">暂无最近项目</div>
          </div>
        </div>
        <button @click="openFile">打开文件</button>
        <button @click="saveFile">保存</button>
        <button @click="buildProject" class="btn-primary">编译 (F5)</button>
        <button @click="runProject" class="btn-run">运行 (F6)</button>
        <button @click="buildAndRun" class="btn-run">编译运行 (F7)</button>
        <span class="toolbar-sep">|</span>
        <button @click="startDebug" class="btn-debug" :disabled="!lastOutputPath">调试 (F8)</button>
        <button @click="debugContinue" class="btn-debug" :disabled="!debugRunning">继续 (F9)</button>
        <button @click="debugStep" class="btn-debug" :disabled="!debugRunning">单步 (F10)</button>
        <button @click="stopDebug" class="btn-debug" :disabled="!debugRunning">停止</button>
      </div>
      <div class="toolbar-right">
        <select v-model="targetPlatform">
          <option value="x86_64-windows">Windows x64</option>
          <option value="x86-windows">Windows x86</option>
          <option value="x86_64-linux">Linux x64</option>
        </select>
        <button @click="toggleAI">AI 助手</button>
        <button @click="toggleDevtools">开发者工具</button>
        <button @click="showSettings = true">设置</button>
        <button @click="toggleTheme">{{ theme === 'dark' ? '亮色' : '暗色' }}</button>
      </div>
    </header>

    <div class="main-area">
      <aside
        class="sidebar"
        v-if="showSidebar"
        :style="{ width: sidebarWidth + 'px' }"
      >
        <FileTree
          :files="projectFiles"
          @select="onFileSelect"
          @file-action="onFileAction"
        />
      </aside>

      <div
        v-if="showSidebar"
        class="sidebar-resizer"
        @mousedown="startSidebarResize"
      ></div>

      <div class="editor-area">
        <div class="tabs" v-if="openTabs.length > 0">
          <div
            v-for="tab in openTabs"
            :key="tab.path"
            class="tab"
            :class="{ active: tab.path === currentFile }"
            @click="switchTab(tab.path)"
          >
            {{ tab.name }}
            <span class="tab-close" @click.stop="closeTab(tab.path)">&times;</span>
          </div>
        </div>
        <template v-if="isProjectTomlFile && projectConfig">
          <div class="editor-plain-pane">
            <ProjectConfigEditor
              :config="projectConfig"
              @save="onProjectConfigSave"
              @dirty="projectConfigDirty = $event"
            />
          </div>
        </template>

        <template v-else-if="!isUIFile">
          <div class="editor-plain-pane">
            <Editor
              ref="editorRef"
              :code="currentCode"
              :language="'long'"
              :errorLines="errorLines"
              :breakpoints="breakpoints"
              :debugLine="currentDebugLine"
              :debugHoverVars="debugHoverVars"
              :settings="editorSettings"
              @change="onCodeChange"
              @toggleBreakpoint="toggleBreakpoint"
            />
          </div>
        </template>

        <template v-else>
          <div class="editor-mode-bar">
            <button :class="{ active: editorMode === 'code' }" @click="setEditorMode('code')">代码</button>
            <button :class="{ active: editorMode === 'split' }" @click="setEditorMode('split')">分屏</button>
            <button :class="{ active: editorMode === 'design' }" @click="setEditorMode('design')">设计</button>
          </div>

          <div class="editor-split-container">
            <WidgetPalette v-if="editorMode !== 'code'" @add="onDesignerAddWidget" />

            <div class="editor-code-pane" v-if="editorMode !== 'design'">
              <Editor
                ref="editorRef"
                :code="currentCode"
                :language="'long'"
                :errorLines="errorLines"
                :breakpoints="breakpoints"
                :debugLine="currentDebugLine"
                :debugHoverVars="debugHoverVars"
                :settings="editorSettings"
                @change="onCodeChange"
                @toggleBreakpoint="toggleBreakpoint"
              />
            </div>

            <div class="editor-preview-pane" v-if="editorMode !== 'code'">
              <UIPreview
                :parseResult="uiParseResult"
                :selectedId="selectedWidgetId"
                @select="onDesignerSelect"
                @move-up="onDesignerMoveUp"
                @move-down="onDesignerMoveDown"
                @delete-widget="onDesignerDelete"
                @toggle-layout="onDesignerToggleLayout"
              />
            </div>

            <PropPanel
              v-if="editorMode !== 'code'"
              :widget="selectedWidget"
              @change="onPropChange"
            />
          </div>
        </template>
      </div>

      <aside class="ai-panel" v-if="showAIPanel">
        <AIPanel @insert="onAIInsert" />
      </aside>
    </div>

    <div
      v-if="showOutput"
      class="bottom-resizer"
      @mousedown="startBottomResize"
    ></div>

    <div
      class="bottom-panel"
      v-if="showOutput"
      :style="{ height: bottomPanelHeight + 'px' }"
    >
      <div class="panel-tabs">
        <button :class="{ active: bottomTab === 'output' }" @click="bottomTab = 'output'">输出</button>
        <button :class="{ active: bottomTab === 'terminal' }" @click="bottomTab = 'terminal'">终端</button>
        <button :class="{ active: bottomTab === 'problems' }" @click="bottomTab = 'problems'">问题 ({{ errorLines.length }})</button>
        <button :class="{ active: bottomTab === 'variables' }" @click="bottomTab = 'variables'" v-if="debugRunning">变量</button>
        <button :class="{ active: bottomTab === 'callstack' }" @click="bottomTab = 'callstack'" v-if="debugRunning">调用栈</button>
        <span class="panel-spacer"></span>
        <button class="panel-clear" @click="buildOutput = ''">清空</button>
        <button class="panel-toggle" @click="showOutput = false">×</button>
      </div>
      <div class="panel-content">
        <pre v-if="bottomTab === 'output'" ref="outputPre" v-html="colorizeOutput(buildOutput)"></pre>
        <Terminal v-else-if="bottomTab === 'terminal'" ref="termRef" />
        <div v-else-if="bottomTab === 'variables'" class="variables-list">
          <div v-for="(v, i) in debugVariables" :key="i" class="var-item">
            <template v-if="v.struct_name && v.fields">
              <div class="var-main-line">
                <span class="var-name">{{ v.name }}</span>
                <span class="var-eq">=</span>
                <span class="var-value">{{ v.struct_name }}</span>
                <span class="var-hex">({{ v.hex }})</span>
              </div>
              <div class="var-struct-fields">
                <div v-for="(fieldVal, fieldName) in v.fields" :key="fieldName" class="var-field-row">
                  <span class="var-field-name">{{ String(fieldName) }}</span>
                  <span class="var-eq">:</span>
                  <span
                    class="var-field-value"
                    :title="fullDebugValue((fieldVal as any).value)"
                  >{{ shortDebugValue((fieldVal as any).value) }}</span>
                  <span v-if="(fieldVal as any).hex" class="var-hex">({{ (fieldVal as any).hex }})</span>
                </div>
              </div>
            </template>
            <template v-else>
              <div class="var-main-line">
                <span class="var-name">{{ v.name }}</span>
                <span class="var-eq">=</span>
                <span class="var-value" :title="fullDebugValue(v.value)">{{ shortDebugValue(v.value) }}</span>
                <span class="var-hex">({{ v.hex }})</span>
              </div>
            </template>
          </div>
          <div v-if="debugVariables.length === 0" class="no-problems">暂无变量信息</div>
        </div>
        <div v-else-if="bottomTab === 'callstack'" class="callstack-list">
          <div v-for="(frame, i) in debugCallStack" :key="i" class="stack-item" :class="{ 'stack-current': i === 0 }">
            <span class="stack-idx">#{{ i }}</span>
            <span>第 {{ frame.line }} 行</span>
            <span class="stack-addr">{{ frame.address }}</span>
          </div>
          <div v-if="debugCallStack.length === 0" class="no-problems">暂无调用栈信息</div>
        </div>
        <div v-else class="problems-list">
          <div v-for="(err, i) in errorLines" :key="i" class="problem-item" @click="goToError(err)">
            <span class="problem-icon">●</span>
            <span>第{{ err.line }}行: {{ err.message }}</span>
          </div>
          <div v-if="errorLines.length === 0" class="no-problems">暂无问题</div>
        </div>
      </div>
    </div>

    <div class="modal-overlay" v-if="inputDialog.visible" @click.self="closeInputDialog">
      <div class="input-dialog">
        <div class="input-dialog-header">
          <span>{{ inputDialog.title }}</span>
          <button class="fb-close" @click="closeInputDialog">&times;</button>
        </div>
        <div class="input-dialog-body">
          <label class="input-dialog-label">{{ inputDialog.label }}</label>
          <input
            ref="inputDialogRef"
            v-model="inputDialog.value"
            class="input-dialog-input"
            @keydown.enter="confirmInputDialog"
            :placeholder="inputDialog.placeholder"
          />
        </div>
        <div class="input-dialog-footer">
          <button @click="closeInputDialog">取消</button>
          <button class="btn-primary" @click="confirmInputDialog">确定</button>
        </div>
      </div>
    </div>

    <footer class="statusbar">
      <span @click="showOutput = !showOutput" style="cursor:pointer">{{ showOutput ? '▼' : '▲' }} 输出</span>
      <span>{{ currentFile || '未打开文件' }}</span>
      <span>{{ targetPlatform }}</span>
      <span>龙语言 v0.3</span>
    </footer>

    <ProjectWizard
      v-if="showNewProject"
      @close="showNewProject = false"
      @create="onCreateProject"
    />

    <Settings
      v-if="showSettings"
      @close="showSettings = false"
      @settings-changed="onSettingsChanged"
    />
  </div>
</template>

<script setup lang="ts">
import { ref, nextTick, onMounted, onBeforeUnmount } from 'vue';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { invoke } from '@tauri-apps/api/core';
import { open, save } from '@tauri-apps/plugin-dialog';
import Editor from './components/Editor.vue';
import FileTree from './components/FileTree.vue';
import AIPanel from './components/AIPanel.vue';
import Terminal from './components/Terminal.vue';
import ProjectWizard from './components/ProjectWizard.vue';
import Settings from './components/Settings.vue';
import UIPreview from './components/UIPreview.vue';
import PropPanel from './components/PropPanel.vue';
import WidgetPalette from './components/WidgetPalette.vue';
import ProjectConfigEditor from './components/ProjectConfigEditor.vue';
import { parseLongUICode, isLongUIFile, findRunLineIndex } from './longui-parser';
import type { ParseResult, UIWidget } from './longui-parser';
import { generateWidgetCode, insertCodeAtLine, findMainFunctionBounds, indentGeneratedCode, generatePropCode, propKeyToSourceKey } from './longui-codegen';
import { API_BASE } from './config';
import { parseProjectToml, stringifyProjectToml } from './project-config';
import type { ProjectConfig } from './project-config';

const isTauriRuntime =
  typeof window !== 'undefined' &&
  ('__TAURI_INTERNALS__' in window || '__TAURI__' in window);

const appWindow = isTauriRuntime ? getCurrentWindow() : null;
const MIN_SIDEBAR_WIDTH = 180;
const MAX_SIDEBAR_WIDTH = 520;
const MIN_BOTTOM_HEIGHT = 120;
const MAX_BOTTOM_HEIGHT = 520;

const theme = ref('dark');
const showSidebar = ref(true);
const showAIPanel = ref(false);
const showOutput = ref(true);
const showNewProject = ref(false);
const showSettings = ref(false);
const bottomTab = ref('output');
const targetPlatform = ref('x86_64-windows');
const editorSettings = ref<{ fontSize?: number; tabSize?: number; wordWrap?: string; minimap?: boolean }>({});
const sidebarWidth = ref(240);
const bottomPanelHeight = ref(220);
const isWindowMaximized = ref(false);

const currentFile = ref('');
const currentCode = ref('// 龙语言 — 在此编写代码\n\n函数 主函数() {\n    输出行("你好，世界！")\n}\n');
const buildOutput = ref('');
const lastOutputPath = ref('');
const projectDir = ref('');
const fileContents = ref<Record<string, string>>({});
const errorLines = ref<{line: number; col: number; message: string}[]>([]);
const debugRunning = ref(false);
const currentDebugLine = ref(0);
const debugVariables = ref<{name: string; value: number; hex: string; func?: string; struct_name?: string; fields?: any[]}[]>([]);
const debugCallStack = ref<{line: number; address: string}[]>([]);
const debugHoverVars = ref<Record<string, string>>({});
const breakpoints = ref<Set<number>>(new Set());

const openTabs = ref<{ path: string; name: string }[]>([]);
const projectFiles = ref<any[]>([]);

const editorRef = ref();

// Designer state
type EditorMode = 'code' | 'design' | 'split';
const editorMode = ref<EditorMode>('code');
const uiParseResult = ref<ParseResult>({ appVar: '', widgets: [], appTitle: '', appWidth: 800, appHeight: 600, theme: 'dark', fontPath: '' });
const selectedWidgetId = ref('');
const isUIFile = ref(false);
const isProjectTomlFile = ref(false);
const projectConfig = ref<ProjectConfig | null>(null);

function updateUIPreview() {
  if (!currentCode.value) return;
  isProjectTomlFile.value = /(^|[\\/])龙项目\.toml$/i.test(currentFile.value);
  if (isProjectTomlFile.value) {
    projectConfig.value = parseProjectToml(currentCode.value);
  } else {
    projectConfig.value = null;
  }
  isUIFile.value = isLongUIFile(currentCode.value);
  if (isUIFile.value) {
    uiParseResult.value = parseLongUICode(currentCode.value);
  }
}

function findWidgetById(widgets: UIWidget[], id: string): UIWidget | null {
  for (const w of widgets) {
    if (w.id === id) return w;
    const found = findWidgetById(w.children, id);
    if (found) return found;
  }
  return null;
}

const selectedWidget = ref<UIWidget | null>(null);
const projectConfigDirty = ref(false);

function onDesignerSelect(id: string) {
  selectedWidgetId.value = id;
  selectedWidget.value = findWidgetById(uiParseResult.value.widgets, id);
}

function relayoutEditor() {
  nextTick(() => editorRef.value?.layout?.());
}

function setEditorMode(mode: EditorMode) {
  editorMode.value = mode;
  updateUIPreview();
  relayoutEditor();
}

function onPropChange(id: string, key: string, value: any) {
  const w = findWidgetById(uiParseResult.value.widgets, id);
  if (!w) return;

  w.props[key] = value;

  const appVar = uiParseResult.value.appVar || '应用';
  const sourceKey = propKeyToSourceKey(key);
  const newLine = generatePropCode(appVar, w.varName, key, value, w);
  if (!newLine) {
    uiParseResult.value = { ...uiParseResult.value };
    return;
  }

  const lines = currentCode.value.split('\n');
  const existingProp = w.propLines[sourceKey];

  if (existingProp && existingProp.lineIndex >= 0 && existingProp.lineIndex < lines.length) {
    const indent = lines[existingProp.lineIndex].match(/^(\s*)/)?.[1] || '    ';
    lines[existingProp.lineIndex] = indent + newLine.trimStart();
  } else {
    const insertAfter = w.endLine > 0 ? w.endLine - 1 : w.line - 1;
    const indent = lines[insertAfter]?.match(/^(\s*)/)?.[1] || '    ';
    lines.splice(insertAfter + 1, 0, indent + newLine.trimStart());
  }

  currentCode.value = lines.join('\n');
  updateUIPreview();
}

function onProjectConfigSave(config: ProjectConfig) {
  projectConfig.value = config;
  currentCode.value = stringifyProjectToml(config);
  fileContents.value[currentFile.value] = currentCode.value;
  projectConfigDirty.value = false;
  saveCurrentBuffer();
}

async function getProjectCompileInput() {
  if (!projectDir.value) {
    return {
      filename: currentFile.value || '未命名.long',
      source: currentCode.value,
    };
  }

  let cfg = projectConfig.value;
  const projectTomlPath = `${projectDir.value}\\龙项目.toml`;
  if (!cfg) {
    const tomlResult = await apiCall('/api/file/read', { path: projectTomlPath });
    if (tomlResult.content !== undefined) {
      cfg = parseProjectToml(tomlResult.content);
    }
  }

  if (!cfg) {
    return {
      filename: currentFile.value || '未命名.long',
      source: currentCode.value,
    };
  }

  const entryPath = `${projectDir.value}\\${cfg.project.entry.replace(/\//g, '\\')}`;
  if (currentFile.value === entryPath) {
    return { filename: entryPath, source: currentCode.value };
  }

  const entryResult = await apiCall('/api/file/read', { path: entryPath });
  if (entryResult.content !== undefined) {
    return { filename: entryPath, source: entryResult.content };
  }

  return {
    filename: currentFile.value || entryPath,
    source: currentCode.value,
  };
}

async function saveCurrentBuffer() {
  if (!currentFile.value) return;
  const result = await apiCall('/api/file/write', { path: currentFile.value, content: currentCode.value });
  if (result.success) {
    fileContents.value[currentFile.value] = currentCode.value;
    log(`[保存] ${currentFile.value}`);
  } else {
    log(`[错误] ${result.error}`);
  }
}

function onDesignerAddWidget(type: string) {
  const appVar = uiParseResult.value.appVar || '应用';
  const parentVar = selectedWidget.value?.varName || '主面';
  const { code } = generateWidgetCode(type, parentVar, appVar);
  const mainFn = findMainFunctionBounds(currentCode.value);
  if (!mainFn) {
    log('[设计器] 未找到 主函数()，无法插入控件代码');
    return;
  }

  const indented = indentGeneratedCode(code, mainFn.indent);
  const runLine = findRunLineIndex(currentCode.value);
  const insertAt = (runLine >= 0 && runLine > mainFn.startLine && runLine < mainFn.endLine)
    ? runLine
    : Math.max(mainFn.startLine + 1, mainFn.endLine);
  currentCode.value = insertCodeAtLine(currentCode.value, insertAt, indented);
  updateUIPreview();
}

function findAllWidgets(widgets: UIWidget[]): UIWidget[] {
  const result: UIWidget[] = [];
  for (const w of widgets) {
    result.push(w);
    result.push(...findAllWidgets(w.children));
  }
  return result;
}

function onDesignerMoveUp(id: string) {
  const allWidgets = findAllWidgets(uiParseResult.value.widgets);
  const w = allWidgets.find(w => w.id === id);
  if (!w || w.line <= 1) return;
  const lines = currentCode.value.split('\n');
  const startIdx = w.line - 1;
  const endIdx = w.endLine - 1;
  if (startIdx <= 0) return;
  const widgetLines = lines.splice(startIdx, endIdx - startIdx + 1);
  lines.splice(startIdx - 1, 0, ...widgetLines);
  currentCode.value = lines.join('\n');
  updateUIPreview();
}

function onDesignerMoveDown(id: string) {
  const allWidgets = findAllWidgets(uiParseResult.value.widgets);
  const w = allWidgets.find(w => w.id === id);
  if (!w) return;
  const lines = currentCode.value.split('\n');
  const startIdx = w.line - 1;
  const endIdx = w.endLine - 1;
  if (endIdx >= lines.length - 1) return;
  const widgetLines = lines.splice(startIdx, endIdx - startIdx + 1);
  lines.splice(startIdx + 1, 0, ...widgetLines);
  currentCode.value = lines.join('\n');
  updateUIPreview();
}

function onDesignerDelete(id: string) {
  const allWidgets = findAllWidgets(uiParseResult.value.widgets);
  const w = allWidgets.find(w => w.id === id);
  if (!w) return;
  const lines = currentCode.value.split('\n');
  const startIdx = w.line - 1;
  const endIdx = w.endLine - 1;
  lines.splice(startIdx, endIdx - startIdx + 1);
  currentCode.value = lines.join('\n');
  selectedWidgetId.value = '';
  selectedWidget.value = null;
  updateUIPreview();
}

function onDesignerToggleLayout(id: string) {
  const w = findWidgetById(uiParseResult.value.widgets, id);
  if (!w) return;
  const current = w.props.layout || 'vertical';
  const next = current === 'horizontal' ? 'vertical' : 'horizontal';
  onPropChange(id, 'layout', next);
}

const termRef = ref();
const outputPre = ref<HTMLElement>();
const dropdownRef = ref<HTMLElement>();
const inputDialogRef = ref<HTMLInputElement>();
const inputDialog = ref({
  visible: false,
  title: '',
  label: '',
  value: '',
  placeholder: '',
  mode: '' as '' | 'new-file' | 'new-folder' | 'rename',
  path: '',
});

async function waitForBackend(maxMs = 3000) {
  const start = Date.now();
  while (Date.now() - start < maxMs) {
    try {
      const r = await fetch(`${API_BASE}/api/health`);
      if (r.ok) return true;
    } catch {}
    await new Promise(resolve => setTimeout(resolve, 200));
  }
  return false;
}

async function refreshRecentProjects() {
  const recents = await fetch(`${API_BASE}/api/recent`).then(r => r.json()).catch(() => []);
  if (Array.isArray(recents)) {
    recentProjects.value = recents.filter((p: any) => !!p?.path && !!p?.name);
  }
}

const recentMenuStyle = ref<Record<string, string>>({});

async function toggleRecentMenu() {
  showRecentMenu.value = !showRecentMenu.value;
  if (showRecentMenu.value) {
    await refreshRecentProjects();
    nextTick(() => {
      if (dropdownRef.value) {
        const rect = dropdownRef.value.getBoundingClientRect();
        recentMenuStyle.value = {
          top: `${rect.bottom + 2}px`,
          left: `${rect.left}px`,
        };
      }
    });
  }
}

function clampSidebarWidth(value: number) {
  return Math.min(MAX_SIDEBAR_WIDTH, Math.max(MIN_SIDEBAR_WIDTH, value));
}

function clampBottomHeight(value: number) {
  return Math.min(MAX_BOTTOM_HEIGHT, Math.max(MIN_BOTTOM_HEIGHT, value));
}

function saveLayoutState() {
  try {
    localStorage.setItem('longstudio-layout', JSON.stringify({
      sidebarWidth: sidebarWidth.value,
      bottomPanelHeight: bottomPanelHeight.value,
    }));
  } catch {}
}

function loadLayoutState() {
  try {
    const saved = localStorage.getItem('longstudio-layout');
    if (!saved) return;
    const layout = JSON.parse(saved);
    if (typeof layout.sidebarWidth === 'number') {
      sidebarWidth.value = clampSidebarWidth(layout.sidebarWidth);
    }
    if (typeof layout.bottomPanelHeight === 'number') {
      bottomPanelHeight.value = clampBottomHeight(layout.bottomPanelHeight);
    }
  } catch {}
}

async function syncWindowState() {
  if (!appWindow) return;
  try {
    isWindowMaximized.value = await appWindow.isMaximized();
  } catch {}
}

async function startWindowDrag() {
  if (!appWindow) return;
  try {
    await appWindow.startDragging();
  } catch {}
}

async function minimizeWindow() {
  if (!appWindow) return;
  try {
    await appWindow.minimize();
  } catch {}
}

async function toggleWindowMaximize() {
  if (!appWindow) return;
  try {
    await appWindow.toggleMaximize();
    await syncWindowState();
  } catch {}
}

async function closeWindow() {
  if (!appWindow) return;
  try {
    await appWindow.close();
  } catch {}
}

async function toggleDevtools() {
  showOutput.value = true;
  bottomTab.value = 'output';
  if (!isTauriRuntime) {
    log('[调试] 当前为浏览器环境，请直接按 F12 打开浏览器开发者工具。');
    return;
  }
  try {
    await invoke('plugin:webview|internal_toggle_devtools');
    log('[调试] 已切换桌面版开发者工具。');
  } catch (e: any) {
    log(`[错误] 打开开发者工具失败: ${e?.message || e}`);
  }
}

function startSidebarResize(event: MouseEvent) {
  const startX = event.clientX;
  const startWidth = sidebarWidth.value;

  const onMove = (moveEvent: MouseEvent) => {
    sidebarWidth.value = clampSidebarWidth(startWidth + (moveEvent.clientX - startX));
  };

  const onUp = () => {
    window.removeEventListener('mousemove', onMove);
    window.removeEventListener('mouseup', onUp);
    saveLayoutState();
  };

  window.addEventListener('mousemove', onMove);
  window.addEventListener('mouseup', onUp);
}

function startBottomResize(event: MouseEvent) {
  const startY = event.clientY;
  const startHeight = bottomPanelHeight.value;

  const onMove = (moveEvent: MouseEvent) => {
    bottomPanelHeight.value = clampBottomHeight(startHeight - (moveEvent.clientY - startY));
  };

  const onUp = () => {
    window.removeEventListener('mousemove', onMove);
    window.removeEventListener('mouseup', onUp);
    saveLayoutState();
  };

  window.addEventListener('mousemove', onMove);
  window.addEventListener('mouseup', onUp);
}

function onClickOutside(e: MouseEvent) {
  if (showRecentMenu.value && dropdownRef.value && !dropdownRef.value.contains(e.target as Node)) {
    showRecentMenu.value = false;
  }
}
onMounted(async () => {
  document.addEventListener('mousedown', onClickOutside);
  loadLayoutState();
  await syncWindowState();
  await waitForBackend();
  await refreshRecentProjects();
});
onBeforeUnmount(() => document.removeEventListener('mousedown', onClickOutside));
const recentProjects = ref<{name: string; path: string; time: string}[]>([]);
const showRecentMenu = ref(false);
const drives = ref<string[]>([]);

// Load drives on startup
(async () => {
  const [drvs] = await Promise.all([
    fetch(`${API_BASE}/api/drives`).then(r => r.json()).catch(() => []),
  ]);
  if (Array.isArray(drvs)) drives.value = drvs;
})();

function toggleTheme() { theme.value = theme.value === 'dark' ? 'light' : 'dark'; }
function toggleAI() { showAIPanel.value = !showAIPanel.value; }

function openInputDialog(mode: '' | 'new-file' | 'new-folder' | 'rename', path: string, currentName = '') {
  const mapping = {
    'new-file': { title: '新建文件', label: '输入文件名', placeholder: '例如: 主程序.long', value: '' },
    'new-folder': { title: '新建文件夹', label: '输入文件夹名', placeholder: '例如: 源码', value: '' },
    'rename': { title: '重命名', label: '输入新名称', placeholder: '', value: currentName },
    '': { title: '', label: '', placeholder: '', value: '' },
  }[mode];

  inputDialog.value = {
    visible: true,
    title: mapping.title,
    label: mapping.label,
    value: mapping.value,
    placeholder: mapping.placeholder,
    mode,
    path,
  };

  nextTick(() => {
    inputDialogRef.value?.focus();
    inputDialogRef.value?.select();
  });
}

function closeInputDialog() {
  inputDialog.value.visible = false;
}

async function confirmInputDialog() {
  const value = inputDialog.value.value.trim();
  if (!value) return;

  const action = inputDialog.value.mode;
  const path = inputDialog.value.path;
  closeInputDialog();

  await onFileAction({
    type: action,
    path,
    name: value,
  });
}

// ===== API =====
async function apiCall(endpoint: string, body?: any) {
  try {
    const resp = await fetch(`${API_BASE}${endpoint}`, {
      method: body ? 'POST' : 'GET',
      headers: body ? { 'Content-Type': 'application/json' } : {},
      body: body ? JSON.stringify(body) : undefined,
    });
    return await resp.json();
  } catch (e: any) {
    return { error: `后端未连接: ${e.message}` };
  }
}

// ===== File Operations =====
async function onFileSelect(file: any) {
  if (file.is_dir) return;
  const fullPath = file.path;
  if (!openTabs.value.find(t => t.path === fullPath)) {
    openTabs.value.push({ path: fullPath, name: file.name });
  }
  if (currentFile.value) fileContents.value[currentFile.value] = currentCode.value;
  currentFile.value = fullPath;
  if (fileContents.value[fullPath]) {
    currentCode.value = fileContents.value[fullPath];
  } else {
    const result = await apiCall('/api/file/read', { path: fullPath });
    if (result.content !== undefined) {
      currentCode.value = result.content;
      fileContents.value[fullPath] = result.content;
    } else {
      log(`[错误] ${result.error}`);
    }
  }
  updateUIPreview();
  if (!isUIFile.value) editorMode.value = 'code';
  relayoutEditor();
}

function switchTab(path: string) {
  if (currentFile.value) fileContents.value[currentFile.value] = currentCode.value;
  currentFile.value = path;
  currentCode.value = fileContents.value[path] || '';
  updateUIPreview();
  if (!isUIFile.value) editorMode.value = 'code';
  relayoutEditor();
}

function closeTab(path: string) {
  openTabs.value = openTabs.value.filter(t => t.path !== path);
  delete fileContents.value[path];
  if (currentFile.value === path) {
    const next = openTabs.value[0]?.path || '';
    currentFile.value = next;
    currentCode.value = next ? (fileContents.value[next] || '') : '';
    updateUIPreview();
    relayoutEditor();
  }
}

function onCodeChange(code: string) {
  currentCode.value = code;
  updateUIPreview();
}

async function onFileAction(action: { type: string; path: string; name?: string; currentName?: string }) {
  let result: any;
  const sep = '\\';
  switch (action.type) {
    case 'prompt-new-file':
      openInputDialog('new-file', action.path);
      return;
    case 'prompt-new-folder':
      openInputDialog('new-folder', action.path);
      return;
    case 'prompt-rename':
      openInputDialog('rename', action.path, action.name || (action as any).currentName || '');
      return;
    case 'new-file': {
      const filePath = action.path + sep + action.name;
      result = await apiCall('/api/file/write', { path: filePath, content: '' });
      if (result.success) log(`[文件] 已创建: ${filePath}`);
      else log(`[错误] ${result.error}`);
      break;
    }
    case 'new-folder': {
      const dirPath = action.path + sep + action.name;
      result = await apiCall('/api/file/mkdir', { path: dirPath });
      if (result.success) log(`[文件] 已创建目录: ${dirPath}`);
      else log(`[错误] ${result.error}`);
      break;
    }
    case 'rename': {
      const parentPath = action.path.substring(0, action.path.lastIndexOf(sep));
      const newPath = parentPath + sep + action.name;
      result = await apiCall('/api/file/rename', { from: action.path, to: newPath });
      if (result.success) log(`[文件] 已重命名: ${action.name}`);
      else log(`[错误] ${result.error}`);
      break;
    }
    case 'delete': {
      result = await apiCall('/api/file/delete', { path: action.path });
      if (result.success) log(`[文件] 已删除: ${action.path}`);
      else log(`[错误] ${result.error}`);
      break;
    }
  }
  // Refresh file tree
  if (projectDir.value) {
    const files = await apiCall('/api/file/list', { path: projectDir.value });
    if (Array.isArray(files)) projectFiles.value = files;
  }
}

async function openFile() {
  const path = await open({
    multiple: false,
    directory: false,
    filters: [
      { name: '龙语言源码', extensions: ['long'] },
      { name: '龙项目配置', extensions: ['toml'] },
      { name: '全部文件', extensions: ['*'] },
    ],
  });
  if (!path || Array.isArray(path)) return;
  if (/(^|[\\/])龙项目\.toml$/i.test(path)) {
    await loadProject(path);
    return;
  }
  const result = await apiCall('/api/file/read', { path });
  if (result.content !== undefined) {
    currentCode.value = result.content;
    currentFile.value = path;
    fileContents.value[path] = result.content;
    const name = path.split(/[\\/]/).pop() || path;
    if (!openTabs.value.find(t => t.path === path)) {
      openTabs.value.push({ path, name });
    }
    log(`[文件] 已打开: ${path}`);
  } else {
    log(`[错误] ${result.error}`);
  }
}

async function saveFile() {
  if (!currentFile.value) {
    const path = await save({
      filters: [
        { name: '龙语言源码', extensions: ['long'] },
        { name: '全部文件', extensions: ['*'] },
      ],
      defaultPath: '主程序.long',
    });
    if (!path) return;
    currentFile.value = path;
  }
  await saveCurrentBuffer();
}

async function openProject() {
  try {
    showRecentMenu.value = false;
    const path = await open({
      directory: false,
      multiple: false,
      filters: [
        { name: '龙项目配置', extensions: ['toml'] },
      ],
    });
    if (!path || Array.isArray(path)) {
      log('[项目] 已取消选择项目配置');
      return;
    }
    log(`[项目] 选择配置: ${path}`);
    await loadProject(path);
  } catch (e: any) {
    log(`[错误] 打开项目失败: ${e?.message || e}`);
  }
}

async function openRecentProject(path: string) {
  showOutput.value = true;
  bottomTab.value = 'output';
  showRecentMenu.value = false;
  log(`[项目] 从最近项目打开: ${path}`);

  const candidates = [path];
  if (/[\\/]源码$/i.test(path)) {
    candidates.push(path.replace(/[\\/]源码$/i, ''));
    candidates.push(path.replace(/[\\/]源码$/i, '') + '\\龙项目.toml');
  } else if (!/[\\/]龙项目\.toml$/i.test(path)) {
    candidates.push(path + '\\龙项目.toml');
  }

  let opened = false;
  for (const candidate of candidates) {
    const result = /[\\/]龙项目\.toml$/i.test(candidate)
      ? await apiCall('/api/file/read', { path: candidate })
      : await apiCall('/api/file/list', { path: candidate });
    if ((Array.isArray(result)) || (result && result.content !== undefined)) {
      log(`[项目] 最近项目有效，加载目录: ${candidate}`);
      await loadProject(candidate);
      opened = true;
      break;
    }
  }

  if (!opened) {
    log(`[错误] 最近项目无法打开: ${path}`);
  }
}

async function loadProject(path: string) {
  const isToml = /(^|[\\/])龙项目\.toml$/i.test(path);
  const projectRoot = isToml ? path.replace(/[\\/]龙项目\.toml$/i, '') : path;
  const projectToml = isToml ? path : `${projectRoot}\\龙项目.toml`;

  projectDir.value = projectRoot;
  const result = await apiCall('/api/file/list', { path: projectRoot });
  if (Array.isArray(result)) {
    projectFiles.value = result;
    const name = projectRoot.split(/[\\/]/).pop() || projectRoot;
    log(`[项目] 已打开: ${projectToml}`);
    // Save to recent projects
    await apiCall('/api/recent/add', { path: projectToml, name });
    const recents = await fetch(`${API_BASE}/api/recent`).then(r => r.json()).catch(() => []);
    if (Array.isArray(recents)) recentProjects.value = recents;

    // Auto-open project config as the primary project entry tab
    if (!openTabs.value.find(t => t.path === projectToml)) {
      openTabs.value.unshift({ path: projectToml, name: '龙项目.toml' });
    }
    currentFile.value = projectToml;
    const tomlResult = await apiCall('/api/file/read', { path: projectToml });
    if (tomlResult.content !== undefined) {
      currentCode.value = tomlResult.content;
      fileContents.value[projectToml] = tomlResult.content;
      updateUIPreview();
    }
  } else {
    log(`[错误] ${result.error || '无法读取目录'}`);
  }
}

// ===== Build & Run =====
async function buildProject() {
  showOutput.value = true;
  bottomTab.value = 'output';
  errorLines.value = [];
  const compileInput = await getProjectCompileInput();
  log(`[编译] 平台: ${targetPlatform.value} | 文件: ${compileInput.filename || '未保存'}`);

  const result = await apiCall('/api/compile', {
    source: compileInput.source,
    filename: compileInput.filename || '未命名.long',
    target: targetPlatform.value,
    output_type: 'exe',
  });

  if (result.success) {
    lastOutputPath.value = result.output_path || '';
    log(`[编译] ✓ ${result.message}`);
    log(`[编译] 输出: ${result.output_path}`);
  } else {
    log(`[编译] ✗ ${result.message}`);
    if (result.error_lines && result.error_lines.length > 0) {
      errorLines.value = result.error_lines;
      bottomTab.value = 'problems';
    }
  }
}

async function runProject() {
  if (!lastOutputPath.value) {
    log('[运行] 请先编译项目');
    return;
  }
  showOutput.value = true;
  bottomTab.value = 'output';
  log(`[运行] ${lastOutputPath.value}`);
  const result = await apiCall('/api/run', { path: lastOutputPath.value });
  if (result.stdout) log(result.stdout);
  if (result.stderr) log(`[stderr] ${result.stderr}`);
  if (result.code !== undefined) log(`[运行] 退出码: ${result.code}`);
  if (result.error) log(`[错误] ${result.error}`);
}

async function buildAndRun() {
  await buildProject();
  if (lastOutputPath.value) await runProject();
}

// ===== Debug =====
async function startDebug() {
  if (!lastOutputPath.value) await buildProject();
  if (!lastOutputPath.value) return;
  showOutput.value = true;
  bottomTab.value = 'output';

  // Register all breakpoints with backend first
  for (const line of breakpoints.value) {
    await apiCall('/api/debug/breakpoint', { line, enabled: true });
  }

  log(`[调试] 启动 (${breakpoints.value.size} 个断点)...`);
  const mapPath = lastOutputPath.value.replace(/\.[^.]+$/, '.map');
  const varsPath = lastOutputPath.value.replace(/\.[^.]+$/, '.vars');
  const result = await apiCall('/api/debug/start', {
    exe_path: lastOutputPath.value,
    map_path: mapPath,
    vars_path: varsPath,
  });

  if (result.error) {
    log(`[调试] 启动失败: ${result.error}`);
    return;
  }

  debugRunning.value = true;
  if (result.bp_info) {
    log(`[调试] 断点信息: ${JSON.stringify(result.bp_info)}`);
    if (result.image_base) log(`[调试] ImageBase: ${result.image_base}`);
  }
  if (result.paused || result.exception) {
    handleDebugResult(result);
  } else if (result.finished) {
    handleDebugResult(result);
  } else {
    log('[调试] 运行中...');
    pollDebugState();
  }
}

async function stopDebug() {
  await apiCall('/api/debug/stop', {});
  debugRunning.value = false;
  currentDebugLine.value = 0;
  debugVariables.value = [];
  debugCallStack.value = [];
  debugHoverVars.value = {};
  log('[调试] 已停止');
}

async function debugContinue() {
  log('[调试] ▶ 继续...');
  const result = await apiCall('/api/debug/continue', {});
  handleDebugResult(result);
}

function updateDebugInfo(result: any) {
  if (result.variables) {
    debugVariables.value = result.variables;
    const hoverMap: Record<string, string> = {};
    for (const v of result.variables) {
      if (v.struct_name && v.fields) {
        hoverMap[v.name] = `${v.struct_name} @ ${v.hex || v.value}`;
        for (const [fieldName, fieldVal] of Object.entries(v.fields)) {
          const fv: any = fieldVal;
          hoverMap[`${v.name}.${fieldName}`] =
            typeof fv.value === 'string'
              ? `"${fv.value}"${fv.hex ? ` (${fv.hex})` : ''}`
              : `${fv.value}${fv.hex ? ` (${fv.hex})` : ''}`;
        }
      } else {
        hoverMap[v.name] = `${v.value}${v.hex ? ` (${v.hex})` : ''}`;
      }
    }
    debugHoverVars.value = hoverMap;
  }
  if (result.stack_trace) debugCallStack.value = result.stack_trace;
  if (result.stdout) log(result.stdout.replace(/\r?\n$/, ''));
  if (result.stderr) log(`[stderr] ${result.stderr.replace(/\r?\n$/, '')}`);
}

function handleDebugResult(result: any) {
  if (result.finished) {
    debugRunning.value = false;
    currentDebugLine.value = 0;
    debugVariables.value = [];
    debugCallStack.value = [];
    debugHoverVars.value = {};
    if (result.stdout) log(result.stdout.replace(/\r?\n$/, ''));
    if (result.stderr) log(`[stderr] ${result.stderr.replace(/\r?\n$/, '')}`);
    log(`[调试] 程序正常结束, 退出码: ${result.code}`);
  } else if (result.exception) {
    currentDebugLine.value = result.line || 0;
    updateDebugInfo(result);
    log(`[调试] ⚠ 异常捕获!`);
    log(`[调试] 异常: ${result.exception_name} (${result.exception_code})`);
    log(`[调试] 崩溃位置: 第 ${result.line} 行, 地址: ${result.address}`);
    log(`[调试] 寄存器: RIP=${result.rip} RAX=${result.rax} RCX=${result.rcx} RDX=${result.rdx}`);
    log(`[调试]          RSP=${result.rsp} RBP=${result.rbp}`);
    if (result.stack_trace && result.stack_trace.length > 0) {
      log(`[调试] 调用栈:`);
      for (const frame of result.stack_trace) {
        log(`[调试]   第 ${frame.line} 行 (${frame.address})`);
      }
    }
  } else if (result.paused) {
    currentDebugLine.value = result.line || 0;
    updateDebugInfo(result);
    log(`[调试] ⏸ 断点命中: 第 ${result.line} 行`);
  } else if (result.timeout) {
    log('[调试] 运行中...');
    setTimeout(pollDebugState, 300);
  }
}

async function debugStep() {
  log('[调试] → 单步...');
  const result = await apiCall('/api/debug/step', {});
  if (result.finished) {
    debugRunning.value = false;
    currentDebugLine.value = 0;
    debugVariables.value = [];
    debugCallStack.value = [];
    debugHoverVars.value = {};
    if (result.stdout) log(result.stdout.replace(/\r?\n$/, ''));
    if (result.stderr) log(`[stderr] ${result.stderr.replace(/\r?\n$/, '')}`);
    log(`[调试] 程序结束, 退出码: ${result.code}`);
  } else if (result.exception) {
    handleDebugResult(result);
  } else if (result.paused) {
    currentDebugLine.value = result.line || 0;
    updateDebugInfo(result);
    log(`[调试] ⏸ 第 ${result.line} 行 | RIP=${result.rip} RAX=${result.rax}`);
  } else if (result.error) {
    log(`[调试] 单步失败: ${result.error}`);
  } else if (result.timeout) {
    log('[调试] 单步超时');
  }
}

async function pollDebugState() {
  if (!debugRunning.value) return;
  const result = await apiCall('/api/debug/continue', {});
  handleDebugResult(result);
}

async function toggleBreakpoint(line: number) {
  if (breakpoints.value.has(line)) {
    breakpoints.value.delete(line);
  } else {
    breakpoints.value.add(line);
  }
  await apiCall('/api/debug/breakpoint', { line, enabled: breakpoints.value.has(line) });
  log(`[断点] 第 ${line} 行: ${breakpoints.value.has(line) ? '已设置' : '已移除'}`);
}

// ===== Keyboard Shortcuts =====
function onKeyDown(e: KeyboardEvent) {
  if (e.key === 'F5') { e.preventDefault(); buildProject(); }
  else if (e.key === 'F6') { e.preventDefault(); runProject(); }
  else if (e.key === 'F7') { e.preventDefault(); buildAndRun(); }
  else if (e.key === 'F8') { e.preventDefault(); startDebug(); }
  else if (e.key === 'F9') { e.preventDefault(); debugContinue(); }
  else if (e.key === 'F10') { e.preventDefault(); debugStep(); }
  else if (e.ctrlKey && e.key === 's') { e.preventDefault(); saveFile(); }
  else if (e.ctrlKey && e.key === 'o') { e.preventDefault(); openFile(); }
}

// ===== Helpers =====
function log(msg: string) {
  showOutput.value = true;
  bottomTab.value = 'output';
  buildOutput.value += msg + '\n';
  nextTick(() => {
    if (outputPre.value) {
      const parent = outputPre.value.parentElement;
      if (parent) parent.scrollTop = parent.scrollHeight;
    }
  });
}

function colorizeOutput(text: string): string {
  return text
    .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
    .replace(/\[编译\] ✓/g, '<span style="color:#a6e3a1">[编译] ✓</span>')
    .replace(/\[编译\] ✗/g, '<span style="color:#f38ba8">[编译] ✗</span>')
    .replace(/\[错误\]/g, '<span style="color:#f38ba8">[错误]</span>')
    .replace(/\[运行\]/g, '<span style="color:#89b4fa">[运行]</span>')
    .replace(/\[保存\]/g, '<span style="color:#a6e3a1">[保存]</span>')
    .replace(/\[项目\]/g, '<span style="color:#fab387">[项目]</span>')
    .replace(/\[文件\]/g, '<span style="color:#74c7ec">[文件]</span>');
}

function fullDebugValue(value: any): string {
  if (value === null || value === undefined) return String(value);
  if (typeof value === 'string') return value;
  return String(value);
}

function shortDebugValue(value: any): string {
  const text = fullDebugValue(value).replace(/\r/g, '\\r').replace(/\n/g, '\\n');
  return text.length > 120 ? text.slice(0, 120) + '...' : text;
}

function goToError(err: {line: number; col: number; message: string}) {
  if (editorRef.value?.goToLine) {
    editorRef.value.goToLine(err.line, err.col || 1);
  }
}

async function onCreateProject(config: any) {
  showNewProject.value = false;
  const result = await apiCall('/api/project/create', {
    name: config.name,
    template: config.type,
    path: config.path || '.',
  });
  if (result.success) {
    log(`[项目] 创建成功: ${result.path}`);
    projectDir.value = result.path;
    const files = await apiCall('/api/file/list', { path: result.path });
    if (Array.isArray(files)) projectFiles.value = files;
  } else {
    log(`[项目] ${result.error || '创建失败'}`);
  }
}

function onSettingsChanged(s: any) {
  editorSettings.value = {
    fontSize: s.fontSize,
    tabSize: s.tabSize,
    wordWrap: s.wordWrap ? 'on' : 'off',
    minimap: s.minimap,
  };
  if (s.theme) theme.value = s.theme;
  if (s.defaultTarget) targetPlatform.value = s.defaultTarget;
}

// Load saved settings on startup
(() => {
  try {
    const saved = localStorage.getItem('longstudio-settings');
    if (saved) {
      const s = JSON.parse(saved);
      onSettingsChanged(s);
    }
  } catch {}
})();

function onAIInsert(code: string) { currentCode.value += '\n' + code; }
</script>

<style>
:root {
  --bg-primary: #1e1e2e;
  --bg-secondary: #181825;
  --bg-tertiary: #11111b;
  --text-primary: #cdd6f4;
  --text-secondary: #a6adc8;
  --accent: #89b4fa;
  --accent-hover: #74c7ec;
  --border: #313244;
  --success: #a6e3a1;
  --error: #f38ba8;
  --warning: #fab387;
  --font-mono: 'Cascadia Code', 'Source Han Mono SC', 'Consolas', monospace;
  --font-ui: 'Microsoft YaHei', system-ui, sans-serif;
}
.light {
  --bg-primary: #eff1f5; --bg-secondary: #e6e9ef; --bg-tertiary: #dce0e8;
  --text-primary: #4c4f69; --text-secondary: #6c6f85;
  --accent: #1e66f5; --border: #ccd0da;
}
* { margin: 0; padding: 0; box-sizing: border-box; }
.app {
  display: flex; flex-direction: column; height: 100vh;
  background: var(--bg-primary); color: var(--text-primary);
  font-family: var(--font-ui); font-size: 13px; overflow: hidden;
}
.titlebar {
  height: 34px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  background: #0c0c13;
  border-bottom: 1px solid var(--border);
  user-select: none;
}
.titlebar-drag {
  flex: 1;
  min-width: 0;
  height: 100%;
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 0 12px;
}
.titlebar-brand {
  display: flex;
  align-items: center;
  gap: 8px;
  font-weight: 700;
  color: var(--text-primary);
}
.titlebar-dot {
  width: 10px;
  height: 10px;
  border-radius: 999px;
  background: linear-gradient(135deg, var(--accent), var(--success));
  box-shadow: 0 0 10px rgba(137, 180, 250, 0.55);
}
.titlebar-title {
  letter-spacing: 0.2px;
}
.titlebar-caption {
  color: var(--text-secondary);
  font-size: 12px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.titlebar-controls {
  display: flex;
  align-items: stretch;
  height: 100%;
}
.window-btn {
  min-width: 46px;
  height: 100%;
  border: none;
  border-left: 1px solid rgba(255,255,255,0.04);
  border-radius: 0;
  background: transparent;
  color: var(--text-primary);
  font-size: 15px;
  padding: 0;
}
.window-btn:hover {
  background: rgba(255,255,255,0.08);
}
.window-btn-close:hover {
  background: #e81123;
  color: #fff;
}
.toolbar {
  display: flex; justify-content: space-between; align-items: center;
  padding: 4px 12px; background: var(--bg-tertiary);
  border-bottom: 1px solid var(--border); height: 40px;
  gap: 12px;
  overflow: visible;
}
.toolbar-left, .toolbar-right { display: flex; gap: 6px; align-items: center; }
.toolbar-left {
  min-width: 0;
  flex: 1;
  overflow-x: auto;
  overflow-y: visible;
  scrollbar-width: none;
}
.toolbar-left::-webkit-scrollbar { display: none; }
.toolbar-right { flex-shrink: 0; }
.logo { font-size: 16px; font-weight: bold; color: var(--accent); margin-right: 12px; }
button {
  padding: 4px 12px; border: 1px solid var(--border); background: var(--bg-secondary);
  color: var(--text-primary); border-radius: 4px; cursor: pointer;
  font-family: var(--font-ui); font-size: 12px;
}
button:hover { background: var(--border); }
.btn-primary { background: var(--accent); color: #1e1e2e; border-color: var(--accent); }
.btn-primary:hover { background: var(--accent-hover); }
.btn-run { background: var(--success); color: #1e1e2e; border-color: var(--success); }
.btn-run:hover { background: #94e2d5; }
.btn-debug { background: var(--warning); color: #1e1e2e; border-color: var(--warning); }
.btn-debug:hover { background: #f9e2af; }
.btn-debug:disabled { opacity: 0.5; cursor: not-allowed; }
.toolbar-sep { color: var(--border); margin: 0 4px; }
.dropdown { position: relative; display: inline-block; }
.dropdown-menu {
  position: fixed; z-index: 9999;
  min-width: 320px; max-height: 400px; overflow-y: auto;
  background: var(--bg-secondary); border: 1px solid var(--border);
  border-radius: 6px; box-shadow: 0 4px 16px rgba(0,0,0,0.3);
  padding: 4px 0;
}
.dropdown-header {
  padding: 6px 12px; font-size: 11px; color: var(--text-secondary);
  text-transform: uppercase; letter-spacing: 1px; border-bottom: 1px solid var(--border);
}
.dropdown-item {
  padding: 8px 12px; cursor: pointer; display: flex; flex-direction: column; gap: 2px;
}
.dropdown-item:hover { background: var(--border); }
.dropdown-name { font-size: 13px; color: var(--text-primary); font-weight: 500; }
.dropdown-path { font-size: 11px; color: var(--text-secondary); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.dropdown-empty { padding: 12px; color: var(--text-secondary); text-align: center; font-size: 12px; }
.browse-item { border-bottom: 1px solid var(--border); }
.modal-overlay {
  position: fixed; inset: 0; background: rgba(0,0,0,0.5); z-index: 2000;
  display: flex; align-items: center; justify-content: center;
}
.input-dialog {
  width: 420px;
  max-width: calc(100vw - 32px);
  background: var(--bg-primary);
  border: 1px solid var(--border);
  border-radius: 10px;
  display: flex;
  flex-direction: column;
  box-shadow: 0 8px 32px rgba(0,0,0,0.4);
}
.input-dialog-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 12px 16px;
  border-bottom: 1px solid var(--border);
  font-weight: bold;
}
.input-dialog-body {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 16px;
}
.input-dialog-label {
  font-size: 12px;
  color: var(--text-secondary);
}
.input-dialog-input {
  width: 100%;
  background: var(--bg-secondary);
  border: 1px solid var(--border);
  color: var(--text-primary);
  padding: 8px 10px;
  border-radius: 6px;
  font-size: 13px;
  font-family: var(--font-ui);
  outline: none;
}
.input-dialog-input:focus {
  border-color: var(--accent);
  box-shadow: 0 0 0 1px rgba(137, 180, 250, 0.3);
}
.input-dialog-footer {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  padding: 0 16px 16px 16px;
}
.fb-header {
  display: flex; justify-content: space-between; align-items: center;
  padding: 12px 16px; border-bottom: 1px solid var(--border); font-weight: bold;
}
.fb-close { background: none; border: none; font-size: 18px; cursor: pointer; color: var(--text-secondary); }
select {
  padding: 4px 8px; background: var(--bg-secondary); color: var(--text-primary);
  border: 1px solid var(--border); border-radius: 4px; font-size: 12px;
}
.main-area { display: flex; flex: 1; overflow: hidden; }
.sidebar {
  background: var(--bg-secondary);
  border-right: 1px solid var(--border);
  overflow-y: auto;
  flex-shrink: 0;
  min-width: 0;
}
.sidebar-resizer {
  width: 6px;
  flex-shrink: 0;
  cursor: col-resize;
  background: transparent;
  position: relative;
}
.sidebar-resizer:hover::after,
.sidebar-resizer:active::after {
  content: '';
  position: absolute;
  left: 2px;
  top: 0;
  bottom: 0;
  width: 2px;
  background: var(--accent);
}
.editor-area { flex: 1; display: flex; flex-direction: column; overflow: hidden; min-width: 0; }
.tabs {
  display: flex; background: var(--bg-tertiary);
  border-bottom: 1px solid var(--border); overflow-x: auto;
}
.tab {
  padding: 6px 16px; cursor: pointer; border-right: 1px solid var(--border);
  color: var(--text-secondary); white-space: nowrap; display: flex;
  align-items: center; gap: 8px; font-size: 12px;
}
.tab.active { background: var(--bg-primary); color: var(--text-primary); }
.tab-close { font-size: 14px; opacity: 0.5; }
.tab-close:hover { opacity: 1; color: var(--error); }
.ai-panel { width: 340px; background: var(--bg-secondary); border-left: 1px solid var(--border); overflow-y: auto; flex-shrink: 0; }
.bottom-resizer {
  height: 6px;
  flex-shrink: 0;
  cursor: row-resize;
  background: transparent;
  position: relative;
}
.bottom-resizer:hover::after,
.bottom-resizer:active::after {
  content: '';
  position: absolute;
  left: 0;
  right: 0;
  top: 2px;
  height: 2px;
  background: var(--accent);
}
.bottom-panel {
  border-top: 1px solid var(--border);
  display: flex; flex-direction: column;
  flex-shrink: 0;
  min-height: 0;
}
.panel-tabs {
  display: flex; background: var(--bg-tertiary);
  border-bottom: 1px solid var(--border); align-items: center;
}
.panel-tabs button { border: none; border-radius: 0; background: transparent; padding: 4px 16px; }
.panel-tabs button.active { background: var(--bg-primary); color: var(--accent); }
.panel-spacer { flex: 1; }
.panel-clear, .panel-toggle { font-size: 11px; color: var(--text-secondary); padding: 2px 8px; }
.panel-content {
  flex: 1; overflow: auto; padding: 8px 12px;
  font-family: var(--font-mono); font-size: 12px; background: var(--bg-primary);
}
.panel-content pre { margin: 0; white-space: pre-wrap; line-height: 1.5; }
.problems-list { padding: 4px 0; }
.problem-item {
  padding: 4px 8px; cursor: pointer; display: flex; gap: 8px; align-items: center;
}
.problem-item:hover { background: var(--bg-secondary); }
.problem-icon { color: var(--error); font-size: 10px; }
.no-problems { color: var(--text-secondary); padding: 12px; text-align: center; }
.variables-list, .callstack-list { padding: 4px 0; }
.var-item {
  padding: 6px 12px;
  display: flex;
  flex-direction: column;
  gap: 4px;
  font-family: var(--font-mono); font-size: 12px;
  border-bottom: 1px solid rgba(255,255,255,0.04);
}
.var-item:hover { background: var(--bg-secondary); }
.var-main-line {
  display: flex;
  gap: 8px;
  align-items: baseline;
  flex-wrap: wrap;
}
.var-name { color: var(--accent); font-weight: 500; }
.var-eq { color: var(--text-secondary); }
.var-value { color: var(--success); }
.var-hex { color: var(--text-secondary); font-size: 11px; }
.var-struct-fields {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding-left: 18px;
}
.var-field-row {
  display: flex;
  gap: 8px;
  align-items: baseline;
  flex-wrap: wrap;
}
.var-field-value {
  color: var(--text-primary);
  white-space: pre-wrap;
  word-break: break-word;
  max-width: min(900px, 100%);
}
.var-field-name {
  color: #f9e2af;
  min-width: 48px;
}
.stack-item {
  padding: 4px 12px; display: flex; gap: 10px; align-items: center;
  font-family: var(--font-mono); font-size: 12px; cursor: pointer;
}
.stack-item:hover { background: var(--bg-secondary); }
.stack-current { background: rgba(229, 192, 123, 0.1); font-weight: 500; }
.stack-idx { color: var(--text-secondary); min-width: 24px; }
.stack-addr { color: var(--text-secondary); font-size: 11px; margin-left: auto; }
.statusbar {
  display: flex; justify-content: space-between; padding: 2px 12px;
  background: var(--accent); color: #1e1e2e; font-size: 11px;
  height: 22px; align-items: center;
}

/* ======= Designer Mode ======= */
.editor-mode-bar {
  display: flex;
  gap: 2px;
  padding: 3px 8px;
  background: var(--bg-tertiary);
  border-bottom: 1px solid var(--border);
}
.editor-mode-bar button {
  padding: 3px 14px;
  border: 1px solid var(--border);
  background: transparent;
  color: var(--text-secondary);
  border-radius: 4px;
  cursor: pointer;
  font-size: 12px;
  font-family: var(--font-ui);
}
.editor-mode-bar button.active {
  background: var(--accent);
  color: #1e1e2e;
  border-color: var(--accent);
}
.editor-split-container {
  display: flex;
  flex: 1;
  overflow: hidden;
  min-height: 0;
  height: 100%;
}
.editor-plain-pane {
  flex: 1;
  min-width: 0;
  min-height: 0;
  height: 100%;
  display: flex;
  flex-direction: column;
}
.editor-code-pane {
  flex: 1;
  min-width: 0;
  min-height: 0;
  height: 100%;
  display: flex;
  flex-direction: column;
}
.editor-preview-pane {
  flex: 1;
  min-width: 0;
  min-height: 0;
  border-left: 1px solid var(--border);
  overflow: auto;
}
</style>

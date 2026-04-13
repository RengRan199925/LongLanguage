<template>
  <div class="terminal">
    <div class="terminal-output" ref="outputRef">
      <pre>{{ output }}</pre>
    </div>
    <div class="terminal-input">
      <span class="prompt">龙&gt;</span>
      <input
        v-model="input"
        @keydown.enter="executeCommand"
        placeholder="输入命令..."
      />
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref } from 'vue';

import { API_BASE } from '../config';
const output = ref('龙语言终端 v0.1.0\n输入 "帮助" 查看可用命令\n\n');
const input = ref('');
const outputRef = ref<HTMLDivElement>();
const running = ref(false);

async function executeCommand() {
  const cmd = input.value.trim();
  if (!cmd) return;

  output.value += `龙> ${cmd}\n`;
  input.value = '';

  switch (cmd) {
    case '帮助':
      output.value += '可用命令:\n  编译 <文件>  - 编译源文件\n  运行 <文件>  - 运行已编译程序\n  清屏        - 清除终端\n  版本        - 显示版本\n  帮助        - 显示此帮助\n  其他命令将通过系统执行\n\n';
      break;
    case '版本':
      output.value += '龙语言编译器 longc v0.1.0\n龙工坊 IDE v0.1.0\n\n';
      break;
    case '清屏':
      output.value = '';
      break;
    default:
      await execRemote(cmd);
  }

  scrollToBottom();
}

async function execRemote(cmd: string) {
  running.value = true;
  try {
    const resp = await fetch(`${API_BASE}/api/exec`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ command: cmd }),
    });
    const result = await resp.json();
    if (result.stdout) output.value += result.stdout + '\n';
    if (result.stderr) output.value += `[stderr] ${result.stderr}\n`;
    if (result.error) output.value += `[错误] ${result.error}\n`;
    if (result.code !== undefined && result.code !== 0) {
      output.value += `退出码: ${result.code}\n`;
    }
  } catch (e: any) {
    output.value += `[错误] 后端未连接: ${e.message}\n`;
  }
  output.value += '\n';
  running.value = false;
}

function scrollToBottom() {
  setTimeout(() => {
    if (outputRef.value) {
      outputRef.value.scrollTop = outputRef.value.scrollHeight;
    }
  }, 0);
}
</script>

<style scoped>
.terminal {
  height: 100%;
  display: flex;
  flex-direction: column;
  font-family: var(--font-mono);
  font-size: 12px;
}
.terminal-output {
  flex: 1;
  overflow-y: auto;
}
.terminal-output pre {
  margin: 0;
  white-space: pre-wrap;
}
.terminal-input {
  display: flex;
  align-items: center;
  border-top: 1px solid var(--border);
  padding: 4px 0;
}
.prompt {
  color: var(--accent);
  margin-right: 6px;
  font-weight: bold;
}
.terminal-input input {
  flex: 1;
  background: transparent;
  border: none;
  color: var(--text-primary);
  font-family: var(--font-mono);
  font-size: 12px;
  outline: none;
}
</style>

<template>
  <div class="ai-panel-inner">
    <div class="ai-header">
      <span>AI 助手</span>
    </div>

    <div class="ai-messages" ref="messagesRef">
      <div v-for="(msg, i) in messages" :key="i" :class="['message', msg.role]">
        <div class="msg-role">{{ msg.role === 'user' ? '你' : 'AI' }}</div>
        <div class="msg-content">
          <pre v-if="msg.isCode">{{ msg.content }}</pre>
          <span v-else>{{ msg.content }}</span>
        </div>
        <button
          v-if="msg.isCode"
          class="insert-btn"
          @click="$emit('insert', msg.content)"
        >插入代码</button>
      </div>
    </div>

    <div class="ai-input-area">
      <select v-model="provider" class="provider-select">
        <option value="openai">OpenAI</option>
        <option value="deepseek">DeepSeek</option>
        <option value="wenxin">文心一言</option>
        <option value="tongyi">通义千问</option>
        <option value="custom">自定义</option>
      </select>
      <div class="input-row">
        <textarea
          v-model="userInput"
          placeholder="输入需求，如：写一个冒泡排序..."
          @keydown.enter.ctrl="sendMessage"
          rows="3"
        ></textarea>
        <button @click="sendMessage" class="send-btn">发送</button>
      </div>
    </div>

    <div class="ai-shortcuts">
      <button @click="quickAction('解释代码')">解释代码</button>
      <button @click="quickAction('修复错误')">修复错误</button>
      <button @click="quickAction('优化代码')">优化代码</button>
      <button @click="quickAction('生成文档')">生成文档</button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { ref, nextTick } from 'vue';

defineEmits<{ insert: [code: string] }>();

const userInput = ref('');
const provider = ref('openai');
const messagesRef = ref<HTMLDivElement>();

interface Message {
  role: 'user' | 'assistant';
  content: string;
  isCode: boolean;
}

const messages = ref<Message[]>([
  { role: 'assistant', content: '你好！我是龙语言 AI 助手。你可以让我生成代码、解释代码、修复错误，或者回答关于龙语言的问题。', isCode: false },
]);

async function sendMessage() {
  const text = userInput.value.trim();
  if (!text) return;

  messages.value.push({ role: 'user', content: text, isCode: false });
  userInput.value = '';

  await nextTick();
  scrollToBottom();

  const response = await callAI(text);
  const isCode = response.includes('函数') || response.includes('变量') || response.includes('如果');
  messages.value.push({ role: 'assistant', content: response, isCode });

  await nextTick();
  scrollToBottom();
}

function quickAction(action: string) {
  userInput.value = action;
  sendMessage();
}

function scrollToBottom() {
  if (messagesRef.value) {
    messagesRef.value.scrollTop = messagesRef.value.scrollHeight;
  }
}

async function callAI(prompt: string): Promise<string> {
  // Placeholder: in production, this calls the actual LLM API via Tauri backend
  const templates: Record<string, string> = {
    '解释代码': '这段代码定义了一个函数，它将输出一行文本到控制台。`输出行` 是龙语言的内置函数，用于打印字符串并换行。',
    '修复错误': '// 修复后的代码\n函数 主函数() {\n    变量 结果 = 计算(10, 20)\n    输出行(转文字(结果))\n}\n\n函数 计算(a: 整数, b: 整数) -> 整数 {\n    返回 a + b\n}',
    '优化代码': '// 优化建议：使用常量替代重复计算\n常量 最大值 = 100\n\n函数 主函数() {\n    变量 总和 = 0\n    变量 i = 0\n    当 i < 最大值 {\n        总和 += i\n        i += 1\n    }\n    输出行(转文字(总和))\n}',
    '生成文档': '/// 主函数 - 程序入口点\n/// 该函数在程序启动时自动调用\n函数 主函数() {\n    输出行("你好，世界！")\n}',
  };

  if (templates[prompt]) return templates[prompt];

  if (prompt.includes('冒泡排序') || prompt.includes('排序')) {
    return '函数 冒泡排序(数组: 数组<整数>) {\n    变量 长度 = 数组.长度()\n    变量 i = 0\n    当 i < 长度 {\n        变量 j = 0\n        当 j < 长度 - i - 1 {\n            如果 数组[j] > 数组[j + 1] {\n                变量 临时 = 数组[j]\n                数组[j] = 数组[j + 1]\n                数组[j + 1] = 临时\n            }\n            j += 1\n        }\n        i += 1\n    }\n}';
  }

  return `我理解你的需求："${prompt}"。\n\n在正式版本中，此处会调用 ${provider.value} API 来生成回答。请在设置中配置 API 密钥。`;
}
</script>

<style scoped>
.ai-panel-inner {
  height: 100%;
  display: flex;
  flex-direction: column;
}
.ai-header {
  padding: 8px 12px;
  font-weight: bold;
  border-bottom: 1px solid var(--border);
  color: var(--accent);
}
.ai-messages {
  flex: 1;
  overflow-y: auto;
  padding: 8px;
}
.message {
  margin-bottom: 12px;
  padding: 8px;
  border-radius: 6px;
}
.message.user {
  background: var(--border);
}
.message.assistant {
  background: var(--bg-tertiary);
}
.msg-role {
  font-size: 11px;
  color: var(--accent);
  margin-bottom: 4px;
  font-weight: bold;
}
.msg-content {
  font-size: 13px;
  line-height: 1.5;
}
.msg-content pre {
  font-family: var(--font-mono);
  font-size: 12px;
  background: var(--bg-primary);
  padding: 8px;
  border-radius: 4px;
  overflow-x: auto;
  white-space: pre-wrap;
}
.insert-btn {
  margin-top: 4px;
  font-size: 11px;
  padding: 2px 8px;
  background: var(--accent);
  color: #1e1e2e;
  border: none;
}
.ai-input-area {
  padding: 8px;
  border-top: 1px solid var(--border);
}
.provider-select {
  width: 100%;
  margin-bottom: 6px;
  padding: 4px;
  background: var(--bg-primary);
  color: var(--text-primary);
  border: 1px solid var(--border);
  border-radius: 4px;
}
.input-row {
  display: flex;
  gap: 6px;
}
.input-row textarea {
  flex: 1;
  resize: none;
  padding: 6px;
  background: var(--bg-primary);
  color: var(--text-primary);
  border: 1px solid var(--border);
  border-radius: 4px;
  font-family: var(--font-ui);
  font-size: 12px;
}
.send-btn {
  background: var(--accent);
  color: #1e1e2e;
  border: none;
  padding: 6px 12px;
  align-self: flex-end;
}
.ai-shortcuts {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  padding: 6px 8px;
  border-top: 1px solid var(--border);
}
.ai-shortcuts button {
  font-size: 11px;
  padding: 2px 8px;
}
</style>

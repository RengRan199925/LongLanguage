<template>
  <div class="prop-panel" v-if="widget">
    <div class="pp-header">
      <span class="pp-type">{{ widget.type }}</span>
      <span class="pp-var">{{ widget.varName }}</span>
    </div>

    <!-- Common: size -->
    <div class="pp-section">
      <div class="pp-title">尺寸</div>
      <div class="pp-row">
        <label>宽</label>
        <input type="number" :value="widget.props.width || ''" @input="setProp('width', numVal($event))" />
      </div>
      <div class="pp-row">
        <label>高</label>
        <input type="number" :value="widget.props.height || ''" @input="setProp('height', numVal($event))" />
      </div>
    </div>

    <!-- Text -->
    <div class="pp-section" v-if="hasText">
      <div class="pp-title">文字</div>
      <div class="pp-row">
        <label>内容</label>
        <input type="text" :value="widget.props.text || widget.props.placeholder || widget.props.label || ''" @input="setTextProp($event)" />
      </div>
      <div class="pp-row" v-if="widget.type === '文字' || widget.type === '标题文字'">
        <label>字号</label>
        <input type="number" :value="widget.props.fontSize || 14" @input="setProp('fontSize', numVal($event))" />
      </div>
    </div>

    <!-- Button style -->
    <div class="pp-section" v-if="widget.type === '按钮'">
      <div class="pp-title">样式</div>
      <div class="pp-row">
        <label>类型</label>
        <select :value="widget.props.style || 'primary'" @change="setProp('style', ($event.target as HTMLSelectElement).value)">
          <option value="primary">主要</option>
          <option value="secondary">次要</option>
          <option value="outline">轮廓</option>
          <option value="text">文字</option>
        </select>
      </div>
    </div>

    <!-- Toggle -->
    <div class="pp-section" v-if="widget.type === '开关'">
      <div class="pp-title">状态</div>
      <div class="pp-row">
        <label>默认开启</label>
        <input type="checkbox" :checked="widget.props.toggled" @change="setProp('toggled', ($event.target as HTMLInputElement).checked)" />
      </div>
    </div>

    <!-- Slider -->
    <div class="pp-section" v-if="widget.type === '滑块'">
      <div class="pp-title">范围</div>
      <div class="pp-row">
        <label>最小</label>
        <input type="number" :value="widget.props.min || 0" @input="setProp('min', numVal($event))" />
      </div>
      <div class="pp-row">
        <label>最大</label>
        <input type="number" :value="widget.props.max || 100" @input="setProp('max', numVal($event))" />
      </div>
      <div class="pp-row">
        <label>初始值</label>
        <input type="number" :value="widget.props.value || 0" @input="setProp('value', numVal($event))" />
      </div>
    </div>

    <!-- Progress -->
    <div class="pp-section" v-if="widget.type === '进度条'">
      <div class="pp-title">进度</div>
      <div class="pp-row">
        <label>初始值</label>
        <input type="number" step="0.01" min="0" max="1" :value="widget.props.value || 0" @input="setProp('value', numVal($event))" />
      </div>
    </div>

    <!-- Layout -->
    <div class="pp-section" v-if="isContainer">
      <div class="pp-title">布局</div>
      <div class="pp-layout-toggle">
        <button :class="['pp-lt-btn', { active: (widget.props.layout || 'vertical') === 'vertical' }]" @click="setProp('layout', 'vertical')" title="垂直布局">
          &#8597; 垂直
        </button>
        <button :class="['pp-lt-btn', { active: widget.props.layout === 'horizontal' }]" @click="setProp('layout', 'horizontal')" title="水平布局">
          &#8596; 水平
        </button>
      </div>
      <div class="pp-row">
        <label>间距</label>
        <input type="number" :value="widget.props.spacing || 0" @input="setProp('spacing', numVal($event))" />
      </div>
    </div>

    <!-- Padding -->
    <div class="pp-section" v-if="isContainer">
      <div class="pp-title">内边距</div>
      <div class="pp-grid4">
        <div><label>上</label><input type="number" :value="widget.props.paddingTop || 0" @input="setProp('paddingTop', numVal($event))" /></div>
        <div><label>右</label><input type="number" :value="widget.props.paddingRight || 0" @input="setProp('paddingRight', numVal($event))" /></div>
        <div><label>下</label><input type="number" :value="widget.props.paddingBottom || 0" @input="setProp('paddingBottom', numVal($event))" /></div>
        <div><label>左</label><input type="number" :value="widget.props.paddingLeft || 0" @input="setProp('paddingLeft', numVal($event))" /></div>
      </div>
    </div>

    <!-- Margin -->
    <div class="pp-section">
      <div class="pp-title">外边距</div>
      <div class="pp-grid4">
        <div><label>上</label><input type="number" :value="widget.props.marginTop || 0" @input="setProp('marginTop', numVal($event))" /></div>
        <div><label>右</label><input type="number" :value="widget.props.marginRight || 0" @input="setProp('marginRight', numVal($event))" /></div>
        <div><label>下</label><input type="number" :value="widget.props.marginBottom || 0" @input="setProp('marginBottom', numVal($event))" /></div>
        <div><label>左</label><input type="number" :value="widget.props.marginLeft || 0" @input="setProp('marginLeft', numVal($event))" /></div>
      </div>
    </div>

    <!-- Text Align -->
    <div class="pp-section" v-if="hasText">
      <div class="pp-title">文字对齐</div>
      <div class="pp-layout-toggle">
        <button :class="['pp-lt-btn', { active: (widget.props.textAlign || 'left') === 'left' }]" @click="setProp('textAlign', 'left')">左</button>
        <button :class="['pp-lt-btn', { active: widget.props.textAlign === 'center' }]" @click="setProp('textAlign', 'center')">中</button>
        <button :class="['pp-lt-btn', { active: widget.props.textAlign === 'right' }]" @click="setProp('textAlign', 'right')">右</button>
      </div>
    </div>

    <!-- List/Grid items -->
    <div class="pp-section" v-if="widget.type === '列表' || widget.type === '网格'">
      <div class="pp-title">数据项 ({{ (widget.props.items || []).length }})</div>
      <div class="pp-items">
        <div v-for="(item, i) in (widget.props.items || [])" :key="i" class="pp-item-row">
          <input :value="item" @input="updateItem(i, ($event.target as HTMLInputElement).value)" />
          <button class="pp-item-del" @click="removeItem(i)">×</button>
        </div>
        <button class="pp-add-btn" @click="addItem">+ 添加项</button>
      </div>
    </div>

    <div class="pp-line">第 {{ widget.line }} 行</div>
  </div>
  <div class="prop-panel prop-empty" v-else>
    <p>点击预览中的控件<br/>查看和编辑属性</p>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { UIWidget } from '../longui-parser';

const props = defineProps<{
  widget: UIWidget | null;
}>();

const emit = defineEmits<{
  change: [id: string, key: string, value: any];
  'update-items': [id: string, items: string[]];
}>();

const hasText = computed(() => {
  if (!props.widget) return false;
  return ['文字', '标题文字', '按钮', '输入框', '开关', '标题栏'].includes(props.widget.type);
});

const isContainer = computed(() => {
  if (!props.widget) return false;
  return ['面板', '卡片', '滚动视图'].includes(props.widget.type);
});

function numVal(e: Event) {
  return parseFloat((e.target as HTMLInputElement).value) || 0;
}

function setProp(key: string, value: any) {
  if (props.widget) emit('change', props.widget.id, key, value);
}

function setTextProp(e: Event) {
  if (!props.widget) return;
  const val = (e.target as HTMLInputElement).value;
  if (props.widget.type === '输入框') setProp('placeholder', val);
  else if (props.widget.type === '开关') setProp('label', val);
  else setProp('text', val);
}

function updateItem(index: number, value: string) {
  if (!props.widget) return;
  const items = [...(props.widget.props.items || [])];
  items[index] = value;
  emit('update-items', props.widget.id, items);
}

function removeItem(index: number) {
  if (!props.widget) return;
  const items = [...(props.widget.props.items || [])];
  items.splice(index, 1);
  emit('update-items', props.widget.id, items);
}

function addItem() {
  if (!props.widget) return;
  const items = [...(props.widget.props.items || []), '新项目'];
  emit('update-items', props.widget.id, items);
}
</script>

<style scoped>
.prop-panel {
  width: 240px;
  background: #1a1a28;
  border-left: 1px solid #2a2a3c;
  overflow-y: auto;
  padding: 8px;
  font-size: 12px;
  color: #ccc;
}
.prop-empty {
  display: flex;
  align-items: center;
  justify-content: center;
  text-align: center;
  color: #666;
}
.pp-header {
  padding: 8px;
  border-bottom: 1px solid #2a2a3c;
  margin-bottom: 8px;
}
.pp-type { font-weight: 600; color: #4080ff; margin-right: 8px; }
.pp-var { color: #888; }
.pp-section { margin-bottom: 10px; }
.pp-title {
  font-size: 11px;
  color: #888;
  text-transform: uppercase;
  letter-spacing: 1px;
  margin-bottom: 4px;
  padding: 2px 4px;
}
.pp-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 3px 4px;
}
.pp-row label { width: 48px; color: #999; flex-shrink: 0; font-size: 11px; }
.pp-row input[type="number"],
.pp-row input[type="text"],
.pp-row select {
  flex: 1;
  background: #12121c;
  border: 1px solid #333;
  border-radius: 4px;
  padding: 4px 6px;
  color: #ddd;
  font-size: 12px;
}
.pp-row input[type="checkbox"] { width: 16px; height: 16px; }
.pp-grid4 {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 4px;
  padding: 0 4px;
}
.pp-grid4 div { display: flex; align-items: center; gap: 4px; }
.pp-grid4 label { width: 20px; color: #999; font-size: 11px; }
.pp-grid4 input {
  width: 100%;
  background: #12121c;
  border: 1px solid #333;
  border-radius: 4px;
  padding: 3px 4px;
  color: #ddd;
  font-size: 11px;
}
.pp-items { padding: 4px; }
.pp-item-row {
  display: flex;
  gap: 4px;
  margin-bottom: 3px;
}
.pp-item-row input {
  flex: 1;
  background: #12121c;
  border: 1px solid #333;
  border-radius: 3px;
  padding: 3px 6px;
  color: #ddd;
  font-size: 11px;
}
.pp-item-del {
  background: none;
  border: none;
  color: #e74c3c;
  cursor: pointer;
  font-size: 14px;
  padding: 0 4px;
}
.pp-add-btn {
  width: 100%;
  background: #2a2a3c;
  border: 1px dashed #444;
  border-radius: 4px;
  padding: 4px;
  color: #888;
  cursor: pointer;
  font-size: 11px;
  margin-top: 4px;
}
.pp-add-btn:hover { border-color: #4080ff; color: #4080ff; }
.pp-layout-toggle {
  display: flex;
  gap: 4px;
  padding: 0 4px;
  margin-bottom: 6px;
}
.pp-lt-btn {
  flex: 1;
  padding: 6px 8px;
  background: #12121c;
  border: 1px solid #333;
  border-radius: 4px;
  color: #888;
  font-size: 11px;
  cursor: pointer;
  transition: all 0.15s;
}
.pp-lt-btn:hover { border-color: #555; color: #ccc; }
.pp-lt-btn.active { background: #4080ff22; border-color: #4080ff; color: #4080ff; }
.pp-line { padding: 8px 4px; color: #555; font-size: 10px; border-top: 1px solid #2a2a3c; margin-top: 8px; }
</style>

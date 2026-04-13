<template>
  <div
    :class="['wn', `wn-${widget.type}`, { 'wn-selected': selected === widget.id, 'wn-horizontal': isContainer && widget.props.layout === 'horizontal' }]"
    :style="widgetStyle"
    @click.stop="$emit('select', widget.id)"
  >
    <!-- Widget action bar (shown on hover/select) -->
    <div class="wn-actions" v-if="selected === widget.id">
      <button class="wn-act-btn" @click.stop="$emit('move-up', widget.id)" title="上移">&#9650;</button>
      <button class="wn-act-btn" @click.stop="$emit('move-down', widget.id)" title="下移">&#9660;</button>
      <button class="wn-act-btn wn-act-del" @click.stop="$emit('delete', widget.id)" title="删除">&#10005;</button>
    </div>

    <!-- Layout indicator for containers -->
    <div class="wn-layout-badge" v-if="isContainer" @click.stop="$emit('toggle-layout', widget.id)" :title="'切换布局: ' + (widget.props.layout === 'horizontal' ? '水平' : '垂直')">
      {{ widget.props.layout === 'horizontal' ? '&#8596;' : '&#8597;' }}
    </div>

    <!-- Titlebar -->
    <template v-if="widget.type === '标题栏'">
      <div class="wn-titlebar-inner">
        <span>{{ widget.props.text || '标题' }}</span>
        <span class="wn-tb-controls">&#8722; &#9633; &#10005;</span>
      </div>
    </template>

    <!-- Label / Title Text -->
    <template v-else-if="widget.type === '文字' || widget.type === '标题文字'">
      <span :style="{ fontSize: (widget.props.fontSize || 14) + 'px' }">
        {{ widget.props.text || '文字' }}
      </span>
    </template>

    <!-- Button -->
    <template v-else-if="widget.type === '按钮'">
      <button :class="['wn-btn', `wn-btn-${widget.props.style || 'primary'}`]">
        {{ widget.props.text || '按钮' }}
      </button>
    </template>

    <!-- Input -->
    <template v-else-if="widget.type === '输入框'">
      <div class="wn-input">
        <span class="wn-input-placeholder">{{ widget.props.placeholder || '输入...' }}</span>
      </div>
    </template>

    <!-- Toggle -->
    <template v-else-if="widget.type === '开关'">
      <div class="wn-toggle-row">
        <span>{{ widget.props.label || '开关' }}</span>
        <div :class="['wn-toggle-track', { on: widget.props.toggled }]">
          <div class="wn-toggle-thumb"></div>
        </div>
      </div>
    </template>

    <!-- Slider -->
    <template v-else-if="widget.type === '滑块'">
      <div class="wn-slider">
        <div class="wn-slider-track">
          <div class="wn-slider-fill" :style="{ width: sliderPercent + '%' }"></div>
          <div class="wn-slider-knob" :style="{ left: sliderPercent + '%' }"></div>
        </div>
      </div>
    </template>

    <!-- Progress -->
    <template v-else-if="widget.type === '进度条'">
      <div class="wn-progress">
        <div class="wn-progress-fill" :style="{ width: (widget.props.value || 0) * 100 + '%' }"></div>
      </div>
    </template>

    <!-- Divider -->
    <template v-else-if="widget.type === '分割线'">
      <div class="wn-divider"></div>
    </template>

    <!-- List -->
    <template v-else-if="widget.type === '列表'">
      <div class="wn-list">
        <div v-for="(item, idx) in (widget.props.items || [])" :key="idx" class="wn-list-item">
          {{ item }}
        </div>
        <div v-if="!widget.props.items?.length" class="wn-list-empty">（空列表）</div>
      </div>
    </template>

    <!-- Grid -->
    <template v-else-if="widget.type === '网格'">
      <div class="wn-grid" :style="{ gridTemplateColumns: `repeat(${widget.props.columns || 3}, 1fr)` }">
        <div v-for="(item, idx) in (widget.props.items || [])" :key="idx" class="wn-grid-cell">
          {{ item }}
        </div>
      </div>
    </template>

    <!-- Table -->
    <template v-else-if="widget.type === '表格'">
      <div class="wn-table">
        <div class="wn-table-header" v-if="widget.props.columns">
          <span v-for="(col, ci) in widget.props.columns" :key="ci" class="wn-table-th"
                :style="{ width: col.width + 'px' }">{{ col.header }}</span>
        </div>
        <div class="wn-table-body">
          <div v-for="(row, ri) in tableRows" :key="ri" class="wn-table-row">
            <span v-for="(cell, ci) in row" :key="ci" class="wn-table-td"
                  :style="{ width: (widget.props.columns?.[ci]?.width || 100) + 'px' }">{{ cell }}</span>
          </div>
        </div>
      </div>
    </template>

    <!-- Container children (panel, card, scrollview) -->
    <template v-if="isContainer">
      <WidgetNode
        v-for="child in widget.children"
        :key="child.id"
        :widget="child"
        :selected="selected"
        @select="$emit('select', $event)"
        @move-up="$emit('move-up', $event)"
        @move-down="$emit('move-down', $event)"
        @delete="$emit('delete', $event)"
        @toggle-layout="$emit('toggle-layout', $event)"
      />
      <div class="wn-drop-hint" v-if="widget.children.length === 0">
        拖入或点击控件添加
      </div>
    </template>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { UIWidget } from '../longui-parser';

const props = defineProps<{
  widget: UIWidget;
  selected: string;
}>();

defineEmits<{
  select: [id: string];
  'move-up': [id: string];
  'move-down': [id: string];
  delete: [id: string];
  'toggle-layout': [id: string];
}>();

const isContainer = computed(() =>
  ['面板', '卡片', '滚动视图'].includes(props.widget.type)
);

const sliderPercent = computed(() => {
  const w = props.widget.props;
  const min = w.min || 0, max = w.max || 100, val = w.value || 0;
  return max > min ? ((val - min) / (max - min)) * 100 : 50;
});

const tableRows = computed(() => {
  const cells = props.widget.props.cells || [];
  const colCount = props.widget.props.columns?.length || 1;
  const rows: string[][] = [];
  for (let i = 0; i < cells.length; i += colCount) {
    rows.push(cells.slice(i, i + colCount));
  }
  return rows;
});

const hasFixedWidth = computed(() => {
  return ['按钮', '开关'].includes(props.widget.type);
});

const widgetStyle = computed(() => {
  const p = props.widget.props;
  const wtype = props.widget.type;
  const s: Record<string, string> = {};

  if (p.width) s.width = p.width + 'px';
  if (p.height) s.height = p.height + 'px';

  if (p.paddingTop || p.paddingRight || p.paddingBottom || p.paddingLeft) {
    s.padding = `${p.paddingTop || 0}px ${p.paddingRight || 0}px ${p.paddingBottom || 0}px ${p.paddingLeft || 0}px`;
  }
  if (p.spacing !== undefined) s.gap = p.spacing + 'px';

  if (isContainer.value) {
    const horiz = p.layout === 'horizontal';
    s.flexDirection = horiz ? 'row' : 'column';
    s.flexWrap = horiz ? 'wrap' : 'nowrap';
    s.alignItems = horiz ? 'center' : 'stretch';
    if (wtype === '面板') s.flex = '1';
  }

  if (hasFixedWidth.value) {
    s.alignSelf = 'flex-start';
  }

  return s;
});
</script>

<style scoped>
.wn {
  display: flex;
  flex-direction: column;
  position: relative;
  transition: outline 0.15s;
}
.wn-selected {
  outline: 2px solid #4080ff;
  outline-offset: 1px;
  border-radius: 4px;
}

/* Action bar */
.wn-actions {
  position: absolute;
  top: -22px;
  right: 0;
  display: flex;
  gap: 2px;
  z-index: 10;
  background: #1a1a28;
  border: 1px solid #3a3a50;
  border-radius: 4px;
  padding: 1px;
}
.wn-act-btn {
  width: 20px;
  height: 20px;
  border: none;
  background: transparent;
  color: #aaa;
  font-size: 10px;
  cursor: pointer;
  border-radius: 3px;
  display: flex;
  align-items: center;
  justify-content: center;
}
.wn-act-btn:hover { background: #2a2a3c; color: #fff; }
.wn-act-del:hover { background: #e74c3c33; color: #e74c3c; }

/* Layout badge */
.wn-layout-badge {
  position: absolute;
  top: 2px;
  left: 2px;
  width: 18px;
  height: 18px;
  background: #4080ff33;
  border: 1px solid #4080ff66;
  border-radius: 3px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 11px;
  color: #4080ff;
  cursor: pointer;
  z-index: 5;
  opacity: 0.6;
  transition: opacity 0.15s;
}
.wn-layout-badge:hover { opacity: 1; }

/* Drop hint */
.wn-drop-hint {
  padding: 12px;
  text-align: center;
  color: #555;
  font-size: 11px;
  border: 1px dashed #333;
  border-radius: 6px;
  margin: 4px;
}

/* Titlebar */
.wn-标题栏 { background: #1e1e2e; }
.wn-titlebar-inner {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 6px 12px;
  font-size: 12px;
  color: #aaa;
}
.wn-tb-controls { color: #666; font-size: 13px; letter-spacing: 6px; }

/* Panel / Card - flex-direction comes from inline style */
.wn-面板 { display: flex; min-height: 40px; flex: 1; }
.wn-卡片 {
  background: #2a2a3c;
  border-radius: 12px;
  padding: 16px;
  display: flex;
  gap: 10px;
  min-height: 40px;
}

/* Horizontal layout class */
.wn-horizontal { flex-direction: row; flex-wrap: wrap; align-items: center; }

/* Label */
.wn-文字, .wn-标题文字 { color: #eeeef0; padding: 2px 0; }
.wn-标题文字 { font-size: 24px; font-weight: 600; }

/* Button */
.wn-btn {
  border: none;
  border-radius: 8px;
  padding: 8px 20px;
  font-size: 14px;
  cursor: default;
  font-family: inherit;
}
.wn-btn-primary { background: #4080ff; color: #fff; }
.wn-btn-secondary { background: #1e1e2e; color: #eee; }
.wn-btn-outline { background: transparent; border: 1.5px solid #4080ff; color: #4080ff; }
.wn-btn-text { background: transparent; color: #4080ff; }
.wn-按钮 { display: inline-flex; align-self: flex-start; flex-shrink: 0; }

/* Input - stretches to parent width in vertical layout (matches C runtime) */
.wn-输入框 { align-self: stretch; }
.wn-input {
  background: #1e1e2e;
  border: 1px solid #3a3a50;
  border-radius: 8px;
  padding: 9px 12px;
  min-height: 36px;
}
.wn-input-placeholder { color: #666; font-size: 14px; }

/* Toggle - fixed width like button in C runtime */
.wn-开关 { align-self: flex-start; }
.wn-toggle-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  color: #eee;
  font-size: 14px;
}
.wn-toggle-track {
  width: 44px;
  height: 22px;
  border-radius: 11px;
  background: #3a3a50;
  position: relative;
  transition: background 0.2s;
}
.wn-toggle-track.on { background: #4080ff; }
.wn-toggle-thumb {
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: #fff;
  position: absolute;
  top: 3px;
  left: 3px;
  transition: left 0.2s;
}
.wn-toggle-track.on .wn-toggle-thumb { left: 25px; }

/* Slider - stretches to parent width in vertical layout */
.wn-滑块 { align-self: stretch; }
.wn-slider { padding: 8px 0; }
.wn-slider-track {
  height: 4px;
  background: #3a3a50;
  border-radius: 2px;
  position: relative;
}
.wn-slider-fill { height: 100%; background: #4080ff; border-radius: 2px; }
.wn-slider-knob {
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: #4080ff;
  border: 3px solid #fff;
  position: absolute;
  top: -6px;
  transform: translateX(-50%);
}

/* Progress - stretches to parent width */
.wn-进度条 { align-self: stretch; }
.wn-progress {
  height: 8px;
  background: #1e1e2e;
  border-radius: 4px;
  overflow: hidden;
}
.wn-progress-fill { height: 100%; background: #4080ff; border-radius: 4px; transition: width 0.3s; }

/* Divider */
.wn-分割线 { padding: 4px 0; }
.wn-divider { height: 1px; background: #3a3a50; width: 100%; }

/* List */
.wn-列表 { align-self: stretch; }
.wn-list {
  background: #1e1e2e;
  border-radius: 8px;
  overflow: hidden;
  max-height: 200px;
  overflow-y: auto;
}
.wn-list-item {
  padding: 8px 12px;
  color: #eee;
  font-size: 13px;
  border-bottom: 1px solid #2a2a3c;
}
.wn-list-item:nth-child(odd) { background: rgba(255,255,255,0.02); }
.wn-list-empty { padding: 16px; color: #666; text-align: center; font-size: 13px; }

/* Grid */
.wn-网格 { align-self: stretch; }
.wn-grid { display: grid; gap: 8px; }
.wn-grid-cell {
  background: #2a2a3c;
  border-radius: 8px;
  padding: 16px;
  text-align: center;
  color: #eee;
  font-size: 13px;
}

/* Table */
.wn-表格 { align-self: stretch; }
.wn-table { background: #1e1e2e; border-radius: 8px; overflow: hidden; }
.wn-table-header {
  display: flex;
  background: #2a2a3c;
  border-bottom: 1px solid #3a3a50;
}
.wn-table-th {
  padding: 8px 10px;
  font-size: 12px;
  color: #888aaa;
  flex-shrink: 0;
}
.wn-table-row { display: flex; border-bottom: 1px solid rgba(255,255,255,0.03); }
.wn-table-td { padding: 8px 10px; font-size: 13px; color: #eee; flex-shrink: 0; }

/* Scroll view */
.wn-滚动视图 { overflow-y: auto; max-height: 300px; display: flex; }
</style>

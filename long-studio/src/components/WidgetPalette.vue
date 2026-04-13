<template>
  <div class="widget-palette">
    <div class="wp-title">控件库</div>
    <div class="wp-group">
      <div class="wp-group-title">文本</div>
      <div class="wp-item" draggable="true" @dragstart="onDrag($event, '标题文字')" @click="$emit('add', '标题文字')">
        <span class="wp-icon">H</span><span>标题文字</span>
      </div>
      <div class="wp-item" draggable="true" @dragstart="onDrag($event, '文字')" @click="$emit('add', '文字')">
        <span class="wp-icon">T</span><span>普通文字</span>
      </div>
    </div>
    <div class="wp-group">
      <div class="wp-group-title">交互</div>
      <div class="wp-item" draggable="true" @dragstart="onDrag($event, '按钮')" @click="$emit('add', '按钮')">
        <span class="wp-icon">▣</span><span>按钮</span>
      </div>
      <div class="wp-item" draggable="true" @dragstart="onDrag($event, '输入框')" @click="$emit('add', '输入框')">
        <span class="wp-icon">▭</span><span>输入框</span>
      </div>
      <div class="wp-item" draggable="true" @dragstart="onDrag($event, '开关')" @click="$emit('add', '开关')">
        <span class="wp-icon">◑</span><span>开关</span>
      </div>
      <div class="wp-item" draggable="true" @dragstart="onDrag($event, '滑块')" @click="$emit('add', '滑块')">
        <span class="wp-icon">━</span><span>滑块</span>
      </div>
      <div class="wp-item" draggable="true" @dragstart="onDrag($event, '进度条')" @click="$emit('add', '进度条')">
        <span class="wp-icon">▬</span><span>进度条</span>
      </div>
    </div>
    <div class="wp-group">
      <div class="wp-group-title">容器</div>
      <div class="wp-item" draggable="true" @dragstart="onDrag($event, '卡片')" @click="$emit('add', '卡片')">
        <span class="wp-icon">▢</span><span>卡片</span>
      </div>
      <div class="wp-item" draggable="true" @dragstart="onDrag($event, '面板')" @click="$emit('add', '面板')">
        <span class="wp-icon">☐</span><span>面板</span>
      </div>
      <div class="wp-item" draggable="true" @dragstart="onDrag($event, '分割线')" @click="$emit('add', '分割线')">
        <span class="wp-icon">―</span><span>分割线</span>
      </div>
    </div>
    <div class="wp-group">
      <div class="wp-group-title">数据</div>
      <div class="wp-item" draggable="true" @dragstart="onDrag($event, '列表')" @click="$emit('add', '列表')">
        <span class="wp-icon">☰</span><span>列表</span>
      </div>
      <div class="wp-item" draggable="true" @dragstart="onDrag($event, '网格')" @click="$emit('add', '网格')">
        <span class="wp-icon">⊞</span><span>网格</span>
      </div>
      <div class="wp-item" draggable="true" @dragstart="onDrag($event, '表格')" @click="$emit('add', '表格')">
        <span class="wp-icon">⊟</span><span>表格</span>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
defineEmits<{ add: [type: string] }>();

function onDrag(e: DragEvent, type: string) {
  e.dataTransfer?.setData('longui/widget-type', type);
}
</script>

<style scoped>
.widget-palette {
  width: 160px;
  background: #1a1a28;
  border-right: 1px solid #2a2a3c;
  overflow-y: auto;
  padding: 8px 0;
  user-select: none;
}
.wp-title {
  padding: 6px 12px;
  font-size: 12px;
  font-weight: 600;
  color: #888;
  text-transform: uppercase;
  letter-spacing: 1px;
  border-bottom: 1px solid #2a2a3c;
  margin-bottom: 4px;
}
.wp-group { margin-bottom: 4px; }
.wp-group-title {
  padding: 4px 12px;
  font-size: 10px;
  color: #666;
  text-transform: uppercase;
  letter-spacing: 1px;
}
.wp-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 12px;
  font-size: 12px;
  color: #bbb;
  cursor: grab;
  border-radius: 4px;
  margin: 1px 4px;
  transition: background 0.1s;
}
.wp-item:hover { background: #2a2a3c; color: #fff; }
.wp-item:active { cursor: grabbing; background: #3a3a50; }
.wp-icon {
  width: 20px;
  text-align: center;
  font-size: 14px;
  color: #4080ff;
  flex-shrink: 0;
}
</style>

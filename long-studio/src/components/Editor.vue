<template>
  <div ref="container" class="editor-container"></div>
</template>

<script setup lang="ts">
import { ref, onMounted, watch, onBeforeUnmount } from 'vue';
import * as monaco from 'monaco-editor';

const props = defineProps<{
  code: string;
  language: string;
  errorLines?: { line: number; col: number; message: string }[];
  breakpoints?: Set<number>;
  debugLine?: number;
  debugHoverVars?: Record<string, string>;
  settings?: { fontSize?: number; tabSize?: number; wordWrap?: string; minimap?: boolean };
}>();

const emit = defineEmits<{
  change: [code: string];
  toggleBreakpoint: [line: number];
}>();

const container = ref<HTMLDivElement>();
let editor: monaco.editor.IStandaloneCodeEditor | null = null;
let hoverProviderDisposable: monaco.IDisposable | null = null;

function formatHoverValue(expr: string, value: string) {
  const normalized = value ?? '';
  const display = normalized.length > 400 ? normalized.slice(0, 400) + '\n...' : normalized;
  const escaped = display.replace(/```/g, '\\`\\`\\`');
  const isLong = normalized.length > 120 || normalized.includes('\n');
  return {
    title: `**${expr}**`,
    body: isLong
      ? `值:\n\`\`\`text\n${escaped}\n\`\`\`\n长度: ${normalized.length}`
      : `值: \`${escaped}\`${normalized.length > 0 ? `\n长度: ${normalized.length}` : ''}`,
  };
}

onMounted(() => {
  registerLongLanguage();
  if (!hoverProviderDisposable) {
    hoverProviderDisposable = monaco.languages.registerHoverProvider('long', {
      provideHover(model, position) {
        const line = model.getLineContent(position.lineNumber);
        const col = position.column - 1;
        const left = line.slice(0, col);
        const right = line.slice(col);
        const leftMatch = left.match(/[\u4e00-\u9fffA-Za-z_][\w\u4e00-\u9fff]*(?:\.[\u4e00-\u9fffA-Za-z_][\w\u4e00-\u9fff]*)*$/);
        const rightMatch = right.match(/^[\w\u4e00-\u9fff]*(?:\.[\u4e00-\u9fffA-Za-z_][\w\u4e00-\u9fff]*)*/);
        const expr = `${leftMatch?.[0] || ''}${rightMatch?.[0] || ''}`;
        if (!expr) return null;
        const val = props.debugHoverVars?.[expr];
        if (!val) return null;
        const formatted = formatHoverValue(expr, val);
        return {
          range: new monaco.Range(position.lineNumber, col - (leftMatch?.[0]?.length || 0) + 1, position.lineNumber, col + (rightMatch?.[0]?.length || 0) + 1),
          contents: [
            { value: formatted.title },
            { value: formatted.body },
          ],
        };
      },
    });
  }
  if (container.value) {
    editor = monaco.editor.create(container.value, {
      value: props.code,
      language: 'long',
      theme: 'long-dark',
      fontSize: 14,
      fontFamily: "'Cascadia Code', 'Source Han Mono SC', Consolas, monospace",
      minimap: { enabled: true },
      lineNumbers: 'on',
      wordWrap: 'on',
      automaticLayout: true,
      tabSize: 4,
      renderWhitespace: 'selection',
      bracketPairColorization: { enabled: true },
      smoothScrolling: true,
      cursorBlinking: 'smooth',
      glyphMargin: true,
    });
    editor.onDidChangeModelContent(() => {
      if (!editor) return;
      emit('change', editor.getValue());
      if (diagnosticTimer) clearTimeout(diagnosticTimer);
      diagnosticTimer = setTimeout(() => {
        const m = editor?.getModel();
        if (m) runDiagnostics(m);
      }, 500);
    });

    const initModel = editor.getModel();
    if (initModel) runDiagnostics(initModel);

    // Click on glyph margin → toggle breakpoint
    editor.onMouseDown((e) => {
      if (e.target.type === monaco.editor.MouseTargetType.GUTTER_GLYPH_MARGIN) {
        const line = e.target.position?.lineNumber;
        if (line) emit('toggleBreakpoint', line);
      }
    });
  }
});

onBeforeUnmount(() => {
  if (diagnosticTimer) clearTimeout(diagnosticTimer);
  editor?.dispose();
  hoverProviderDisposable?.dispose();
  hoverProviderDisposable = null;
});

watch(() => props.code, (newCode) => {
  if (editor && editor.getValue() !== newCode) {
    editor.setValue(newCode);
    const m = editor.getModel();
    if (m) {
      if (diagnosticTimer) clearTimeout(diagnosticTimer);
      diagnosticTimer = setTimeout(() => runDiagnostics(m), 500);
    }
  }
});

let bpDecorations: string[] = [];
watch(() => props.breakpoints, () => {
  if (!editor) return;
  const bps = props.breakpoints || new Set();
  const decorations: monaco.editor.IModelDeltaDecoration[] = [];
  for (const line of bps) {
    decorations.push({
      range: new monaco.Range(line, 1, line, 1),
      options: {
        isWholeLine: false,
        glyphMarginClassName: 'breakpoint-glyph',
        glyphMarginHoverMessage: { value: `断点: 第 ${line} 行` },
      },
    });
  }
  bpDecorations = editor.deltaDecorations(bpDecorations, decorations);
}, { deep: true });

let debugDecorations: string[] = [];
watch(() => props.debugLine, (line) => {
  if (!editor) return;
  if (line && line > 0) {
    debugDecorations = editor.deltaDecorations(debugDecorations, [{
      range: new monaco.Range(line, 1, line, 1),
      options: {
        isWholeLine: true,
        className: 'debug-line-highlight',
        glyphMarginClassName: 'debug-line-glyph',
      },
    }]);
    editor.revealLineInCenter(line);
  } else {
    debugDecorations = editor.deltaDecorations(debugDecorations, []);
  }
});

watch(() => props.settings, (s) => {
  if (!editor || !s) return;
  const opts: any = {};
  if (s.fontSize !== undefined) opts.fontSize = s.fontSize;
  if (s.tabSize !== undefined) opts.tabSize = s.tabSize;
  if (s.wordWrap !== undefined) opts.wordWrap = s.wordWrap;
  if (s.minimap !== undefined) opts.minimap = { enabled: s.minimap };
  editor.updateOptions(opts);
}, { deep: true });

function goToLine(line: number, col?: number) {
  if (!editor) return;
  editor.revealLineInCenter(line);
  editor.setPosition({ lineNumber: line, column: col || 1 });
  editor.focus();
}

function layout() {
  editor?.layout();
}

defineExpose({ goToLine, layout });

watch(() => props.errorLines, (errors) => {
  if (!editor) return;
  const model = editor.getModel();
  if (!model) return;
  const markers = (errors || []).map(err => ({
    startLineNumber: err.line,
    startColumn: err.col || 1,
    endLineNumber: err.line,
    endColumn: err.col ? err.col + 10 : model.getLineMaxColumn(err.line),
    message: err.message,
    severity: monaco.MarkerSeverity.Error,
  }));
  monaco.editor.setModelMarkers(model, 'longc', markers);
}, { deep: true });

let diagnosticTimer: ReturnType<typeof setTimeout> | null = null;

function runDiagnostics(model: monaco.editor.ITextModel) {
  const text = model.getValue();
  const lines = text.split('\n');
  const markers: monaco.editor.IMarkerData[] = [];

  // 1. Bracket matching
  const stack: { ch: string; line: number; col: number }[] = [];
  const pairs: Record<string, string> = { '(': ')', '[': ']', '{': '}' };
  const closing: Record<string, string> = { ')': '(', ']': '[', '}': '{' };
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    let inStr = false;
    let inComment = false;
    for (let j = 0; j < line.length; j++) {
      if (inComment) break;
      const ch = line[j];
      if (ch === '/' && line[j + 1] === '/') break;
      if (ch === '"') { inStr = !inStr; continue; }
      if (inStr) continue;
      if (pairs[ch]) {
        stack.push({ ch, line: i + 1, col: j + 1 });
      } else if (closing[ch]) {
        if (stack.length === 0 || stack[stack.length - 1].ch !== closing[ch]) {
          markers.push({
            startLineNumber: i + 1, startColumn: j + 1,
            endLineNumber: i + 1, endColumn: j + 2,
            message: `多余的闭括号 '${ch}'`,
            severity: monaco.MarkerSeverity.Error,
          });
        } else {
          stack.pop();
        }
      }
    }
  }
  for (const unclosed of stack) {
    markers.push({
      startLineNumber: unclosed.line, startColumn: unclosed.col,
      endLineNumber: unclosed.line, endColumn: unclosed.col + 1,
      message: `未闭合的括号 '${unclosed.ch}'`,
      severity: monaco.MarkerSeverity.Error,
    });
  }

  // 2. Check for 主函数 in non-module files
  const isModule = /^\s*模块\s+/.test(text);
  if (!isModule && !text.includes('函数 主函数(') && !text.includes('函数 主函数 (')) {
    if (lines.length > 2) {
      markers.push({
        startLineNumber: 1, startColumn: 1,
        endLineNumber: 1, endColumn: 1,
        message: '缺少 主函数() 入口',
        severity: monaco.MarkerSeverity.Warning,
      });
    }
  }

  // 3. Common error: 界面_点击 callback without &
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const clickMatch = line.match(/界面_点击\s*\([^)]*,\s*[^)]*,\s*([^&\s)][^\s,)]*)\s*\)/);
    if (clickMatch) {
      const col = line.indexOf(clickMatch[1]) + 1;
      markers.push({
        startLineNumber: i + 1, startColumn: col,
        endLineNumber: i + 1, endColumn: col + clickMatch[1].length,
        message: `回调函数应使用 &${clickMatch[1]} 传递函数指针`,
        severity: monaco.MarkerSeverity.Warning,
      });
    }
  }

  // 4. LongUI file without 界面_运行
  if (text.includes('界面_创建') && !text.includes('界面_运行')) {
    markers.push({
      startLineNumber: lines.length, startColumn: 1,
      endLineNumber: lines.length, endColumn: 1,
      message: '使用了 界面_创建 但缺少 界面_运行() 调用，窗口不会显示',
      severity: monaco.MarkerSeverity.Warning,
    });
  }

  // 5. 引入 龙界面 missing when using 界面_* APIs
  if (text.includes('界面_') && !text.includes('引入 龙界面') && !text.includes('模块 龙界面')) {
    markers.push({
      startLineNumber: 1, startColumn: 1,
      endLineNumber: 1, endColumn: 1,
      message: '使用了 界面_* API 但未引入龙界面库，请添加: 引入 龙界面',
      severity: monaco.MarkerSeverity.Error,
    });
  }

  monaco.editor.setModelMarkers(model, 'long-lint', markers);
}

const PINYIN_MAP: Record<string, string> = {
  'hs': '函数', 'bl': '变量', 'cl': '常量', 'rg': '如果', 'qz': '否则',
  'xh': '循环', 'd': '当', 'fh': '返回', 'tc': '跳出', 'jx': '继续',
  'jg': '结构', 'mj': '枚举', 'jk': '接口', 'sx': '实现', 'yr': '引入',
  'mk': '模块', 'gk': '公开', 'wb': '外部', 'dc': '导出',
  'xc': '协程', 'rc': '让出', 'dd': '等待', 'yb': '异步', 'xc2': '线程',
  'cs': '尝试', 'bh': '捕获', 'pc': '抛出', 'pp': '匹配', 'mr': '默认',
  'zw': '作为', 'z': '在', 'zs': '整数', 'xshu': '小数', 'zfc': '字符串',
  'be': '布尔', 'zf': '字符', 'zz': '指针', 'sz': '数组',
  'sch': '输出行', 'sc': '输出', 'zwz': '转文字', 'zzs': '转整数',
  'xxk': '消息框', 'zfccd': '字符串长度', 'szcd': '数组长度', 'sztj': '数组添加',
  'fp': '蜂鸣', 'cjck': '创建窗口', 'an': '按钮', 'bq': '标签',
  'yx': '运行', 'tcck': '退出窗口', 'ybzx': '异步执行', 'ddqb': '等待全部',
  'jmcj': '界面_创建', 'jmyx': '界面_运行', 'jmzt': '界面_主题',
  'jmzt2': '界面_字体', 'jmbtl': '界面_标题栏', 'jmmb': '界面_面板',
  'jmwz': '界面_文字', 'jmbt': '界面_标题', 'jman': '界面_按钮',
  'jmsrk': '界面_输入框', 'jmkg': '界面_开关', 'jmhk': '界面_滑块',
  'jmjdt': '界面_进度条', 'jmkp': '界面_卡片', 'jmfgx': '界面_分割线',
  'jmlb': '界面_列表', 'jmwg': '界面_网格', 'jmbg': '界面_表格',
  'jmdx': '界面_大小', 'jmnbj': '界面_内边距', 'jmwbj': '界面_外边距', 'jmjj': '界面_间距',
  'jmbj': '界面_布局', 'jmzh': '界面_字号', 'jmdj': '界面_点击',
  'jmtz': '界面_通知', 'jmcg': '界面_成功', 'jmjg': '界面_警告',
  'jmcw': '界面_错误', 'jmqjs': '界面_前景色', 'jmwzys': '界面_文字颜色',
  'jmbb': '界面_边框', 'jmyy': '界面_阴影', 'jmxtbj': '界面_悬停背景',
  'jmaxbj': '界面_按下背景', 'jmjdbk': '界面_焦点边框', 'jmwzdq': '界面_文字对齐',
  'jmzdcc': '界面_最小尺寸', 'jmzdacc': '界面_最大尺寸', 'jmqy': '界面_启用',
  'jmsxzt': '界面_刷新主题',
};

function registerLongLanguage() {
  if (monaco.languages.getLanguages().find(l => l.id === 'long')) return;
  monaco.languages.register({ id: 'long', extensions: ['.long'] });

  monaco.languages.setLanguageConfiguration('long', {
    wordPattern: /[\u4e00-\u9fffA-Za-z_][\w\u4e00-\u9fff]*/,
    brackets: [
      ['{', '}'],
      ['[', ']'],
      ['(', ')'],
    ],
    autoClosingPairs: [
      { open: '{', close: '}' },
      { open: '[', close: ']' },
      { open: '(', close: ')' },
      { open: '"', close: '"' },
      { open: "'", close: "'" },
    ],
    comments: {
      lineComment: '//',
      blockComment: ['/*', '*/'],
    },
  });

  monaco.languages.setMonarchTokensProvider('long', {
    keywords: [
      '函数','变量','常量','如果','否则','循环','当','返回','跳出','继续',
      '结构','枚举','接口','实现','引入','模块','公开','外部','导出',
      '协程','让出','等待','异步','线程','尝试','捕获','抛出',
      '匹配','默认','作为','在','真','假','空','自身','非',
      '且','或','调用约定','发送','接收',
    ],
    typeKeywords: [
      '整数','整数8','整数16','整数32','整数64',
      '无符号整数','无符号整数8','无符号整数16','无符号整数32','无符号整数64',
      '小数','小数32','字符串','布尔','字符','指针','空类型','数组',
    ],
    builtinFunctions: [
      '输出行','输出','转文字','转整数','消息框',
      '字符串长度','字符串包含','字符串替换','字符串分割','子串',
      '数组长度','数组添加','蜂鸣','创建窗口','按钮','标签','运行','退出窗口',
      '异步执行','等待全部',
      'HTTP获取','HTTP提交','HTTP请求','创建会话','会话获取','关闭会话',
      '初始化网络','连接到','发送数据','接收数据','关闭连接','清理网络',
    ],
    uiApiFunctions: [
      '界面_创建','界面_运行','界面_退出','界面_主题','界面_字体',
      '界面_标题栏','界面_面板','界面_文字','界面_标题','界面_按钮',
      '界面_输入框','界面_开关','界面_滑块','界面_进度条','界面_卡片',
      '界面_分割线','界面_滚动视图','界面_列表','界面_网格','界面_表格',
      '界面_大小','界面_设文字','界面_字号','界面_圆角',
      '界面_内边距','界面_外边距','界面_间距','界面_布局','界面_对齐','界面_可见','界面_值',
      '界面_选中','界面_伸展','界面_背景色','界面_前景色','界面_文字颜色','界面_透明度',
      '界面_边框','界面_阴影','界面_悬停背景','界面_按下背景','界面_焦点边框',
      '界面_悬停文字色','界面_文字对齐','界面_最小尺寸','界面_最大尺寸',
      '界面_启用','界面_刷新主题',
      '界面_点击','界面_点击通知','界面_点击成功','界面_点击警告','界面_点击错误',
      '界面_添加项','界面_表格列','界面_表格数据','界面_进度动画',
      '界面_通知','界面_成功','界面_警告','界面_错误',
    ],
    constants: [
      '暗色主题','亮色主题','紫韵主题',
      '布局_垂直','布局_水平',
      '样式_主要','样式_次要','样式_轮廓','样式_文字',
      '文字_居左','文字_居中','文字_居右',
    ],
    operators: ['=','>','<','!','==','!=','<=','>=','&&','||','+','-','*','/','%','+=','-=','*=','/=','->','=>','&','|','^','~','<<','>>','..'],
    symbols: /[=><!~?:&|+\-*\/\^%]+/,
    tokenizer: {
      root: [
        [/[a-zA-Z\u4e00-\u9fff_][\w\u4e00-\u9fff]*/, {
          cases: {
            '@keywords': 'keyword',
            '@typeKeywords': 'type',
            '@builtinFunctions': 'predefined',
            '@uiApiFunctions': 'support.function',
            '@constants': 'constant',
            '@default': 'identifier',
          }
        }],
        [/[{}()\[\]]/, 'delimiter.bracket'],
        [/@symbols/, { cases: { '@operators': 'operator', '@default': '' } }],
        [/\d*\.\d+/, 'number.float'],
        [/0[xX][0-9a-fA-F]+/, 'number.hex'],
        [/\d+/, 'number'],
        [/[;,.]/, 'delimiter'],
        [/"([^"\\]|\\.)*$/, 'string.invalid'],
        [/"/, 'string', '@string'],
        [/'[^\\']'/, 'string'],
        [/\/\/.*$/, 'comment'],
        [/\/\*/, 'comment', '@comment'],
      ],
      string: [[/[^\\"]+/, 'string'], [/\\./, 'string.escape'], [/"/, 'string', '@pop']],
      comment: [[/[^\/*]+/, 'comment'], [/\*\//, 'comment', '@pop'], [/[\/*]/, 'comment']],
    },
  });

  monaco.editor.defineTheme('long-dark', {
    base: 'vs-dark', inherit: true,
    rules: [
      { token: 'keyword', foreground: 'c678dd', fontStyle: 'bold' },
      { token: 'type', foreground: 'e5c07b' },
      { token: 'string', foreground: '98c379' },
      { token: 'number', foreground: 'd19a66' },
      { token: 'comment', foreground: '5c6370', fontStyle: 'italic' },
      { token: 'operator', foreground: '56b6c2' },
      { token: 'identifier', foreground: 'abb2bf' },
      { token: 'predefined', foreground: '61afef' },
      { token: 'support.function', foreground: '61afef', fontStyle: 'italic' },
      { token: 'constant', foreground: 'e06c75' },
    ],
    colors: {
      'editor.background': '#1e1e2e', 'editor.foreground': '#cdd6f4',
      'editorLineNumber.foreground': '#6c7086',
      'editor.selectionBackground': '#45475a', 'editor.lineHighlightBackground': '#313244',
    },
  });

  // DocumentHighlightProvider for Chinese identifier highlighting
  monaco.languages.registerDocumentHighlightProvider('long', {
    provideDocumentHighlights(model, position) {
      const wordInfo = model.getWordAtPosition(position);
      if (!wordInfo) return [];
      const word = wordInfo.word;
      if (!word || word.length < 1) return [];
      const results: monaco.languages.DocumentHighlight[] = [];
      const text = model.getValue();
      const re = new RegExp(`(?<![\\w\\u4e00-\\u9fff])${word.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?![\\w\\u4e00-\\u9fff])`, 'g');
      let match;
      while ((match = re.exec(text)) !== null) {
        const startPos = model.getPositionAt(match.index);
        const endPos = model.getPositionAt(match.index + word.length);
        results.push({
          range: new monaco.Range(startPos.lineNumber, startPos.column, endPos.lineNumber, endPos.column),
          kind: monaco.languages.DocumentHighlightKind.Read,
        });
      }
      return results;
    },
  });

  monaco.languages.registerCompletionItemProvider('long', {
    triggerCharacters: [],
    provideCompletionItems: (model, position) => {
      const word = model.getWordUntilPosition(position);
      const range = {
        startLineNumber: position.lineNumber, endLineNumber: position.lineNumber,
        startColumn: word.startColumn, endColumn: word.endColumn,
      };
      const kw = (label: string, detail?: string, pinyin?: string) => ({
        label, kind: monaco.languages.CompletionItemKind.Keyword, insertText: label, range, detail,
        filterText: pinyin ? `${label} ${pinyin}` : label,
        sortText: `0_${label}`,
      });
      const fn = (label: string, sig: string, doc: string, pinyin?: string) => ({
        label, kind: monaco.languages.CompletionItemKind.Function,
        insertText: label + '(${0})',
        insertTextRules: monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet,
        range, detail: sig, documentation: doc,
        filterText: pinyin ? `${label} ${pinyin}` : label,
        sortText: `1_${label}`,
      });
      const sn = (label: string, text: string, doc: string) => ({
        label, kind: monaco.languages.CompletionItemKind.Snippet,
        insertText: text,
        insertTextRules: monaco.languages.CompletionItemInsertTextRule.InsertAsSnippet,
        range, documentation: doc,
        sortText: `2_${label}`,
      });
      return { suggestions: [
        // 关键字 (with pinyin)
        kw('函数','函数声明','hs hanshu'), kw('变量','变量声明','bl bianliang'), kw('常量','常量声明','cl changliang'),
        kw('如果','条件分支','rg ruguo'), kw('否则','else','qz fouze'), kw('循环','for-in循环','xh xunhuan'), kw('当','while循环','d dang'),
        kw('返回','返回值','fh fanhui'), kw('跳出','break','tc tiaochu'), kw('继续','continue','jx jixu'),
        kw('结构','结构体','jg jiegou'), kw('枚举','枚举类型','mj meiju'), kw('实现','方法实现','sx shixian'), kw('接口','接口定义','jk jiekou'),
        kw('引入','模块引入','yr yinru'), kw('外部','FFI声明','wb waibu'), kw('公开','public','gk gongkai'), kw('导出','export','dc daochu'),
        kw('协程','协程函数','xc xiecheng'), kw('让出','yield','rc rangchu'), kw('等待','await','dd dengdai'), kw('异步','async spawn','yb yibu'),
        kw('线程','创建线程','xc xiancheng'), kw('尝试','try','cs changshi'), kw('捕获','catch','bh buhuo'), kw('抛出','throw','pc paochu'),
        kw('匹配','match','pp pipei'), kw('默认','default','mr moren'), kw('作为','类型转换','zw zuowei'), kw('在','in','z zai'),
        kw('真','true','zhen'), kw('假','false','jia'), kw('空','null','kong'), kw('自身','self','zs zishen'), kw('非','not','fei'),
        kw('且','逻辑与','qie'), kw('或','逻辑或','huo'), kw('调用约定','calling convention','dyyd'), kw('发送','send','fs fasong'), kw('接收','receive','js jieshou'),
        // 类型
        kw('整数',undefined,'zs zhengshu'), kw('整数32',undefined,'zs32'), kw('整数64',undefined,'zs64'),
        kw('小数',undefined,'xs xiaoshu'), kw('字符串',undefined,'zfc zifuchuan'), kw('布尔',undefined,'be buer'),
        kw('指针',undefined,'zz zhizhen'), kw('数组',undefined,'sz shuzu'),
        // 内建函数 (with pinyin)
        fn('输出行', '输出行(文字: 字符串)', '输出字符串+换行', 'sch shuchuhang'),
        fn('输出', '输出(文字: 字符串)', '输出字符串不换行', 'sc shuchu'),
        fn('转文字', '转文字(值: 整数) -> 字符串', '整数转字符串', 'zwz zhuanwenzi'),
        fn('转整数', '转整数(文字: 字符串) -> 整数', '字符串转整数', 'zzs zhuanzhengshu'),
        fn('消息框', '消息框(内容, 标题)', 'Windows消息框', 'xxk xiaoxikuang'),
        fn('字符串长度', '字符串长度(s: 字符串) -> 整数', '获取字符串字节长度', 'zfccd'),
        fn('字符串包含', '字符串包含(s, 子串) -> 布尔', '检查字符串包含', 'zfcbh'),
        fn('字符串替换', '字符串替换(s, 旧, 新) -> 字符串', '字符串替换', 'zfcth'),
        fn('字符串分割', '字符串分割(s, 分隔符) -> 数组', '字符串分割', 'zfcfg'),
        fn('子串', '子串(s, 起始, 长度) -> 字符串', '截取子串', 'zc zichuan'),
        fn('数组长度', '数组长度(arr) -> 整数', '获取数组元素数', 'szcd'),
        fn('数组添加', '数组添加(arr, 值)', '向数组末尾添加元素', 'sztj'),
        fn('蜂鸣', '蜂鸣(频率, 毫秒)', '播放蜂鸣声', 'fm fengming'),
        fn('创建窗口', '创建窗口(标题, 宽, 高) -> 指针', '创建Win32窗口', 'cjck'),
        fn('按钮', '按钮(父, 文字, x, y, 宽, 高) -> 整数', '创建按钮(返回控件ID)', 'an anniu'),
        fn('标签', '标签(父, 文字, x, y, 宽, 高) -> 指针', '创建静态文本标签', 'bq biaoqian'),
        fn('运行', '运行(窗口句柄)', '启动窗口消息循环', 'yx yunxing'),
        fn('退出窗口', '退出窗口()', '关闭窗口', 'tcck'),
        fn('异步执行', '异步执行(&函数名)', '在新线程中执行函数', 'ybzx'),
        fn('等待全部', '等待全部()', '等待所有异步任务完成', 'ddqb'),
        // 龙界面 API (with pinyin)
        fn('界面_创建', '界面_创建(标题, 宽, 高) -> 指针', '创建龙界面应用', 'jmcj jiemian_chuangjian'),
        fn('界面_运行', '界面_运行(应用)', '启动界面主循环', 'jmyx jiemian_yunxing'),
        fn('界面_主题', '界面_主题(应用, 主题常量)', '设置界面主题', 'jmzt jiemian_zhuti'),
        fn('界面_字体', '界面_字体(应用, 路径, 大小)', '加载字体文件', 'jmzt2 jiemian_ziti'),
        fn('界面_标题栏', '界面_标题栏(应用, 标题)', '创建自定义标题栏', 'jmbtl jiemian_biaotilan'),
        fn('界面_面板', '界面_面板(应用, 父ID) -> 整数', '创建面板容器', 'jmmb jiemian_mianban'),
        fn('界面_文字', '界面_文字(应用, 父, 内容, 字号) -> 整数', '创建文字标签', 'jmwz jiemian_wenzi'),
        fn('界面_标题', '界面_标题(应用, 父, 内容) -> 整数', '创建标题文字(24号)', 'jmbt jiemian_biaoti'),
        fn('界面_按钮', '界面_按钮(应用, 父, 文字, 样式) -> 整数', '创建按钮', 'jman jiemian_anniu'),
        fn('界面_输入框', '界面_输入框(应用, 父, 提示) -> 整数', '创建输入框', 'jmsrk jiemian_shurukkuang'),
        fn('界面_开关', '界面_开关(应用, 父, 标签) -> 整数', '创建开关控件', 'jmkg jiemian_kaiguan'),
        fn('界面_滑块', '界面_滑块(应用, 父, 最小, 最大, 初始) -> 整数', '创建滑块', 'jmhk jiemian_huakuai'),
        fn('界面_进度条', '界面_进度条(应用, 父, 值) -> 整数', '创建进度条', 'jmjdt jiemian_jindutiao'),
        fn('界面_卡片', '界面_卡片(应用, 父) -> 整数', '创建卡片容器', 'jmkp jiemian_kapian'),
        fn('界面_分割线', '界面_分割线(应用, 父) -> 整数', '创建分割线', 'jmfgx jiemian_fengexian'),
        fn('界面_列表', '界面_列表(应用, 父, 宽, 高, 行高) -> 整数', '创建列表', 'jmlb jiemian_liebiao'),
        fn('界面_网格', '界面_网格(应用, 父, 宽, 高, 列数) -> 整数', '创建网格', 'jmwg jiemian_wangge'),
        fn('界面_表格', '界面_表格(应用, 父, 宽, 高) -> 整数', '创建表格', 'jmbg jiemian_biaoge'),
        fn('界面_大小', '界面_大小(应用, 控件, 宽, 高)', '设置控件大小', 'jmdx jiemian_daxiao'),
        fn('界面_内边距', '界面_内边距(应用, 控件, 上, 右, 下, 左)', '设置内边距', 'jmnbj jiemian_neibiaoju'),
        fn('界面_间距', '界面_间距(应用, 控件, 间距)', '设置子控件间距', 'jmjj jiemian_jianju'),
        fn('界面_布局', '界面_布局(应用, 控件, 模式)', '设置布局方向', 'jmbj jiemian_buju'),
        fn('界面_字号', '界面_字号(应用, 控件, 大小)', '设置字号', 'jmzh jiemian_zihao'),
        fn('界面_点击', '界面_点击(应用, 控件, &回调)', '绑定点击事件', 'jmdj jiemian_dianji'),
        fn('界面_添加项', '界面_添加项(应用, 列表, 文字)', '向列表/网格添加项', 'jmtjx jiemian_tianjia'),
        fn('界面_表格列', '界面_表格列(应用, 表格, 标题, 宽度)', '添加表格列', 'jmbgl jiemian_biaogelie'),
        fn('界面_表格数据', '界面_表格数据(应用, 表格, 文字)', '添加表格数据', 'jmbgsj jiemian_biaogesj'),
        fn('界面_通知', '界面_通知(应用, 消息)', '显示通知Toast', 'jmtz jiemian_tongzhi'),
        fn('界面_成功', '界面_成功(应用, 消息)', '显示成功Toast', 'jmcg jiemian_chenggong'),
        fn('界面_警告', '界面_警告(应用, 消息)', '显示警告Toast', 'jmjg jiemian_jinggao'),
        fn('界面_错误', '界面_错误(应用, 消息)', '显示错误Toast', 'jmcw jiemian_cuowu'),
        fn('界面_选中', '界面_选中(应用, 控件, 0/1)', '设置开关选中状态', 'jmxz jiemian_xuanzhong'),
        fn('界面_进度动画', '界面_进度动画(应用, 进度条, 目标, 速度)', '启动进度条动画', 'jmjddh'),
        fn('界面_前景色', '界面_前景色(应用, 控件, r, g, b, a)', '设置前景色(滑块/进度条等)', 'jmqjs jiemian_qianjingse'),
        fn('界面_文字颜色', '界面_文字颜色(应用, 控件, r, g, b, a)', '设置文字颜色', 'jmwzys jiemian_wenziys'),
        fn('界面_边框', '界面_边框(应用, 控件, 宽度, r, g, b, a)', '设置边框', 'jmbb jiemian_biankuang'),
        fn('界面_阴影', '界面_阴影(应用, 控件, 模糊, r, g, b, a)', '设置阴影', 'jmyy jiemian_yinying'),
        fn('界面_外边距', '界面_外边距(应用, 控件, 上, 右, 下, 左)', '设置外边距(margin)', 'jmwbj jiemian_waibiaoju'),
        fn('界面_悬停背景', '界面_悬停背景(应用, 控件, r, g, b, a)', '设置悬停时背景色(:hover)', 'jmxtbj jiemian_xuanting'),
        fn('界面_按下背景', '界面_按下背景(应用, 控件, r, g, b, a)', '设置按下时背景色(:active)', 'jmaxbj jiemian_anxia'),
        fn('界面_焦点边框', '界面_焦点边框(应用, 控件, r, g, b, a)', '设置焦点时边框色(:focus)', 'jmjdbk jiemian_jiaodian'),
        fn('界面_悬停文字色', '界面_悬停文字色(应用, 控件, r, g, b, a)', '悬停时文字颜色', 'jmxtwzs jiemian_xuantingwz'),
        fn('界面_文字对齐', '界面_文字对齐(应用, 控件, 对齐)', '设置文字对齐(0左/1中/2右)', 'jmwzdq jiemian_wenziduiqi'),
        fn('界面_最小尺寸', '界面_最小尺寸(应用, 控件, 宽, 高)', '设置最小宽高', 'jmzdcc jiemian_zuixiao'),
        fn('界面_最大尺寸', '界面_最大尺寸(应用, 控件, 宽, 高)', '设置最大宽高', 'jmzdacc jiemian_zuida'),
        fn('界面_对齐', '界面_对齐(应用, 控件, 对齐)', '设置子控件交叉轴对齐', 'jmdq jiemian_duiqi'),
        fn('界面_启用', '界面_启用(应用, 控件, 0/1)', '启用或禁用控件', 'jmqy jiemian_qiyong'),
        fn('界面_刷新主题', '界面_刷新主题(应用)', '切换主题后刷新所有控件', 'jmsxzt jiemian_shuaxin'),
        // 常量
        kw('暗色主题','主题: 暗色','aszt'), kw('亮色主题','主题: 亮色','lszt'), kw('紫韵主题','主题: 紫韵','zyzt'),
        kw('布局_垂直','垂直布局','bjcz'), kw('布局_水平','水平布局','bjsp'),
        kw('样式_主要','按钮主要样式','yszy'), kw('样式_次要','按钮次要样式','yscy'),
        kw('样式_轮廓','按钮轮廓样式','yslk'), kw('样式_文字','按钮文字样式','yswz'),
        kw('文字_居左','文字左对齐','wjzz'), kw('文字_居中','文字居中','wjzj'), kw('文字_居右','文字右对齐','wjzy'),
        // 标准库: HTTP
        fn('HTTP获取', 'HTTP获取(url) -> HTTP响应', '发送HTTP GET请求', 'httpget'),
        fn('HTTP提交', 'HTTP提交(url, 正文) -> HTTP响应', '发送HTTP POST请求', 'httppost'),
        fn('HTTP请求', 'HTTP请求(方法, url, 头部, 正文) -> HTTP响应', '完整HTTP请求', 'httpreq'),
        fn('创建会话', '创建会话() -> HTTP会话', '创建HTTP Session', 'cjhh'),
        fn('会话获取', '会话获取(会话, url) -> HTTP响应', 'Session GET', 'hhhq'),
        fn('关闭会话', '关闭会话(会话)', '关闭Session', 'gbhh'),
        // 标准库: 网络
        fn('初始化网络', '初始化网络() -> 整数', 'WSAStartup初始化', 'cshwl'),
        fn('连接到', '连接到(IP, 端口) -> 整数', 'TCP连接', 'ljd lianjiedao'),
        fn('发送数据', '发送数据(sock, 数据) -> 整数', '发送TCP数据', 'fssj'),
        fn('接收数据', '接收数据(sock, 最大长度) -> 字符串', '接收TCP数据', 'jssj'),
        fn('关闭连接', '关闭连接(sock)', '关闭TCP连接', 'gblj'),
        fn('清理网络', '清理网络()', 'WSACleanup', 'qlwl'),
        // 代码片段
        sn('主函数模板', '函数 主函数() {\n\t${0}\n}', '创建主函数入口'),
        sn('函数模板', '函数 ${1:函数名}(${2:参数}) -> ${3:返回类型} {\n\t${0}\n}', '创建函数'),
        sn('如果模板', '如果 ${1:条件} {\n\t${0}\n}', '条件判断'),
        sn('如果否则', '如果 ${1:条件} {\n\t${2}\n} 否则 {\n\t${0}\n}', '条件分支'),
        sn('循环模板', '循环 ${1:变量} 在 ${2:范围} {\n\t${0}\n}', 'for-in循环'),
        sn('当循环', '当 ${1:条件} {\n\t${0}\n}', 'while循环'),
        sn('结构体模板', '结构 ${1:名称} {\n\t${2:字段}: ${3:类型}\n}', '定义结构体'),
        sn('外部声明', '外部 "${1:kernel32.dll}" {\n\t函数 ${2:函数名}(${3:参数}) -> ${4:返回类型}\n}', 'FFI外部函数声明'),
        sn('匹配模板', '匹配 ${1:值} {\n\t${2:模式} => { ${3} }\n\t默认 => { ${0} }\n}', '模式匹配'),
        sn('尝试捕获', '尝试 {\n\t${1}\n} 捕获 {\n\t${0}\n}', '异常处理'),
        sn('龙界面应用模板', '引入 龙界面\n\n函数 主函数() {\n\t变量 应用 = 界面_创建("${1:我的应用}", 800, 600)\n\t界面_主题(应用, 暗色主题)\n\t界面_字体(应用, "C:\\\\Windows\\\\Fonts\\\\msyh.ttc", 14.0)\n\t界面_标题栏(应用, "${1:我的应用}")\n\n\t变量 主面 = 界面_面板(应用, 0)\n\t界面_内边距(应用, 主面, 20.0, 20.0, 20.0, 20.0)\n\t界面_间距(应用, 主面, 12.0)\n\n\t界面_标题(应用, 主面, "欢迎")\n\t${0}\n\n\t界面_运行(应用)\n}', '龙界面GUI应用模板'),
        sn('HTTP请求模板', '引入 标准库.HTTP\n\n函数 主函数() {\n\t变量 响应 = HTTP获取("${1:http://example.com/}")\n\t输出行("状态码: " + 转文字(响应.状态码))\n\t输出行(响应.正文)\n}', 'HTTP请求示例'),
        sn('引入网络', '引入 标准库.网络', '引入网络库'),
        sn('引入HTTP', '引入 标准库.HTTP', '引入HTTP库'),
        sn('引入龙界面', '引入 龙界面', '引入龙界面库'),
      ] };
    },
  });
}
</script>

<style scoped>
.editor-container { width: 100%; height: 100%; min-height: 200px; }
</style>

<style>
.breakpoint-glyph {
  background: #f38ba8;
  border-radius: 50%;
  width: 10px !important;
  height: 10px !important;
  margin-left: 4px;
  margin-top: 4px;
}
.debug-line-highlight {
  background: rgba(229, 192, 123, 0.2) !important;
  border-left: 3px solid #e5c07b;
}
.debug-line-glyph {
  background: #a6e3a1;
  clip-path: polygon(0 0, 100% 50%, 0 100%);
  width: 10px !important;
  height: 14px !important;
  margin-left: 3px;
  margin-top: 2px;
}
</style>

/**
 * LongUI Parser - Parses .long source code to extract UI widget tree
 * Recognizes 界面_* function calls and builds a structured widget tree.
 */

export interface PropLineInfo {
  lineIndex: number;
  lineText: string;
}

export interface UIWidget {
  id: string;
  varName: string;
  type: string;
  parentVar: string;
  props: Record<string, any>;
  propLines: Record<string, PropLineInfo>;
  children: UIWidget[];
  line: number;
  endLine: number;
}

export interface ParseResult {
  appVar: string;
  widgets: UIWidget[];
  appTitle: string;
  appWidth: number;
  appHeight: number;
  theme: string;
  fontPath: string;
}

const CREATOR_MAP: Record<string, string> = {
  '界面_标题栏': '标题栏',
  '界面_面板': '面板',
  '界面_标题': '标题文字',
  '界面_文字': '文字',
  '界面_按钮': '按钮',
  '界面_输入框': '输入框',
  '界面_开关': '开关',
  '界面_滑块': '滑块',
  '界面_进度条': '进度条',
  '界面_卡片': '卡片',
  '界面_分割线': '分割线',
  '界面_列表': '列表',
  '界面_网格': '网格',
  '界面_表格': '表格',
  '界面_滚动视图': '滚动视图',
};

const PROP_MAP: Record<string, string> = {
  '界面_大小': 'size',
  '界面_内边距': 'padding',
  '界面_外边距': 'margin',
  '界面_间距': 'spacing',
  '界面_布局': 'layout',
  '界面_对齐': 'align',
  '界面_字号': 'fontSize',
  '界面_圆角': 'cornerRadius',
  '界面_选中': 'toggled',
  '界面_伸展': 'stretch',
  '界面_可见': 'visible',
  '界面_背景色': 'bgColor',
  '界面_前景色': 'fgColor',
  '界面_文字颜色': 'textColor',
  '界面_透明度': 'opacity',
  '界面_边框': 'border',
  '界面_阴影': 'shadow',
  '界面_悬停背景': 'hoverBg',
  '界面_按下背景': 'activeBg',
  '界面_焦点边框': 'focusBorder',
  '界面_文字对齐': 'textAlign',
  '界面_最小尺寸': 'minSize',
  '界面_最大尺寸': 'maxSize',
  '界面_启用': 'enabled',
};

const STYLE_NAMES: Record<string, string> = {
  '样式_主要': 'primary',
  '样式_次要': 'secondary',
  '样式_轮廓': 'outline',
  '样式_文字': 'text',
  '0': 'primary',
  '1': 'secondary',
  '2': 'outline',
  '3': 'text',
};

const LAYOUT_NAMES: Record<string, string> = {
  '布局_垂直': 'vertical',
  '布局_水平': 'horizontal',
  '1': 'vertical',
  '2': 'horizontal',
};

function parseStringArg(s: string): string {
  s = s.trim();
  if ((s.startsWith('"') && s.endsWith('"')) || (s.startsWith("'") && s.endsWith("'")))
    return s.slice(1, -1);
  return s;
}

function parseNumArg(s: string): number {
  return parseFloat(s.trim()) || 0;
}

function splitArgs(argsStr: string): string[] {
  const result: string[] = [];
  let depth = 0;
  let current = '';
  let inStr = false;
  let strChar = '';

  for (const ch of argsStr) {
    if (inStr) {
      current += ch;
      if (ch === strChar) inStr = false;
      continue;
    }
    if (ch === '"' || ch === "'") {
      inStr = true;
      strChar = ch;
      current += ch;
      continue;
    }
    if (ch === '(' || ch === '[') { depth++; current += ch; continue; }
    if (ch === ')' || ch === ']') { depth--; current += ch; continue; }
    if (ch === ',' && depth === 0) {
      result.push(current.trim());
      current = '';
      continue;
    }
    current += ch;
  }
  if (current.trim()) result.push(current.trim());
  return result;
}

export function parseLongUICode(source: string): ParseResult {
  const lines = source.split('\n');
  const result: ParseResult = {
    appVar: '',
    widgets: [],
    appTitle: '',
    appWidth: 800,
    appHeight: 600,
    theme: 'dark',
    fontPath: '',
  };

  const varToWidget: Record<string, UIWidget> = {};
  const widgetById: Record<string, UIWidget> = {};
  let idCounter = 0;

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i].trim();
    const lineNum = i + 1;

    // 界面_创建
    const createMatch = line.match(/(?:变量\s+)?(\S+)\s*=\s*界面_创建\(([^)]+)\)/);
    if (createMatch) {
      result.appVar = createMatch[1];
      const args = splitArgs(createMatch[2]);
      if (args[0]) result.appTitle = parseStringArg(args[0]);
      if (args[1]) result.appWidth = parseNumArg(args[1]);
      if (args[2]) result.appHeight = parseNumArg(args[2]);
      continue;
    }

    // 界面_主题
    const themeMatch = line.match(/界面_主题\([^,]+,\s*(\S+)\)/);
    if (themeMatch) {
      const t = themeMatch[1].trim();
      if (t === '亮色主题' || t === '1') result.theme = 'light';
      else if (t === '紫韵主题' || t === '2') result.theme = 'purple';
      else result.theme = 'dark';
      continue;
    }

    // 界面_字体
    const fontMatch = line.match(/界面_字体\([^,]+,\s*"([^"]+)"/);
    if (fontMatch) {
      result.fontPath = fontMatch[1];
      continue;
    }

    // Widget creators: 变量 xx = 界面_xxx(应用, 父, ...)
    for (const [funcName, widgetType] of Object.entries(CREATOR_MAP)) {
      const re = new RegExp(`(?:变量\\s+)?(\\S+)\\s*=\\s*${funcName.replace('_', '_')}\\(([^)]+)\\)`);
      const m = line.match(re);
      if (m) {
        const varName = m[1];
        const args = splitArgs(m[2]);
        const parentVar = args[1]?.trim() || '0';
        const widget: UIWidget = {
          id: `w${idCounter++}`,
          varName,
          type: widgetType,
          parentVar,
          props: {},
          propLines: {},
          children: [],
          line: lineNum,
          endLine: lineNum,
        };
        widget.propLines['_create'] = { lineIndex: i, lineText: lines[i] };

        // Extract type-specific props from remaining args
        if (widgetType === '按钮' && args[2]) {
          widget.props.text = parseStringArg(args[2]);
          if (args[3]) widget.props.style = STYLE_NAMES[args[3].trim()] || 'primary';
        } else if (widgetType === '文字' && args[2]) {
          widget.props.text = parseStringArg(args[2]);
          if (args[3]) widget.props.fontSize = parseNumArg(args[3]);
        } else if (widgetType === '标题文字' && args[2]) {
          widget.props.text = parseStringArg(args[2]);
          widget.props.fontSize = 24;
        } else if (widgetType === '标题栏' && args[1]) {
          widget.props.text = parseStringArg(args[1]);
        } else if (widgetType === '输入框' && args[2]) {
          widget.props.placeholder = parseStringArg(args[2]);
        } else if (widgetType === '开关' && args[2]) {
          widget.props.label = parseStringArg(args[2]);
        } else if (widgetType === '滑块') {
          if (args[2]) widget.props.min = parseNumArg(args[2]);
          if (args[3]) widget.props.max = parseNumArg(args[3]);
          if (args[4]) widget.props.value = parseNumArg(args[4]);
        } else if (widgetType === '进度条' && args[2]) {
          widget.props.value = parseNumArg(args[2]);
        } else if (widgetType === '列表') {
          if (args[2]) widget.props.width = parseNumArg(args[2]);
          if (args[3]) widget.props.height = parseNumArg(args[3]);
        } else if (widgetType === '网格') {
          if (args[2]) widget.props.width = parseNumArg(args[2]);
          if (args[3]) widget.props.height = parseNumArg(args[3]);
          if (args[4]) widget.props.columns = parseNumArg(args[4]);
        } else if (widgetType === '表格') {
          if (args[2]) widget.props.width = parseNumArg(args[2]);
          if (args[3]) widget.props.height = parseNumArg(args[3]);
        }

        varToWidget[varName] = widget;
        widgetById[widget.id] = widget;
        break;
      }

      // No-assignment creator: 界面_xxx(应用, 父, ...)
      const reNoVar = new RegExp(`${funcName.replace('_', '_')}\\(([^)]+)\\)`);
      const mNv = line.match(reNoVar);
      if (mNv && !line.includes('=')) {
        const args = splitArgs(mNv[1]);
        const parentVar = args[1]?.trim() || '0';
        const widget: UIWidget = {
          id: `w${idCounter++}`,
          varName: `_anon_${idCounter}`,
          type: widgetType,
          parentVar,
          props: {},
          propLines: {},
          children: [],
          line: lineNum,
          endLine: lineNum,
        };
        widget.propLines['_create'] = { lineIndex: i, lineText: lines[i] };
        if (widgetType === '文字' && args[2]) {
          widget.props.text = parseStringArg(args[2]);
          if (args[3]) widget.props.fontSize = parseNumArg(args[3]);
        } else if (widgetType === '分割线') {
          // no extra props
        } else if (widgetType === '标题栏' && args[1]) {
          widget.props.text = parseStringArg(args[1]);
        }
        varToWidget[widget.varName] = widget;
        widgetById[widget.id] = widget;
        break;
      }
    }

    // Property setters: 界面_大小(应用, varName, ...)
    for (const [funcName, propKey] of Object.entries(PROP_MAP)) {
      const re = new RegExp(`${funcName.replace('_', '_')}\\(([^)]+)\\)`);
      const m = line.match(re);
      if (m) {
        const args = splitArgs(m[1]);
        const targetVar = args[1]?.trim();
        const w = targetVar ? varToWidget[targetVar] : null;
        if (w) {
          w.endLine = lineNum;
          const pli: PropLineInfo = { lineIndex: i, lineText: lines[i] };
          if (propKey === 'size') {
            w.props.width = parseNumArg(args[2] || '0');
            w.props.height = parseNumArg(args[3] || '0');
            w.propLines['size'] = pli;
          } else if (propKey === 'padding') {
            w.props.paddingTop = parseNumArg(args[2] || '0');
            w.props.paddingRight = parseNumArg(args[3] || '0');
            w.props.paddingBottom = parseNumArg(args[4] || '0');
            w.props.paddingLeft = parseNumArg(args[5] || '0');
            w.propLines['padding'] = pli;
          } else if (propKey === 'margin') {
            w.props.marginTop = parseNumArg(args[2] || '0');
            w.props.marginRight = parseNumArg(args[3] || '0');
            w.props.marginBottom = parseNumArg(args[4] || '0');
            w.props.marginLeft = parseNumArg(args[5] || '0');
            w.propLines['margin'] = pli;
          } else if (propKey === 'spacing') {
            w.props.spacing = parseNumArg(args[2] || '0');
            w.propLines['spacing'] = pli;
          } else if (propKey === 'layout') {
            w.props.layout = LAYOUT_NAMES[args[2]?.trim() || ''] || 'vertical';
            w.propLines['layout'] = pli;
          } else if (propKey === 'fontSize') {
            w.props.fontSize = parseNumArg(args[2] || '14');
            w.propLines['fontSize'] = pli;
          } else if (propKey === 'toggled') {
            w.props.toggled = args[2]?.trim() === '1';
            w.propLines['toggled'] = pli;
          } else if (propKey === 'stretch') {
            w.props.stretch = args[2]?.trim() === '1';
            w.propLines['stretch'] = pli;
          } else if (propKey === 'textAlign') {
            const ta = args[2]?.trim() || '0';
            w.props.textAlign = ta === '文字_居中' || ta === '1' ? 'center' : ta === '文字_居右' || ta === '2' ? 'right' : 'left';
            w.propLines['textAlign'] = pli;
          } else if (propKey === 'enabled') {
            w.props.enabled = args[2]?.trim() !== '0';
            w.propLines['enabled'] = pli;
          } else if (propKey === 'bgColor' || propKey === 'fgColor' || propKey === 'textColor' ||
                     propKey === 'hoverBg' || propKey === 'activeBg' || propKey === 'focusBorder') {
            w.props[propKey] = {
              r: parseNumArg(args[2] || '0'), g: parseNumArg(args[3] || '0'),
              b: parseNumArg(args[4] || '0'), a: parseNumArg(args[5] || '255'),
            };
            w.propLines[propKey] = pli;
          } else if (propKey === 'border') {
            w.props.borderWidth = parseNumArg(args[2] || '0');
            w.props.borderColor = {
              r: parseNumArg(args[3] || '0'), g: parseNumArg(args[4] || '0'),
              b: parseNumArg(args[5] || '0'), a: parseNumArg(args[6] || '255'),
            };
            w.propLines['border'] = pli;
          } else if (propKey === 'minSize') {
            w.props.minWidth = parseNumArg(args[2] || '0');
            w.props.minHeight = parseNumArg(args[3] || '0');
            w.propLines['minSize'] = pli;
          } else if (propKey === 'maxSize') {
            w.props.maxWidth = parseNumArg(args[2] || '0');
            w.props.maxHeight = parseNumArg(args[3] || '0');
            w.propLines['maxSize'] = pli;
          }
        }
        break;
      }
    }

    // 界面_添加项
    const addItemMatch = line.match(/界面_添加项\([^,]+,\s*(\S+),\s*"([^"]+)"\)/);
    if (addItemMatch) {
      const w = varToWidget[addItemMatch[1].trim()];
      if (w) {
        if (!w.props.items) w.props.items = [];
        w.props.items.push(addItemMatch[2]);
      }
      continue;
    }

    // 界面_表格列
    const colMatch = line.match(/界面_表格列\([^,]+,\s*(\S+),\s*"([^"]+)",\s*([^)]+)\)/);
    if (colMatch) {
      const w = varToWidget[colMatch[1].trim()];
      if (w) {
        if (!w.props.columns) w.props.columns = [];
        w.props.columns.push({ header: colMatch[2], width: parseNumArg(colMatch[3]) });
      }
      continue;
    }

    // 界面_表格数据
    const cellMatch = line.match(/界面_表格数据\([^,]+,\s*(\S+),\s*"([^"]+)"\)/);
    if (cellMatch) {
      const w = varToWidget[cellMatch[1].trim()];
      if (w) {
        if (!w.props.cells) w.props.cells = [];
        w.props.cells.push(cellMatch[2]);
      }
      continue;
    }

    // 界面_点击 / 界面_点击成功 etc
    const clickMatch = line.match(/界面_点击(?:成功|警告|通知|错误)?\([^,]+,\s*(\S+)/);
    if (clickMatch) {
      const w = varToWidget[clickMatch[1].trim()];
      if (w) w.props.hasClick = true;
      continue;
    }

    // 界面_进度动画
    const animMatch = line.match(/界面_进度动画\([^,]+,\s*(\S+),\s*([^,]+),\s*([^)]+)\)/);
    if (animMatch) {
      const w = varToWidget[animMatch[1].trim()];
      if (w) {
        w.props.animTarget = parseNumArg(animMatch[2]);
        w.props.animSpeed = parseNumArg(animMatch[3]);
      }
      continue;
    }
  }

  // Build tree: connect children to parents
  const rootWidgets: UIWidget[] = [];
  for (const w of Object.values(varToWidget)) {
    if (w.parentVar === '0' || w.parentVar === result.appVar) {
      rootWidgets.push(w);
    } else {
      const parent = varToWidget[w.parentVar];
      if (parent) {
        parent.children.push(w);
      } else {
        rootWidgets.push(w);
      }
    }
  }

  result.widgets = rootWidgets;
  return result;
}

export function findRunLineIndex(source: string): number {
  const lines = source.split('\n');
  for (let i = 0; i < lines.length; i++) {
    if (lines[i].trim().match(/界面_运行\s*\(/)) return i;
  }
  return -1;
}

export { PROP_MAP };

export function isLongUIFile(source: string): boolean {
  return (
    source.includes('界面_创建') ||
    source.includes('引入 龙界面') ||
    source.includes('创建窗口(') ||
    source.includes('按钮(') ||
    source.includes('.点击 =')
  );
}

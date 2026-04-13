/**
 * LongUI Code Generator - generates .long code from widget type/props
 */

const STYLE_MAP: Record<string, string> = {
  primary: '样式_主要',
  secondary: '样式_次要',
  outline: '样式_轮廓',
  text: '样式_文字',
};

const LAYOUT_MAP: Record<string, string> = {
  vertical: '布局_垂直',
  horizontal: '布局_水平',
};

let _varCounter = 0;

function nextVar(prefix: string): string {
  return `${prefix}${++_varCounter}`;
}

export function generateWidgetCode(
  type: string,
  parentVar: string,
  appVar: string = '应用'
): { code: string; varName: string } {
  const v = nextVar(type === '按钮' ? 'btn' : type === '输入框' ? 'input' : type === '卡片' ? 'card' : 'w');
  let lines: string[] = [];

  switch (type) {
    case '标题文字':
      lines.push(`    变量 ${v} = 界面_标题(${appVar}, ${parentVar}, "标题文字")`);
      break;
    case '文字':
      lines.push(`    变量 ${v} = 界面_文字(${appVar}, ${parentVar}, "文字内容", 14.0)`);
      break;
    case '按钮':
      lines.push(`    变量 ${v} = 界面_按钮(${appVar}, ${parentVar}, "按钮", 样式_主要)`);
      lines.push(`    界面_大小(${appVar}, ${v}, 120.0, 36.0)`);
      break;
    case '输入框':
      lines.push(`    变量 ${v} = 界面_输入框(${appVar}, ${parentVar}, "请输入...")`);
      lines.push(`    界面_大小(${appVar}, ${v}, 300.0, 36.0)`);
      break;
    case '开关':
      lines.push(`    变量 ${v} = 界面_开关(${appVar}, ${parentVar}, "开关")`);
      break;
    case '滑块':
      lines.push(`    变量 ${v} = 界面_滑块(${appVar}, ${parentVar}, 0.0, 100.0, 50.0)`);
      lines.push(`    界面_大小(${appVar}, ${v}, 300.0, 24.0)`);
      break;
    case '进度条':
      lines.push(`    变量 ${v} = 界面_进度条(${appVar}, ${parentVar}, 0.5)`);
      lines.push(`    界面_大小(${appVar}, ${v}, 300.0, 8.0)`);
      break;
    case '卡片':
      lines.push(`    变量 ${v} = 界面_卡片(${appVar}, ${parentVar})`);
      lines.push(`    界面_间距(${appVar}, ${v}, 10.0)`);
      break;
    case '面板':
      lines.push(`    变量 ${v} = 界面_面板(${appVar}, ${parentVar})`);
      break;
    case '分割线':
      lines.push(`    界面_分割线(${appVar}, ${parentVar})`);
      return { code: lines.join('\n'), varName: '' };
    case '列表':
      lines.push(`    变量 ${v} = 界面_列表(${appVar}, ${parentVar}, 280.0, 150.0, 32.0)`);
      lines.push(`    界面_添加项(${appVar}, ${v}, "项目1")`);
      lines.push(`    界面_添加项(${appVar}, ${v}, "项目2")`);
      break;
    case '网格':
      lines.push(`    变量 ${v} = 界面_网格(${appVar}, ${parentVar}, 0.0, 100.0, 3)`);
      lines.push(`    界面_添加项(${appVar}, ${v}, "项1")`);
      lines.push(`    界面_添加项(${appVar}, ${v}, "项2")`);
      lines.push(`    界面_添加项(${appVar}, ${v}, "项3")`);
      break;
    case '表格':
      lines.push(`    变量 ${v} = 界面_表格(${appVar}, ${parentVar}, 400.0, 150.0)`);
      lines.push(`    界面_表格列(${appVar}, ${v}, "列1", 120.0)`);
      lines.push(`    界面_表格列(${appVar}, ${v}, "列2", 120.0)`);
      lines.push(`    界面_表格数据(${appVar}, ${v}, "数据1")`);
      lines.push(`    界面_表格数据(${appVar}, ${v}, "数据2")`);
      break;
    default:
      lines.push(`    // 未知控件: ${type}`);
  }

  return { code: lines.join('\n'), varName: v };
}

export interface MainFunctionBounds {
  startLine: number;
  endLine: number;
  indent: string;
}

export function findMainFunctionBounds(source: string): MainFunctionBounds | null {
  const lines = source.split('\n');
  let start = -1;
  let depth = 0;
  let indent = '    ';

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (start === -1) {
      const m = line.match(/^(\s*)函数\s+主函数\s*\(\s*\)\s*\{/);
      if (m) {
        start = i;
        indent = (m[1] || '') + '    ';
        depth = 1;
        continue;
      }
    } else {
      for (const ch of line) {
        if (ch === '{') depth++;
        else if (ch === '}') depth--;
      }
      if (depth === 0) {
        return { startLine: start, endLine: i, indent };
      }
    }
  }
  return null;
}

export function indentGeneratedCode(code: string, indent: string): string {
  return code
    .split('\n')
    .map(line => (line.trim().length ? indent + line.trimStart() : line))
    .join('\n');
}

export function generatePropCode(
  appVar: string,
  targetVar: string,
  propKey: string,
  value: any,
  widget?: { props?: Record<string, any> }
): string {
  const TEXT_ALIGN_MAP: Record<string, string> = { left: '文字_居左', center: '文字_居中', right: '文字_居右' };
  switch (propKey) {
    case 'width':
    case 'height': {
      const w = propKey === 'width' ? value : (widget?.props?.width ?? 0);
      const h = propKey === 'height' ? value : (widget?.props?.height ?? 0);
      return `    界面_大小(${appVar}, ${targetVar}, ${toFloat(w)}, ${toFloat(h)})`;
    }
    case 'spacing':
      return `    界面_间距(${appVar}, ${targetVar}, ${toFloat(value)})`;
    case 'layout':
      return `    界面_布局(${appVar}, ${targetVar}, ${LAYOUT_MAP[value] || '布局_垂直'})`;
    case 'fontSize':
      return `    界面_字号(${appVar}, ${targetVar}, ${toFloat(value)})`;
    case 'toggled':
      return `    界面_选中(${appVar}, ${targetVar}, ${value ? 1 : 0})`;
    case 'text':
      return `    界面_设文字(${appVar}, ${targetVar}, "${value}")`;
    case 'marginTop':
    case 'marginRight':
    case 'marginBottom':
    case 'marginLeft': {
      const mt = propKey === 'marginTop' ? value : (widget?.props?.marginTop ?? 0);
      const mr = propKey === 'marginRight' ? value : (widget?.props?.marginRight ?? 0);
      const mb = propKey === 'marginBottom' ? value : (widget?.props?.marginBottom ?? 0);
      const ml = propKey === 'marginLeft' ? value : (widget?.props?.marginLeft ?? 0);
      return `    界面_外边距(${appVar}, ${targetVar}, ${toFloat(mt)}, ${toFloat(mr)}, ${toFloat(mb)}, ${toFloat(ml)})`;
    }
    case 'textAlign':
      return `    界面_文字对齐(${appVar}, ${targetVar}, ${TEXT_ALIGN_MAP[value] || '文字_居左'})`;
    case 'enabled':
      return `    界面_启用(${appVar}, ${targetVar}, ${value ? 1 : 0})`;
    case 'cornerRadius':
      return `    界面_圆角(${appVar}, ${targetVar}, ${toFloat(value)})`;
    default:
      return '';
  }
}

function toFloat(v: any): string {
  const n = Number(v) || 0;
  const s = String(n);
  return s.includes('.') ? s : s + '.0';
}

export function propKeyToSourceKey(propKey: string): string {
  switch (propKey) {
    case 'width': case 'height': return 'size';
    case 'spacing': return 'spacing';
    case 'layout': return 'layout';
    case 'fontSize': return 'fontSize';
    case 'toggled': return 'toggled';
    case 'text': return 'text';
    case 'marginTop': case 'marginRight': case 'marginBottom': case 'marginLeft': return 'margin';
    case 'textAlign': return 'textAlign';
    case 'enabled': return 'enabled';
    case 'cornerRadius': return 'cornerRadius';
    default: return propKey;
  }
}

export function insertCodeAtLine(
  source: string,
  insertLine: number,
  newCode: string
): string {
  const lines = source.split('\n');
  lines.splice(insertLine, 0, newCode);
  return lines.join('\n');
}

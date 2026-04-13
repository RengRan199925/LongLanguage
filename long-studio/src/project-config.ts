export interface ProjectConfig {
  project: {
    name: string
    version: string
    type: string
    entry: string
  }
  build: {
    optimizationLevel: number
    debugInfo: boolean
    outputDir: string
  }
  refs: {
    dlls: string[]
  }
}

export function parseProjectToml(source: string): ProjectConfig {
  const cfg: ProjectConfig = {
    project: {
      name: '',
      version: '0.1.0',
      type: 'win-控制台-x64',
      entry: '源码/主程序.long',
    },
    build: {
      optimizationLevel: 0,
      debugInfo: true,
      outputDir: 'build',
    },
    refs: {
      dlls: [],
    },
  };

  let section = '';
  for (const raw of source.split('\n')) {
    const line = raw.trim();
    if (!line || line.startsWith('#')) continue;
    if (line.startsWith('[') && line.endsWith(']')) {
      section = line.slice(1, -1);
      continue;
    }
    const idx = line.indexOf('=');
    if (idx < 0) continue;
    const key = line.slice(0, idx).trim();
    const value = line.slice(idx + 1).trim();

    const strVal = value.replace(/^"/, '').replace(/"$/, '');
    const boolVal = value === 'true';
    const numVal = Number(value);

    if (section === '项目') {
      if (key === '名称') cfg.project.name = strVal;
      else if (key === '版本') cfg.project.version = strVal;
      else if (key === '类型') cfg.project.type = strVal;
      else if (key === '入口') cfg.project.entry = strVal;
    } else if (section === '构建') {
      if (key === '优化等级') cfg.build.optimizationLevel = Number.isFinite(numVal) ? numVal : 0;
      else if (key === '调试信息') cfg.build.debugInfo = boolVal;
      else if (key === '输出目录') cfg.build.outputDir = strVal || 'build';
    } else if (section === '引用') {
      if (key === '动态库') {
        const body = value.trim();
        if (body.startsWith('[') && body.endsWith(']')) {
          const inner = body.slice(1, -1).trim();
          cfg.refs.dlls = inner
            ? inner.split(',').map(s => s.trim().replace(/^"/, '').replace(/"$/, '')).filter(Boolean)
            : [];
        }
      }
    }
  }

  return cfg;
}

export function stringifyProjectToml(cfg: ProjectConfig): string {
  const dlls = cfg.refs.dlls.map(d => `"${d.replace(/\\/g, '\\\\')}"`).join(', ');
  return [
    '[项目]',
    `名称 = "${cfg.project.name}"`,
    `版本 = "${cfg.project.version}"`,
    `类型 = "${cfg.project.type}"`,
    `入口 = "${cfg.project.entry}"`,
    '',
    '[构建]',
    `优化等级 = ${cfg.build.optimizationLevel}`,
    `调试信息 = ${cfg.build.debugInfo ? 'true' : 'false'}`,
    `输出目录 = "${cfg.build.outputDir}"`,
    '',
    '[引用]',
    `动态库 = [${dlls}]`,
    '',
  ].join('\n');
}

// Offline checks for the shipped pages. Never use project text as a key.
const assert = require('node:assert/strict');
const {readFileSync, readdirSync} = require('node:fs');
const {join} = require('node:path');
const vm = require('node:vm');
const {test} = require('node:test');
const root = join(__dirname, '..');
const read = f => readFileSync(join(root, f), 'utf8');
const folder = 'reviewer/web/';
const panel = read('integrations/file-time-machine/launcher.html');
const web = readdirSync(join(root, folder)).filter(f=>f.endsWith('.js')).map(f=>read(folder+f));
const script = panel.match(/<script>([\s\S]*?)<\/script>/)[1];

function catalog(source) {
  const table = source.match(/const english\s*=\s*Object.freeze\((\{[\s\S]*?\})\)/)[1];
  const labels = JSON.parse(table);
  assert.equal(Object.keys(labels).length, table.split('\n').length-2, 'duplicate translation');
  return labels;
}
const desktop = catalog(read(folder+'i18n.js'));
const sidebar = catalog(script);

for (const [name, html, sources, table] of [
  ['Desktop', read(folder+'index.html'), web, desktop],
  ['MCP App', panel, [script], sidebar]
]) {
  test(name+' · all static labels, accessible names and tr() keys have English copy', () => {
    const missing = new Set();
    const check = key => {
      if (key && /\p{Script=Han}/u.test(key) && key!=='简体中文' && !table[key]?.trim()) missing.add(key);
    };
    for (const source of sources) {
      new vm.Script(source);
      for (const [,quote,key] of source.matchAll(/\btr\((['"])([^'"\n]+)\1\)/g)) check(key);
    }
    const body = html.replace(/<(script|style)>[\s\S]*?<\/\1>/g,'');
    for (const [,key] of body.matchAll(/>([^<>]+)</g)) check(key.trim());
    for (const [,key] of body.matchAll(/\b(?:aria-label|title|alt|placeholder)="([^"]+)"/g)) check(key);
    for (const [key, value] of Object.entries(table)) {
      assert.ok(value.trim() && !/[<>]/.test(value), key);
      assert.deepEqual(key.match(/%[A-Z_]+%/g),value.match(/%[A-Z_]+%/g),key);
    }
    assert.deepEqual([...missing],[]);
  });
}

test('Both surfaces use the same words for core actions and shared warnings', () => {
  for(const key of ['新增','修改','删除','文件时光机','单任务限额','不支持此界面语言。','无法保存界面语言，请检查应用偏好文件。']) {
    assert.ok(desktop[key],key);
    assert.equal(desktop[key],sidebar[key],key);
  }
  for(const key in sidebar) if(key.length>16 && desktop[key]) assert.equal(desktop[key],sidebar[key],key);
});

test('Locale affects labels, quantities and app errors only', () => {
  const src=read(folder+'i18n.js').split('const shellLabels=')[0];
  const run=vm.runInNewContext(src+`
    code => {
      locale=code
      return [roundsUI(1),roundsUI(2),projectsUI(1),projectsUI(0),tr('修改'),
        messageUI('未知诊断 /中文/修改'),messageUI('未完成。安装内容已变化，请重新检查。 仍需核对 应用、本机历史。 备份在 /中文/修改。'),
        messageUI('仅记录信息 · 未保存原文（单文件超过 10 MB，30 字节）。')]
    }`);
  const labels=run('en');
  assert.deepEqual(Array.from(labels.slice(0,5)), ['1 round','2 rounds','1 project','0 projects','Modified']);
  assert.ok(labels[5].endsWith('未知诊断 /中文/修改'));
  assert.match(labels[6],/Removal incomplete.*app, local history.*\/中文\/修改/);
  assert.match(labels[7],/Metadata only.*10 MB.*30 bytes/);
  assert.equal(run('zh-CN')[4],'修改');
});

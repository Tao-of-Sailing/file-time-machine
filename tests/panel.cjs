// node tests/panel.cjs [安装包中的 launcher.html]
// 仅在内存中运行面板脚本，模拟 Codex 消息和剪贴板，检查交互和请求参数。
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const {test} = require('node:test');
const vm = require('node:vm');

const file = process.argv[2] || path.join(__dirname, '../integrations/file-time-machine/launcher.html');
const html = fs.readFileSync(file, 'utf8');
const script = new vm.Script(html.match(/<script>([\s\S]*?)<\/script>/)[1], {filename: file});
const tick = () => new Promise(resolve => setImmediate(resolve));

class Element {
  constructor(tag, text = '', value = '') {
    this.tag = tag;
    this.children = [];
    this.dataset = {};
    this.attrs = {};
    this.hidden = false;
    this.value = value;
    this.text = text;
  }
  select() {}
  showModal() { this.open = true; }
  close() { this.open = false; }
  get childElementCount() { return this.children.length; }
  get parentNode() { return this.parent; }
  get textContent() { return this.text + this.children.map(child => child.textContent).join(''); }
  set textContent(text) { this.text = text; this.replaceChildren(); }
  setAttribute(key, value) { this.attrs[key] = String(value); }
  getAttribute(key) { return this.attrs[key] ?? null; }
  removeAttribute(key) { delete this.attrs[key]; }
  toggleAttribute(key, force) { if (force) this.setAttribute(key, ''); else this.removeAttribute(key); }
  add(child) { this.append(child); }
  append(...items) {
    for (const item of items) this.insertBefore(typeof item === 'string' ? new Element('text', item) : item, null);
  }
  replaceChildren(...items) {
    for (const child of [...this.children]) child.remove();
    this.append(...items);
  }
  insertBefore(child, before) {
    child.remove();
    child.parent = this;
    this.children.splice(before ? this.children.indexOf(before) : this.children.length, 0, child);
  }
  remove() {
    if (this.parent) this.parent.children.splice(this.parent.children.indexOf(this), 1);
    this.parent = null;
  }
  querySelector(selector) {
    for (const child of this.children) {
      if (child.tag === selector || (selector.startsWith('.') && child.className?.split(' ').includes(selector.slice(1)))) return child;
      const match = child.querySelector(selector);
      if (match) return match;
    }
  }
}

const image = '设计/样本 <B>.png';
function row(number, session, changes) {
  return {number, id: 'r' + number, name: '任务 ' + number, session_id: session,
    checkpoint: 'c' + number, captured_at: '2026-12-09T00:00:00Z', changes};
}

async function mount(theme, variables, waiting = false) {
  const elements = {ol: new Element('ol')};
  for (const [, tag, attrs, id, text] of html.matchAll(/<(\w+)([^<>]*\bid="([\w-]+)"[^<>]*)>([^<]*)/g)) {
    elements[id] = new Element(tag, text.trim());
    elements[id].hidden = /\bhidden\b/.test(attrs);
    elements[id].focus = () => { document.activeElement = elements[id]; };
  }
  const selection = {
    removeAllRanges() { this.node = null; },
    addRange(range) { this.node = range.node; }
  };
  const document = {
    documentElement: new Element('html'), hidden: false,
    getElementById: id => elements[id], querySelector: selector => elements[selector],
    createElement(tag) {
      const node = new Element(tag);
      node.focus = () => { document.activeElement = node; };
      return node;
    },
    createElementNS: (_, tag) => new Element(tag),
    createRange: () => ({selectNodeContents(node) { this.node = node; }}),
    addEventListener(event, fn) { this['on' + event] = fn; }
  };
  const properties = new Map();
  document.documentElement.style = {
    setProperty: (key, value) => properties.set(key, value),
    removeProperty: key => properties.delete(key)
  };
  const CSS = {supports: (key, value) => key === 'color' && /^#[0-9a-f]{6}$/i.test(value)};
  const clipboard = {async writeText(text) { this.text = text; }};
  const data = {project: '样本', project_id: 'one', enabled: false, paused: false, session_id: 'main', rounds: []};
  const calls = [];
  const window = {getSelection: () => selection, addEventListener(event, fn) { this['on' + event] = fn; }};
  function receive(message) {
    window.onmessage({source: window.parent, data: {jsonrpc: '2.0', ...message}});
  }
  window.parent = {postMessage({id, method, params, result: reply}) {
    if (!method) return panel.replies.push(JSON.parse(JSON.stringify({id, result: reply})));
    if (!id) return;
    if (method === 'ui/initialize') return receive({id, result: {hostContext: theme ? {theme, styles: {variables}} : {}}});
    if (method === 'ui/open-link') {
      panel.links.push(JSON.parse(JSON.stringify(params)));
      return receive({id, ...panel.linkReply});
    }
    assert.equal(method, 'tools/call');
    calls.push(JSON.parse(JSON.stringify(params)));
    if (panel.holdRead && params.name === 'current_rounds') {
      panel.finishRead = (reply=data) => receive({id, result: {content: [{type: 'text', text: JSON.stringify(reply)}]}});
      return;
    }
    if (panel.holdAction && params.name === 'recording') {
      panel.finishAction = () => receive({id, result: {content: [{type: 'text', text: '{}'}]}});
      return;
    }
    if (params.name === 'set_ui_language') {
      if (panel.languageError) return receive({id, result: {isError: true, content: [{type:'text', text:panel.languageError}]}});
      data.ui_language = params.arguments.language;
      return receive({id, result: {content: [{type:'text', text:JSON.stringify({ui_language:data.ui_language})}]}});
    }
    if (params.name === 'rename_round') {
      const {round_id, name} = params.arguments;
      const target = data.rounds.find(r => r.id === round_id);
      if (panel.renameError) return receive({id, result: {isError: true, content: [{type: 'text', text: panel.renameError}]}});
      target.manual_title = name;
      target.display_title = name || target.suggested_title;
    }
    if (params.name === 'recording') {
      if (panel.recordingError) {
        return receive({id, result: {isError: true, content: [{type: 'text', text: panel.recordingError}]}});
      }
      const action = params.arguments.action;
      if (action === 'enable' || action === 'disable') data.enabled = action === 'enable';
      data.paused = action === 'pause';
    }
    if (params.name === 'current_rounds' && panel.readError)
      return receive({id, result: {isError: true, _meta:{ui_language:data.ui_language}, content: [{type: 'text', text: panel.readError}]}});
    if (params.name === 'open_round' && panel.windowReply)
      return receive({id, result: panel.windowReply});
    const result = params.name === 'current_rounds' ? (panel.waiting ? {waiting_for_project: true, ui_language:data.ui_language, message:panel.waitingReason} : data) : {opened: true};
    receive({id, result: {content: [{type: 'text', text: JSON.stringify(result)}]}});
  }};
  class Option extends Element {
    constructor(label, value) { super('option', label, value); }
  }
  const timers = new Set();
  const panel = {elements, data, calls, clipboard, document, selection, properties, waiting,
    window, receive, timers, replies: [], links: [], linkReply: {result: {}},
    notify: params => receive({method: 'ui/notifications/host-context-changed', params})};
  script.runInNewContext({document, window, CSS, navigator: {clipboard}, Option,
    setTimeout(fn) { timers.add(fn); return fn; },
    clearTimeout(fn) { timers.delete(fn); },
    clearInterval(fn) { if (panel.poll === fn) panel.poll = null; },
    setInterval(fn, delay) { panel.poll = fn; panel.delay = delay; return fn; }});
  await tick();
  assert.equal(elements.project.textContent, waiting ? '文件时光机' : data.project, elements.message.textContent);
  return panel;
}

test('签章随面板切换配色，时间线、文件地图及空态只在点击后请求两个固定外链', async () => {
  const p = await mount('light');
  const el = p.elements;
  const author = 'https://github.com/Tao-of-Sailing';
  const repos = author + '/file-time-machine';
  const signatures = [...html.matchAll(/src="data:image\/svg\+xml;base64,([^"]+)"/g)]
    .map(m => Buffer.from(m[1], 'base64').toString());
  assert.equal(signatures.length, 2);
  assert.match(signatures[0], /#1D2F38/);
  assert.match(signatures[1], /#EAF1F2/);
  assert.deepEqual(p.links, []);
  await el['author-link'].onclick();
  assert.deepEqual(p.links, [{url: author}]);
  p.data.rounds = [row(9, 'main', {[image]: '修改'})];
  await el.refresh.onclick();
  el['map-view'].onclick();
  p.notify({theme: 'dark'});
  assert.equal(el.map.hidden, false);
  assert.equal(p.links.length, 1);
  p.linkReply = {result: {isError: true}};
  await el['github-link'].onclick();
  assert.deepEqual(p.links[1], {url: repos});
  assert.match(el['link-status'].textContent, /未能打开/);
  assert.ok(el['link-status'].textContent.includes(repos));
  p.linkReply = {error: {message: '拒绝 https://example.invalid/'}};
  await el['author-link'].onclick();
  assert.ok(el['link-status'].textContent.includes(author));
  assert.doesNotMatch(el['link-status'].textContent, /invalid|repositories/);
  p.linkReply = {result: {}};
  await el['github-link'].onclick();
  assert.equal(el['link-status'].textContent, '');
  assert.equal(el.map.hidden, false);
  assert.ok(p.calls.every(c => c.name === 'current_rounds'));
  p.window.onpagehide({persisted: false});
  await el['author-link'].onclick();
  assert.equal(p.links.length, 4);
});

test('关闭面板时立即回复宿主，清理刷新和在途读取，不受迟到消息影响', async () => {
  const p = await mount('light');
  const request = {id: 0, method: 'ui/resource-teardown', params: {}};
  p.window.onmessage({source: {}, data: {jsonrpc: '2.0', ...request}});
  p.holdRead = true;
  p.poll();
  assert.equal(p.timers.size, 1);
  p.receive(request);
  assert.deepEqual(p.replies, [{id: 0, result: {}}]);
  assert.equal(p.timers.size, 0);
  p.receive({...request, id: 'close-again'});
  assert.deepEqual(p.replies[1], {id: 'close-again', result: {}});
  p.finishRead();
  await tick();
  assert.equal(p.poll, null);
  p.document.onvisibilitychange();
  p.elements.refresh.onclick();
  await p.elements['start-recording'].onclick();
  await tick();
  assert.equal(p.calls.length, 2);
  assert.equal(p.timers.size, 0);
});

test('页面进入缓存后可继续刷新，真正卸载时停止刷新', async () => {
  const p = await mount('dark', {}, true);
  p.window.onpagehide({persisted: true});
  p.poll();
  await tick();
  assert.equal(p.calls.length, 2);
  p.window.onpagehide({persisted: false});
  assert.equal(p.poll, null);
  p.document.onvisibilitychange();
  await tick();
  assert.equal(p.calls.length, 2);
});

test('新聊天等待真实目录，前台自动重试，项目就绪后恢复常规刷新', async () => {
  const p = await mount('light', {}, true);
  const {elements: e, calls, document} = p;
  assert.ok(p.delay <= 3000 && e.recording.hidden && e.filters.hidden && e.pause.hidden);
  assert.equal(e.waiting.hidden, false);
  assert.match(e.waiting.textContent, /自动识别当前项目并显示历史记录/);
  assert.ok(!e['chat-option'].open);
  e['chat-option'].open = true;
  await e['copy-prompt'].onclick();
  assert.match(p.clipboard.text, /为当前项目开启文件时光机/);
  e['chat-option'].open = false;
  assert.equal(e.message.dataset.error, 'false');
  await e['start-recording'].onclick();
  p.notify({theme: 'dark'});
  document.hidden = true;
  p.poll();
  await tick();
  assert.equal(calls.length, 1);
  document.hidden = false;
  document.onvisibilitychange();
  await tick();
  assert.equal(calls.length, 2);
  assert.ok(!e['chat-option'].open);
  assert.match(e['copy-status'].textContent, /已复制/);
  p.waiting = false;
  p.poll();
  await tick();
  assert.equal(e.project.textContent, p.data.project);
  assert.equal(e['prompt-label'].textContent, '也可以用聊天指令开启');
  assert.equal(e['copy-status'].textContent, '');
  assert.ok(e.waiting.hidden && !e.recording.hidden && !e['start-recording'].hidden && !e.hint.hidden);
  assert.equal(p.delay, 20000);
  assert.ok(calls.every(c => c.name === 'current_rounds'));
  assert.equal(document.documentElement.dataset.theme, 'dark');
});

for (const [host, message] of [['Codex', '收到工程目录后会自动显示历史。'], ['Antigravity', undefined]]) {
  test(host + ' 等待页兼顾已开启和首次使用的项目，收到工程后自动显示原有历史', async () => {
    const p = await mount('light', {}, true);
    const {elements: e, data, calls} = p;
    p.waiting = false;
    Object.assign(data, {waiting_for_project: true, message});
    p.poll();
    await tick();
    assert.equal(e.project.textContent, '文件时光机');
    assert.deepEqual(e.waiting.children.map(node => node.textContent), [
      '开始对话后，将自动识别当前项目并显示历史记录。',
      '已开启的项目无需重复开启。首次使用，请在修改文件前开启自动记录。'
    ]);
    assert.equal(e['prompt-label'].textContent, '如何开启自动记录');
    assert.ok(e.recording.hidden && !e['browse-history'].hidden && !e['chat-option'].open);
    assert.equal(e.message.dataset.error, 'false');
    assert.equal(e.warning.textContent, '');
    delete data.waiting_for_project;
    delete data.message;
    Object.assign(data, {enabled:true, rounds:[row(5, 'old', {'test.txt':'新增'})]});
    p.poll();
    await tick();
    assert.ok(e.waiting.hidden && e['browse-history'].hidden && !e.recording.hidden);
    assert.match(e.ol.textContent, /任务 5/);
    assert.ok(calls.every(c => c.name === 'current_rounds'));
  });
}

test('目录冲突与多目录错误不显示正常引导，解除后恢复', async () => {
  const p = await mount('dark', {}, true);
  const {elements:e, data} = p;
  p.waiting = false;
  data.waiting_for_project = true;
  data.message = 'Codex 的目录不唯一或与启动位置不符。请在目标目录重新打开对话。';
  await e.refresh.onclick();
  assert.equal(e.project.textContent, '等待连接项目');
  assert.equal(e.waiting.textContent, data.message);
  p.readError = '当前对话挂载了多个目录。请在 Antigravity 中打开仅含目标目录的项目。未采集任何文件。';
  await e.refresh.onclick();
  assert.ok(e.waiting.hidden && !e['browse-history'].hidden);
  assert.equal(e.message.textContent, p.readError);
  assert.equal(e.message.dataset.error, 'true');
  p.readError = null;
  delete data.message;
  await e.refresh.onclick();
  assert.equal(e.project.textContent, '文件时光机');
  assert.ok(!e.waiting.hidden && !e.message.textContent);
  assert.equal(e.waiting.children.length, 2);
});

test('丢失工程时清除历史、筛选和确认，真实读取错误仍单独显示', async () => {
  const p = await mount();
  const {elements: e, data} = p;
  data.enabled = true;
  data.skipped = {'旧工程.bin': '大文件'};
  data.rounds = [row(1, 'other', {'说明.md': '修改'})];
  await e.refresh.onclick();
  e.search.value = '说明';
  e['stop-recording'].onclick();
  p.waiting = true;
  await e.refresh.onclick();
  assert.equal(e.ol.children.length, 0);
  assert.equal(e.chat.children.length, 0);
  assert.equal(e.search.value, '');
  assert.ok(e['stop-confirm'].hidden && e.skipped.hidden && e.pause.hidden && e.recording.hidden);
  await e['confirm-stop'].onclick();
  assert.ok(p.calls.every(c => c.name === 'current_rounds'));
  p.readError = '工程目录已移走';
  await e.refresh.onclick();
  assert.equal(e.project.textContent, '无法读取工程');
  assert.equal(e.message.textContent, p.readError);
  assert.ok(e.onboarding.hidden && e.waiting.hidden);
  assert.equal(p.delay, 20000);
});

test('宿主未指定主题时沿用系统配色，开启提示支持复制和失败反馈', async () => {
  const {elements, clipboard, document, calls, data, selection} = await mount();
  assert.equal(document.documentElement.dataset.theme, undefined);
  assert.ok(/color-scheme:\s*light dark;/.test(html) && html.includes('light-dark('), '默认跟随系统配色');
  for (const mode of ['light', 'dark']) {
    const scheme = new RegExp(String.raw`\[data-theme=["']?${mode}["']?\]\s*\{\s*color-scheme:\s*${mode}\b`);
    assert.ok(scheme.test(html), `宿主应能指定 ${mode}`);
  }
  assert.equal(elements.onboarding.hidden, false);
  assert.equal(elements.filters.hidden, true);
  const prompt = elements['prompt-text'].textContent.trim();
  assert.match(prompt, /开启.*文件时光机/);
  await elements['copy-prompt'].onclick();
  assert.equal(clipboard.text, prompt);
  assert.match(elements['copy-status'].textContent, /已复制/);
  clipboard.writeText = async () => { throw new Error('denied'); };
  await elements['copy-prompt'].onclick();
  assert.match(elements['copy-status'].textContent, /手动复制/);
  assert.equal(selection.node, elements['prompt-text']);
  assert.deepEqual(calls, [{name: 'current_rounds', arguments: {refresh:true}}]);
  data.enabled = true;
  await elements.refresh.onclick();
  assert.equal(elements.onboarding.hidden, true);
  assert.equal(elements.filters.hidden, true);
  assert.ok(elements.empty.textContent);
  data.enabled = false;
  data.rounds = [row(1, '', {})];
  await elements.refresh.onclick();
  assert.equal(elements.ol.children.length, 1, '关闭自动记录后仍应显示已有历史');
  assert.equal(elements.ol.querySelector('.source').tag, 'span');
});

test('项目开启后重读状态，停用须确认，取消不发请求，停用后可继续查看历史', async () => {
  const {elements, calls, data, document} = await mount();
  const start = elements['start-recording'];
  const stop = elements['stop-recording'];
  const confirmation = elements['stop-confirm'];
  function checkControls(enabled) {
    assert.equal(elements.onboarding.hidden, enabled);
    assert.equal(elements.recording.hidden, false);
    assert.equal(start.hidden, enabled);
    assert.equal(elements['copy-prompt'].hidden || elements.onboarding.hidden, enabled);
    assert.equal(stop.hidden, !enabled);
    assert.equal(elements.pause.hidden, !enabled);
    assert.equal(confirmation.hidden, true);
  }
  async function change(button, action) {
    const index = calls.length;
    await button.onclick();
    assert.deepEqual(calls.slice(index), [
      {name: 'recording', arguments: {action, context: 'one:main'}},
      {name: 'current_rounds', arguments: {}}
    ]);
  }
  checkControls(false);
  await change(start, 'enable');
  checkControls(true);
  data.rounds = [row(1, 'main', {'交接.md': '修改'})];
  await elements.refresh.onclick();
  const index = calls.length;
  await stop.onclick();
  assert.equal(confirmation.hidden, false);
  assert.equal(document.activeElement, elements['cancel-stop']);
  await elements['cancel-stop'].onclick();
  checkControls(true);
  assert.equal(document.activeElement, stop);
  await stop.onclick();
  confirmation.onkeydown({key: 'Escape'});
  assert.equal(confirmation.hidden, true);
  assert.equal(document.activeElement, stop);
  await stop.onclick();
  assert.equal(confirmation.hidden, false);
  assert.equal(calls.length, index);
  await change(elements['confirm-stop'], 'disable');
  checkControls(false);
  await elements.ol.querySelector('.title').onclick();
  assert.deepEqual(calls.at(-1), {name: 'open_round', arguments: {round_id: 'r1'}});
});

test('切换同名工程或当前聊天时关闭原确认区', async () => {
  const {elements, data, calls} = await mount();
  data.enabled = true;
  await elements.refresh.onclick();
  for (const key of ['project_id', 'session_id']) {
    await elements['stop-recording'].onclick();
    assert.equal(elements['stop-confirm'].hidden, false);
    data[key] = 'other';
    await elements.refresh.onclick();
    assert.equal(elements['stop-confirm'].hidden, true);
    assert.equal(elements['stop-recording'].hidden, false);
    await elements['confirm-stop'].onclick();
  }
  assert.ok(calls.every(call => call.name === 'current_rounds'));
});

test('项目启停请求失败时保留实际记录状态和错误提示', async () => {
  const panel = await mount();
  const {elements, data} = panel;
  panel.recordingError = '本机拒绝记录操作';
  await elements['start-recording'].onclick();
  assert.equal(elements.state.dataset.mode, 'off');
  assert.equal(elements.onboarding.hidden, false);
  assert.equal(elements['stop-recording'].hidden, true);
  assert.equal(elements.message.textContent, panel.recordingError);
  data.enabled = true;
  await elements.refresh.onclick();
  await elements['stop-recording'].onclick();
  await elements['confirm-stop'].onclick();
  assert.equal(elements.state.dataset.mode, 'unconfirmed');
  assert.equal(elements.onboarding.hidden, true);
  assert.equal(elements.message.textContent, panel.recordingError);
});

test('首次开启说明任务结束时自动保存，暂停、收到任务和完成后不再显示等待提示', async () => {
  const panel = await mount('light');
  const {data, elements: e} = panel;
  data.warning = '等待下一次任务触发。请在 Codex 设置中核对钩子信任。';
  await e['start-recording'].onclick();
  assert.equal(e.state.textContent, '已开启 · 等待任务');
  assert.equal(e.state.dataset.mode, 'pending');
  assert.match(e.warning.textContent, /下次.*任务结束.*文件.*实际改动.*自动保存一轮/);
  assert.match(e.warning.textContent, /只聊天或撤销全部改动，不会新增轮次/);
  assert.doesNotMatch(e.warning.textContent, /信任/);
  assert.equal(e.warning.dataset.error, 'false');
  data.warning = '等待下一次任务触发。请在 Antigravity 中核对插件和钩子。';
  await e.refresh.onclick();
  assert.equal(e.state.textContent, '已开启 · 等待任务');
  assert.match(e.warning.textContent, /下次.*自动保存一轮/);
  assert.doesNotMatch(e.warning.textContent, /Codex/);

  data.paused = true;
  await e.refresh.onclick();
  assert.match(e.state.textContent, /已暂停/);
  assert.equal(e.warning.textContent, '');
  data.paused = false;
  data.awaiting_end = true;
  await e.refresh.onclick();
  assert.match(e.state.textContent, /等待结束/);
  assert.equal(panel.delay, 2500);
  assert.equal(e.warning.textContent, '');
  data.warning = '';
  data.awaiting_end = false;
  data.rounds = [{...row(1, 'main', {}), status: 'initial'},
    {...row(2, 'main', {'稿件.md': '修改'}), turn_id: 'turn2', status: 'completed'}];
  data.confirmed_round = 2;
  panel.poll();
  await tick();
  assert.equal(panel.delay, 20000);
  assert.match(e.state.textContent, /最近保存第 02 轮/);
  assert.equal(e.warning.textContent, '');
});

test('真实异常保留原文和警示色，不会被首次等待提示遮盖', async () => {
  const {data, elements: e} = await mount('dark');
  data.enabled = true;
  for (const warning of ['本次取样未能完成，请核对工程文件和外置存储。',
    '任务已中断，正在核对最终状态。', '等待下一次任务触发。上次取样失败。']) {
    data.warning = warning;
    await e.refresh.onclick();
    assert.equal(e.state.textContent, '已开启 · 请检查提示');
    assert.equal(e.warning.textContent, warning);
    assert.equal(e.warning.dataset.error, 'true');
  }
});

test('绿灯须有当前聊天已结束的真实轮次，暂停、未结束和归属不明优先提示', async () => {
  const {data, elements: e} = await mount('light');
  const saved = {...row(2, 'main', {'报告.md': '修改'}), turn_id: 'turn2', status: 'completed'};
  data.enabled = true;
  data.rounds = [{...row(1, 'main', {}), status: 'initial'}, saved];
  async function check(mode, label) {
    await e.refresh.onclick();
    assert.equal(e.state.dataset.mode, mode);
    assert.match(e.state.textContent, label);
  }
  await check('unconfirmed', /暂无已确认/);
  data.confirmed_round = 2;
  await check('active', /最近保存第 02 轮/);
  data.awaiting_end = true;
  await check('pending', /等待结束/);
  data.paused = true;
  await check('pending', /已暂停/);
  data.paused = data.awaiting_end = false;
  saved.status = 'interrupted';
  await check('pending', /已中断/);
  saved.status = 'incomplete';
  await check('pending', /第 02 轮缺少结束信号/);
  saved.status = 'overlap';
  await check('pending', /归属待确认/);
  saved.status = 'completed';
  data.rounds.push({...row(3, '', {}), status: 'external'});
  await check('pending', /待核对/);
  data.warning = '取样失败';
  await check('pending', /检查提示/);
  data.rounds.pop();
  data.warning = '';
  data.session_id = 'other';
  await check('unconfirmed', /暂无已确认/);
});

test('窗口回执区分首屏完成、旧版请求和启动受阻', async () => {
  const p = await mount();
  const {data, elements: e} = p;
  data.rounds = [row(1, 'main', {'说明.md': '修改'})];
  await e.refresh.onclick();
  const title = e.ol.querySelector('.title');
  await title.onclick();
  assert.match(e.message.textContent, /已请求/);
  p.windowReply = {content: [{type: 'text', text: JSON.stringify({opened: true, window_ready: true})}]};
  await title.onclick();
  assert.match(e.message.textContent, /已打开独立审阅窗口/);
  e.ol.querySelector('.changes').onclick();
  await e.ol.querySelector('.file').onclick();
  assert.match(e.message.textContent, /已在独立窗口打开 说明.md/);
  p.windowReply = {isError: true, content: [{type: 'text', text: 'ftm-review 未能启动'}]};
  await title.onclick();
  assert.equal(e.message.textContent, 'ftm-review 未能启动');
  assert.equal(e.message.dataset.error, 'true');
});

test('主题切换保留聊天筛选、搜索、展开的文件和原编号', async () => {
  const {elements, data, calls, document, notify, properties} = await mount('dark', {
    '--color-background-primary': '#202020', '--color-text-primary': '#ededed',
    '--color-border-tertiary': 'invalid'
  });
  const theme = document.documentElement.dataset;
  assert.equal(theme.theme, 'dark');
  assert.equal(properties.get('--page'), '#202020');
  assert.equal(properties.get('--ink'), '#ededed');
  assert.equal(properties.has('--line'), false);
  data.enabled = true;
  data.rounds = [row(1, 'main', {'旧文件': '删除'}), row(2, 'other', {[image]: '新增', 'a.txt': '修改'})];
  data.rounds[1].note = '保留的轮次说明';
  await elements.refresh.onclick();
  assert.equal(elements.filters.hidden, false);
  elements.chat.value = 'current';
  elements.chat.onchange();
  assert.equal(elements.ol.children.length, 1);
  assert.equal(elements.ol.children[0].dataset.round, 'r1');
  elements.chat.value = 'other';
  elements.chat.onchange();
  elements.search.value = '.PNG';
  elements.search.oninput();
  const list = elements.ol;
  assert.equal(list.children.length, 1);
  assert.equal(Number(list.querySelector('.number').textContent), 2);
  const toggle = list.querySelector('.changes');
  const note = list.querySelector('.note');
  assert.equal(note.hidden, true);
  list.querySelector('.show-note').onclick();
  assert.equal(note.textContent, data.rounds[1].note);
  assert.equal(note.hidden, false);
  const previousCalls = calls.length;
  notify({theme: 'light'});
  assert.equal(theme.theme, 'light');
  assert.equal(properties.size, 0);
  assert.equal(note.hidden, false);
  notify({styles: {variables: {'--color-text-secondary': '#404040'}}});
  assert.equal(properties.get('--muted'), '#404040');
  notify({locale: 'zh-CN'});
  assert.equal(theme.theme, 'light');
  assert.equal(elements.chat.value, 'other');
  assert.equal(elements.search.value, '.PNG');
  assert.equal(list.querySelector('.changes'), toggle);
  assert.equal(toggle.getAttribute('aria-expanded'), 'true');
  const files = list.querySelector('ul');
  assert.equal(files.hidden, false);
  assert.equal(files.children.length, 1);
  assert.equal(files.querySelector('code').textContent, image);
  assert.equal(calls.length, previousCalls);
  await files.querySelector('button').onclick();
  assert.deepEqual(calls.at(-1), {name: 'open_round', arguments: {round_id: 'r2', path: image}});
  await list.querySelector('.title').onclick();
  assert.deepEqual(calls.at(-1), {name: 'open_round', arguments: {round_id: 'r2'}});
  await list.querySelector('.meta').querySelector('.source').onclick();
  assert.deepEqual(calls.at(-1), {name: 'open_chat', arguments: {round_id: 'r2'}});
  const arrow = list.querySelector('.disclose');
  assert.equal(arrow.getAttribute('aria-expanded'), 'true');
  arrow.onclick();
  assert.equal(toggle.getAttribute('aria-expanded'), 'false');
  notify({theme: 'dark'});
  assert.equal(theme.theme, 'dark');
  assert.equal(files.hidden, true);
  toggle.onclick();
  assert.equal(arrow.getAttribute('aria-expanded'), 'true');
  assert.equal(files.hidden, false);
});

test('聊天筛选后首个可见轮次仍标记当天日期', async () => {
  const {elements, data} = await mount();
  const today = new Date();
  const yesterday = new Date(today);
  yesterday.setDate(today.getDate() - 1);
  data.rounds = [row(1, 'main', {}), row(2, 'main', {}), row(3, 'other', {})];
  data.rounds[0].captured_at = yesterday.toISOString();
  data.rounds[1].captured_at = data.rounds[2].captured_at = today.toISOString();
  await elements.refresh.onclick();
  const days = () => elements.ol.children.map(item => item.dataset.day);
  assert.deepEqual(days(), ['今天', undefined, '昨天']);
  elements.chat.value = 'current';
  elements.chat.onchange();
  assert.deepEqual(days(), ['今天', '昨天']);
  elements.chat.value = '';
  elements.chat.onchange();
  assert.deepEqual(days(), ['今天', undefined, '昨天']);
});

test('浅色启动、暂停恢复、自动刷新、切换同名工程', async () => {
  const {data, calls, elements, document, poll} = await mount('light');
  assert.equal(document.documentElement.dataset.theme, 'light');
  data.enabled = true;
  data.rounds = [row(3, 'main', {'说明.md': '新增'})];
  data.skipped = {'large.bin': '超过 50 MB'};
  poll();
  await tick();
  assert.equal(elements.ol.children.length, 1);
  assert.equal(elements.skipped.hidden, false);
  elements.skipped.open = true;
  elements.skipped.ontoggle();
  assert.match(elements['skipped-list'].textContent, /large.bin/);
  for (const [action, label] of [['pause', /暂停/], ['resume', /恢复/]]) {
    assert.match(elements.pause.getAttribute('aria-label'), label);
    await elements.pause.onclick();
    assert.deepEqual(calls.at(-2), {name: 'recording', arguments: {action, context: 'one:main'}});
  }
  elements.search.value = '说明';
  elements.search.oninput();
  data.project_id = 'two';
  data.rounds = [];
  await elements.refresh.onclick();
  assert.equal(elements.search.value, '');
  assert.equal(elements.ol.children.length, 0);
  assert.equal(elements.filters.hidden, true);
});

function cells(map, path) {
  const line = map.querySelector('tbody').children.find(tr => tr.querySelector('.cell').dataset.path === path);
  return line.children.slice(1).map(td => td.querySelector('button'));
}

test('删除超限文件后保留当时的未留存提示，其他文件仍能比较', async () => {
  const {elements:e, data} = await mount('light');
  const path = '原图/航迹.tif';
  const reason = 'A 页仅记录信息 · 未保存原文（单文件超限，10000000000 字节）。';
  data.rounds = [{...row(2, 'main', {[path]:'删除'}), content_limits:{[path]:reason}}];
  data.skipped = {};
  await e.refresh.onclick();
  const f = e.ol.querySelector('.file');
  assert.ok(f.textContent.includes('仅记录信息 · 未保存原文'));
  assert.ok(f.getAttribute('aria-label').includes('变更前仅记录信息'));
  e['map-view'].onclick();
  assert.equal(e.map.querySelector('.map-limit').textContent,reason.replace('A 页','变更前'));
  assert.ok(e.map.querySelector('.map-open').textContent.includes('轮信息'));
  data.rounds[0].content_limits = {};
  await e.refresh.onclick();
  assert.ok(!e.map.querySelector('.map-limit'));
  assert.ok(e.map.querySelector('.map-open').textContent.includes('轮差异'));
});

test('文件地图按相对路径和真实范围判定初始、未变、未记录，方向键移动选择', async () => {
  const {elements: e, data, calls, document, notify} = await mount('light');
  const untrusted = '前稿/<img src=x>.md';
  const nested = '后稿/<img src=x>.md';
  data.rounds = [
    {...row(1, 'main', {}), status: 'initial', initial_paths: [untrusted]},
    row(2, 'main', {constructor: '新增'}),
    row(3, 'other', {[nested]: '新增'}),
    row(4, 'main', {[untrusted]: '删除'}),
    row(5, 'main', {[nested]: '修改', [untrusted]: '新增'})
  ];
  data.unchanged_ranges = {[untrusted]: [[2,3]], [nested]: [[4,4]]};
  await e.refresh.onclick();
  assert.ok(e.map.hidden && !e.ol.hidden);
  const list = e.ol.querySelector('ul');
  assert.ok(!list.hidden);
  await list.children[1].querySelector('button').onclick();
  assert.equal(calls.at(-1).arguments.path, untrusted);
  e['map-view'].onclick();
  assert.ok(!e.map.hidden && e.ol.hidden);
  assert.equal(e['map-view'].getAttribute('aria-pressed'), 'true');
  assert.ok(e.map.querySelector('tbody').textContent.includes(untrusted));
  assert.equal(e.map.querySelector('img'), undefined);
  const old = cells(e.map, untrusted);
  assert.deepEqual(old.map(c => c.dataset.kind), ['初始', '未变', '未变', '删除', '新增']);
  assert.deepEqual(cells(e.map, nested).map(c => c.dataset.kind), ['未记录', '未记录', '新增', '未变', '修改']);
  assert.equal(cells(e.map, 'constructor')[4].dataset.kind, '未记录');
  assert.equal(old[4].getAttribute('aria-pressed'), 'true');
  old[4].onkeydown({key:'ArrowLeft', preventDefault() {}});
  assert.equal(document.activeElement, old[3]);
  assert.equal(old[3].tabIndex, 0);
  assert.equal(old[4].tabIndex, -1);
  notify({theme:'dark'});
  await e.map.querySelector('.map-open').onclick();
  assert.deepEqual(calls.at(-1), {name:'open_round', arguments:{round_id:'r4', path:untrusted}});
  old[2].onclick();
  assert.match(e.map.querySelector('.map-hint').textContent, /未变/);
  assert.equal(e.map.querySelector('.map-open'), undefined);
  old[0].onclick();
  assert.match(e.map.querySelector('.map-hint').textContent, /初始/);
  assert.equal(e.map.querySelector('.history').children.length, 2);
});

test('从地图跨页打开历史差异，切回时间线保留轮次与文件，筛选后保留原编号', async () => {
  const {elements: e, data, calls} = await mount();
  const path = '目录/'.repeat(45) + '报告.md';
  data.rounds = Array.from({length:9}, (_, i) => row(i + 1, i === 4 ? 'other' : 'main', {}));
  data.rounds[1].changes = {'附录.md': '修改', [path]: '新增'};
  data.rounds[4].changes = {[path]:'修改'};
  data.rounds[8].changes = {[path]:'删除'};
  await e.refresh.onclick();
  e['map-view'].onclick();
  const numbers = () => cells(e.map,path).map(c => c.dataset.number);
  assert.deepEqual(numbers(), ['5','6','7','8','9']);
  assert.ok(e.map.querySelector('.selected-path').textContent.includes(path));
  assert.equal(e.map.querySelector('.history').children.length, 3);
  await e.map.querySelector('.history').children[2].onclick();
  assert.deepEqual(calls.at(-1), {name:'open_round', arguments:{round_id:'r2', path}});
  assert.deepEqual(numbers(), ['1','2','3','4']);
  e['timeline-view'].onclick();
  const target = e.ol.children.find(li => li.dataset.round === 'r2').querySelector('ul');
  assert.ok(!target.hidden);
  assert.equal(target.children[1].querySelector('button').getAttribute('aria-current'),'true');
  e['map-view'].onclick();
  const arrows = () => e.map.querySelector('.map-heading').children.filter(node => node.tag === 'button');
  arrows()[1].onclick();
  assert.deepEqual(numbers(), ['5','6','7','8','9']);
  arrows()[0].onclick();
  assert.deepEqual(numbers(), ['1','2','3','4']);
  e.search.value = '报告.MD';
  e.search.oninput();
  e.chat.value = 'other';
  e.chat.onchange();
  assert.deepEqual(numbers(), ['5']);
  assert.equal(e.map.querySelector('.history').children.length, 1);
  e['timeline-view'].onclick();
  assert.equal(e.chat.value, 'other');
  assert.equal(e.search.value, '报告.MD');
  assert.equal(e.ol.children[0].dataset.round, 'r5');
  e['map-view'].onclick();
  e.search.value = '不存在';
  e.search.oninput();
  assert.equal(e.map.children.length, 0);
  assert.match(e.empty.textContent, /没有匹配/);
  data.project_id = 'unrelated';
  data.rounds = [];
  await e.refresh.onclick();
  assert.ok(e.views.hidden && e.map.hidden && !e.ol.hidden);
  assert.equal(e.map.children.length, 0);
});

test('刷新后轮次翻页，保留所选交点和错误反馈，清空后回到时间线', async () => {
  const p = await mount();
  const {elements: e, data} = p;
  data.rounds = Array.from({length:5}, (_, i) => row(i + 1, 'main', {'日志.md':'修改'}));
  await e.refresh.onclick();
  e['map-view'].onclick();
  cells(e.map, '日志.md')[0].onclick();
  p.windowReply = {isError:true, content:[{type:'text', text:'未收到窗口确认'}]};
  await e.map.querySelector('.map-open').onclick();
  data.rounds.push(row(6,'main',{'新文件.md':'新增'}));
  p.poll();
  await tick();
  assert.equal(cells(e.map, '日志.md')[0].dataset.number, '1');
  assert.equal(cells(e.map, '日志.md')[0].getAttribute('aria-pressed'), 'true');
  assert.equal(e.message.textContent, '未收到窗口确认');
  data.rounds = [];
  await e.refresh.onclick();
  assert.ok(e.views.hidden && e.map.hidden && !e.ol.hidden);
  assert.equal(e.map.children.length, 0);
});

test('两种工具按来源和对话交叉筛选，不重编轮次，地图仍打开当轮原路径', async () => {
  const {elements: e, calls, data} = await mount('light');
  const filter = e['tool-filter'];
  const path = '文稿/原文.txt';
  const ag = 'antigravity:00000000-0000-4000-8000-000000000103';
  data.rounds = [
    {...row(1, 'main', {[path]:'新增'}),tool:'codex'},
    {...row(2, ag, {[path]:'修改'}),tool:'antigravity'},
    {...row(3, '', {'其他/原文.txt':'新增'}),tool:null}
  ];
  await e.refresh.onclick();
  assert.equal(e.ol.children.length,3);
  filter.value = 'antigravity';
  filter.onchange();
  assert.equal(e.ol.children.length,1);
  assert.match(e.ol.querySelector('.source').textContent,/Antigravity/);
  assert.equal(e.ol.querySelector('.source').tag,'span');
  e.search.value = '文稿/';
  e.search.oninput();
  e['map-view'].onclick();
  assert.deepEqual(cells(e.map,path).map(b=>b.dataset.number),['2']);
  await e.map.querySelector('.history').children[0].onclick();
  assert.deepEqual(calls.at(-1),{name:'open_round',arguments:{round_id:'r2',path}});
  e.chat.value = 'current';
  e.chat.onchange();
  assert.ok(!e.map.querySelector('tbody'));
  filter.value = 'codex';
  filter.onchange();
  assert.deepEqual(cells(e.map,path).map(b=>b.dataset.number),['1']);
  e['timeline-view'].onclick();
  assert.match(e.ol.querySelector('.source').textContent,/Codex.*当前聊天/);
  data.project_id = 'new';
  await e.refresh.onclick();
  assert.equal(filter.value,'');
  assert.equal(e.chat.value,'');
});

test('等待目录可打开只读历史，取得目录后先读历史，补齐会话标识时保留筛选', async () => {
  const p = await mount('light', {}, true);
  const {elements: e, calls, data} = p;
  assert.ok(!e['browse-history'].hidden);
  await e['browse-history'].onclick();
  assert.deepEqual(calls.at(-1), {name:'browse_history', arguments:{}});
  assert.ok(e.recording.hidden);
  p.waiting = false;
  Object.assign(data, {enabled:true,session_id:'',awaiting_session:true,rounds:[row(1,'old',{'潮汐.md':'新增'})]});
  p.poll();
  await tick();
  assert.ok(e['browse-history'].hidden && !e.filters.hidden && e.pause.hidden && e['stop-recording'].hidden);
  assert.ok(p.delay <= 3000);
  assert.match(e.state.textContent, /等待聊天标识/);
  e.search.value = '潮汐';
  e.search.oninput();
  Object.assign(data, {session_id:'new',awaiting_session:false});
  p.poll();
  await tick();
  assert.ok(!e.pause.hidden && !e['stop-recording'].hidden);
  assert.equal(e.search.value,'潮汐');
});

test('编辑轮次按稳定标识保存，地图同步，冲突不关闭，取消和仅浏览不写入', async () => {
  const p = await mount('dark');
  const {elements:e, data, calls} = p;
  const dialog = e['name-dialog'], field = e['name-field'];
  const submit = () => e['name-form'].onsubmit({preventDefault() {}});
  const edit = () => e.ol.querySelector('.rename').onclick();
  const original = '修改 潮汐时间.md';
  data.rounds = [{...row(1, 'main', { '潮汐时间.md': '修改' }), name: '确认',
    display_title: original, suggested_title: original, manual_title: ''}];
  await e.refresh.onclick();
  assert.equal(e.ol.querySelector('strong').textContent, original);
  edit();
  assert.equal(field.value, original);
  assert.ok(e['name-default'].hidden);
  field.value = '时'.repeat(41);
  await submit();
  assert.match(e['name-error'].textContent, /40/);
  e['name-cancel'].onclick();
  assert.ok(!dialog.open && !calls.some(c => c.name === 'rename_round'));
  edit();
  field.value = '　十二月潮汐 <A>　';
  p.renameError = '标题已变更';
  await submit();
  assert.ok(dialog.open);
  assert.match(e['name-error'].textContent, /变更/);
  p.renameError = null;
  await submit();
  assert.deepEqual(calls.filter(c=>c.name==='rename_round').at(-1).arguments,
    {round_id:'r1', name:'十二月潮汐 <A>', previous:'', context:'one:main'});
  assert.ok(!dialog.open);
  e['map-view'].onclick();
  assert.match(e.map.textContent, /十二月潮汐 <A>/);
  e['timeline-view'].onclick();
  edit();
  assert.equal(field.value,'十二月潮汐 <A>');
  await e['name-default'].onclick();
  assert.equal(e.ol.querySelector('strong').textContent, original);
  edit();
  data.project_id='two';
  await e.refresh.onclick();
  assert.ok(!dialog.open);
  data.awaiting_session=true;
  await e.refresh.onclick();
  assert.equal(e.ol.querySelector('.rename'), undefined);
});

test('手动刷新取代在途读取，忽略迟到旧工程，重显和上下文变化复核目录', async () => {
  const p = await mount('light');
  const {elements:e, data, calls}=p;
  assert.deepEqual(calls[0],{name:'current_rounds',arguments:{refresh:true}});
  p.holdRead=true;
  p.poll();
  const late=p.finishRead;
  p.holdRead=false;
  Object.assign(data,{project:'第二个工程',project_id:'two',session_id:'new'});
  await e.refresh.onclick();
  assert.equal(e.project.textContent,'第二个工程');
  assert.equal(calls.at(-1).arguments.refresh,true);
  data.project='旧响应';
  late();
  await tick();
  assert.equal(e.project.textContent,'第二个工程');
  assert.equal(p.timers.size,0);
  for (const trigger of [
    ()=>p.notify({toolInfo:{id:'entry'}}),
    ()=>p.receive({method:'ui/notifications/tool-input',params:{arguments:{}}}),
    ()=>p.document.onvisibilitychange(),
    ()=>p.window.onpageshow({persisted:true})
  ]) {
    data.project='第'+calls.length+'个工程';
    trigger();
    await tick();
    assert.equal(e.project.textContent,data.project);
    assert.deepEqual(calls.at(-1),{name:'current_rounds',arguments:{refresh:true}});
  }
});

test('等待工程时不重复引导开启，目录回执快速复查，旧会话先只读显示，确认后继承选择', async () => {
  const p=await mount('dark',{},true);
  const {elements:e,data,calls}=p;
  assert.ok(!e['chat-option'].open && !e['browse-history'].hidden);
  e['browse-history'].hidden=true;
  await e.refresh.onclick();
  assert.ok(!e['browse-history'].hidden);
  p.waiting=false;
  data.waiting_for_project=data.checking_roots=true;
  await e.refresh.onclick();
  assert.ok(p.delay<500);
  delete data.checking_roots;
  delete data.waiting_for_project;
  Object.assign(data,{enabled:true,session_id:'',historical_session:true,awaiting_session:true,
    rounds:[{...row(1,'old',{'潮汐.md':'新增'}),manual_title:''}]});
  p.poll();
  await tick();
  assert.deepEqual(calls.at(-1).arguments,{});
  assert.match(e.state.textContent,/只读/);
  assert.match(e.warning.textContent,/聊天/);
  assert.ok(e.pause.hidden && e['stop-recording'].hidden && !e.ol.querySelector('.rename'));
  e['map-view'].onclick();
  assert.ok(!e.map.hidden);
  e.search.value='潮汐';
  e.search.oninput();
  Object.assign(data,{session_id:'confirmed',historical_session:false,awaiting_session:false});
  p.poll();
  await tick();
  assert.equal(e.search.value,'潮汐');
  assert.ok(!e.map.hidden && !e.pause.hidden && !e['stop-recording'].hidden);
  assert.ok(calls.every(c=>c.name==='current_rounds'));
});

test('切工程时放弃等待读取的操作，已发出的操作只执行一次再复查', async () => {
  const p=await mount('light');
  const {elements:e, data, calls}=p;
  p.holdRead=true;
  p.poll();
  const pending=e['start-recording'].onclick();
  p.holdRead=false;
  Object.assign(data,{project:'乙',project_id:'two',session_id:'second'});
  p.notify({toolInfo:{id:'two'}});
  await pending;
  await tick();
  assert.equal(e.project.textContent,'乙');
  assert.ok(calls.every(c=>c.name==='current_rounds'));
  p.finishRead();
  p.holdAction=true;
  const started=e['start-recording'].onclick();
  assert.equal(calls.at(-1).arguments.context,'two:second');
  Object.assign(data,{project:'丙',project_id:'three',session_id:'third'});
  p.notify({toolInfo:{id:'three'}});
  await e.refresh.onclick();
  p.finishAction();
  await started;
  await tick();
  assert.equal(e.project.textContent,'丙');
  assert.equal(calls.filter(c=>c.name==='recording').length,1);
  assert.deepEqual(calls.at(-1),{name:'current_rounds',arguments:{refresh:true}});
  assert.ok(!p.document.documentElement.dataset.rechecking && !p.timers.size);
});

test('宿主回复目录较慢时只查询进度，手动刷新才替换未完成的请求', async () => {
  const p=await mount('light',{},true);
  const {elements:e,data,calls}=p;
  p.waiting=false;
  data.waiting_for_project=data.checking_roots=true;
  await e.refresh.onclick();
  const first=calls.length;
  for(let i=0;i<6;i++) {
    p.poll();
    await tick();
  }
  assert.ok(calls.slice(first).every(c=>!c.arguments.refresh));
  assert.ok(!e['browse-history'].hidden && p.delay===2500);
  await e.refresh.onclick();
  assert.ok(calls.at(-1).arguments.refresh && p.delay<500);
  delete data.waiting_for_project;
  delete data.checking_roots;
  p.poll();
  await tick();
  assert.equal(e.project.textContent,data.project);
});

test('未取得工程也可切换界面，等待页不发消息，目录迟到后继续使用已保存的语言', async () => {
  const p = await mount('dark',{},true);
  const {elements:e, calls, data} = p;
  await e.language.onclick();
  assert.equal(p.document.documentElement.lang, 'en');
  assert.equal(e.project.textContent, 'File Time Machine');
  assert.match(e.waiting.textContent, /Start a chat/);
  assert.deepEqual(calls.filter(c=>c.name!=='current_rounds'), [{name:'set_ui_language',arguments:{language:'en'}}]);
  assert.ok(e.recording.hidden && !e['browse-history'].hidden);
  p.waiting = false;
  Object.assign(data,{project:'文件时光机',enabled:true,paused:true,rounds:[row(1,'main',{'路径/文件名.txt':'新增'})]});
  p.poll();
  await tick();
  assert.equal(e.project.textContent,'文件时光机');
  assert.match(e.state.textContent,/paused/i);
  assert.equal(e.ol.querySelector('strong').textContent,'任务 1');
  assert.ok(!calls.some(c=>c.name==='recording'));
  data.ui_language='zh-CN';
  p.window.onfocus();
  await tick();
  assert.match(e.state.textContent,/暂停/);
  assert.equal(e.language.title,'Switch to English');
});

test('界面词条同名的工程、文件、任务与改名不参与翻译，地图保留筛选和真实打开参数', async () => {
  const p=await mount('light');
  const {elements:e, data, calls}=p;
  const file='新增/文件时光机.md';
  data.project='删除';
  data.rounds=[
    {...row(1,'main',{[file]:'新增'}),tool:'codex',display_title:'Added 文件时光机.md'},
    {...row(2,'antigravity:qa',{[file]:'修改'}),tool:'antigravity',display_title:'修改',manual_title:'修改'}
  ];
  await e.refresh.onclick();
  assert.match(e.ol.textContent,/Added 文件时光机.md/);
  e['tool-filter'].value='antigravity';
  e['tool-filter'].onchange();
  e.search.value='文件时光机';
  e.search.oninput();
  e['map-view'].onclick();
  await e.language.onclick();
  assert.equal(e.project.textContent,'删除');
  assert.equal(e.search.value,'文件时光机');
  assert.equal(e['tool-filter'].value,'antigravity');
  assert.ok(!e.map.hidden);
  assert.deepEqual(cells(e.map,file).map(c=>c.dataset.number),['2']);
  assert.match(e.map.querySelector('.history').textContent,/Modified.*修改/);
  await e.map.querySelector('.history').children[0].onclick();
  assert.deepEqual(calls.at(-1), {name:'open_round',arguments:{round_id:'r2',path:file}});
  e['timeline-view'].onclick();
  assert.equal(e.ol.querySelector('strong').textContent,'修改');
  assert.ok(!calls.some(c=>c.name==='rename_round'));
});

test('宿主读取失败也能翻译界面，未识别的诊断逐字保留，写入错误不伪装切换成功', async () => {
  const p=await mount('dark');
  const {elements:e,data}=p;
  p.languageError='无法保存界面语言，请检查应用偏好文件。';
  await e.language.onclick();
  assert.equal(e.message.textContent,p.languageError);
  assert.ok(p.document.documentElement.lang!=='en');
  p.readError='磁盘「修改」异常 E41';
  data.ui_language='en';
  await e.refresh.onclick();
  assert.equal(e.message.textContent,p.readError);
  assert.match(e.project.textContent,/project/i);
  p.readError='当前对话挂载了多个目录。请在 Antigravity 中打开仅含目标目录的项目。未采集任何文件。';
  await e.refresh.onclick();
  assert.match(e.message.textContent,/Multiple folders/);
  assert.ok(e.recording.hidden);
});

test('迟到的旧读取不能覆盖刚保存的语言，编辑草稿与停止确认期间保持原语言', async () => {
  const p=await mount('dark');
  const {elements:e,data}=p;
  Object.assign(data,{enabled:true,ui_language:'zh-CN',rounds:[{...row(1,'main',{'A.txt':'新增'}),manual_title:''}]});
  await e.refresh.onclick();
  p.holdRead=true;
  const slow=e.refresh.onclick();
  const old=JSON.parse(JSON.stringify(data));
  await e.language.onclick();
  p.holdRead=false;
  p.finishRead(old);
  await slow;
  assert.equal(p.document.documentElement.lang,'en');
  e.ol.querySelector('.rename').onclick();
  e['name-field'].value='草稿不丢失';
  data.ui_language='zh-CN';
  await e.refresh.onclick();
  assert.equal(e['name-field'].value,'草稿不丢失');
  assert.equal(p.document.documentElement.lang,'en');
  e['name-cancel'].onclick();
  await e.refresh.onclick();
  assert.equal(p.document.documentElement.lang,'zh-CN');
  e['stop-recording'].onclick();
  data.ui_language='en';
  await e.refresh.onclick();
  assert.equal(p.document.documentElement.lang,'zh-CN');
  e['cancel-stop'].onclick();
  await tick();
  assert.equal(p.document.documentElement.lang,'en');
  assert.ok(!p.calls.some(c=>c.name==='recording'||c.name==='rename_round'));
});

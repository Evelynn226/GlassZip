'use strict';
const $ = (id) => document.getElementById(id),
  $$ = (q) => [...document.querySelectorAll(q)];
const formatIcons = /*FORMAT_ICONS*/ {};
const paths = {
  down: 'm6 9 6 6 6-6',
  trash: 'M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15M10 10v7m4-7v7',
  list: 'M4 5h1M4 12h1M4 19h1M9 5h11M9 12h11M9 19h11',
  grid: 'M3 3h7v7H3ZM14 3h7v7h-7ZM3 14h7v7H3ZM14 14h7v7h-7Z',
  folder:
    'M3 7V5a2 2 0 0 1 2-2h5l3 3h7a2 2 0 0 1 2 2v3M2 10h20l-2 9a2 2 0 0 1-2 1H5a2 2 0 0 1-2-2Z',
  settings:
    'M10 2h4l.7 2.5 2.1 1.2 2.6-.6 2 3.5-1.8 2v2.8l1.8 2-2 3.5-2.6-.6-2.1 1.2L14 22h-4l-.7-2.5-2.1-1.2-2.6.6-2-3.5 1.8-2v-2.8l-1.8-2 2-3.5 2.6.6 2.1-1.2ZM15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 0 1 7 0',
  min: 'M4 12h16',
  max: 'M5 5h14v14H5Z',
  close: 'm5 5 14 14M19 5 5 19',
  plus: 'M4 12h16M12 4v16',
  clock: 'M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0M12 6v6l4 2',
  history: 'M3 11a9 9 0 1 1 2 7M3 5v6h6M12 7v5l3 2',
  home: 'm3 10 9-8 9 8v10a1 1 0 0 1-1 1h-5v-7H9v7H4a1 1 0 0 1-1-1Z',
  spark: 'M13 2 4 14h7l-1 8 10-13h-8Z',
  extract: 'M4 14v5a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-5M12 3v12m-5-5 5 5 5-5',
  up: 'M12 20V4M5 11l7-7 7 7',
  left: 'm15 5-7 7 7 7',
  right: 'm9 5 7 7-7 7',
  search: 'M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6',
  archive: 'M3 3h18v5H3ZM5 8v12h14V8M10 12h4',
  lock: 'M5 10h14v11H5ZM8 10V7a4 4 0 1 1 8 0v3m-4 4v3',
  file: 'M5 3h9l5 5v13H5ZM14 3v6h5',
  image: 'M3 4h18v16H3ZM3 17l5-5 4 4 3-3 6 5M16 9a1 1 0 1 1-2 0 1 1 0 0 1 2 0',
  check: 'M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0m-13 0 3 3 5-6',
  arrow: 'M6 18 18 6M7 6h11v11',
};
function icon(name) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  const p = document.createElementNS(svg.namespaceURI, 'path');
  p.setAttribute('d', paths[name]);
  svg.append(p);
  Object.entries({
    viewBox: '0 0 24 24',
    fill: 'none',
    stroke: 'currentColor',
    'stroke-width': 1.8,
    'stroke-linejoin': 'round',
    'stroke-linecap': 'round',
    'data-icon': name,
  }).forEach(([k, v]) => svg.setAttribute(k, v));
  return svg;
}
$$('[data-i]').forEach((i) => i.replaceWith(icon(i.dataset.i)));
function el(tag, cls = '', str = '') {
  const n = document.createElement(tag);
  n.className = cls;
  n.textContent = str;
  return n;
}
const base = (p) => p.split(/[\\/]/).pop(),
  parent = (p) => p.slice(0, p.length - base(p).length);
const send = (op, params = {}) => window.ipc?.postMessage(JSON.stringify({ op, ...params }));
const click = (id, f) => ($(id).onclick = f);
const text = (id, s) => ($(id).textContent = s);
const show = (id, on = true) => ($(id).hidden = !on);
const imageRE = /\.(png|jpe?g|webp|ico|gif|bmp)$/i;
function bytes(n) {
  let u = 0;
  while (n >= 1024 && u < 4) {
    u++;
    n /= 1024;
  }
  return (u ? n.toFixed(1) : n) + ' ' + ['B', 'KB', 'MB', 'GB', 'TB'][u];
}
const textRE =
  /(?:^|\/)(?:readme|license|changelog|makefile|dockerfile|authors|notice)$|\.(?:txt|text|md|markdown|mdx|rst|log|jsonc?|jsonl|xml|ya?ml|toml|ini|conf|cfg|csv|tsv|sql|html?|css|scss|js|ts|jsx|tsx|vue|py|rs|go|java|c|cpp|h|hpp|cs|bat|cmd|sh|ps1|env|properties|srt|vtt|tex|docx|odt)$/i;
const canPreview = (f) => !!f && !f.dir && (imageRE.test(f.path) || textRE.test(f.path));
let current = '',
  systemDark = matchMedia('(prefers-color-scheme: dark)').matches;
let notice;
function toast(msg) {
  text('toast', msg);
  show('toast');
  clearTimeout(notice);
  notice = setTimeout(() => show('toast', false), 3100);
}
function empty(title, sub = '') {
  const e = el('div', 'empty');
  e.append(icon('history'), el('span', '', title), el('small', '', sub));
  return e;
}

let modal = '',
  busy = null,
  archive = null,
  secret = '',
  folder = '',
  files = [],
  selected = new Set(),
  sortKey = 'name',
  asc = true;
let sources = [],
  result,
  photo = '',
  zoom = 0,
  retry,
  afterError = '',
  quitAfter = false;
let compact = false;
const layers = [];
const nestedRE = /\.(7z|rar|zip|tar|gz|xz|bz2|zst|(?:7z|zip)\.\d{3,8})$/i;
function discardChild() {
  send('trimLayers', {depth:layers.length});
}
function rootPath() {
  return layers[0]?.archive.path || archive?.path;
}
function childKey(item) {
  return (archive.key || archive.path) + '|' + item;
}
function titlePath() {
  const title = [...layers.map(s=>base(s.archive.path)),base(archive.path)].join('  ›  ');
  text('archiveName', layers.length ? '↰  ' + base(archive.path) : title);
  $('archiveName').title = layers.length ? title + '　·　点击返回外层' : archive.path;
  $('archiveName').classList.toggle('nested', !!layers.length);
  show('smartDelete', !layers.length);
  show('deleteHint', !layers.length);
}
function parentArchive() {
  if (busy || modal || !layers.length) return;
  const prev = layers.pop();
  resetThumbnails();
  archive = prev.archive;
  secret = prev.secret;
  backStack.splice(0,backStack.length,...prev.back);
  forwardStack.splice(0,forwardStack.length,...prev.forward);
  discardChild();
  titlePath();
  navigateTo(prev.place);
}
click('archiveName',parentArchive);
function openChild(f) {
  if (layers.length >= 8) return toast('最多打开 8 层内嵌压缩包');
  task({op:'nested',path:archive.path,item:f.path,password:secret});
}
function panel(name = '') {
  if (compact && modal !== name) send('panelSize',{panel:name});
  if (modal !== name) vaultSeq++;
  if (modal === 'prefs' && name !== 'prefs') clearEdit();
  if (modal === 'password' && name !== 'password') $('pass').value = '';

  smartMenu(false);
  show('skipOne', name === 'password' && !!batch);
  modal = name;
  show('overlay', !!name);
  for (const n of $('overlay').children) n.hidden = n.id !== name;
  $('home').inert = $('browser').inert = !!name;
  $('brand').disabled = $('settings').disabled = !!name;
}
function dismiss() {
  if (modal === 'busy') return;
  if (modal === 'error') {
    panel(afterError);
    afterError = '';
    if (quitAfter && !modal) send('close');
    else if (archive && !modal) drawRows();
    return;
  }
  if (modal === 'prefs') apply(true);
  if (modal === 'preview') {
    $('photo').removeAttribute('src');
    text('document', '');
    photo = '';
  }
  if (modal === 'password') {
    if (retry?.child) discardChild();
    $('pass').value = '';
    retry = null;
    batch = null;
  }
  if (modal === 'multi') multiPaths = [];
  if (modal === 'pack' || modal === 'saved') {
    $('p1').value = $('p2').value = '';
    sources = [];
  }
  panel();
  if (archive && current) $('rows').focus({ preventScroll: true });
  if (archive) drawRows();
  if (quitAfter) send('close');
}
$$('.dismiss').forEach((b) => (b.onclick = dismiss));
click('errorBack', dismiss);
$('bar').onmousedown = (e) => {
  if (e.button === 0 && !e.target.closest('button')) send(e.detail === 2 ? 'max' : 'drag');
};
$$('[data-win]').forEach((b) => (b.onclick = () => send(b.dataset.win)));
for (const dir of ['n', 's', 'w', 'e', 'ne', 'nw', 'se', 'sw']) {
  const n = el('div', 'edge');
  n.style.cssText =
    'cursor:' +
    dir +
    '-resize;' +
    (dir.includes('n')
      ? 'top:0;height:5px;'
      : dir.includes('s')
        ? 'bottom:0;height:5px;'
        : 'top:5px;bottom:5px;') +
    (dir.includes('w')
      ? 'left:0;width:5px;'
      : dir.includes('e')
        ? 'right:0;width:5px;'
        : 'left:5px;right:5px;');
  n.onmousedown = (e) => {
    if (!e.button) send('resize', { dir });
  };
  document.body.append(n);
}
function home() {
  if (modal) return;
  smartMenu(false);
  show('home');
  show('browser', false);
  resetThumbnails();
  endGesture();
  backStack.length = forwardStack.length = 0;
  layers.length = 0;
  discardChild();
  archive = null;
  secret = '';
  selected.clear();
  files = [];
  $('rows').replaceChildren();
  quitAfter = false;
}
click('brand', home);
click('homeBtn', home);
function archiveIcon(ext) {
  if (!Object.hasOwn(formatIcons, ext)) return icon('archive');
  const img = el('img', 'format-icon');
  img.src = 'data:image/png;base64,' + formatIcons[ext];
  img.alt = ext.toUpperCase();
  img.draggable = false;
  return img;
}
function recent(list) {
  const host = $('recent');
  host.replaceChildren();
  show('clear', !!list?.length);
  if (!list?.length) {
    host.append(empty('还没有打开过压缩包', '打开后，可在这里快速访问'));
    return;
  }
  for (const f of list) {
    const row = el('div', 'recent-row'),
      name = base(f.path),
      ext = name.split('.').pop().toLowerCase();
    const desc = el('div', 'filedesc'),
      remove = el('button', 'flat icon');
    row.title = f.path;
    row.tabIndex = 0;
    desc.append(el('strong', '', name), el('span', '', parent(f.path)));
    remove.title = '移除记录';
    remove.append(icon('close'));
    remove.onclick = (e) => {
      e.stopPropagation();
      send('recent', { path: f.path, remove: true });
    };
    row.onclick = () => openArchive(f.path);
    row.onkeydown = (e) => {
      if (e.key === 'Enter' && e.target === row) row.click();
    };
    row.append(
      archiveIcon(ext),
      desc,
      el('div', 'info', bytes(f.bytes)),
      el('div', 'info', new Date(f.time).toLocaleDateString('zh-CN')),
      remove,
    );
    host.append(row);
  }
}
click('clear', () => send('recent'));
const dialog = (kind) =>
  send('dialog', {
    kind,
    path: kind === 'output' ? $('output').value : rootPath() || pendingPath,
    format: $('format').value,
  });
let pendingPath = '';
click('open', () => dialog('open'));
click('create', () => pack([]));
click('files', () => dialog('files'));
click('dir', () => dialog('dir'));
click('browse', () => dialog('output'));
function task(params) {
  if (busy) return;
  stopThumbnail();
  busy = params;
  panel('busy');
  text(
    'jobTitle',
    { nested: '正在打开内层压缩包', list: '正在打开压缩包', pack: '正在压缩', preview: '正在读取预览', extract: '正在解压' }[
      params.op
    ],
  );
  text('jobPath', base(params.output || params.item || params.path));
  if (params.separate)
    text('jobTitle', '分别解压  ·  ' + (batch.index + 1) + ' / ' + batch.paths.length);
  if (params.smart) text('jobTitle', '智能解压');
  else if (params.quick) text('jobTitle','解压所选项目');
  if (params.tree) text('jobTitle', '多级解压');
  if (params.delete) text('jobTitle', '智能解压并删除');
  $('busy').classList.toggle('glassJob', !!(params.quick || params.delete || params.tree));
  $('progress').removeAttribute('value');
  text('percent', '正在准备…');
  $('cancel').disabled = false;
  send(params.op, params);
}
click('cancel', () => {
  send('cancel');
  $('cancel').disabled = true;
  text('percent', '正在取消…');
});
function openArchive(path) {
  task({ op: 'list', path, password: '' });
}
function extract(path, folder = null, items = []) {
  const smart = !folder;
  if (smart && layers.length) folder = parent(rootPath());
  task({ op:'extract', path, folder, items, command:compact, quick:smart, smart:smart && !items.length,
    password:archive?.path === path ? secret : '' });
}
function smartMenu(open) {
  show('smartMenu', open);
  $('smartMore').setAttribute('aria-expanded', String(open));
}
click('smartMore', () => smartMenu($('smartMenu').hidden));
for (const event of ['pointerdown', 'focusin'])
  document.addEventListener(event, (e) => {
    if (!$('smartGroup').contains(e.target)) smartMenu(false);
  });
function smartDelete(path) {
  task({
    op: 'extract',
    path,
    items: [],
    delete: true, command:compact,
    password: archive?.path === path ? secret : '',
  });
}
click('smartDelete', () => {
  if (!layers.length && !selected.size && archive) smartDelete(archive.path);
});
click('treeExtract', () => {
  smartMenu(false);
  if (archive && !selected.size) dialog('treeDest');
});
let multiPaths = [],
  batch = null;
function chooseArchives(paths) {
  if (paths.length === 1) return openArchive(paths[0]);
  multiPaths = paths;
  text('multiTitle', '已选择 ' + paths.length + ' 个文件');
  panel('multi');
}
function destination(paths) {
  multiPaths = paths;
  pendingPath = paths[0];
  send('dialog', { kind: 'batchDest', path: pendingPath });
}
click('separate', () => destination(multiPaths));
click('packMany', () => {
  pack(multiPaths);
  multiPaths = [];
});
function nextArchive(problem) {
  if (problem) batch.errors.push(base(batch.paths[batch.index]) + '　' + problem);
  batch.index++;
  if (batch.index < batch.paths.length) {
    task({
      op: 'extract',
      path: batch.paths[batch.index],
      folder: batch.folder,
      items: [],
      separate: true,
      password: '',
    });
    return;
  }
  const { paths, folder, errors } = batch;
  batch = null;
  if (errors.length) {
    afterError = '';
    text(
      'problem',
      '已解压 ' +
        (paths.length - errors.length) +
        ' 个，未完成 ' +
        errors.length +
        ' 个。\n' +
        folder +
        '\n\n' +
        errors.join('\n'),
    );
    panel('error');
  } else window.receive({ type: 'saved', path: folder, count: paths.length });
}
click('skipOne', () => {
  if (!batch) return;
  $('pass').value = '';
  retry = null;
  nextArchive('已跳过');
});
click('smart', () => extract(archive.path, null, [...selected]));
click('extract', () => {
  pendingPath = archive.path;
  dialog('dest');
});
click('unlock', () => {
  const value = $('pass').value;
  if (!value) return toast('请输入密码');
  $('pass').value = '';
  const prev = retry;
  retry = null;
  if (prev?.op === 'dragOut') {
    secret = value;
    panel();
    drawRows();
    toast('请重新拖动所选项目');
    return;
  }
  task({ ...prev, password: value, remember:$('remember').checked, saveKey:keyFor(prev),
    saveLabel:base(prev.path) });
});
function sort(k) {
  asc = k === sortKey ? !asc : true;
  sortKey = k;
  render();
}
$$('[data-sort]').forEach((b) => {
  b.dataset.label = b.textContent;
  b.onclick = () => sort(b.dataset.sort);
});
const backStack = [], forwardStack = [];
function locationSnapshot() {
  return { folder, query: $('query').value, top: $('rows').scrollTop, current };
}
function navigateTo(place) {
  folder = place.folder;
  $('query').value = place.query || '';
  render();
  if (place.top) {
    $('rows').scrollTop = place.top;
    drawRows();
  }
  current = place.current || '';
  highlight();
  $('rows').focus({ preventScroll: true });
}
function enter(f) {
  if (folder === f && !$('query').value) return;
  backStack.push(locationSnapshot());
  forwardStack.length = 0;
  navigateTo({folder:f});
}
function travel(from, to) {
  if (!archive || busy || modal || !from.length) return;
  to.push(locationSnapshot());
  navigateTo(from.pop());
}
click('navBack', () => backStack.length ? travel(backStack, forwardStack) : parentArchive());
click('forward', () => travel(forwardStack, backStack));
function up() {
  if (folder) enter(folder.split('/').slice(0, -1).join('/'));
  else parentArchive();
}
click('up', up);
$('query').oninput = render;
function updateSelection() {
  const count = selected.size;
  text(
    'stats',
    files.length +
      ' 个项目　·　' +
      (count ? '已选 ' + count + ' 项' : '压缩包 ' + bytes(archive.bytes)) +
      (prefs.spacePreview
        ? '　·　空白处框选，拖出以复制，空格预览'
        : '　·　空白处框选，拖出以复制，双击打开'),
  );
  $('smart').title = $('extract').title = count ? '仅解压所选项目' : '解压整个压缩包';
  $('treeExtract').disabled = !!count;
  $('smartDelete').disabled = !!count || !!layers.length;
  text(
    'deleteHint',
    count
      ? '请先取消选择。仅解压整个压缩包时可用。'
      : '整包解压成功后，永久删除原包及其分卷，不经过回收站。',
  );
}
function highlight() {
  for (const row of $('rows').querySelectorAll('.item')) {
    const path = row.dataset.path;
    row.classList.toggle('current', current === path);
    row.classList.toggle('selected', selected.has(path));
    row.setAttribute('aria-selected', String(selected.has(path)));
  }
  updateSelection();
}
function render() {
  endGesture();
  $('navBack').disabled = !backStack.length && !layers.length;
  $('forward').disabled = !forwardStack.length;
  const q = $('query').value.trim().toLowerCase(),
    prefix = folder ? folder + '/' : '';
  const rows = new Map();
  for (const f of archive.entries) {
    if (!f.path.startsWith(prefix)) continue;
    let tail = f.path.slice(prefix.length);
    if (!tail) continue;
    if (q && !tail.toLowerCase().includes(q)) continue;
    if (!q && tail.includes('/')) {
      const name = tail.split('/')[0],
        path = prefix + name;
      if (!rows.has(path))
        rows.set(path, { name, path, dir: true, size: 0, modified: '', method: '' });
    } else rows.set(f.path, { ...f, name: tail });
  }
  files = [...rows.values()].sort(
    (a, b) =>
      Number(b.dir) - Number(a.dir) ||
      (asc ? 1 : -1) *
        (sortKey === 'size'
          ? a.size - b.size
          : a[sortKey].localeCompare(b[sortKey], 'zh-CN', { numeric: true })),
  );
  for (const b of $$('[data-sort]'))
    b.textContent = b.dataset.label + (b.dataset.sort === sortKey ? (asc ? ' ↑' : ' ↓') : '');
  $('up').disabled = !folder && !layers.length;
  const host = $('crumb');
  host.replaceChildren();
  if (layers.length) {
    const back = el('button','flat','外层压缩包');
    back.onclick = parentArchive;
    host.append(back,icon('right'));
  }
  const parts = folder ? folder.split('/') : [];
  ['根目录', ...parts].forEach((part, i) => {
    const btn = el('button', 'flat', part);
    btn.onclick = () => enter(parts.slice(0, i).join('/'));
    if (i) host.append(icon('right'));
    host.append(btn);
  });
  host.scrollLeft = host.scrollWidth;
  selected.clear();
  current = '';
  $('rows').scrollTop = 0;
  drawRows();
  updateSelection();
}
const thumbs = new Map();
let queue = new Map(),
  loading = null,
  thumbId = 0,
  cacheSize = 0;
function stopThumbnail() {
  if (loading) send('stopThumbnail');
  loading = null;
}
function resetThumbnails() {
  stopThumbnail();
  queue.clear();
  thumbs.clear();
  cacheSize = 0;
}
function displayThumb(media, data) {
  const img = el('img', 'thumb');
  img.src = 'data:image/png;base64,' + data;
  img.alt = '';
  img.draggable = false;
  media.replaceChildren(img);
}
function pumpThumbnail() {
  if (busy || loading || !archive || !prefs.gridView || !queue.size) return;
  const item = queue.keys().next().value;
  loading = { item, id: ++thumbId };
  send('thumbnail', { ...loading, path: archive.path, password: secret });
}
function finishThumbnail({ id, data }) {
  if (!loading || loading.id !== id) return;
  const { item } = loading;
  loading = null;
  if (queue.has(item) && data) displayThumb(queue.get(item), data);
  queue.delete(item);
  thumbs.set(item, data || '');
  cacheSize += data?.length || 0;
  while (thumbs.size > 200 || cacheSize > 24 * 1024 * 1024) {
    const oldest = thumbs.keys().next().value;
    cacheSize -= thumbs.get(oldest).length;
    thumbs.delete(oldest);
  }
  pumpThumbnail();
}
function layout() {
  const size = prefs.tileSize;
  const columns = prefs.gridView
    ? Math.max(1, Math.floor(($('rows').clientWidth - 16) / (size + 30)))
    : 1;
  return { columns, height: prefs.gridView ? size + Math.ceil(2.5 * prefs.size) + 34 : 43 };
}
function changeView(grid, size) {
  const host = $('rows');
  const old = layout();
  const anchor = Math.floor(host.scrollTop / old.height) * old.columns;
  endGesture();
  prefs.gridView = grid;
  $('tileSize').value = size;
  apply(true);
  const { columns, height } = layout();
  host.scrollTop = Math.floor(anchor / columns) * height;
  drawRows();
}
click('viewList', () => changeView(false, prefs.tileSize));
click('viewGrid', () => changeView(true, prefs.tileSize));
click('smaller', () => changeView(true, prefs.tileSize - 12));
click('larger', () => changeView(true, prefs.tileSize + 12));
$('rows').onwheel = (e) => {
  if (!e.ctrlKey || !prefs.gridView) return;
  e.preventDefault();
  changeView(true, prefs.tileSize + (e.deltaY > 0 ? -12 : 12));
};
let pendingDrag = null;
function dragPassword(params) {
  retry = params;
  text(
    'passHint',
    params.password ? '密码不正确，请重新输入后再拖动。' : '文件已加密，输入密码后请重新拖动。',
  );
  promptPassword(params);
}
function startFileDrag(item) {
  if (busy || modal || !archive) return;
  const items = selected.has(item) ? [...selected] : [item];
  const params = { op: 'dragOut', path: archive.path, items, password: secret };
  if (
    !secret &&
    archive.entries.some((f) => {
      if (!f.encrypted) return false;
      let name = f.path;
      do {
        if (selected.has(item) ? selected.has(name) : name === item) return true;
        const split = name.lastIndexOf('/');
        if (split < 0) return false;
        name = name.slice(0, split);
      } while (name);
      return false;
    })
  ) {
    dragPassword(params);
    return;
  }
  stopThumbnail();
  busy = params;
  $('browser').inert = true;
  $('brand').disabled = $('settings').disabled = true;
  text('dragHint', '正在拖出 ' + items.length + ' 项　·　松开以复制　·　Esc 取消');
  show('dragHint');
  send('dragOut', params);
}
function endFileDrag() {
  show('dragHint', false);
  $('browser').inert = false;
  $('brand').disabled = $('settings').disabled = false;
  pendingDrag = null;
}
const viewport = $('rows');
let box = null, frame = 0, suppressClick = false;
function endGesture() {
  const id = box?.id;
  box = pendingDrag = null;
  cancelAnimationFrame(frame);
  frame = 0;
  show('marquee', false);
  if (id != null && viewport.hasPointerCapture(id)) viewport.releasePointerCapture(id);
}
// Work in content coordinates. Rows outside the virtual DOM can be selected while scrolling.
function paintBox() {
  frame = 0;
  if (!box?.moving) return;
  const bounds = viewport.getBoundingClientRect();
  const width = viewport.clientWidth, bottom = viewport.clientHeight;
  const y = box.y - bounds.top;
  const speed = y < 16 ? -Math.min(32, 16-y) : Math.max(0, Math.min(32, y-bottom+16));
  const oldTop = viewport.scrollTop;
  if (speed) viewport.scrollTop += speed;
  const top = viewport.scrollTop;
  const tip = top + Math.max(0, Math.min(bottom, y));
  const x = Math.max(0, Math.min(width, box.x - bounds.left));
  const left = Math.min(box.startX, x), right = Math.max(box.startX, x);
  const low = Math.min(box.startY, tip), high = Math.max(box.startY, tip);
  const visibleTop = Math.max(0, low - top);
  Object.assign($('marquee').style, {
    left: bounds.left + left + 'px', top: bounds.top + visibleTop + 'px',
    width: right-left + 'px', height: Math.max(0, Math.min(bottom, high-top) - visibleTop) + 'px',
  });
  show('marquee');
  const { columns, height } = layout();
  const grid = prefs.gridView, cell = (width-16)/columns;
  const first = Math.floor(low/height)*columns;
  const end = Math.min(files.length, (Math.floor(high/height)+1)*columns);
  selected = new Set(box.base);
  current = '';
  for (let i = first; i < end; i++) {
    if (grid) {
      const cx = 8 + i%columns*cell, cy = Math.floor(i/columns)*height;
      if (cx+5 > right || cx+cell-5 < left || cy+5 > high || cy+height-5 < low) continue;
    }
    current = files[i].path;
    selected.add(current);
  }
  highlight();
  if (top !== oldTop) frame = requestAnimationFrame(paintBox);
}
viewport.addEventListener('pointerdown', (e) => {
  if (e.button !== 0 || !e.isPrimary || e.pointerType === 'touch' || busy || modal) return;
  const rect = viewport.getBoundingClientRect();
  const startX = e.clientX-rect.left, y = e.clientY-rect.top;
  if (startX >= viewport.clientWidth || y >= viewport.clientHeight) return;
  suppressClick = false;
  const row = e.target.closest('.row.item');
  const point = {id:e.pointerId, x:e.clientX, y:e.clientY};
  if (row && !e.ctrlKey && !e.shiftKey &&
      (selected.has(row.dataset.path) || e.target.closest('.media img, .media svg, .entry span'))) {
    pendingDrag = {...point, item:row.dataset.path};
    row.setPointerCapture(e.pointerId);
    return;
  }
  box = {...point, startX, startY:y+viewport.scrollTop, base:e.ctrlKey || e.shiftKey ? selected : new Set()};
  // Capture only once movement starts, so a click or double click still targets the item.
  if (!row) viewport.setPointerCapture(e.pointerId);
});
viewport.addEventListener('pointermove', (e) => {
  const drag = box || pendingDrag;
  if (!drag || drag.id !== e.pointerId) return;
  if (!(e.buttons & 1)) return endGesture();
  if (!drag.moving && Math.hypot(drag.x-e.clientX, drag.y-e.clientY) < 5) return;
  suppressClick = true;
  e.preventDefault();
  if (box) {
    if (!box.moving) viewport.setPointerCapture(e.pointerId);
    Object.assign(box, {moving:true, x:e.clientX, y:e.clientY});
    if (!frame) frame = requestAnimationFrame(paintBox);
    return;
  }
  pendingDrag = null;
  const row = e.target.closest('.row.item');
  if (row?.hasPointerCapture(e.pointerId)) row.releasePointerCapture(e.pointerId);
  startFileDrag(drag.item);
});
viewport.addEventListener('pointerup', (e) => {
  if (box?.id === e.pointerId && box.moving) {
    box.x = e.clientX;
    box.y = e.clientY;
    cancelAnimationFrame(frame);
    paintBox();
  }
  if ((box || pendingDrag)?.id === e.pointerId) endGesture();
});
for (const event of ['pointercancel', 'lostpointercapture']) {
  viewport.addEventListener(event, (e) => {
    if ((box || pendingDrag)?.id === e.pointerId) endGesture();
  });
}
window.addEventListener('blur', endGesture);
viewport.addEventListener('click', (e) => {
  if (suppressClick) {
    suppressClick = false;
    e.stopPropagation();
  } else if (!e.target.closest('.item') && !e.ctrlKey && !e.shiftKey) {
    selected.clear();
    current = '';
    highlight();
  }
}, true);
function rangeSelect(index, additive) {
  const from = files.findIndex((f) => f.path === current);
  if (from < 0) return false;
  if (!additive) selected.clear();
  for (let i = Math.min(from, index); i <= Math.max(from, index); i++) selected.add(files[i].path);
  current = files[index].path;
  $('rows').focus({ preventScroll: true });
  highlight();
  return true;
}

function drawRows() {
  const host = $('rows');
  if (!archive) return;
  const grid = prefs.gridView;
  host.classList.toggle('tiles', grid);
  queue = new Map();
  const extra = new Map();
  if (!files.length) {
    stopThumbnail();
    host.replaceChildren(empty('没有可显示的文件'));
    return;
  }
  const { columns, height } = layout();
  host.style.setProperty('--tile', prefs.tileSize + 'px');
  const totalRows = Math.ceil(files.length / columns);
  const top = Math.min(totalRows - 1, Math.floor(host.scrollTop / height));
  const first = Math.max(0, top - (grid ? 1 : 6)) * columns;
  const visibleStart = top * columns;
  const visibleEnd = (top + Math.ceil(host.clientHeight / height) + 1) * columns;
  const end = Math.min(files.length, visibleEnd + columns * (grid ? 1 : 7));
  const fragment = document.createDocumentFragment();
  const gap = (h) => {
    const d = el('div');
    d.style.height = h * height + 'px';
    fragment.append(d);
  };
  gap(first / columns);
  const group = grid ? el('div', 'tiles-body') : fragment;
  if (grid) {
    group.style.gridTemplateColumns = 'repeat(' + columns + ', minmax(0,1fr))';
    group.style.gridAutoRows = height + 'px';
    fragment.append(group);
  }
  for (let index = first; index < end; index++) {
    const f = files[index];
    const row = el('div', 'row item'),
      name = el('div', 'entry');
    row.classList.toggle('current', current === f.path);
    row.setAttribute('role', 'option');
    row.setAttribute('aria-selected', String(selected.has(f.path)));
    row.classList.toggle('selected', selected.has(f.path));
    const isImage = !f.dir && imageRE.test(f.path);
    const ext = f.path.split('.').pop().toLowerCase();
    const media = el('div', 'media');
    if (f.dir && grid) {
      const folderIcon = el('img');
      folderIcon.src = 'data:image/png;base64,DIR_PNG';
      folderIcon.alt = '文件夹';
      folderIcon.draggable = false;
      media.append(folderIcon);
    } else if (!f.dir && Object.hasOwn(formatIcons, ext)) media.append(archiveIcon(ext));
    else media.append(icon(f.dir ? 'folder' : isImage ? 'image' : 'file'));
    if (grid && isImage && f.size <= 64 * 1024 * 1024 && (!f.encrypted || secret)) {
      if (thumbs.has(f.path)) {
        const data = thumbs.get(f.path);
        if (data) displayThumb(media, data);
      } else {
        if (index >= visibleStart && index < visibleEnd) queue.set(f.path, media);
        else extra.set(f.path, media);
      }
    }
    name.append(media, el('span', '', f.name));
    if (f.encrypted) name.append(icon('lock'));
    row.append(name);
    if (!grid)
      row.append(
        el('span', '', f.dir ? '—' : bytes(f.size)),
        el('span', '', f.method || '—'),
        el('span', '', f.modified || '—'),
      );
    row.dataset.path = f.path;
    row.title = f.path + (f.method ? '　' + f.method : '') + '　·　拖出以复制';
    row.onclick = (e) => {
      if (busy || modal || e.detail >= 2) return;
      if (e.shiftKey && rangeSelect(index, e.ctrlKey)) return;
      const toggle = selected.has(f.path) && (e.ctrlKey || selected.size === 1);
      if (!e.ctrlKey) selected.clear();
      if (toggle) selected.delete(f.path);
      else selected.add(f.path);
      current = f.path;
      host.focus({preventScroll:true});
      highlight();
    };
    row.ondblclick = () => {
      if (busy || modal) return;
      if (f.dir) enter(f.path);
      else if (nestedRE.test(f.path)) openChild(f);
      else if (canPreview(f)) preview(f);
      else toast('选中文件后，点击「解压到…」保存到本地');
    };
    group.append(row);
  }
  gap(Math.ceil((files.length - end) / columns));
  host.replaceChildren(fragment);
  for (const [path, media] of extra) queue.set(path, media);
  if (loading && !queue.has(loading.item)) stopThumbnail();
  pumpThumbnail();
}
$('rows').onscroll = drawRows;
window.addEventListener('resize', drawRows);
function preview(f) {
  if (!canPreview(f)) return toast('请选择图片、文档或文本文件');
  const isText = textRE.test(f.path);
  const limit = isText && !/\.(docx|odt)$/i.test(f.path) ? 2 : 64;
  if (f.size > limit * 1024 * 1024) return toast('文件超过 ' + limit + ' MiB，请解压后查看');
  current = f.path;
  drawRows();
  task({ op: 'preview', path: archive.path, item: f.path, text: isText, password: secret });
}
function shift(n) {
  const imgs = files.filter(canPreview);
  if (imgs.length > 1)
    preview(imgs[(imgs.findIndex((f) => f.path === photo) + n + imgs.length) % imgs.length]);
}
function scale(k) {
  const img = $('photo');
  zoom = k ? Math.max(0.1, Math.min(5, (zoom || img.clientWidth / img.naturalWidth || 1) * k)) : 0;
  img.style.maxWidth = img.style.maxHeight = zoom ? 'none' : '100%';
  img.style.width = zoom ? img.naturalWidth * zoom + 'px' : 'auto';
  text('fit', zoom ? Math.round(zoom * 100) + '% · 适应' : '适应窗口');
}
click('prev', () => shift(-1));
click('next', () => shift(1));
click('minus', () => scale(0.8));
click('plus', () => scale(1.25));
click('fit', () => scale(0));
$('canvas').onwheel = (e) => {
  if (e.ctrlKey) {
    e.preventDefault();
    scale(e.deltaY > 0 ? 0.85 : 1.18);
  }
};
function pack(inputs) {
  $('format').value = '7z';
  $('level').value = '5';
  $('encrypt').checked = $('savePack').checked = false;
  $('hideNames').checked = true;
  show('encryption', false);
  $('p1').value = $('p2').value = $('output').value = '';
  sources = [];
  methods();
  addSources(inputs);
  panel('pack');
}
function addSources(inputs) {
  sources = [...new Set([...sources, ...inputs])];
  text('sourceTitle', '待压缩项目  ·  ' + sources.length);
  const host = $('sources');
  host.replaceChildren();
  if (!sources.length) {
    const msg = el('p', 'hint', '选择或拖入要压缩的文件和文件夹');
    msg.style.padding = '12px';
    host.append(msg);
  }
  if (sources.length && !$('output').value) {
    const path = sources[0],
      name = base(path).replace(/\.[^./]+$/, '') || base(path);
    $('output').value = parent(path) + name + '.' + $('format').value;
  }
  for (const path of sources) {
    const row = el('div', 'source'),
      b = el('button', 'flat icon');
    b.title = '移除';
    b.append(icon('close'));
    b.onclick = () => {
      sources = sources.filter((p) => p !== path);
      if (!sources.length) $('output').value = '';
      addSources([]);
    };
    row.title = path;
    row.append(icon('file'), el('span', '', path), b);
    host.append(row);
  }
}
function methods() {
  const zip = $('format').value === 'zip';
  $('method').replaceChildren(
    ...(zip ? ['Deflate', 'ZSTD'] : ['ZSTD', 'LZMA2']).map((m) => new Option(m, m)),
  );
  if ($('output').value)
    $('output').value = $('output').value.replace(/\.(7z|zip)$/i, '') + '.' + $('format').value;
  show('hideWrap', !zip);
  compat();
}
function compat() {
  text(
    'compat',
    $('method').value === 'ZSTD'
      ? 'ZSTD 速度快，接收方需要支持该算法的解压软件。'
      : $('method').value === 'Deflate'
        ? 'Deflate 兼容性好，适合跨平台分享。'
        : 'LZMA2 适合优先考虑压缩率的场景。',
  );
}
$('format').onchange = methods;
$('method').onchange = compat;
$('encrypt').onchange = () => {
  show('encryption', $('encrypt').checked);
  if ($('encrypt').checked) requestVault('packPick');
  else {
    vaultSeq++;
    $('p1').value = $('p2').value = '';
    $('savePack').checked = false;
  }
};
click('compress', () => {
  if (!sources.length) return toast('请先添加文件或文件夹');
  const format = $('format').value,
    output = $('output').value.trim(),
    password = $('encrypt').checked ? $('p1').value : '';
  if (!output.toLowerCase().endsWith('.' + format))
    return toast('请选择以 .' + format + ' 结尾的保存路径');
  if ($('encrypt').checked && (!password || password !== $('p2').value))
    return toast('请输入两次一致的密码');
  task({
    op: 'pack',
    inputs: sources,
    output,
    format,
    method: $('method').value,
    level: +$('level').value,
    password,
    hide: $('hideNames').checked,
    remember:!!password && $('savePack').checked, saveLabel:base(output),saveKey:output,
  });
});
click('reveal', () => send('reveal', { path: result.path }));
click('viewSaved', () => {
  quitAfter = false;
  panel();
  openArchive(result.path);
});

const defaults = {
  theme: 'system',
  spacePreview: true,
  autoClose: true,
  autoCheck: false,
  gridView: false,
  defaultView:'last',
  autoFill:true,
  tileSize: 120,
  glass: true,
  frost: 62,
  refraction: 67,
  saturation: 58,
  tint: 55,
  hue: 214,
  wash: 54,
  font: 'Microsoft YaHei UI',
  size: 15,
};
let prefs = { ...defaults },
  saveTimer;
for (const [id, label, max] of [
  ['frost', '磨砂度', 100],
  ['refraction', '折射度', 100],
  ['saturation', '饱和度', 100],
  ['tint', '染色强度', 100],
  ['hue', '色调', 360],
  ['wash', '底色浓度', 95],
]) {
  const row = el('label', '', label),
    input = el('input'),
    out = el('output');
  input.type = 'range';
  input.id = id;
  input.min = id === 'wash' ? 10 : 0;
  input.max = max;
  out.id = id + 'Val';
  row.append(input, out);
  $('sliders').append(row);
}
for (let n = 12; n <= 20; n++) $('size').add(new Option(n + ' px', n));
function populate() {
  for (const [k, v] of Object.entries(prefs))
    if ($(k)) {
      if (typeof defaults[k] === 'boolean') $(k).checked = v;
      else $(k).value = v;
    }
  apply(false, true);
}
function apply(save, initial = false) {
  for (const k of Object.keys(defaults)) {
    if (k === 'gridView') continue;
    const n = $(k);
    prefs[k] =
      typeof defaults[k] === 'boolean'
        ? n.checked
        : typeof defaults[k] === 'string'
          ? n.value
          : +n.value;
    if ($(k + 'Val')) text(k + 'Val', n.value + (k === 'hue' ? '°' : '%'));
  }
  document.documentElement.classList.toggle(
    'dark',
    prefs.theme === 'dark' || (prefs.theme === 'system' && systemDark),
  );
  $('viewList').setAttribute('aria-pressed', String(!prefs.gridView));
  $('viewGrid').setAttribute('aria-pressed', String(prefs.gridView));
  show('gridZoom', prefs.gridView);
  $('smaller').disabled = prefs.tileSize <= 72;
  $('larger').disabled = prefs.tileSize >= 264;
  if (archive) updateSelection();
  const style = document.documentElement.style;
  style.setProperty('--h', prefs.hue);
  style.setProperty('--wash', prefs.wash / 100);
  style.setProperty('--face', JSON.stringify(prefs.font));
  style.fontSize = prefs.size + 'px';
  if (archive) drawRows();
  if (!initial) {
    send('settings', { prefs, save });
    send('state');
  }
}
for (const k of Object.keys(defaults).filter(id => $(id)))
  $(k).oninput = () => {
    apply(false);
    clearTimeout(saveTimer);
    saveTimer = setTimeout(() => apply(true), 260);
  };
$('tileSize').oninput = () => changeView(true, +$('tileSize').value);
click('reset', () => {
  prefs = { ...defaults };
  populate();
  apply(true);
});
function settingsTab(updates, vault = false) {
  if (!vault) clearEdit();
  show('vaultPrefs',vault);
  $('vaultTab').setAttribute('aria-pressed',String(vault));
  if (vault) requestVault('manager');
  show('generalPrefs', !updates && !vault);
  show('versionPrefs', updates);
  show('reset', !updates && !vault);
  $('versionsTab').setAttribute('aria-pressed', String(updates));
  $('generalTab').setAttribute('aria-pressed', String(!updates && !vault));
  if (updates && !$('versions').childElementCount) send('components');
}
click('vaultTab', () => settingsTab(false,true));
click('versionsTab', () => settingsTab(true));
click('generalTab', () => settingsTab(false));
const labels = {
  standard: 'LZMA2 压缩 · RAR 解压',
  extended: '7z · ZSTD 扩展引擎',
  zstd: 'ZIP · ZSTD 编码库',
  zip: 'ZIP 读写组件',
};
function versionTask(op, options = {}) {
  $('checkVersions').disabled = true;
  for (const btn of $$('#versions button')) btn.disabled = true;
  text(
    'versionStatus',
    op === 'upgrade'
      ? '正在下载、校验和测试组件…'
      : op === 'restoreEngine'
        ? '正在恢复随包版本…'
        : '正在检查 GitHub 稳定版…',
  );
  send(op, options);
}
click('checkVersions', () => versionTask('checkVersions'));
function renderVersions(m) {
  $('checkVersions').disabled = false;
  for (const btn of $$('#versions button')) btn.disabled = false;
  if (m.error) {
    text('versionStatus', m.error);
    return;
  }
  $('versions').replaceChildren();
  const count = m.parts.filter((p) => p.newer).length;
  const failed = m.parts.filter((p) => !p.latest).length;
  const summary = !m.checked
    ? '在 GitHub 上检查各组件的稳定版。'
    : failed === m.parts.length
      ? '未能获取版本，请检查网络后重试。'
      : (count
          ? count + ' 个组件有新版本'
          : failed
            ? '已检查的组件均为最新'
            : '所有组件均为最新稳定版') +
        (failed ? '，另有 ' + failed + ' 项检查失败' : '') +
        '。';
  text('versionStatus', m.message || summary);
  if (m.automatic && count) toast('检测到组件更新，请前往「设置 → 组件更新」');
  if (m.message && (modal !== 'prefs' || $('versionPrefs').hidden)) toast(m.message);
  $('versionsTab').classList.toggle('has-update', count > 0);
  for (const p of m.parts) {
    const row = el('div', 'version-row');
    const info = el('div');
    const title = el('strong', '', labels[p.id]);
    const version = el('div', 'version-label', p.current + (p.newer ? ' → ' + p.latest : ''));
    info.append(title, version);
    row.append(info);
    if (p.newer && p.installable) {
      const install = el('button', 'small primary', '更新');
      install.onclick = () => versionTask('upgrade', { id: p.id, tag: p.latest });
      row.append(install);
    } else if (p.updated) {
      const restore = el('button', 'small', '恢复随包版');
      restore.onclick = () => versionTask('restoreEngine', { id: p.id });
      row.append(restore);
    } else {
      const status = !m.checked
        ? p.installable
          ? '随包版'
          : '内置'
        : !p.latest
          ? '检查失败'
          : p.newer
            ? '需更新主程序'
            : '已是最新';
      row.append(el('span', 'hint' + (p.newer ? ' newer' : ''), status));
    }
    $('versions').append(row);
  }
}
let requestedFonts = false;
click('settings', () => {
  if (!requestedFonts) {
    requestedFonts = true;
    send('fonts');
  }
  settingsTab(false);
  panel('prefs');
  send('state');
});
$('shell').onchange = () => {
  send('shell', { enabled: $('shell').checked });
  $('shell').checked = !$('shell').checked;
};
click('defaults', () => send('defaults'));
function integration(m) {
  $('shell').checked = m.shell;
}
function drag(paths) {
  if (busy || !paths.length) return;
  if (modal === 'pack') return addSources(paths);
  if (modal) return;
  if (paths.every((p) => /\.(7z|rar|zip|tar|gz|xz|bz2|zst|(?:7z|zip)\.\d{3,8})$/i.test(p)))
    chooseArchives(paths);
  else pack(paths);
}
let presented = false, glassPoll;
let vaultSeq=0, vaultTarget='', editId=0;
function keyFor(params) {
  return params.key || (archive?.path===params.path && archive.key) || params.path;
}
function requestVault(target,key='') {
  vaultTarget=target;
  if (target!=='manager') {
    $(target).replaceChildren(new Option('选择已保存的密码',''));
    $(target).hidden=true;
  }
  send('vaultList',{key,seq:++vaultSeq});
}
function promptPassword(prev) {
  panel('password');
  $('remember').checked=!!prev.remember;
  show('rememberLine',prev.op!=='dragOut');
  $('pass').value='';
  requestVault('passPick',keyFor(prev));
  $('pass').focus();
}
function clearEdit() {
  if (editId) vaultSeq++;
  editId=0;
  $('vaultLabel').value=$('vaultPass').value='';
  show('vaultCancel',false);
  text('vaultSave','添加密码');
}
click('vaultCancel',()=>{vaultSeq++;clearEdit();});
click('vaultSave',()=>{
  const label=$('vaultLabel').value.trim(),password=$('vaultPass').value;
  if (!label || !password) return toast('请填写名称和密码');
  send('vaultSave',{label,password,id:editId,seq:++vaultSeq});
});
function renderVault(m) {
  if (vaultTarget!=='manager') {
    const select=$(vaultTarget);
    for (const entry of m.items) select.add(new Option(entry.label,entry.id));
    select.hidden=!m.items.length;
    const match=m.items.find(e=>e.matched);
    if (vaultTarget==='passPick' && match && prefs.autoFill && !retry?.password && !$('pass').value) {
      select.value=match.id;
      select.onchange();
    }
    return;
  }
  if (m.changed) {clearEdit();toast('密码库已更新');}
  const host=$('vaultItems');
  host.replaceChildren();
  if (!m.items.length) host.append(el('p','hint','尚未保存密码。也可以在压缩或解压时勾选「记住密码」。'));
  for (const e of m.items) {
    const row=el('div','line vaultRow'),name=el('strong','',e.label);
    name.title=e.label;
    const edit=el('button','flat small','编辑'),del=el('button','flat small','删除');
    edit.onclick=()=>{
      editId=e.id;
      $('vaultLabel').value=e.label;
      $('vaultPass').value='';
      show('vaultCancel');
      text('vaultSave','保存修改');
      $('vaultLabel').focus();
      send('vaultFill',{id:e.id,seq:++vaultSeq});
    };
    del.onclick=()=>{
      if (del.textContent==='确认删除') send('vaultDelete',{id:e.id,seq:++vaultSeq});
      else {del.textContent='确认删除';setTimeout(()=>del.textContent='删除',3500);}
    };
    row.append(name,edit,del);
    host.append(row);
  }
}
for (const id of ['packPick','passPick']) {
  $(id).onchange=()=>{
    vaultSeq++;
    if (id==='packPick') $('p1').value=$('p2').value='';
    else $('pass').value='';
    if ($(id).value) send('vaultFill',{id:+$(id).value,seq:vaultSeq});
  };
}
for (const id of ['p1','p2','pass','vaultPass']) $(id).oninput=()=>{
  vaultSeq++;
  if (id!=='vaultPass') $(id==='pass'?'passPick':'packPick').value='';
};
function fillVault(m) {
  if (vaultTarget==='manager' && editId===m.id && modal==='prefs') $('vaultPass').value=m.password;
  if (vaultTarget==='passPick' && modal==='password') {
    $('pass').value=m.password;
    $('pass').focus();
  }
  if (vaultTarget==='packPick' && modal==='pack' && $('encrypt').checked) $('p1').value=$('p2').value=m.password;
}
$('busy').onmousedown=(e)=>{
  if (compact && e.button===0 && !e.target.closest('button')) send('drag');
};
function present() {
  if (presented) return;
  presented = true;
  send('present');
}
window.receive = (m) => {
  if (m.saveError && m.type !== 'saved') toast('密码未保存：' + m.saveError);
  switch (m.type) {
    case 'vault':
      if (m.seq === vaultSeq) renderVault(m);
      break;
    case 'filled':
      if (m.seq === vaultSeq) fillVault(m);
      break;
    case 'vaultError':
      toast(m.message);
      break;
    case 'fonts':
      for (const name of m.fonts) $('fontList').append(new Option(name, name));
      break;
    case 'init':
      compact = ['--smart','--smart-delete'].includes(m.mode);
      document.body.classList.toggle('compact',compact);
      systemDark = m.dark;
      prefs = { ...defaults, ...m.prefs };
      populate();
      integration(m);
      if (!compact) recent(m.recent);
      if (prefs.autoCheck && !m.mode) send('checkVersions', { automatic: true });
      text('engine', m.engine ? '就绪' : '缺少 engine 组件，请完整解压安装包');
      $('engine').classList.toggle('missing', !m.engine);
      // A slow graphics driver must not keep the window cloaked indefinitely.
      setTimeout(present, 180);
      if (m.glassStatus) window.receive(m.glassStatus);
      else send('state');
      setInterval(() => {
        if (!document.hidden && (prefs.glass || prefs.theme === 'system')) send('state');
      }, 3000);
      pendingPath = m.args[0] || '';
      quitAfter = ['--add', '--smart', '--extract', '--smart-delete', '--separate'].includes(
        m.mode,
      );
      if (m.mode === '--add') pack(m.args);
      else if (m.mode === '--smart-delete' && m.args.length === 1) smartDelete(pendingPath);
      else if (m.mode === '--smart-delete')
        window.receive({ type: 'error', message: '智能解压并删除仅支持单选压缩包' });
      else if (m.mode === '--separate' && m.args.length) destination(m.args);
      else if (!m.mode && m.args.length > 1) chooseArchives(m.args);
      else if (m.mode === '--smart') extract(pendingPath);
      else if (m.mode === '--extract') dialog('dest');
      else if (pendingPath) openArchive(pendingPath);
      break;
    case 'components':
      renderVersions(m);
      break;
    case 'integration':
      integration(m);
      toast('系统设置已更新');
      break;
    case 'recent':
      recent(m.items);
      break;
    case 'glass': {
      clearTimeout(glassPoll);
      if (m.state === 'starting') {
        glassPoll = setTimeout(() => send('state'), presented ? 55 : 16);
      } else if (!presented) {
        requestAnimationFrame(() => requestAnimationFrame(present));
      }
      const live = m.state === 'running';
      document.body.classList.toggle('solid', !live);
      if (systemDark !== m.dark) {
        systemDark = m.dark;
        if (prefs.theme === 'system') apply(false);
      }
      text('glassLabel', m.state === 'failed' ? '玻璃效果暂不可用' : '');
      text(
        'glassInfo',
        live
          ? m.mode === 'Affinity'
            ? '当前捕获模式会在截图或共享屏幕时隐藏本窗口。'
            : '实时折射窗口背后的桌面，仅在本机处理。'
          : m.state === 'failed'
            ? '当前环境无法使用玻璃效果，已切换纯色背景。'
            : '设置自动保存。关闭玻璃可停止桌面捕获。',
      );

      break;
    }
    case 'drag':
      show('drag', m.on && !busy);
      break;
    case 'drop':
      show('drag', false);
      if (!compact) drag(m.paths);
      break;
    case 'dialog':
      if (!m.files?.length) {
        if (quitAfter && ['dest', 'batchDest'].includes(m.kind)) send('close');
        break;
      }
      if (m.kind === 'open') chooseArchives(m.files);
      else if (m.kind === 'batchDest') {
        batch = { folder: m.files[0], errors: [], index: -1 };
        send('group', { paths: multiPaths });
        multiPaths = [];
      } else if (m.kind === 'treeDest') {
        task({op:'extract',tree:true,items:[],path:archive.path,folder:m.files[0],password:secret});
      } else if (m.kind === 'dest') extract(pendingPath, m.files[0], [...selected]);
      else if (m.kind === 'output') $('output').value = m.files[0];
      else addSources(m.files);
      break;
    case 'group':
      batch.paths = m.paths;
      nextArchive();
      break;
    case 'progress':
      if (busy && !$('cancel').disabled) {
        $('progress').value = m.value;
        text('percent', m.value === 99 && busy.op === 'extract' ? '正在校验…' : m.value + '%');
      }
      break;
    case 'dragDone':
      endFileDrag();
      busy = null;
      if (archive) drawRows();
      break;
    case 'error': {
      const prev = busy;
      // Paths in diagnostic messages may themselves contain 密码 or 操作已取消.
      const needsPassword = m.passwordRequired ||
        /^(需要密码|密码格式无效|(?:无法读取文件|无法解压|读取失败)，请检查密码)/.test(m.message);
      const cancelled = m.message === '操作已取消';
      busy = null;
      if (prev?.op === 'dragOut') {
        endFileDrag();
        if (needsPassword) {
          secret = '';
          dragPassword(prev);
          break;
        }
      }
      if (prev && needsPassword && prev.op !== 'pack') {
        retry = prev;
        const hint = (prev.delete ? '成功后永久删除原包 · ' : '') +
          (prev.password ? '密码不正确，请重试' : '请输入密码') + ' · ' + base(prev.path);
        text('passHint', hint);
        $('passHint').title=hint;
        promptPassword(prev);
        break;
      }
      if (prev?.child) discardChild();
      if (prev?.separate) {
        if (!cancelled) {
          nextArchive(m.message);
          break;
        }
        batch = null;
      }
      afterError = prev ? (prev.op === 'pack' ? 'pack' : '') : modal;
      if (cancelled) {
        panel(afterError);
        if (!afterError && quitAfter) send('close');
        else if (archive && !modal) drawRows();
        break;
      }
      text('problem', m.message);
      panel('error');
      break;
    }
    case 'thumbnail':
      finishThumbnail(m);
      break;
    case 'child': {
      const done = busy;
      secret = done.password;
      busy = null;
      task({op:'list',path:m.path,child:true,key:childKey(done.item),password:''});
      break;
    }
    case 'list': {
      resetThumbnails();
      if (busy.child) {
        layers.push({archive,secret,place:locationSnapshot(),back:[...backStack],forward:[...forwardStack]});
        m.key = busy.key;
      } else {
        if (layers.length) { layers.length = 0; discardChild(); }
        send('recent', { path:m.path, bytes:m.bytes, time:Date.now() });
      }
      secret = busy.password;
      busy = null;
      archive = m;
      panel();
      show('browser');
      show('home', false);
      titlePath();
      backStack.length = forwardStack.length = 0;
      if (prefs.defaultView !== 'last') {
        prefs.gridView = prefs.defaultView === 'grid';
        apply(false,true);
      }
      navigateTo({folder:''});
      break;
    }
    case 'preview':
      secret = busy.password;
      busy = null;
      photo = m.item;
      text('photoName', base(photo));
      const isDoc = typeof m.content === 'string';
      for (const id of ['canvas', 'minus', 'fit', 'plus']) show(id, !isDoc);
      show('document', isDoc);
      show('textHelp', isDoc);
      text('dimensions', isDoc ? m.encoding : m.w + ' × ' + m.h);
      text('document', isDoc ? m.content : '');
      if (isDoc) $('photo').removeAttribute('src');
      else $('photo').src = 'data:image/png;base64,' + m.data;
      panel('preview');
      if (isDoc) {
        $('document').scrollTop = 0;
        $('document').focus({ preventScroll: true });
      } else scale(0);
      $('prev').disabled = $('next').disabled = files.filter(canPreview).length < 2;
      break;
    case 'saved':
      $('p1').value = $('p2').value = '';
      if (busy?.separate) {
        busy = null;
        nextArchive();
        break;
      }
      if (m.deleted && archive) {
        panel();
        home();
        send('recent', { path: busy.path, remove: true });
      }
      if (m.saveError) {
        busy = null;
        afterError = '';
        text('problem','文件已保存到 ' + m.path + '，但密码保存失败。' + m.saveError);
        panel('error');
        break;
      }
      if (prefs.autoClose || compact) {
        $('progress').value = 100;
        text('percent','100%');
        if (compact) {
          $('cancel').disabled = true;
          setTimeout(()=>send('close'),150);
          return;
        }
        send('close');
        return;
      }
      if (!m.packed && archive && busy) secret = busy.password;
      busy = null;
      result = m;
      sources = [];
      panel('saved');
      text(
        'success',
        m.packed
          ? '压缩完成'
          : m.deleted
            ? '解压完成，已永久删除原包'
            : m.count
              ? '已分别解压 ' + m.count + ' 个压缩包'
              : '解压完成',
      );
      text('savedPath', m.path);
      show('viewSaved', m.packed);
      break;
  }
};
document.addEventListener('keydown', (e) => {
  if (e.altKey && !e.ctrlKey && !e.shiftKey && !e.metaKey && !e.isComposing && archive && !modal &&
      (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) {
    e.preventDefault();
    $(e.key === 'ArrowLeft' ? 'navBack' : 'forward').click();
    return;
  }
  if (e.isComposing || e.altKey || e.metaKey || busy?.op === 'dragOut') return;
  const typing = e.target.matches(
    'input:not([type=checkbox]),select,textarea,[contenteditable=true]',
  );
  if (
    (e.code === 'Space' || e.key === ' ' || e.keyCode === 32) &&
    prefs.spacePreview &&
    !typing &&
    !e.ctrlKey &&
    !e.shiftKey
  ) {
    if (modal === 'preview' || (!modal && archive && current && !e.target.closest('button'))) {
      e.preventDefault();
      if (e.repeat) return;
      if (modal === 'preview') dismiss();
      else preview(files.find((f) => f.path === current));
      return;
    }
  }
  if (
    !modal &&
    archive &&
    !typing &&
    !e.target.closest('button') &&
    files.length &&
    (['ArrowDown', 'ArrowUp', 'Enter'].includes(e.key) ||
      (prefs.gridView && ['ArrowLeft', 'ArrowRight'].includes(e.key)))
  ) {
    let i = files.findIndex((f) => f.path === current);
    if (e.key === 'Enter') {
      if (i < 0) return;
      e.preventDefault();
      if (files[i].dir) enter(files[i].path);
      else if (nestedRE.test(files[i].path)) openChild(files[i]);
      else preview(files[i]);
      return;
    }
    e.preventDefault();
    const { columns, height } = layout();
    const delta = { ArrowDown: columns, ArrowUp: -columns, ArrowLeft: -1, ArrowRight: 1 }[e.key];
    i = i < 0 ? 0 : Math.max(0, Math.min(files.length - 1, i + delta));
    current = files[i].path;
    const host = $('rows');
    host.focus({ preventScroll: true });
    const top = Math.floor(i / columns) * height;
    host.scrollTop = Math.max(top + height - host.clientHeight, Math.min(host.scrollTop, top));
    drawRows();
    return;
  }
  if (e.key === 'Escape') {
    if (box) endGesture();
    else if (!$('smartMenu').hidden) smartMenu(false);
    else if (modal === 'busy' && compact) $('cancel').click();
    else if (modal) dismiss();
    else if (layers.length) parentArchive();
    else if (archive) home();
    return;
  }
  if (modal === 'password' && e.key === 'Enter' && e.target === $('pass')) $('unlock').click();
  if (modal === 'preview' && ['ArrowLeft', 'ArrowRight'].includes(e.key))
    shift(e.key === 'ArrowLeft' ? -1 : 1);
  if (modal) return;
  if (archive && !typing && e.ctrlKey && e.key.toLowerCase() === 'a') {
    e.preventDefault();
    selected = new Set(files.map(f => f.path));
    highlight();
    $('rows').focus({ preventScroll: true });
    return;
  }
  if (e.ctrlKey && e.key === 'o') {
    e.preventDefault();
    dialog('open');
  }
  if (e.ctrlKey && e.key === 'n') {
    e.preventDefault();
    pack([]);
  }
  if (archive && e.key === 'Backspace' && e.target.tagName !== 'INPUT') up();
});
recent([]);
send('ready');

use axum::response::Html;

pub async fn index_page() -> Html<&'static str> {
    Html(INDEX_HTML)
}

pub async fn ticket_page() -> Html<&'static str> {
    Html(TICKET_HTML)
}

const INDEX_HTML: &str = r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>aibuddy — tickets</title>
<style>
:root {
  --bg: #0d1117; --surface: #161b22; --border: #30363d;
  --text: #e6edf3; --text2: #8b949e; --accent: #58a6ff;
  --green: #3fb950; --yellow: #d29922; --red: #f85149;
  --purple: #bc8cff; --orange: #f0883e;
}
* { margin:0; padding:0; box-sizing:border-box; }
body { font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Helvetica, Arial, sans-serif; background:var(--bg); color:var(--text); min-height:100vh; }
header { background:var(--surface); border-bottom:1px solid var(--border); padding:12px 24px; display:flex; align-items:center; justify-content:space-between; }
header h1 { font-size:18px; font-weight:600; }
header h1 span { color:var(--text2); font-weight:400; }
.filters { background:var(--surface); border-bottom:1px solid var(--border); padding:12px 24px; display:flex; gap:12px; flex-wrap:wrap; align-items:center; }
.filters select { background:var(--bg); color:var(--text); border:1px solid var(--border); border-radius:6px; padding:6px 10px; font-size:13px; cursor:pointer; }
.filters select:focus { border-color:var(--accent); outline:none; }
.filters label { font-size:12px; color:var(--text2); }
.filter-group { display:flex; flex-direction:column; gap:2px; }
#live-dot { width:8px; height:8px; border-radius:50%; background:var(--green); display:inline-block; margin-left:8px; animation:pulse 2s infinite; }
@keyframes pulse { 0%,100%{opacity:1} 50%{opacity:0.4} }
main { padding:24px; max-width:1200px; margin:0 auto; }
.ticket-list { display:flex; flex-direction:column; gap:8px; }
.ticket-card { background:var(--surface); border:1px solid var(--border); border-radius:8px; padding:14px 18px; display:flex; align-items:center; gap:16px; cursor:pointer; transition:border-color 0.15s; text-decoration:none; color:inherit; }
.ticket-card:hover { border-color:var(--accent); }
.ticket-id { color:var(--text2); font-size:13px; font-family:monospace; min-width:36px; }
.ticket-title { flex:1; font-size:14px; font-weight:500; }
.ticket-type { font-size:11px; color:var(--text2); background:var(--bg); border:1px solid var(--border); border-radius:12px; padding:2px 8px; }
.ticket-priority { font-size:11px; border-radius:12px; padding:2px 8px; font-weight:600; }
.priority-critical { background:rgba(248,81,73,0.15); color:var(--red); }
.priority-high { background:rgba(240,136,62,0.15); color:var(--orange); }
.priority-medium { background:rgba(210,153,34,0.15); color:var(--yellow); }
.priority-low { background:rgba(139,148,158,0.15); color:var(--text2); }
.state-badge { font-size:11px; font-weight:600; border-radius:12px; padding:3px 10px; text-transform:uppercase; letter-spacing:0.5px; }
.state-open { background:rgba(88,166,255,0.15); color:var(--accent); }
.state-claimed { background:rgba(210,153,34,0.15); color:var(--yellow); }
.state-in_progress { background:rgba(240,136,62,0.15); color:var(--orange); }
.state-review { background:rgba(188,140,255,0.15); color:var(--purple); }
.state-blocked { background:rgba(248,81,73,0.15); color:var(--red); }
.state-verified { background:rgba(63,185,80,0.15); color:var(--green); border:1px solid var(--green); }
.state-done { background:rgba(63,185,80,0.15); color:var(--green); }
.state-failed { background:rgba(248,81,73,0.15); color:var(--red); }
.empty { text-align:center; color:var(--text2); padding:48px; }
.ticket-card.updated { animation:flash 0.6s; }
@keyframes flash { 0%{background:rgba(88,166,255,0.2)} 100%{background:var(--surface)} }
.stats { display:flex; gap:16px; margin-bottom:16px; }
.stat { font-size:12px; color:var(--text2); }
.stat strong { color:var(--text); }
.parent-badge { font-size:11px; color:var(--text2); }
.modal-overlay { display:none; position:fixed; inset:0; background:rgba(0,0,0,0.6); z-index:100; align-items:center; justify-content:center; }
.modal-overlay.open { display:flex; }
.modal { background:var(--surface); border:1px solid var(--border); border-radius:12px; padding:24px; width:480px; max-width:90vw; }
.modal h2 { font-size:16px; margin-bottom:16px; }
.modal label { font-size:12px; color:var(--text2); display:block; margin-top:10px; margin-bottom:2px; }
.modal input, .modal textarea, .modal select { width:100%; background:var(--bg); color:var(--text); border:1px solid var(--border); border-radius:6px; padding:8px; font-family:inherit; font-size:13px; }
.modal input:focus, .modal textarea:focus, .modal select:focus { border-color:var(--accent); outline:none; }
.modal textarea { resize:vertical; min-height:60px; }
.modal-actions { display:flex; gap:8px; justify-content:flex-end; margin-top:16px; }
.btn { background:var(--accent); color:#fff; border:none; border-radius:6px; padding:8px 16px; font-size:13px; cursor:pointer; font-weight:600; }
.btn:hover { opacity:0.9; }
.btn-ghost { background:transparent; color:var(--text2); border:1px solid var(--border); }
.btn-ghost:hover { border-color:var(--text); color:var(--text); }
</style>
</head>
<body>
<header>
  <h1>aibuddy <span>tickets</span></h1>
  <div style="display:flex;align-items:center;gap:16px">
    <button class="btn" onclick="openCreate()">+ New ticket</button>
    <span style="font-size:13px;color:var(--text2)">live<span id="live-dot"></span></span>
  </div>
</header>
<div class="filters">
  <div class="filter-group">
    <label>Status</label>
    <select id="f-state"><option value="">All</option>
    <option value="open">open</option><option value="claimed">claimed</option>
    <option value="in_progress">in_progress</option><option value="review">review</option>
    <option value="verified">verified</option>
    <option value="blocked">blocked</option><option value="done">done</option>
    <option value="failed">failed</option></select>
  </div>
  <div class="filter-group">
    <label>Type</label>
    <select id="f-type"><option value="">All</option></select>
  </div>
  <div class="filter-group">
    <label>Priority</label>
    <select id="f-priority"><option value="">All</option>
    <option value="critical">critical</option><option value="high">high</option>
    <option value="medium">medium</option><option value="low">low</option></select>
  </div>
  <div class="filter-group">
    <label>Project</label>
    <select id="f-project"><option value="">All projects</option></select>
  </div>
  <div class="filter-group">
    <label>Grouping</label>
    <select id="f-parent"><option value="">All tickets</option><option value="root">Top-level only</option></select>
  </div>
  <div style="margin-left:auto;display:flex;gap:12px;align-items:center">
    <div class="filter-group">
      <label>Sort by</label>
      <select id="f-sort">
        <option value="id">ID</option><option value="status">Status</option>
        <option value="priority">Priority</option><option value="title">Title</option>
        <option value="type">Type</option>
      </select>
    </div>
    <button id="sort-dir" style="background:var(--bg);color:var(--text);border:1px solid var(--border);border-radius:6px;padding:6px 10px;font-size:13px;cursor:pointer;margin-top:14px" title="Toggle sort direction">&#9650;</button>
  </div>
</div>
<main>
  <div class="stats" id="stats"></div>
  <div class="ticket-list" id="ticket-list"></div>
</main>
<div class="modal-overlay" id="create-modal" onclick="if(event.target===this)closeCreate()">
  <div class="modal">
    <h2>New ticket</h2>
    <label>Title</label>
    <input id="c-title" placeholder="What needs doing?">
    <label>Description</label>
    <textarea id="c-desc" placeholder="Details (optional)"></textarea>
    <div style="display:flex;gap:12px">
      <div style="flex:1"><label>Type</label>
        <select id="c-type"><option value="task">task</option><option value="bug">bug</option><option value="feature">feature</option><option value="enhancement">enhancement</option></select>
      </div>
      <div style="flex:1"><label>Priority</label>
        <select id="c-priority"><option value="medium">medium</option><option value="low">low</option><option value="high">high</option><option value="critical">critical</option></select>
      </div>
    </div>
    <div style="display:flex;gap:12px">
      <div style="flex:1"><label>Parent ticket ID</label><input id="c-parent" type="number" placeholder="(optional)"></div>
      <div style="flex:1"><label>Project</label><select id="c-project"><option value="">None</option></select></div>
    </div>
    <div class="modal-actions">
      <button class="btn btn-ghost" onclick="closeCreate()">Cancel</button>
      <button class="btn" id="c-submit" onclick="submitCreate()">Create</button>
    </div>
  </div>
</div>
<script>
const $ = s => document.querySelector(s);
let allTickets = [];
let sortAsc = true;

const PRIORITY_ORDER = {critical:0, high:1, medium:2, low:3};
const STATE_ORDER = {open:0, claimed:1, in_progress:2, review:3, verified:4, blocked:5, done:6, failed:7};

function sortTickets(tickets) {
  const field = $('#f-sort').value;
  const dir = sortAsc ? 1 : -1;
  return [...tickets].sort((a, b) => {
    let cmp = 0;
    switch (field) {
      case 'id': cmp = a.id - b.id; break;
      case 'status': cmp = (STATE_ORDER[a.state] ?? 99) - (STATE_ORDER[b.state] ?? 99); break;
      case 'priority': cmp = (PRIORITY_ORDER[a.priority] ?? 99) - (PRIORITY_ORDER[b.priority] ?? 99); break;
      case 'title': cmp = (a.title || '').localeCompare(b.title || ''); break;
      case 'type': cmp = (a.ticket_type || '').localeCompare(b.ticket_type || ''); break;
    }
    return cmp === 0 ? (a.id - b.id) * dir : cmp * dir;
  });
}

function buildUrl() {
  const p = new URLSearchParams();
  const state = $('#f-state').value;
  const priority = $('#f-priority').value;
  const type = $('#f-type').value;
  const project = $('#f-project').value;
  if (state) p.set('state', state);
  if (priority) p.set('priority', priority);
  if (type) p.set('ticket_type', type);
  if (project) p.set('project_id', project);
  return '/api/tickets?' + p.toString();
}

function filterClient(tickets) {
  const parent = $('#f-parent').value;
  if (parent === 'root') return tickets.filter(t => !t.parent_id);
  if (parent) return tickets.filter(t => t.parent_id == parent);
  return tickets;
}

function renderTickets(tickets) {
  allTickets = tickets;
  const filtered = sortTickets(filterClient(tickets));
  const list = $('#ticket-list');

  // Stats
  const total = filtered.length;
  const done = filtered.filter(t => t.state === 'done').length;
  const inProg = filtered.filter(t => t.state === 'in_progress').length;
  $('#stats').innerHTML = `<span class="stat"><strong>${total}</strong> tickets</span>
    <span class="stat"><strong>${done}</strong> done</span>
    <span class="stat"><strong>${inProg}</strong> in progress</span>`;

  if (filtered.length === 0) {
    list.innerHTML = '<div class="empty">No tickets match filters</div>';
    return;
  }

  list.innerHTML = filtered.map(t => `
    <a href="/tickets/${t.id}" class="ticket-card" id="card-${t.id}">
      <span class="ticket-id">#${t.id}</span>
      <span class="ticket-title">${esc(t.title)}${t.parent_id ? ' <span class="parent-badge">&uarr;' + t.parent_id + '</span>' : ''}</span>
      <span class="ticket-type">${esc(t.ticket_type)}</span>
      <span class="ticket-priority priority-${t.priority}">${t.priority}</span>
      <span class="state-badge state-${t.state}">${t.state.replace('_',' ')}</span>
    </a>
  `).join('');

  // Populate parent filter with unique parent IDs
  const parents = [...new Set(tickets.filter(t=>t.parent_id).map(t=>t.parent_id))];
  const pSel = $('#f-parent');
  const curVal = pSel.value;
  const existing = new Set([...pSel.options].map(o=>o.value));
  parents.forEach(pid => {
    if (!existing.has(String(pid))) {
      const pt = tickets.find(t=>t.id===pid);
      const o = document.createElement('option');
      o.value = pid;
      o.textContent = pt ? `#${pid} ${pt.title}` : `#${pid}`;
      pSel.appendChild(o);
    }
  });
  pSel.value = curVal;

  // Populate type filter
  const types = [...new Set(tickets.map(t=>t.ticket_type))];
  const tSel = $('#f-type');
  const curType = tSel.value;
  const existingTypes = new Set([...tSel.options].map(o=>o.value));
  types.forEach(ty => {
    if (!existingTypes.has(ty)) {
      const o = document.createElement('option');
      o.value = ty;
      o.textContent = ty;
      tSel.appendChild(o);
    }
  });
  tSel.value = curType;
}

function esc(s) { const d=document.createElement('div'); d.textContent=s; return d.innerHTML; }

async function refresh() {
  try {
    const r = await fetch(buildUrl());
    const data = await r.json();
    renderTickets(data);
  } catch(e) { console.error('fetch error', e); }
}

// Load projects into filter
async function loadProjects() {
  try {
    const r = await fetch('/api/projects');
    const projects = await r.json();
    const sel = $('#f-project');
    projects.forEach(p => {
      const o = document.createElement('option');
      o.value = p.id;
      o.textContent = p.name;
      sel.appendChild(o);
    });
  } catch(e) { console.error('project load error', e); }
}
loadProjects();

// Filters trigger refresh
['f-state','f-type','f-priority','f-project'].forEach(id =>
  $('#'+id).addEventListener('change', refresh));
$('#f-parent').addEventListener('change', () => renderTickets(allTickets));
$('#f-sort').addEventListener('change', () => renderTickets(allTickets));
$('#sort-dir').addEventListener('click', () => {
  sortAsc = !sortAsc;
  $('#sort-dir').innerHTML = sortAsc ? '&#9650;' : '&#9660;';
  renderTickets(allTickets);
});

// Create ticket modal
function openCreate() {
  $('#create-modal').classList.add('open');
  const pSel = $('#c-project');
  if (pSel.options.length <= 1) {
    fetch('/api/projects').then(r=>r.json()).then(projects => {
      projects.forEach(p => { const o=document.createElement('option'); o.value=p.id; o.textContent=p.name; pSel.appendChild(o); });
    }).catch(()=>{});
  }
  setTimeout(() => $('#c-title').focus(), 50);
}
function closeCreate() { $('#create-modal').classList.remove('open'); }
async function submitCreate() {
  const title = $('#c-title').value.trim();
  if (!title) { $('#c-title').focus(); return; }
  const body = { title: title };
  const desc = $('#c-desc').value.trim();
  if (desc) body.description = desc;
  body.ticket_type = $('#c-type').value;
  body.priority = $('#c-priority').value;
  const parent = $('#c-parent').value;
  if (parent) body.parent_id = parseInt(parent);
  const project = $('#c-project').value;
  if (project) body.project_id = parseInt(project);
  try {
    const r = await fetch('/api/tickets', { method:'POST', headers:{'Content-Type':'application/json'}, body:JSON.stringify(body) });
    if (r.ok) {
      closeCreate();
      $('#c-title').value=''; $('#c-desc').value=''; $('#c-parent').value='';
      refresh();
    } else {
      const err = await r.json();
      alert('Error: ' + (err.error || 'Unknown error'));
    }
  } catch(e) { alert('Network error'); }
}

// SSE for live updates
const evtSource = new EventSource('/api/events');
evtSource.addEventListener('ticket_updated', (e) => {
  const data = JSON.parse(e.data);
  const card = document.getElementById('card-' + data.id);
  if (card) card.classList.add('updated');
  refresh();
});
evtSource.addEventListener('comment_added', () => refresh());

// Skip poll refresh if user is typing in a form field
function safeRefresh() {
  const active = document.activeElement;
  if (active && (active.tagName === 'TEXTAREA' || active.tagName === 'INPUT')) return;
  refresh();
}

// Initial load + poll every 3s to catch CLI/MCP changes
refresh();
setInterval(safeRefresh, 3000);
</script>
</body>
</html>
"##;

const TICKET_HTML: &str = r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>aibuddy — ticket detail</title>
<style>
:root {
  --bg: #0d1117; --surface: #161b22; --border: #30363d;
  --text: #e6edf3; --text2: #8b949e; --accent: #58a6ff;
  --green: #3fb950; --yellow: #d29922; --red: #f85149;
  --purple: #bc8cff; --orange: #f0883e;
}
* { margin:0; padding:0; box-sizing:border-box; }
body { font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Helvetica, Arial, sans-serif; background:var(--bg); color:var(--text); min-height:100vh; }
a { color:var(--accent); text-decoration:none; }
a:hover { text-decoration:underline; }
header { background:var(--surface); border-bottom:1px solid var(--border); padding:12px 24px; display:flex; align-items:center; gap:16px; }
header h1 { font-size:18px; font-weight:600; }
header h1 span { color:var(--text2); font-weight:400; }
main { padding:24px; max-width:900px; margin:0 auto; }
.back { font-size:13px; color:var(--text2); }
.ticket-header { margin:16px 0; }
.ticket-header h2 { font-size:22px; margin-bottom:4px; }
.ticket-header .meta { font-size:13px; color:var(--text2); display:flex; gap:12px; flex-wrap:wrap; }
.state-badge { font-size:11px; font-weight:600; border-radius:12px; padding:3px 10px; text-transform:uppercase; letter-spacing:0.5px; }
.state-open { background:rgba(88,166,255,0.15); color:var(--accent); }
.state-claimed { background:rgba(210,153,34,0.15); color:var(--yellow); }
.state-in_progress { background:rgba(240,136,62,0.15); color:var(--orange); }
.state-review { background:rgba(188,140,255,0.15); color:var(--purple); }
.state-blocked { background:rgba(248,81,73,0.15); color:var(--red); }
.state-verified { background:rgba(63,185,80,0.15); color:var(--green); border:1px solid var(--green); }
.state-done { background:rgba(63,185,80,0.15); color:var(--green); }
.state-failed { background:rgba(248,81,73,0.15); color:var(--red); }
.priority-badge { font-size:11px; border-radius:12px; padding:2px 8px; font-weight:600; }
.priority-critical { background:rgba(248,81,73,0.15); color:var(--red); }
.priority-high { background:rgba(240,136,62,0.15); color:var(--orange); }
.priority-medium { background:rgba(210,153,34,0.15); color:var(--yellow); }
.priority-low { background:rgba(139,148,158,0.15); color:var(--text2); }
.section { background:var(--surface); border:1px solid var(--border); border-radius:8px; padding:16px; margin:16px 0; }
.section h3 { font-size:14px; margin-bottom:12px; color:var(--text2); text-transform:uppercase; letter-spacing:0.5px; font-weight:600; }
.field { display:flex; margin:6px 0; font-size:13px; }
.field-label { color:var(--text2); width:130px; flex-shrink:0; }
.field-value { color:var(--text); }
.description { white-space:pre-wrap; font-size:14px; line-height:1.6; color:var(--text); }
.tag { font-size:11px; background:rgba(88,166,255,0.15); color:var(--accent); border-radius:12px; padding:2px 8px; display:inline-block; margin:2px; }
.history-item { font-size:13px; padding:8px 0; border-bottom:1px solid var(--border); display:flex; gap:12px; }
.history-item:last-child { border:none; }
.history-time { color:var(--text2); min-width:140px; font-family:monospace; font-size:12px; }
.history-event { flex:1; }
.comment-item { padding:12px 0; border-bottom:1px solid var(--border); }
.comment-item:last-child { border:none; }
.comment-meta { font-size:12px; color:var(--text2); margin-bottom:4px; }
.comment-body { font-size:14px; white-space:pre-wrap; }
.comment-form { display:flex; gap:8px; margin-top:12px; }
.comment-form textarea { flex:1; background:var(--bg); color:var(--text); border:1px solid var(--border); border-radius:6px; padding:8px; font-family:inherit; font-size:13px; resize:vertical; min-height:60px; }
.comment-form textarea:focus { border-color:var(--accent); outline:none; }
.btn { background:var(--accent); color:#fff; border:none; border-radius:6px; padding:8px 16px; font-size:13px; cursor:pointer; font-weight:600; }
.btn:hover { opacity:0.9; }
.btn-danger { background:var(--red); }
.btn-success { background:var(--green); }
.btn:disabled { opacity:0.5; cursor:not-allowed; }
.validation-section { background:rgba(188,140,255,0.1); border:1px solid var(--purple); border-radius:8px; padding:16px; margin:16px 0; }
.validation-section h3 { color:var(--purple); }
.validation-actions { display:flex; gap:12px; align-items:flex-start; margin-top:12px; }
.validation-actions textarea { flex:1; background:var(--bg); color:var(--text); border:1px solid var(--border); border-radius:6px; padding:8px; font-family:inherit; font-size:13px; resize:vertical; min-height:40px; }
.validation-actions textarea:focus { border-color:var(--accent); outline:none; }
.child-card { display:flex; align-items:center; gap:12px; padding:6px 0; border-bottom:1px solid var(--border); font-size:13px; }
.child-card:last-child { border:none; }
.dep-link { font-size:13px; }
#live-dot { width:8px; height:8px; border-radius:50%; background:var(--green); display:inline-block; margin-left:8px; animation:pulse 2s infinite; }
@keyframes pulse { 0%,100%{opacity:1} 50%{opacity:0.4} }
.context-block { background:var(--bg); border:1px solid var(--border); border-radius:6px; padding:12px; font-family:monospace; font-size:12px; white-space:pre-wrap; overflow-x:auto; }
</style>
</head>
<body>
<header>
  <h1><a href="/" style="color:inherit;text-decoration:none">aibuddy</a> <span>ticket detail</span></h1>
  <div style="display:flex;align-items:center;font-size:13px;color:var(--text2);margin-left:auto">
    live<span id="live-dot"></span>
  </div>
</header>
<main>
  <a href="/" class="back">&larr; back to list</a>
  <div id="content"><div class="empty" style="padding:48px;text-align:center;color:var(--text2)">Loading...</div></div>
</main>
<script>
const ticketId = window.location.pathname.split('/').pop();

function esc(s) { if(!s)return''; const d=document.createElement('div'); d.textContent=s; return d.innerHTML; }
function fmtTime(ts) { return new Date(ts).toLocaleString(); }

async function load() {
  try {
    const r = await fetch('/api/tickets/' + ticketId);
    if (!r.ok) { document.getElementById('content').innerHTML = '<div class="empty">Ticket not found</div>'; return; }
    const t = await r.json();
    render(t);
  } catch(e) { console.error(e); }
}

function render(t) {
  const el = document.getElementById('content');
  document.title = `#${t.id} ${t.title} — aibuddy`;

  let html = `
    <div class="ticket-header">
      <h2><span style="color:var(--text2)">#${t.id}</span> ${esc(t.title)}</h2>
      <div class="meta">
        <span class="state-badge state-${t.state}">${t.state.replace('_',' ')}</span>
        <span class="priority-badge priority-${t.priority}">${t.priority}</span>
        <span>${esc(t.ticket_type)}</span>
        ${t.parent_id ? `<span>parent: <a href="/tickets/${t.parent_id}">#${t.parent_id}</a></span>` : ''}
      </div>
    </div>`;

  // Description
  if (t.description) {
    html += `<div class="section"><h3>Description</h3><div class="description">${esc(t.description)}</div></div>`;
  }

  // Fields
  html += `<div class="section"><h3>Details</h3>
    <div class="field"><span class="field-label">Creator</span><span class="field-value">${esc(t.creator)}</span></div>
    <div class="field"><span class="field-label">Claimed by</span><span class="field-value">${t.claimed_by ? esc(t.claimed_by) : '<span style="color:var(--text2)">—</span>'}</span></div>
    <div class="field"><span class="field-label">Assignee</span><span class="field-value">${t.assignee ? esc(t.assignee) : '<span style="color:var(--text2)">—</span>'}</span></div>
    <div class="field"><span class="field-label">Project</span><span class="field-value">${t.project_id ? '#' + t.project_id : '<span style="color:var(--text2)">—</span>'}</span></div>
    <div class="field"><span class="field-label">Reopened</span><span class="field-value">${t.reopened ? 'yes' : 'no'}</span></div>
    <div class="field"><span class="field-label">Validation</span><span class="field-value">${t.requires_validation ? '<span style="color:var(--purple);font-weight:600">required</span>' : 'not required'}</span></div>
    ${t.verified_by ? `<div class="field"><span class="field-label">Verified by</span><span class="field-value">${esc(t.verified_by)}</span></div>` : ''}
    <div class="field"><span class="field-label">Created</span><span class="field-value">${fmtTime(t.created_at)}</span></div>
    <div class="field"><span class="field-label">Updated</span><span class="field-value">${fmtTime(t.updated_at)}</span></div>`;

  if (t.tags && t.tags.length) {
    html += `<div class="field"><span class="field-label">Tags</span><span class="field-value">${t.tags.map(tg => `<span class="tag">${esc(tg)}</span>`).join(' ')}</span></div>`;
  }
  if (t.depends_on && t.depends_on.length) {
    html += `<div class="field"><span class="field-label">Depends on</span><span class="field-value">${t.depends_on.map(d => `<a href="/tickets/${d}" class="dep-link">#${d}</a>`).join(', ')}</span></div>`;
  }
  if (t.links && t.links.length) {
    html += `<div class="field"><span class="field-label">Links</span><span class="field-value">${t.links.map(l => `${esc(l.link_type)} <a href="/tickets/${l.target_id}">#${l.target_id}</a>`).join(', ')}</span></div>`;
  }
  html += `</div>`;

  // Children
  if (t.children && t.children.length) {
    html += `<div class="section"><h3>Children</h3>`;
    t.children.forEach(c => {
      html += `<div class="child-card">
        <a href="/tickets/${c.id}">#${c.id}</a>
        <span style="flex:1">${esc(c.title)}</span>
        <span class="state-badge state-${c.state}">${c.state.replace('_',' ')}</span>
      </div>`;
    });
    html += `</div>`;
  }

  // Context
  if (t.context) {
    html += `<div class="section"><h3>Context</h3><div class="context-block">${esc(JSON.stringify(t.context, null, 2))}</div></div>`;
  }

  // Acceptance criteria
  if (t.context && t.context.acceptance_criteria && t.context.acceptance_criteria.length) {
    html += `<div class="section"><h3>Acceptance Criteria</h3>`;
    t.context.acceptance_criteria.forEach((ac, idx) => {
      const status = ac.met === true ? '&#x2705;' : ac.met === false ? '&#x274C;' : '&#x2B1C;';
      html += `<div style="display:flex;align-items:center;gap:8px;padding:6px 0;border-bottom:1px solid var(--border);font-size:13px">
        <span style="font-size:16px">${status}</span>
        <span style="flex:1">${esc(ac.criterion)}</span>
        <button class="btn" style="padding:4px 8px;font-size:11px;background:var(--green)" onclick="markCriterion(${idx},true)">Pass</button>
        <button class="btn" style="padding:4px 8px;font-size:11px;background:var(--red)" onclick="markCriterion(${idx},false)">Fail</button>
      </div>`;
    });
    html += `</div>`;
  }

  // Validation workflow — show when ticket is in review or verified
  if (t.state === 'review') {
    html += `<div class="validation-section"><h3>Human Validation</h3>`;
    if (t.requires_validation) {
      html += `<p style="font-size:13px;color:var(--text2);margin-bottom:8px">This ticket requires validation. Verify to approve, reject to send back, or fail.</p>
      <div class="validation-actions">
        <button class="btn btn-success" onclick="verify()">Verify</button>
        <textarea id="reject-reason" placeholder="Reason for rejection (required)..."></textarea>
        <button class="btn" style="background:var(--yellow);color:#000" onclick="reject()">Reject</button>
        <textarea id="fail-reason" placeholder="Reason for failure (required)..."></textarea>
        <button class="btn btn-danger" onclick="failValidation()">Fail</button>
      </div>`;
    } else {
      html += `<p style="font-size:13px;color:var(--text2);margin-bottom:8px">This ticket is awaiting review. Approve to mark done, reject to send back, or fail.</p>
      <div class="validation-actions">
        <button class="btn btn-success" onclick="approve()">Approve</button>
        <textarea id="reject-reason" placeholder="Reason for rejection (required)..."></textarea>
        <button class="btn" style="background:var(--yellow);color:#000" onclick="reject()">Reject</button>
        <textarea id="fail-reason" placeholder="Reason for failure (required)..."></textarea>
        <button class="btn btn-danger" onclick="failValidation()">Fail</button>
      </div>`;
    }
    html += `</div>`;
  } else if (t.state === 'verified') {
    html += `<div class="validation-section"><h3>Verified</h3>
      <p style="font-size:13px;color:var(--text2);margin-bottom:8px">This ticket has been verified${t.verified_by ? ' by ' + esc(t.verified_by) : ''}. Mark as done to complete.</p>
      <div class="validation-actions">
        <button class="btn btn-success" onclick="approve()">Mark Done</button>
      </div>
    </div>`;
  }

  // Comments
  html += `<div class="section"><h3>Comments (${t.comments ? t.comments.length : 0})</h3>`;
  if (t.comments && t.comments.length) {
    t.comments.forEach(c => {
      html += `<div class="comment-item">
        <div class="comment-meta">${esc(c.agent_id)} &middot; ${fmtTime(c.created_at)}</div>
        <div class="comment-body">${esc(c.content)}</div>
      </div>`;
    });
  }
  html += `<div class="comment-form">
    <textarea id="comment-text" placeholder="Add a comment..."></textarea>
    <button class="btn" onclick="addComment()">Comment</button>
  </div></div>`;

  // History
  html += `<div class="section"><h3>History</h3>`;
  if (t.history && t.history.length) {
    t.history.forEach(h => {
      let desc = h.event_type;
      if (h.from_state && h.to_state) desc += ` ${h.from_state} → ${h.to_state}`;
      if (h.agent_id) desc += ` (${esc(h.agent_id)})`;
      if (h.reason) desc += ` — ${esc(h.reason)}`;
      html += `<div class="history-item">
        <span class="history-time">${fmtTime(h.created_at)}</span>
        <span class="history-event">${desc}</span>
      </div>`;
    });
  }
  html += `</div>`;

  el.innerHTML = html;
}

async function addComment() {
  const text = document.getElementById('comment-text').value.trim();
  if (!text) return;
  await fetch('/api/tickets/' + ticketId + '/comments', {
    method: 'POST',
    headers: {'Content-Type': 'application/json'},
    body: JSON.stringify({ content: text })
  });
  document.getElementById('comment-text').value = '';
  load();
}

async function approve() {
  await fetch('/api/tickets/' + ticketId + '/transition', {
    method: 'POST',
    headers: {'Content-Type': 'application/json'},
    body: JSON.stringify({ to: 'done', agent: 'human' })
  });
  load();
}

async function verify() {
  await fetch('/api/tickets/' + ticketId + '/transition', {
    method: 'POST',
    headers: {'Content-Type': 'application/json'},
    body: JSON.stringify({ to: 'verified', agent: 'human' })
  });
  load();
}

async function reject() {
  const reason = document.getElementById('reject-reason').value.trim();
  if (!reason) { alert('A reason is required to reject.'); return; }
  await fetch('/api/tickets/' + ticketId + '/transition', {
    method: 'POST',
    headers: {'Content-Type': 'application/json'},
    body: JSON.stringify({ to: 'claimed', agent: 'human', reason: reason })
  });
  load();
}

async function failValidation() {
  const reason = document.getElementById('fail-reason').value.trim();
  if (!reason) { alert('A reason is required to fail validation.'); return; }
  await fetch('/api/tickets/' + ticketId + '/transition', {
    method: 'POST',
    headers: {'Content-Type': 'application/json'},
    body: JSON.stringify({ to: 'failed', agent: 'human', reason: reason })
  });
  load();
}

async function markCriterion(index, met) {
  await fetch('/api/tickets/' + ticketId + '/criteria/' + index, {
    method: 'POST',
    headers: {'Content-Type': 'application/json'},
    body: JSON.stringify({ met: met, agent: 'human' })
  });
  load();
}

// SSE for live updates
const evtSource = new EventSource('/api/events');
evtSource.addEventListener('ticket_updated', (e) => {
  const data = JSON.parse(e.data);
  if (data.id == ticketId) load();
});
evtSource.addEventListener('comment_added', (e) => {
  const data = JSON.parse(e.data);
  if (data.ticket_id == ticketId) load();
});

// Skip poll refresh if user is typing in a form field
function safeLoad() {
  const active = document.activeElement;
  if (active && (active.tagName === 'TEXTAREA' || active.tagName === 'INPUT')) return;
  load();
}

// Initial load + poll every 3s to catch CLI/MCP changes
load();
setInterval(safeLoad, 3000);
</script>
</body>
</html>
"##;

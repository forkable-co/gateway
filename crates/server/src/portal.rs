//! The gateway's pages: a small message/landing page (sign-in happens at Keycloak)
//! and the portal (the `@0/ui` shell + an iframe showing the selected app).
//! Server-rendered HTML; the shell uses the real `@0/ui` styles served from `/assets`.

use crate::config::App;
use crate::oidc::Session;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn badge(name: &str) -> String {
    let b: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).take(2).collect();
    if b.is_empty() { "0".into() } else { b.to_lowercase() }
}

/// A small centred page carrying a message, with a button that (re)starts sign-in at
/// Keycloak. Used for errors and the "not entitled" case; the happy path redirects
/// straight to Keycloak.
pub fn message_page(brand: &str, message: &str) -> String {
    format!(
        r#"<!doctype html><html><head><meta charset="utf-8"><title>{brand} suite</title>
<link rel="stylesheet" href="/assets/tokens.css"><link rel="stylesheet" href="/assets/ui.css">
<style>body{{font-family:var(--font-sans);background:var(--bg);color:var(--ink);display:grid;place-items:center;height:100vh;margin:0}}
.card{{background:var(--surface);border:1px solid var(--line-strong);border-radius:var(--r-lg);box-shadow:var(--shadow-lg);padding:28px;width:320px;text-align:center}}
h1{{font-size:18px;margin:0 0 4px}}.sub{{color:var(--muted);font-size:13px;margin:0 0 18px}}
a.btn{{display:inline-block;margin-top:6px;padding:10px 18px;border:0;border-radius:var(--r-sm);background:var(--accent);color:var(--on-accent);font:inherit;font-weight:600;text-decoration:none;cursor:pointer}}</style></head>
<body><div class="card">
<h1>{brand} suite</h1><p class="sub">{msg}</p>
<a class="btn" href="/login">Sign in</a></div></body></html>"#,
        brand = esc(brand),
        msg = esc(message),
    )
}

pub fn portal_page(brand: &str, s: &Session, apps: &[&App], is_admin: bool) -> String {
    // Suite-admins get an entry into the admin console; everyone else never sees it.
    let admin_item = if is_admin {
        r#"<a class="ui-usermenu-item" href="/admin" style="display:block;text-decoration:none">Admin console</a>
          <div class="ui-usermenu-sep"></div>"#
    } else {
        ""
    };
    let current = apps.first().map(|a| a.key.as_str()).unwrap_or("");
    let current_name = apps.first().map(|a| a.name.as_str()).unwrap_or("");
    let current_url = apps.first().map(|a| a.url.as_str()).unwrap_or("about:blank");

    let items: String = apps
        .iter()
        .map(|a| {
            format!(
                r##"<a class="ui-apps-item{cur}" href="#" data-app="{key}"><span class="ui-apps-badge" style="background:{accent};color:#fff">{badge}</span><span class="ui-apps-name">{name}</span></a>"##,
                cur = if a.key == current { " is-current" } else { "" },
                key = esc(&a.key),
                accent = esc(a.accent()),
                badge = badge(&a.name),
                name = esc(&a.name),
            )
        })
        .collect();

    // app key -> {url, name}, and the shared token, for the client-side switcher.
    let origins: String = apps
        .iter()
        .map(|a| format!(r#""{}":{}"#, esc(&a.key), serde_json::json!({"url": a.url, "name": a.name})))
        .collect::<Vec<_>>()
        .join(",");
    let initial = s.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into());

    format!(
        r#"<!doctype html><html><head><meta charset="utf-8"><title>{brand} suite</title>
<link rel="stylesheet" href="/assets/tokens.css"><link rel="stylesheet" href="/assets/ui.css">
<style>html,body{{margin:0;height:100%;font-family:var(--font-sans);background:var(--bg)}}
.wrap{{display:flex;flex-direction:column;height:100vh}}
.pop{{position:absolute;z-index:20;margin-top:6px}}.hidden{{display:none}}
iframe{{flex:1;border:0;width:100%;background:var(--surface)}}</style></head>
<body><div class="wrap">
  <header class="ui-suitehead">
    <div class="ui-suitehead-left">
      <div style="position:relative">
        <button class="ui-apps-trigger" id="appsBtn" aria-label="Switch app">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><rect x="3" y="3" width="5" height="5" rx="1.3"/><rect x="9.5" y="3" width="5" height="5" rx="1.3"/><rect x="16" y="3" width="5" height="5" rx="1.3"/><rect x="3" y="9.5" width="5" height="5" rx="1.3"/><rect x="9.5" y="9.5" width="5" height="5" rx="1.3"/><rect x="16" y="9.5" width="5" height="5" rx="1.3"/><rect x="3" y="16" width="5" height="5" rx="1.3"/><rect x="9.5" y="16" width="5" height="5" rx="1.3"/><rect x="16" y="16" width="5" height="5" rx="1.3"/></svg>
        </button>
        <div class="ui-apps-menu pop hidden" id="appsMenu"><div class="ui-apps-head">Your apps</div><div class="ui-apps-grid">{items}</div></div>
      </div>
      <div class="ui-suitehead-ident" style="display:flex;flex-direction:column;line-height:1.15;margin-left:4px">
        <span style="font-size:11px;font-weight:600;letter-spacing:.05em;text-transform:uppercase;opacity:.55">{brand}</span>
        <span class="ui-suitehead-product" id="product" style="font-size:15px;font-weight:600">{current_name}</span>
      </div>
    </div>
    <div class="ui-suitehead-right">
      <div style="position:relative">
        <button class="ui-usermenu-trigger" id="userBtn" aria-label="Account">
          <span class="ui-usermenu-avatar">{initial}</span><span class="ui-usermenu-name">{name}</span>
          <span class="ui-usermenu-chev"><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M6 9l6 6 6-6"/></svg></span>
        </button>
        <div class="ui-usermenu-menu pop hidden" id="userMenu" style="right:0">
          <div class="ui-usermenu-id"><div class="ui-usermenu-id-name">{name}</div><div class="ui-usermenu-id-sub">{email}</div><div class="ui-usermenu-id-org">org {org}</div></div>
          <div class="ui-usermenu-sep"></div>
          {admin_item}
          <form method="post" action="/logout"><button class="ui-usermenu-item" type="submit" style="width:100%;border:0;background:none;text-align:left;cursor:pointer;font:inherit">Sign out</button></form>
        </div>
      </div>
    </div>
  </header>
  <iframe id="app" src="{current_url}/enter?token={token}"></iframe>
</div>
<script>
const token={token_js}, apps={{{origins}}};
const appsBtn=document.getElementById('appsBtn'),appsMenu=document.getElementById('appsMenu'),userBtn=document.getElementById('userBtn'),userMenu=document.getElementById('userMenu');
appsBtn.onclick=(e)=>{{e.stopPropagation();userMenu.classList.add('hidden');appsMenu.classList.toggle('hidden')}};
userBtn.onclick=(e)=>{{e.stopPropagation();appsMenu.classList.add('hidden');userMenu.classList.toggle('hidden')}};
const closeMenus=()=>{{appsMenu.classList.add('hidden');userMenu.classList.add('hidden')}};
document.body.onclick=closeMenus;
// Clicks inside the app iframe don't bubble to this document, so a body click alone
// can't dismiss an open menu once focus is in the app. Close on window blur (focus
// moving into the iframe) and on Escape so the menu never gets stranded open.
window.addEventListener('blur',closeMenus);
window.addEventListener('keydown',(e)=>{{if(e.key==='Escape')closeMenus()}});
function openApp(key,open){{const a=apps[key];if(!a)return false;
  let src=a.url+'/enter?token='+encodeURIComponent(token);
  if(open)src+='&open='+encodeURIComponent(open);
  document.getElementById('app').src=src;
  document.getElementById('product').textContent=a.name;
  document.querySelectorAll('.ui-apps-item').forEach(x=>x.classList.toggle('is-current',x.dataset.app===key));
  appsMenu.classList.add('hidden');try{{localStorage.setItem('suite:lastApp',key)}}catch(e){{}}return true;}}
document.querySelectorAll('.ui-apps-item').forEach(el=>el.onclick=(e)=>{{e.preventDefault();openApp(el.dataset.app);}});
// Restore the app you last had open (unless it's already the default first tile), so
// a reload/sign-in returns you where you were rather than always the first app.
try{{const _l=localStorage.getItem('suite:lastApp'),_f=Object.keys(apps)[0];if(_l&&apps[_l]&&_l!==_f)openApp(_l);}}catch(e){{}}
// Cross-app deep-link: an app (in the iframe) asks the shell to open a sibling at a
// target, e.g. clicking a PDF in file0 -> {{type:'suite:open',app:'pdf0',open:'<id>'}}.
// Only messages from a known app origin, naming an entitled app, are honoured.
const appOrigins=new Set(Object.values(apps).map(a=>{{try{{return new URL(a.url).origin}}catch(e){{return null}}}}));
window.addEventListener('message',(e)=>{{if(!appOrigins.has(e.origin))return;
  const d=e.data;if(!d||d.type!=='suite:open'||typeof d.app!=='string')return;
  openApp(d.app,typeof d.open==='string'?d.open:undefined);}});
</script></body></html>"#,
        brand = esc(brand),
        items = items,
        admin_item = admin_item,
        current_name = esc(current_name),
        current_url = esc(current_url),
        token = esc(&s.token),
        token_js = serde_json::to_string(&s.token).unwrap_or_else(|_| "\"\"".into()),
        origins = origins,
        initial = esc(&initial),
        name = esc(&s.name),
        email = esc(&s.email),
        org = esc(s.org.get(..8).unwrap_or(&s.org)),
    )
}

/// The suite admin UI — a self-contained page that drives id0 through the gateway's
/// `/admin/api/*` proxy (orgs, members, entitlements). Suite-admins only. Styled with
/// the `@0/ui` shell + tokens to match the rest of the suite.
pub fn admin_page(brand: &str, s: &Session) -> String {
    let initial = s
        .name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());
    let org = s.org.get(..8).unwrap_or(&s.org);
    // Raw template (the JS/CSS use braces); user fields spliced via replace().
    PAGE.replace("__NAME__", &esc(&s.name))
        .replace("__EMAIL__", &esc(&s.email))
        .replace("__ORG__", &esc(org))
        .replace("__INITIAL__", &esc(&initial))
        .replace("__BRAND__", &esc(brand))
}

const PAGE: &str = r###"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>__BRAND__ suite — admin</title>
<link rel="stylesheet" href="/assets/tokens.css"><link rel="stylesheet" href="/assets/ui.css">
<style>
*{box-sizing:border-box}
html,body{margin:0;height:100%;font-family:var(--font-sans);background:var(--bg);color:var(--ink)}
a{color:inherit}
.wrap{display:flex;flex-direction:column;height:100vh}
main{flex:1;display:grid;grid-template-columns:340px 1fr;min-height:0}
.pane{padding:20px 22px;overflow:auto}
.pane.left{border-right:1px solid var(--line);background:var(--surface)}
.pane-head{display:flex;align-items:center;justify-content:space-between;margin:0 0 14px}
.pane-head h2,.sec h2{font-size:12px;text-transform:uppercase;letter-spacing:.05em;color:var(--muted);margin:0;font-weight:600}
.applink{font-size:13px;color:var(--muted);text-decoration:none;padding:6px 10px;border-radius:var(--r-sm)}
.applink:hover{background:var(--surface-2);color:var(--ink)}
/* buttons */
.btn{display:inline-flex;align-items:center;gap:6px;padding:8px 14px;border-radius:var(--r-sm);border:1px solid transparent;font:inherit;font-weight:600;font-size:13px;cursor:pointer;transition:background .12s,border-color .12s,opacity .12s}
.btn:focus-visible{outline:none;box-shadow:0 0 0 3px var(--ring)}
.btn[disabled]{opacity:.55;cursor:default}
.btn-primary{background:var(--accent);color:var(--on-accent)}
.btn-primary:hover:not([disabled]){background:var(--accent-hover)}
.btn-ghost{background:var(--surface);border-color:var(--line-strong);color:var(--ink)}
.btn-ghost:hover:not([disabled]){background:var(--surface-2)}
.btn-danger{background:var(--surface);border-color:var(--line-strong);color:var(--danger)}
.btn-danger:hover:not([disabled]){background:var(--danger-weak);border-color:var(--danger)}
.btn-sm{padding:5px 10px;font-size:12px}
/* org list */
.org{display:block;width:100%;text-align:left;padding:11px 13px;border:1px solid var(--line);border-radius:var(--r);margin-bottom:8px;background:var(--surface);cursor:pointer;transition:border-color .12s,box-shadow .12s}
.org:hover{border-color:var(--line-strong)}
.org.sel{border-color:var(--accent);box-shadow:0 0 0 1px var(--accent)}
.org .nm{font-weight:600;font-size:14px;margin-bottom:5px}
.chips{display:flex;flex-wrap:wrap;gap:5px}
.chip{font-size:11.5px;padding:2px 8px;border-radius:999px;background:var(--accent-weak);color:var(--accent-ink);font-weight:600}
.chip.muted{background:var(--surface-2);color:var(--muted);font-weight:500}
/* detail */
.sec{background:var(--surface);border:1px solid var(--line);border-radius:var(--r-lg);padding:18px 20px;margin-bottom:18px;box-shadow:var(--shadow-xs)}
.sec h2{margin-bottom:12px}
.title{font-size:20px;font-weight:650;margin:2px 0 2px}
.sub{color:var(--muted);font-size:12.5px;margin:0 0 18px;font-family:var(--font-mono)}
label{display:block;font-size:12px;color:var(--muted);margin:0 0 5px}
input{width:100%;padding:9px 11px;font:inherit;font-size:13.5px;border:1px solid var(--line-strong);border-radius:var(--r-sm);background:var(--surface);color:var(--ink)}
input:focus{outline:none;border-color:var(--accent);box-shadow:0 0 0 3px var(--ring)}
.row{display:flex;gap:10px;align-items:flex-end}.row>div{flex:1}
table{width:100%;border-collapse:collapse}
th,td{text-align:left;padding:9px 6px;border-bottom:1px solid var(--line);font-size:13px}
th{font-size:11px;text-transform:uppercase;letter-spacing:.04em;color:var(--muted);font-weight:600}
tr:last-child td{border-bottom:0}
.muted{color:var(--muted)}.empty{color:var(--muted);font-size:14px;padding:40px 0;text-align:center}
.msg{font-size:12.5px;margin-top:10px;min-height:1em}
.msg.err{color:var(--danger)}.msg.ok{color:var(--success)}
.danger-zone{border-color:var(--danger-weak)}
.spin{display:inline-block;width:14px;height:14px;border:2px solid var(--line-strong);border-top-color:var(--accent);border-radius:50%;animation:sp .7s linear infinite;vertical-align:-2px}
@keyframes sp{to{transform:rotate(360deg)}}
.pop{position:absolute;z-index:30;margin-top:6px}.hidden{display:none}
</style></head>
<body><div class="wrap">
  <header class="ui-suitehead">
    <div class="ui-suitehead-left">
      <span class="ui-suitehead-brand">__BRAND__</span>
      <span class="ui-suitehead-product">Admin</span>
    </div>
    <div class="ui-suitehead-right">
      <a class="applink" href="/">&larr; Apps</a>
      <div style="position:relative">
        <button class="ui-usermenu-trigger" id="userBtn" aria-label="Account">
          <span class="ui-usermenu-avatar">__INITIAL__</span><span class="ui-usermenu-name">__NAME__</span>
          <span class="ui-usermenu-chev"><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M6 9l6 6 6-6"/></svg></span>
        </button>
        <div class="ui-usermenu-menu pop hidden" id="userMenu" style="right:0">
          <div class="ui-usermenu-id"><div class="ui-usermenu-id-name">__NAME__</div><div class="ui-usermenu-id-sub">__EMAIL__</div><div class="ui-usermenu-id-org">org __ORG__</div></div>
          <div class="ui-usermenu-sep"></div>
          <form method="post" action="/logout"><button class="ui-usermenu-item" type="submit" style="width:100%;border:0;background:none;text-align:left;cursor:pointer;font:inherit">Sign out</button></form>
        </div>
      </div>
    </div>
  </header>
  <main>
    <section class="pane left">
      <div class="pane-head"><h2>Organisations</h2><button class="btn btn-ghost btn-sm" onclick="showCreate()">+ New</button></div>
      <div id="orgs"></div>
    </section>
    <section class="pane" id="detail"><div class="empty">Select an organisation, or create one.</div></section>
  </main>
</div>
<script>
const esc=s=>{const d=document.createElement('div');d.textContent=s==null?'':s;return d.innerHTML};
const api=(m,p,b)=>fetch('/admin/api'+p,{method:m,headers:b?{'content-type':'application/json'}:{},body:b?JSON.stringify(b):undefined}).then(async r=>{const t=await r.text();let j=null;try{j=t?JSON.parse(t):null}catch(e){}if(!r.ok)throw ((j&&j.error)||('request failed ('+r.status+')'));return j});
const el=(h)=>{const t=document.createElement('template');t.innerHTML=h.trim();return t.content.firstChild};
const busy=(btn,on)=>{if(!btn)return;btn.disabled=on;btn.dataset.l=btn.dataset.l||btn.innerHTML;btn.innerHTML=on?'<span class="spin"></span>':btn.dataset.l};
let orgs=[],sel=null;

async function loadOrgs(){const box=document.getElementById('orgs');box.innerHTML='<div class="muted" style="font-size:13px"><span class="spin"></span> Loading…</div>';
  try{orgs=await api('GET','/v1/orgs')}catch(e){box.innerHTML='<div class="msg err"></div>';box.firstChild.textContent=e;return}
  if(!orgs.length){box.innerHTML='<div class="empty" style="padding:20px 0">No organisations yet.</div>';return}
  box.innerHTML='';orgs.forEach(o=>{const ents=(o.entitlements||[]);
    const c=el('<button class="org"><div class="nm"></div><div class="chips"></div></button>');
    if(o.id===sel)c.classList.add('sel');c.querySelector('.nm').textContent=o.name;
    const ch=c.querySelector('.chips');if(ents.length)ents.forEach(e=>{const x=el('<span class="chip"></span>');x.textContent=e;ch.appendChild(x)});else{const x=el('<span class="chip muted">no products</span>');ch.appendChild(x)}
    c.onclick=()=>openOrg(o.id);box.appendChild(c)})}

function showCreate(){sel=null;loadOrgs();document.getElementById('detail').innerHTML=`
  <div class="sec"><h2>New organisation</h2>
    <label>Name</label><input id="c-name" placeholder="Acme Inc" autofocus>
    <div style="height:12px"></div>
    <label>Entitlements <span class="muted">(comma-separated product keys)</span></label><input id="c-ent" placeholder="grid0, word0">
    <div style="margin-top:16px"><button class="btn btn-primary" id="c-btn" onclick="createOrg(this)">Create organisation</button></div>
    <div id="c-msg" class="msg"></div></div>`;document.getElementById('c-name').focus()}

async function createOrg(btn){const name=val('c-name'),ent=list('c-ent'),m=document.getElementById('c-msg');m.className='msg';m.textContent='';
  if(!name){m.className='msg err';m.textContent='Name is required.';return}
  busy(btn,true);try{const o=await api('POST','/v1/orgs',{name,entitlements:ent});await loadOrgs();openOrg(o.id)}catch(e){m.className='msg err';m.textContent=e}finally{busy(btn,false)}}

async function openOrg(id){sel=id;loadOrgs();const d=document.getElementById('detail');d.innerHTML='<div class="empty"><span class="spin"></span></div>';
  const o=orgs.find(x=>x.id===id)||{id,name:'',entitlements:[]};let members=[];try{members=await api('GET','/v1/orgs/'+id+'/members')}catch(e){}
  d.innerHTML=`<div class="title"></div><div class="sub">org ${esc(id)}</div>
    <div class="sec"><h2>Entitlements</h2>
      <label>Product keys <span class="muted">(comma-separated)</span></label><input id="e-ent">
      <div style="margin-top:14px"><button class="btn btn-primary btn-sm" id="e-btn" onclick="saveEnt('${id}',this)">Save</button></div>
      <div id="e-msg" class="msg"></div></div>
    <div class="sec"><h2>Members</h2><table><thead><tr><th>Email</th><th>Name</th><th></th></tr></thead><tbody id="mtb"></tbody></table>
      <div class="row" style="margin-top:14px"><div><label>Invite by email</label><input id="m-email" placeholder="person@acme.test"></div><div><label>Name <span class="muted">(optional)</span></label><input id="m-name"></div><button class="btn btn-primary" id="m-btn" onclick="addMember('${id}',this)">Add</button></div>
      <div id="m-msg" class="msg"></div></div>
    <div class="sec danger-zone"><h2>Danger zone</h2><div style="display:flex;align-items:center;justify-content:space-between;gap:12px"><span class="muted" style="font-size:13px">Delete this organisation and its membership.</span><span id="del-wrap"><button class="btn btn-danger btn-sm" onclick="askDelete('${id}')">Delete organisation</button></span></div><div id="d-msg" class="msg"></div></div>`;
  d.querySelector('.title').textContent=o.name;document.getElementById('e-ent').value=(o.entitlements||[]).join(', ');
  renderMembers(members)}

function renderMembers(members){const tb=document.getElementById('mtb');tb.innerHTML='';
  if(!members.length){tb.innerHTML='<tr><td colspan="3" class="muted" style="padding:14px 6px">No members yet.</td></tr>';return}
  members.forEach(m=>{const tr=el('<tr><td></td><td></td><td style="text-align:right"></td></tr>');
    tr.children[0].textContent=m.email||'';tr.children[1].textContent=m.name||'';
    const b=el('<button class="btn btn-danger btn-sm">Remove</button>');b.onclick=()=>removeMember(sel,m.id,b);tr.children[2].appendChild(b);tb.appendChild(tr)})}

async function saveEnt(id,btn){const ent=list('e-ent'),m=document.getElementById('e-msg');m.className='msg';m.textContent='';busy(btn,true);
  try{await api('PUT','/v1/orgs/'+id+'/entitlements',{entitlements:ent});m.className='msg ok';m.textContent='Saved.';await loadOrgs()}catch(e){m.className='msg err';m.textContent=e}finally{busy(btn,false)}}

async function addMember(id,btn){const email=val('m-email'),name=val('m-name'),m=document.getElementById('m-msg');m.className='msg';m.textContent='';
  if(!email){m.className='msg err';m.textContent='Email is required.';return}
  busy(btn,true);try{await api('POST','/v1/orgs/'+id+'/members',{email,name:name||undefined});openOrg(id)}catch(e){m.className='msg err';m.textContent=e;busy(btn,false)}}

async function removeMember(id,uid,btn){busy(btn,true);try{await api('DELETE','/v1/orgs/'+id+'/members/'+uid);const ms=await api('GET','/v1/orgs/'+id+'/members');renderMembers(ms)}catch(e){busy(btn,false);const m=document.getElementById('m-msg');m.className='msg err';m.textContent=e}}

function askDelete(id){const w=document.getElementById('del-wrap');w.innerHTML='<span class="muted" style="font-size:13px;margin-right:8px">Sure?</span>';
  const yes=el('<button class="btn btn-danger btn-sm">Delete</button>');yes.onclick=()=>doDelete(id,yes);
  const no=el('<button class="btn btn-ghost btn-sm" style="margin-left:6px">Cancel</button>');no.onclick=()=>openOrg(id);
  w.appendChild(yes);w.appendChild(no)}
async function doDelete(id,btn){busy(btn,true);const m=document.getElementById('d-msg');m.className='msg';m.textContent='';
  try{await api('DELETE','/v1/orgs/'+id);sel=null;await loadOrgs();document.getElementById('detail').innerHTML='<div class="empty">Organisation deleted.</div>'}catch(e){busy(btn,false);m.className='msg err';m.textContent=e}}

const val=id=>document.getElementById(id).value.trim();
const list=id=>document.getElementById(id).value.split(',').map(s=>s.trim()).filter(Boolean);
const ub=document.getElementById('userBtn'),um=document.getElementById('userMenu');
ub.onclick=e=>{e.stopPropagation();um.classList.toggle('hidden')};document.body.onclick=()=>um.classList.add('hidden');
loadOrgs();
</script></body></html>"###;

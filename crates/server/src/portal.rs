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
pub fn message_page(message: &str) -> String {
    format!(
        r#"<!doctype html><html><head><meta charset="utf-8"><title>forkable suite</title>
<link rel="stylesheet" href="/assets/tokens.css"><link rel="stylesheet" href="/assets/ui.css">
<style>body{{font-family:var(--font-sans);background:var(--bg);color:var(--ink);display:grid;place-items:center;height:100vh;margin:0}}
.card{{background:var(--surface);border:1px solid var(--line-strong);border-radius:var(--r-lg);box-shadow:var(--shadow-lg);padding:28px;width:320px;text-align:center}}
h1{{font-size:18px;margin:0 0 4px}}.sub{{color:var(--muted);font-size:13px;margin:0 0 18px}}
a.btn{{display:inline-block;margin-top:6px;padding:10px 18px;border:0;border-radius:var(--r-sm);background:var(--accent);color:var(--on-accent);font:inherit;font-weight:600;text-decoration:none;cursor:pointer}}</style></head>
<body><div class="card">
<h1>forkable suite</h1><p class="sub">{msg}</p>
<a class="btn" href="/login">Sign in</a></div></body></html>"#,
        msg = esc(message),
    )
}

pub fn portal_page(s: &Session, apps: &[&App]) -> String {
    let current = apps.first().map(|a| a.key.as_str()).unwrap_or("");
    let current_name = apps.first().map(|a| a.name.as_str()).unwrap_or("");
    let current_url = apps.first().map(|a| a.url.as_str()).unwrap_or("about:blank");

    let items: String = apps
        .iter()
        .map(|a| {
            format!(
                r##"<a class="ui-apps-item{cur}" href="#" data-app="{key}"><span class="ui-apps-badge">{badge}</span><span class="ui-apps-name">{name}</span></a>"##,
                cur = if a.key == current { " is-current" } else { "" },
                key = esc(&a.key),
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
        r#"<!doctype html><html><head><meta charset="utf-8"><title>forkable suite</title>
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
      <span class="ui-suitehead-product" id="product">{current_name}</span>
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
document.body.onclick=()=>{{appsMenu.classList.add('hidden');userMenu.classList.add('hidden')}};
document.querySelectorAll('.ui-apps-item').forEach(el=>el.onclick=(e)=>{{e.preventDefault();const a=apps[el.dataset.app];
  document.getElementById('app').src=a.url+'/enter?token='+encodeURIComponent(token);
  document.getElementById('product').textContent=a.name;
  document.querySelectorAll('.ui-apps-item').forEach(x=>x.classList.toggle('is-current',x===el));
  appsMenu.classList.add('hidden');}});
</script></body></html>"#,
        items = items,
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
/// `/admin/api/*` proxy (orgs, entitlements, members). Suite-admins only.
pub fn admin_page() -> String {
    // Raw string: the embedded JS/CSS use plenty of braces, so no format! here.
    r##"<!doctype html><html><head><meta charset="utf-8"><title>forkable suite — admin</title>
<link rel="stylesheet" href="/assets/tokens.css"><link rel="stylesheet" href="/assets/ui.css">
<style>
body{font-family:var(--font-sans);background:var(--bg);color:var(--ink);margin:0}
header{padding:14px 20px;border-bottom:1px solid var(--line);font-weight:600}
.wrap{display:grid;grid-template-columns:320px 1fr;gap:0;height:calc(100vh - 51px)}
.col{padding:18px;overflow:auto}.col.left{border-right:1px solid var(--line)}
h2{font-size:13px;text-transform:uppercase;letter-spacing:.04em;color:var(--muted);margin:0 0 10px}
.org{padding:9px 11px;border:1px solid var(--line);border-radius:var(--r-sm);margin-bottom:7px;cursor:pointer;background:var(--surface)}
.org.sel{border-color:var(--accent);box-shadow:0 0 0 1px var(--accent)}
.org b{display:block}.org span{color:var(--muted);font-size:12px}
label{display:block;font-size:12px;color:var(--muted);margin:10px 0 4px}
input{width:100%;box-sizing:border-box;padding:8px 10px;font:inherit;border:1px solid var(--line-strong);border-radius:var(--r-sm);background:var(--surface);color:var(--ink)}
button{margin-top:12px;padding:8px 14px;border:0;border-radius:var(--r-sm);background:var(--accent);color:var(--on-accent);font:inherit;font-weight:600;cursor:pointer}
table{width:100%;border-collapse:collapse;margin-top:8px}td,th{text-align:left;padding:6px 8px;border-bottom:1px solid var(--line);font-size:13px}
.msg{margin-top:10px;font-size:12.5px}.err{color:var(--danger)}.ok{color:var(--muted)}
.card{background:var(--surface);border:1px solid var(--line);border-radius:var(--r-md);padding:16px;margin-bottom:16px}
</style></head>
<body>
<header>forkable suite — admin · <a href="/" style="font-weight:400;font-size:13px">← back to apps</a></header>
<div class="wrap">
  <div class="col left">
    <h2>Organisations</h2>
    <div id="orgs"></div>
    <div class="card" style="margin-top:14px">
      <h2>New organisation</h2>
      <label>Name</label><input id="n-name" placeholder="Acme Inc">
      <label>Entitlements (comma-separated)</label><input id="n-ent" placeholder="grid0, word0">
      <button onclick="createOrg()">Create</button>
      <div id="n-msg" class="msg"></div>
    </div>
  </div>
  <div class="col" id="detail"><p class="ok">Select an organisation.</p></div>
</div>
<script>
const api=(m,p,b)=>fetch('/admin/api'+p,{method:m,headers:b?{'content-type':'application/json'}:{},body:b?JSON.stringify(b):undefined}).then(async r=>{const t=await r.text();let j;try{j=t?JSON.parse(t):null}catch(e){j=t}if(!r.ok)throw (j&&j.error)||('HTTP '+r.status);return j});
let sel=null;
async function loadOrgs(){try{const os=await api('GET','/v1/orgs');const el=document.getElementById('orgs');el.innerHTML='';os.forEach(o=>{const d=document.createElement('div');d.className='org'+(sel===o.id?' sel':'');d.onclick=()=>openOrg(o);d.innerHTML='<b></b><span></span>';d.querySelector('b').textContent=o.name;d.querySelector('span').textContent=(o.entitlements||[]).join(', ')||'no products';el.appendChild(d)})}catch(e){document.getElementById('orgs').innerHTML='<p class="err"></p>';document.querySelector('#orgs .err').textContent=e}}
async function createOrg(){const name=document.getElementById('n-name').value.trim();const ent=document.getElementById('n-ent').value.split(',').map(s=>s.trim()).filter(Boolean);const m=document.getElementById('n-msg');m.textContent='';m.className='msg';try{await api('POST','/v1/orgs',{name,entitlements:ent});document.getElementById('n-name').value='';document.getElementById('n-ent').value='';m.textContent='Created.';loadOrgs()}catch(e){m.className='msg err';m.textContent=e}}
async function openOrg(o){sel=o.id;loadOrgs();const d=document.getElementById('detail');d.innerHTML='<p class="ok">Loading…</p>';let members=[];try{members=await api('GET','/v1/orgs/'+o.id+'/members')}catch(e){}
  d.innerHTML=`<div class="card"><h2>${esc(o.name)}</h2>
    <label>Entitlements (comma-separated)</label><input id="e-ent">
    <button onclick="saveEnt('${o.id}')">Save entitlements</button><div id="e-msg" class="msg"></div></div>
    <div class="card"><h2>Members</h2><table id="mtbl"><tr><th>Email</th><th>Name</th></tr></table>
    <label>Invite by email</label><input id="m-email" placeholder="person@acme.test">
    <label>Name (optional)</label><input id="m-name">
    <button onclick="addMember('${o.id}')">Add member</button><div id="m-msg" class="msg"></div></div>`;
  document.getElementById('e-ent').value=(o.entitlements||[]).join(', ');
  const tbl=document.getElementById('mtbl');members.forEach(m=>{const r=tbl.insertRow();r.insertCell().textContent=m.email||'';r.insertCell().textContent=m.name||''});}
async function saveEnt(id){const ent=document.getElementById('e-ent').value.split(',').map(s=>s.trim()).filter(Boolean);const m=document.getElementById('e-msg');m.textContent='';m.className='msg';try{const o=await api('PUT','/v1/orgs/'+id+'/entitlements',{entitlements:ent});m.textContent='Saved.';loadOrgs();}catch(e){m.className='msg err';m.textContent=e}}
async function addMember(id){const email=document.getElementById('m-email').value.trim();const name=document.getElementById('m-name').value.trim();const m=document.getElementById('m-msg');m.textContent='';m.className='msg';try{await api('POST','/v1/orgs/'+id+'/members',{email,name:name||undefined});m.textContent='Added.';openOrg({id,name:document.querySelector('#detail h2').textContent,entitlements:document.getElementById('e-ent').value.split(',').map(s=>s.trim()).filter(Boolean)})}catch(e){m.className='msg err';m.textContent=e}}
function esc(s){const d=document.createElement('div');d.textContent=s;return d.innerHTML}
loadOrgs();
</script></body></html>"##.to_string()
}

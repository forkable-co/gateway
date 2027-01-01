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

/// The endonym (name in its own language) for a suite locale code; falls back to the
/// code. Kept small and in-shell so the picker needs no catalog fetch; mirrors the
/// `language.name` the apps show for the same codes.
fn locale_name(code: &str) -> &str {
    match code {
        "en" => "English",
        "mi" => "Te reo Māori",
        "sm" => "Gagana Sāmoa",
        "fr" => "Français",
        other => other,
    }
}

pub fn portal_page(brand: &str, s: &Session, apps: &[&App], is_admin: bool, locales: &[String]) -> String {
    // Suite-admins get an entry into the admin console; everyone else never sees it.
    let admin_item = if is_admin {
        r#"<a class="ui-usermenu-item" href="/admin" style="display:block;text-decoration:none">Admin console</a>
          <div class="ui-usermenu-sep"></div>"#
    } else {
        ""
    };
    let items: String = apps
        .iter()
        .map(|a| {
            format!(
                r##"<a class="ui-apps-item" href="#" data-app="{key}"><span class="ui-apps-badge" style="background:{accent};color:#fff">{badge}</span><span class="ui-apps-name">{name}</span></a>"##,
                key = esc(&a.key),
                accent = esc(a.accent()),
                badge = badge(&a.name),
                name = esc(&a.name),
            )
        })
        .collect();

    // Launcher tiles — the landing view. No app loads until one is picked.
    let launcher_tiles: String = apps
        .iter()
        .map(|a| {
            format!(
                r##"<button class="launcher-tile" data-app="{key}"><span class="launcher-badge" style="background:{accent}">{badge}</span><span class="launcher-name">{name}</span></button>"##,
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

    // The account-menu language picker: set the suite-wide preference once here and
    // every app follows (via the `locale` token claim). Shown only when the install
    // offers a non-English locale; English is always the first option. The current
    // selection comes from the user's own preference (empty ⇒ English).
    let lang_item = if locales.is_empty() {
        String::new()
    } else {
        let cur = if s.locale.is_empty() { "en" } else { s.locale.as_str() };
        let sel = |c: &str| if c == cur { " selected" } else { "" };
        let opts: String = std::iter::once("en".to_string())
            .chain(locales.iter().cloned())
            .map(|c| format!(r#"<option value="{v}"{s}>{n}</option>"#, v = esc(&c), s = sel(&c), n = esc(locale_name(&c))))
            .collect();
        format!(
            r#"<div class="ui-usermenu-item" style="display:flex;align-items:center;gap:10px" id="langRow"><span>Language</span><select id="langSel" class="zi-language-picker" style="margin-left:auto">{opts}</select></div>
          <div class="ui-usermenu-sep"></div>"#
        )
    };

    format!(
        r#"<!doctype html><html><head><meta charset="utf-8"><title>{brand} suite</title>
<link rel="stylesheet" href="/assets/tokens.css"><link rel="stylesheet" href="/assets/ui.css">
<style>html,body{{margin:0;height:100%;font-family:var(--font-sans);background:var(--bg)}}
.wrap{{display:flex;flex-direction:column;height:100vh}}
.pop{{position:absolute;z-index:20;margin-top:6px}}.hidden{{display:none}}
iframe{{flex:1;border:0;width:100%;background:var(--surface)}}
.launcher{{flex:1;overflow:auto;display:grid;place-items:center;background:var(--bg)}}
.launcher-inner{{width:min(900px,92%);padding:48px 0}}
.launcher-head{{font-size:13px;font-weight:600;letter-spacing:.05em;text-transform:uppercase;opacity:.55;margin:0 0 18px 4px}}
.launcher-grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(150px,1fr));gap:16px}}
.launcher-tile{{display:flex;flex-direction:column;align-items:flex-start;gap:12px;padding:18px;border:1px solid var(--line,#e4e4e7);border-radius:12px;background:var(--surface,#fff);cursor:pointer;font:inherit;text-align:left;transition:border-color .12s,box-shadow .12s}}
.launcher-tile:hover{{border-color:var(--accent,#6b7280);box-shadow:0 2px 12px rgba(0,0,0,.06)}}
.launcher-badge{{width:40px;height:40px;border-radius:10px;display:grid;place-items:center;color:#fff;font-weight:700;font-size:16px}}
.launcher-name{{font-size:15px;font-weight:600;color:var(--ink,#18181b)}}
.zi-language-picker{{font:inherit;font-size:.8rem;color:inherit;background:var(--surface-2,#f4f4f5);border:1px solid var(--line,#d4d4d8);border-radius:6px;padding:.25rem .5rem;max-width:12rem;cursor:pointer}}
.zi-language-picker:hover{{border-color:var(--accent,#6b7280)}}
.zi-language-picker:focus-visible{{outline:2px solid var(--accent,#6b7280);outline-offset:1px}}</style></head>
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
        <span class="ui-suitehead-product" id="product" style="font-size:15px;font-weight:600;cursor:pointer" title="Back to your apps" onclick="showLauncher()">Home</span>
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
          {lang_item}
          {admin_item}
          <form method="post" action="/logout"><button class="ui-usermenu-item" type="submit" style="width:100%;border:0;background:none;text-align:left;cursor:pointer;font:inherit">Sign out</button></form>
        </div>
      </div>
    </div>
  </header>
  <iframe id="app" class="hidden"></iframe>
  <div id="launcher" class="launcher"><div class="launcher-inner"><div class="launcher-head">Your apps</div><div class="launcher-grid">{launcher_tiles}</div></div></div>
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
// Language picker: set the suite-wide preference via id0, then re-auth so the fresh
// token carries the new locale claim and every app picks it up.
const langSel=document.getElementById('langSel');
if(langSel){{langSel.addEventListener('click',(e)=>e.stopPropagation());
  langSel.onchange=()=>{{langSel.disabled=true;
    fetch('/account/locale',{{method:'POST',headers:{{'content-type':'application/json'}},body:JSON.stringify({{locale:langSel.value}})}})
      .then(r=>{{if(r.ok)location.href='/login';else langSel.disabled=false;}}).catch(()=>{{langSel.disabled=false;}});}};}}
function showLauncher(){{document.getElementById('app').classList.add('hidden');
  document.getElementById('launcher').classList.remove('hidden');
  document.getElementById('product').textContent='Home';
  document.querySelectorAll('.ui-apps-item').forEach(x=>x.classList.remove('is-current'));
  appsMenu.classList.add('hidden');}}
function openApp(key,open){{const a=apps[key];if(!a)return false;
  let src=a.url+'/enter?token='+encodeURIComponent(token);
  if(open)src+='&open='+encodeURIComponent(open);
  const f=document.getElementById('app');f.src=src;f.classList.remove('hidden');
  document.getElementById('launcher').classList.add('hidden');
  document.getElementById('product').textContent=a.name;
  document.querySelectorAll('.ui-apps-item').forEach(x=>x.classList.toggle('is-current',x.dataset.app===key));
  appsMenu.classList.add('hidden');try{{localStorage.setItem('suite:lastApp',key)}}catch(e){{}}return true;}}
document.querySelectorAll('.ui-apps-item,.launcher-tile').forEach(el=>el.onclick=(e)=>{{e.preventDefault();openApp(el.dataset.app);}});
// Land on the launcher; a returning session restores the app you last had open.
try{{const _l=localStorage.getItem('suite:lastApp');if(_l&&apps[_l])openApp(_l);else showLauncher();}}catch(e){{showLauncher();}}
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
        lang_item = lang_item,
        launcher_tiles = launcher_tiles,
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
pub fn admin_page(brand: &str, s: &Session, updates_enabled: bool, apps: &[App]) -> String {
    let initial = s
        .name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());
    let org = s.org.get(..8).unwrap_or(&s.org);
    // The admin-plane nav appears only when there's more than one area to move
    // between (i.e. updater is wired); Organisations is the current tab here.
    let nav = admin_nav("orgs", updates_enabled);
    // The products this deployment offers, injected as JSON so the org editor renders
    // an entitlement checkbox per product instead of free-text keys.
    let products = serde_json::to_string(
        &apps.iter().map(|a| serde_json::json!({ "key": a.key, "name": a.name })).collect::<Vec<_>>(),
    )
    .unwrap_or_else(|_| "[]".to_string());
    // Raw template (the JS/CSS use braces); user fields spliced via replace().
    PAGE.replace("__NAME__", &esc(&s.name))
        .replace("__EMAIL__", &esc(&s.email))
        .replace("__ORG__", &esc(org))
        .replace("__INITIAL__", &esc(&initial))
        .replace("__BRAND__", &esc(brand))
        .replace("__NAV__", &nav)
        .replace("__PRODUCTS__", &products)
}

/// The admin-plane tab nav (Organisations / Updates). `current` is "orgs" or
/// "updates"; empty when Updates isn't available so the single-area admin UI is
/// unchanged.
fn admin_nav(current: &str, updates_enabled: bool) -> String {
    if !updates_enabled {
        return String::new();
    }
    let cur = |tab: &str| if tab == current { " is-current" } else { "" };
    format!(
        r#"<nav class="adminnav"><a class="adminnav-link{o}" href="/admin">Organisations</a><a class="adminnav-link{u}" href="/admin/updates">Updates</a></nav>"#,
        o = cur("orgs"),
        u = cur("updates"),
    )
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
.adminnav{display:flex;gap:2px;margin-left:12px}
.adminnav-link{font-size:13px;color:var(--muted);text-decoration:none;padding:6px 11px;border-radius:var(--r-sm);font-weight:600}
.adminnav-link:hover{background:var(--surface-2);color:var(--ink)}
.adminnav-link.is-current{color:var(--ink);background:var(--surface-2)}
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
      __NAV__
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
const PRODUCTS=__PRODUCTS__;
const entBoxes=(s)=>PRODUCTS.map(p=>'<label style="display:inline-flex;align-items:center;gap:6px;font-size:14px;margin:4px 16px 4px 0"><input type="checkbox" value="'+esc(p.key)+'"'+((s||[]).indexOf(p.key)>=0?' checked':'')+'> '+esc(p.name)+'</label>').join('')||'<span class="muted">No products in this deployment.</span>';
const checkedEnts=id=>[...document.getElementById(id).querySelectorAll('input:checked')].map(c=>c.value);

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
    <label>Products</label><div id="c-ent" style="margin-top:6px">${entBoxes([])}</div>
    <div style="margin-top:16px"><button class="btn btn-primary" id="c-btn" onclick="createOrg(this)">Create organisation</button></div>
    <div id="c-msg" class="msg"></div></div>`;document.getElementById('c-name').focus()}

async function createOrg(btn){const name=val('c-name'),ent=checkedEnts('c-ent'),m=document.getElementById('c-msg');m.className='msg';m.textContent='';
  if(!name){m.className='msg err';m.textContent='Name is required.';return}
  busy(btn,true);try{const o=await api('POST','/v1/orgs',{name,entitlements:ent});await loadOrgs();openOrg(o.id)}catch(e){m.className='msg err';m.textContent=e}finally{busy(btn,false)}}

async function openOrg(id){sel=id;loadOrgs();const d=document.getElementById('detail');d.innerHTML='<div class="empty"><span class="spin"></span></div>';
  const o=orgs.find(x=>x.id===id)||{id,name:'',entitlements:[]};let members=[];try{members=await api('GET','/v1/orgs/'+id+'/members')}catch(e){}
  d.innerHTML=`<div class="title"></div><div class="sub">org ${esc(id)}</div>
    <div class="sec"><h2>Entitlements</h2>
      <label>Products</label><div id="e-ent" style="margin-top:6px"></div>
      <div style="margin-top:14px"><button class="btn btn-primary btn-sm" id="e-btn" onclick="saveEnt('${id}',this)">Save</button></div>
      <div id="e-msg" class="msg"></div></div>
    <div class="sec"><h2>Members</h2><table><thead><tr><th>Email</th><th>Name</th><th></th></tr></thead><tbody id="mtb"></tbody></table>
      <div class="row" style="margin-top:14px"><div><label>Invite by email</label><input id="m-email" placeholder="person@acme.test"></div><div><label>Name <span class="muted">(optional)</span></label><input id="m-name"></div><button class="btn btn-primary" id="m-btn" onclick="addMember('${id}',this)">Add</button></div>
      <div id="m-msg" class="msg"></div></div>
    <div class="sec danger-zone"><h2>Danger zone</h2><div style="display:flex;align-items:center;justify-content:space-between;gap:12px"><span class="muted" style="font-size:13px">Delete this organisation and its membership.</span><span id="del-wrap"><button class="btn btn-danger btn-sm" onclick="askDelete('${id}')">Delete organisation</button></span></div><div id="d-msg" class="msg"></div></div>`;
  d.querySelector('.title').textContent=o.name;document.getElementById('e-ent').innerHTML=entBoxes(o.entitlements||[]);
  renderMembers(members)}

function renderMembers(members){const tb=document.getElementById('mtb');tb.innerHTML='';
  if(!members.length){tb.innerHTML='<tr><td colspan="3" class="muted" style="padding:14px 6px">No members yet.</td></tr>';return}
  members.forEach(m=>{const tr=el('<tr><td></td><td></td><td style="text-align:right"></td></tr>');
    tr.children[0].textContent=m.email||'';tr.children[1].textContent=m.name||'';
    const b=el('<button class="btn btn-danger btn-sm">Remove</button>');b.onclick=()=>removeMember(sel,m.id,b);tr.children[2].appendChild(b);tb.appendChild(tr)})}

async function saveEnt(id,btn){const ent=checkedEnts('e-ent'),m=document.getElementById('e-msg');m.className='msg';m.textContent='';busy(btn,true);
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

/// The suite **Updates** UI — read-only in phase 1. A self-contained page that reads
/// updater through the gateway's `/admin/updates/api/*` proxy and renders the
/// per-component diff + the recommended bundle, TrueNAS-style. Suite-admins only.
/// Only served when updater is wired, so the nav always shows both tabs here.
pub fn updates_page(brand: &str, s: &Session) -> String {
    let initial = s
        .name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());
    let org = s.org.get(..8).unwrap_or(&s.org);
    UPDATES_PAGE
        .replace("__NAME__", &esc(&s.name))
        .replace("__EMAIL__", &esc(&s.email))
        .replace("__ORG__", &esc(org))
        .replace("__INITIAL__", &esc(&initial))
        .replace("__BRAND__", &esc(brand))
        .replace("__NAV__", &admin_nav("updates", true))
}

const UPDATES_PAGE: &str = r###"<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>__BRAND__ suite — updates</title>
<link rel="stylesheet" href="/assets/tokens.css"><link rel="stylesheet" href="/assets/ui.css">
<style>
*{box-sizing:border-box}
html,body{margin:0;height:100%;font-family:var(--font-sans);background:var(--bg);color:var(--ink)}
a{color:inherit}
.wrap{display:flex;flex-direction:column;height:100vh}
.applink{font-size:13px;color:var(--muted);text-decoration:none;padding:6px 10px;border-radius:var(--r-sm)}
.applink:hover{background:var(--surface-2);color:var(--ink)}
.adminnav{display:flex;gap:2px;margin-left:12px}
.adminnav-link{font-size:13px;color:var(--muted);text-decoration:none;padding:6px 11px;border-radius:var(--r-sm);font-weight:600}
.adminnav-link:hover{background:var(--surface-2);color:var(--ink)}
.adminnav-link.is-current{color:var(--ink);background:var(--surface-2)}
main{flex:1;overflow:auto;padding:24px}
.container{max-width:760px;margin:0 auto}
.btn{display:inline-flex;align-items:center;gap:6px;padding:8px 14px;border-radius:var(--r-sm);border:1px solid transparent;font:inherit;font-weight:600;font-size:13px;cursor:pointer}
.btn[disabled]{opacity:.55;cursor:not-allowed}
.btn-primary{background:var(--accent);color:var(--on-accent)}
.btn-ghost{background:var(--surface);border:1px solid var(--line-strong);color:var(--ink)}
.banner{display:flex;align-items:center;justify-content:space-between;gap:16px;background:var(--surface);border:1px solid var(--line);border-radius:var(--r-lg);padding:18px 20px;margin-bottom:18px;box-shadow:var(--shadow-xs)}
.banner.up{border-color:var(--accent)}
.banner h1{font-size:17px;margin:0 0 3px}
.banner p{margin:0;color:var(--muted);font-size:13px}
.card{background:var(--surface);border:1px solid var(--line);border-radius:var(--r-lg);padding:15px 18px;margin-bottom:12px;box-shadow:var(--shadow-xs)}
.card-top{display:flex;align-items:flex-start;justify-content:space-between;gap:12px}
.comp{display:flex;align-items:center;gap:9px}
.comp .nm{font-weight:650;font-size:15px}
.ver{font-family:var(--font-mono);font-size:13px;color:var(--muted);margin-top:4px}
.ver b{color:var(--ink)}
.meta{font-size:12px;color:var(--muted);margin-top:6px;display:flex;flex-wrap:wrap;gap:6px}
.pill{font-size:11px;padding:2px 8px;border-radius:999px;font-weight:600}
.pill-patch{background:var(--surface-2);color:var(--muted)}
.pill-minor{background:var(--accent-weak);color:var(--accent-ink)}
.pill-major{background:var(--danger-weak);color:var(--danger)}
.status{font-size:12px;font-weight:600;white-space:nowrap}
.status.update{color:var(--accent-ink)}
.status.uptodate{color:var(--muted)}
.status.blocked{color:var(--danger)}
.warn{color:var(--danger)}
details.notes{margin-top:10px}
details.notes summary{cursor:pointer;font-size:12.5px;color:var(--accent-ink);font-weight:600}
details.notes .body{margin-top:8px;font-size:13px;color:var(--ink);white-space:pre-wrap}
.prov{margin-top:6px;font-size:11.5px;color:var(--muted);font-family:var(--font-mono)}
.aside{display:flex;flex-direction:column;align-items:flex-end;gap:8px}
.empty,.msg{color:var(--muted);font-size:14px}
.msg.err{color:var(--danger)}
.foot{margin-top:18px;font-size:12px;color:var(--muted);text-align:center}
.spin{display:inline-block;width:14px;height:14px;border:2px solid var(--line-strong);border-top-color:var(--accent);border-radius:50%;animation:sp .7s linear infinite;vertical-align:-2px}
@keyframes sp{to{transform:rotate(360deg)}}
.pop{position:absolute;z-index:30;margin-top:6px}.hidden{display:none}
</style></head>
<body><div class="wrap">
  <header class="ui-suitehead">
    <div class="ui-suitehead-left">
      <span class="ui-suitehead-brand">__BRAND__</span>
      <span class="ui-suitehead-product">Admin</span>
      __NAV__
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
  <main><div class="container">
    <div id="banner"></div>
    <div id="progress"></div>
    <div id="list"></div>
    <div class="foot">Updates apply as a tested suite bundle. A failed upgrade rolls back automatically; a completed database migration is not reversible.</div>
  </div></main>
</div>
<script>
const esc=s=>{const d=document.createElement('div');d.textContent=s==null?'':s;return d.innerHTML};
const el=h=>{const t=document.createElement('template');t.innerHTML=h.trim();return t.content.firstChild};
const api=(m,p,body)=>fetch('/admin/updates/api'+p,{method:m,headers:body?{'content-type':'application/json'}:{},body:body?JSON.stringify(body):undefined}).then(async r=>{const t=await r.text();let j=null;try{j=t?JSON.parse(t):null}catch(e){}if(!r.ok)throw ((j&&j.error)||('request failed ('+r.status+')'));return j});
const busy=(btn,on)=>{if(!btn)return;btn.disabled=on;btn.dataset.l=btn.dataset.l||btn.innerHTML;btn.innerHTML=on?'<span class="spin"></span>':btn.dataset.l};
const KIND={patch:'pill-patch',minor:'pill-minor',major:'pill-major'};

function banner(u){const b=document.getElementById('banner');
  if(u.recommended_bundle){b.className='banner up';b.innerHTML=`<div><h1>Suite ${esc(u.recommended_bundle)} available</h1><p>A tested update to the whole suite — the recommended one-click move. Per-component detail below.</p></div>`;
    const btn=el('<button class="btn btn-primary">Update suite</button>');btn.onclick=()=>confirmBundle(u.recommended_bundle,b);b.appendChild(btn);return}
  if(u.updates_available){b.className='banner';b.innerHTML='<div><h1>Component updates available</h1><p>Newer versions are available for some components below.</p></div>';return}
  b.className='banner';b.innerHTML='<div><h1>You\u2019re up to date</h1><p></p></div>';b.querySelector('p').textContent='Every component is running the newest version in the '+u.channel+' channel.'}

function card(c){
  const wrap=el('<div class="card"></div>');
  const top=el('<div class="card-top"></div>');
  const left=el('<div></div>');
  const comp=el('<div class="comp"></div>');
  const nm=el('<span class="nm"></span>');nm.textContent=c.display_name;comp.appendChild(nm);
  if(c.status==='update'&&KIND[c.kind]){const k=el('<span class="pill"></span>');k.classList.add(KIND[c.kind]);k.textContent=c.kind;comp.appendChild(k)}
  left.appendChild(comp);
  const ver=el('<div class="ver"></div>');
  if(c.available&&c.status!=='up_to_date'){ver.innerHTML=esc(c.current)+' \u2192 <b>'+esc(c.available)+'</b>'}else{ver.innerHTML='<b>'+esc(c.current)+'</b>'}
  left.appendChild(ver);
  const meta=el('<div class="meta"></div>');
  if(c.app_version){const x=el('<span></span>');x.textContent='image '+c.app_version;meta.appendChild(x)}
  if(c.available){const mg=el('<span></span>');mg.textContent='\u00b7 '+c.migrations;if(c.migrations==='irreversible')mg.className='warn';meta.appendChild(mg);
    const sg=el('<span></span>');if(c.signed){sg.textContent='\u00b7 signed'}else{sg.textContent='\u00b7 unverified signature';sg.className='warn'}meta.appendChild(sg)}
  if(meta.childNodes.length)left.appendChild(meta);
  top.appendChild(left);
  const aside=el('<div class="aside"></div>');
  const st=el('<span class="status"></span>');
  if(c.status==='update'){st.classList.add('update');st.textContent='Update available'}
  else if(c.status==='blocked'){st.classList.add('blocked');st.textContent='Blocked'}
  else{st.classList.add('uptodate');st.textContent='Up to date'}
  aside.appendChild(st);
  if(c.status==='update'){aside.appendChild(el('<button class="btn btn-ghost" disabled title="Components update together as the suite bundle — use Update suite">Update</button>'))}
  top.appendChild(aside);
  wrap.appendChild(top);
  if(c.status==='blocked'&&c.available){const bl=el('<div class="prov"></div>');bl.textContent='Version '+c.available+' needs a change elsewhere first — take the suite update instead.';wrap.appendChild(bl)}
  if(c.notes){const d=el('<details class="notes"><summary>What\u2019s new</summary><div class="body"></div></details>');d.querySelector('.body').textContent=c.notes;wrap.appendChild(d)}
  if(c.provenance&&c.provenance.length){const p=el('<div class="prov"></div>');p.textContent='Built with: '+c.provenance.join(', ');wrap.appendChild(p)}
  return wrap}

const showProgress=h=>{document.getElementById('progress').innerHTML=h};

// Inline confirm, then apply — matching the admin page's no-dialog style.
function confirmBundle(target,b){
  b.querySelectorAll('button').forEach(x=>x.remove());
  const yes=el('<button class="btn btn-primary"></button>');yes.textContent='Update to '+target;
  const no=el('<button class="btn btn-ghost" style="margin-left:6px">Cancel</button>');
  yes.onclick=()=>applyBundle(target,yes);no.onclick=()=>load();
  b.appendChild(yes);b.appendChild(no)}

async function applyBundle(target,btn){busy(btn,true);
  try{await api('POST','/v1/apply',{target})}
  catch(e){busy(btn,false);showProgress('<div class="banner"><div><h1>Can\u2019t start the update</h1><p></p></div></div>');document.querySelector('#progress p').textContent=e;return}
  document.getElementById('banner').innerHTML='';pollApply()}

async function pollApply(){let s;try{s=await api('GET','/v1/apply/status')}catch(e){showProgress('');return}
  const p=document.getElementById('progress');
  if(s.state==='running'){p.innerHTML='<div class="banner"><div><h1><span class="spin"></span> Updating to '+esc(s.target)+'\u2026</h1><p>Running the upgrade — this can take a few minutes.</p></div></div>';setTimeout(pollApply,3000);return}
  const done=(cls,h1,sub)=>{p.innerHTML='<div class="banner '+cls+'"><div><h1>'+h1+'</h1><p>'+esc(sub)+'</p></div></div>';const r=el('<button class="btn btn-ghost">Refresh</button>');r.onclick=()=>{showProgress('');load()};p.firstChild.appendChild(r)};
  if(s.state==='succeeded'){done('up','Updated to '+esc(s.target)+' \u2713','The suite is now on the new version.');return}
  if(s.state==='rolled_back'){done('','Rolled back \u2713','The release was restored to its previous version.');return}
  if(s.state==='failed'){const w=el('<div class="banner"><div><h1>Update failed</h1><p></p></div></div>');w.querySelector('p').textContent=s.error;const rb=el('<button class="btn btn-ghost" style="color:var(--danger)">Roll back</button>');rb.onclick=()=>rollback(rb);w.appendChild(rb);p.innerHTML='';p.appendChild(w);
    if(s.log){const d=el('<details class="notes" style="margin-top:8px"><summary>helm log</summary><div class="body"></div></details>');d.querySelector('.body').textContent=s.log;p.appendChild(d)}return}
  showProgress('')}

async function rollback(btn){busy(btn,true);try{await api('POST','/v1/rollback')}catch(e){busy(btn,false);return}pollApply()}

async function load(){const list=document.getElementById('list');list.innerHTML='<div class="msg"><span class="spin"></span> Checking for updates\u2026</div>';
  let u;try{u=await api('GET','/v1/updates')}catch(e){document.getElementById('banner').innerHTML='';list.innerHTML='<div class="msg err"></div>';list.firstChild.textContent=e;return}
  banner(u);list.innerHTML='';
  (u.components||[]).forEach(c=>list.appendChild(card(c)));
  // Resume showing progress if an apply is in flight (e.g. after a reload).
  api('GET','/v1/apply/status').then(s=>{if(s&&s.state==='running'){document.getElementById('banner').innerHTML='';pollApply()}}).catch(()=>{})}

const ub=document.getElementById('userBtn'),um=document.getElementById('userMenu');
ub.onclick=e=>{e.stopPropagation();um.classList.toggle('hidden')};document.body.onclick=()=>um.classList.add('hidden');
load();
</script></body></html>"###;

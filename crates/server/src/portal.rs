//! The gateway's two pages: the sign-in form and the portal (the `@0/ui` shell +
//! an iframe showing the selected app). Server-rendered HTML; the shell uses the
//! real `@0/ui` styles served from `/assets`.

use crate::config::App;
use crate::id0_client::Session;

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

pub fn login_page(error: &str) -> String {
    let err = if error.is_empty() {
        String::new()
    } else {
        format!(r#"<div class="err">{}</div>"#, esc(error))
    };
    format!(
        r#"<!doctype html><html><head><meta charset="utf-8"><title>forkable suite — sign in</title>
<link rel="stylesheet" href="/assets/tokens.css"><link rel="stylesheet" href="/assets/ui.css">
<style>body{{font-family:var(--font-sans);background:var(--bg);color:var(--ink);display:grid;place-items:center;height:100vh;margin:0}}
.card{{background:var(--surface);border:1px solid var(--line-strong);border-radius:var(--r-lg);box-shadow:var(--shadow-lg);padding:28px;width:320px}}
h1{{font-size:18px;margin:0 0 4px}}.sub{{color:var(--muted);font-size:13px;margin:0 0 18px}}
label{{display:block;font-size:12px;color:var(--muted);margin:10px 0 4px}}
input{{width:100%;box-sizing:border-box;padding:9px 11px;font:inherit;border:1px solid var(--line-strong);border-radius:var(--r-sm);background:var(--surface);color:var(--ink)}}
button{{margin-top:16px;width:100%;padding:10px;border:0;border-radius:var(--r-sm);background:var(--accent);color:var(--on-accent);font:inherit;font-weight:600;cursor:pointer}}
.err{{color:var(--danger);font-size:12.5px;margin-top:10px}}</style></head>
<body><form class="card" method="post" action="/login">
<h1>forkable suite</h1><p class="sub">One sign-in for every product.</p>
<label>Email</label><input name="email" type="email" autofocus>
<label>Password</label><input name="password" type="password">
<button type="submit">Sign in</button>{err}</form></body></html>"#,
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

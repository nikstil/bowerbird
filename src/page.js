// Runs in every page the app shows: says when you press Esc, and lets a controller move through the page.
// OWN: a page from your own computer. KEPT: what the app saved of it last time.
(() => {
  if (window.top !== window || window.menuPage || location.host === 'accounts.google.com') return; // nothing of the app's belongs where you sign in
  Object.defineProperty(window, 'menuPage', { value: true });
  const say = text => { try { chrome.webview.postMessage(text); } catch { /* not in the app */ } };
  const writes = el => el && (el.isContentEditable || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || (el.tagName === 'INPUT' && !/^(button|checkbox|radio|range|submit|reset|color|file|image)$/.test(el.type)));

  // Esc is for the page first. Only when the page does nothing with it, it leads back to the menu.
  addEventListener('keydown', e => {
    if (!e.isTrusted) return;
    mark(null);
    if (e.key !== 'Escape' || e.repeat) return;
    const el = document.activeElement, busy = document.fullscreenElement || document.querySelector('dialog[open]');
    setTimeout(() => { if (e.defaultPrevented || busy) return; if (writes(el)) el.blur(); else say('esc'); });
  }, true);
  addEventListener('pointerdown', () => mark(null), true);

  /* ---------- What the page plays ---------- */

  // Everything that was ever started, also when it isn't part of the page, and the buttons the page gives to Windows.
  const played = new Set(), acts = {}; let lead = null, told = '', cover = '', soon = 0;
  try {
    const play = HTMLMediaElement.prototype.play; HTMLMediaElement.prototype.play = function (...a) { watch(this); return play.apply(this, a); };
    const set = MediaSession.prototype.setActionHandler; MediaSession.prototype.setActionHandler = function (name, f) { acts[name] = f; later(); return set.call(this, name, f); };
  } catch { /* an old engine */ }
  function watch(m) { if (played.has(m)) return; played.add(m); for (const e of ['play', 'playing', 'pause', 'ended', 'loadedmetadata', 'durationchange', 'seeked', 'ratechange', 'volumechange', 'emptied', 'resize']) m.addEventListener(e, () => { if (!m.paused) choose(m); later(); }); }
  addEventListener('play', e => { if (e.target instanceof HTMLMediaElement) { watch(e.target); choose(e.target); later(); } }, true);
  const there = m => m && (m.duration > 8 || m.duration === Infinity) && (m.currentSrc || m.srcObject); // something to listen to, not a sound of the page itself
  const real = m => there(m) && !m.muted && m.volume > 0; // and not a silent preview
  const choose = m => { if (real(m)) lead = m; };
  const later = () => { clearTimeout(soon); soon = setTimeout(tell, 120); };
  const clean = s => String(s || '').trim().slice(0, 300);
  function tell() {
    if (!there(lead) || lead.paused) for (const m of played) if (real(m) && !m.paused && !m.ended) lead = m;
    if (!there(lead)) { if (told) { told = ''; cover = ''; say('media off'); } return; }
    const d = navigator.mediaSession && navigator.mediaSession.metadata, live = lead.duration === Infinity, on = !lead.paused && !lead.ended;
    const art = d && d.artwork && d.artwork.length ? [...d.artwork].sort((a, b) => (parseInt(b.sizes) || 0) - (parseInt(a.sizes) || 0))[0].src : '';
    const now = { on: !!on, title: clean(d && d.title) || clean(document.title.replace(/^\(\d+\)\s*/, '')), artist: clean(d && d.artist), album: clean(d && d.album), secs: live || !isFinite(lead.duration) ? 0 : lead.duration, at: lead.currentTime || 0, rate: lead.playbackRate, volume: lead.muted ? 0 : lead.volume, next: !!(acts.nexttrack || after()), back: !!acts.previoustrack || !live, seek: !live, video: lead instanceof HTMLVideoElement && lead.videoWidth > 0 && lead.isConnected && lead.getClientRects().length > 0, shape: lead.videoHeight ? lead.videoWidth / lead.videoHeight : 0 };
    const text = JSON.stringify(now); if (text !== told) { told = text; say('media ' + text); }
    const key = art || (now.video ? now.title : ''); if (key && key !== cover) { cover = key; picture(art, key); }
  }
  setInterval(() => { if (lead && !lead.paused) tell(); }, 4000);
  // Its cover, small enough to send. If the website keeps it to itself, the picture the film is at.
  async function picture(url, key) {
    const send = (from, w, h) => { const k = Math.min(1, 720 / Math.max(w, h)), c = document.createElement('canvas'); c.width = Math.round(w * k); c.height = Math.round(h * k); c.getContext('2d').drawImage(from, 0, 0, c.width, c.height); const d = c.toDataURL('image/jpeg', 0.9).split(',')[1]; if (key === cover && d.length > 600) say('cover ' + d); return true; };
    if (url) try { const r = await fetch(url); if (r.ok) { const b = await createImageBitmap(await r.blob()); if (send(b, b.width, b.height)) return; } } catch { /* another way, then */ }
    if (url) try { const i = new Image(); i.crossOrigin = 'anonymous'; i.src = url; await i.decode(); if (send(i, i.naturalWidth, i.naturalHeight)) return; } catch { /* and another */ }
    for (const wait of [300, 1500, 4000]) { await new Promise(r => setTimeout(r, wait)); if (key !== cover) return; try { if (lead instanceof HTMLVideoElement && lead.videoWidth && lead.readyState > 1 && send(lead, lead.videoWidth, lead.videoHeight)) return; } catch { return say('cover'); } }
  }
  // YouTube has a button for the next film, but doesn't always tell Windows about it.
  const after = () => { const b = document.querySelector('#movie_player .ytp-next-button'); return b && b.style.display !== 'none' && b.getAttribute('aria-disabled') !== 'true' ? b : null; };
  // The buttons. The page's own way first, so it knows about it, and then the plain one if nothing happened.
  const use = (name, more) => { try { if (acts[name]) { acts[name]({ action: name, ...more }); return true; } } catch { /* the plain way, then */ } return false; };
  function media(what, n) {
    const m = lead; if (what === 'toggle') what = m && !m.paused && !m.ended ? 'pause' : 'play';
    if (what === 'pause') { use('pause'); setTimeout(() => { if (m && !m.paused) m.pause(); later(); }, 160); }
    else if (what === 'play') { use('play'); setTimeout(() => { if (m && m.paused) m.play().catch(() => {}); later(); }, 160); }
    else if (what === 'next') use('nexttrack') || (after() && (own = true, after().click(), own = false, true)) || (m && isFinite(m.duration) && (m.currentTime = m.duration - 0.2));
    else if (what === 'back') use('previoustrack') || (m && (m.currentTime = 0));
    else if (what === 'seek' && m) { if (!use('seekto', { seekTime: +n, fastSeek: false })) m.currentTime = +n; setTimeout(() => { if (Math.abs(m.currentTime - n) > 4) m.currentTime = +n; later(); }, 250); }
    else if (what === 'volume' && m) { m.volume = Math.max(0, Math.min(1, +n)); m.muted = +n <= 0; later(); }
    else if (what === 'solo') solo(n === 'on');
    else if (what === 'say') { told = ''; cover = ''; tell(); }
  }
  // Only the film, as large as the page: for the small player in the corner and for the player page.
  // While it's alone, pressing it is the app's business, except for what an advert offers.
  let alone = null, looks = null, own = false;
  const advert = e => e.target instanceof Element && e.target.closest('[class*="skip-ad" i],[class*="ad-skip" i],.ytp-ad-player-overlay-layout,.ytp-ad-overlay-container');
  for (const e of ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click', 'dblclick', 'contextmenu']) addEventListener(e, ev => { if (!alone || own || advert(ev)) return; ev.preventDefault(); ev.stopImmediatePropagation(); if (e === 'click' && ev.isTrusted) say('tap'); }, true);
  function solo(on) {
    if (alone) { for (const [el, name] of alone) el.removeAttribute(name); alone = null; if (looks) document.adoptedStyleSheets = document.adoptedStyleSheets.filter(s => s !== looks); dispatchEvent(new Event('resize')); }
    if (!on || !(lead instanceof HTMLVideoElement) || !lead.isConnected) return;
    if (!looks) { looks = new CSSStyleSheet(); looks.replaceSync('[data-menu-path]{transform:none!important;filter:none!important;perspective:none!important;contain:none!important;container-type:normal!important;will-change:auto!important;backdrop-filter:none!important;clip-path:none!important;mask:none!important;opacity:1!important;z-index:2147483646!important;overflow:visible!important}[data-menu-solo]{position:fixed!important;inset:0!important;width:100vw!important;height:100vh!important;max-width:none!important;max-height:none!important;min-width:0!important;min-height:0!important;margin:0!important;padding:0!important;border:0!important;border-radius:0!important;transform:none!important;z-index:2147483647!important;background:#000!important}video[data-menu-solo]{object-fit:contain!important}[data-menu-solo],[data-menu-solo] *{cursor:pointer!important}#movie_player[data-menu-solo]>:not(.html5-video-container,.video-ads,.ytp-ad-module,.ytp-caption-window-container,.ytp-spinner),[data-menu-solo] :is(.ytp-chrome-bottom,.ytp-chrome-top,.ytp-gradient-bottom,.ytp-gradient-top,.ytp-pause-overlay,.ytp-pause-overlay-container,.ytp-ce-element,.ytp-iv-player-content,.ytp-large-play-button,.ytp-bezel-text-wrapper,.ytp-tooltip,.ytp-overlays-container,.ytp-fullscreen-grid,.ytp-fullscreen-quick-actions){display:none!important}html{overflow:hidden!important}'); }
    const it = lead.closest('#movie_player,.html5-video-player,[data-a-target="video-player"]') || lead; alone = [[it, 'data-menu-solo']]; it.setAttribute('data-menu-solo', '');
    for (let el = it.parentElement; el && el !== document.documentElement; el = el.parentElement) { el.setAttribute('data-menu-path', ''); alone.push([el, 'data-menu-path']); }
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, looks]; dispatchEvent(new Event('resize')); setTimeout(() => dispatchEvent(new Event('resize')), 200);
  }

  /* ---------- Controller ---------- */

  const all = 'a[href],button,input:not([type=hidden]),select,textarea,summary,[role=button],[role=link],[role=tab],[role=menuitem],[onclick],[tabindex]:not([tabindex="-1"])';
  let at = null, sheet = null;
  const box = el => {
    if (!el.isConnected || el.disabled) return null;
    const b = el.getBoundingClientRect();
    return b.width < 6 || b.height < 6 || !el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) ? null : b;
  };
  const inside = b => b.bottom > 8 && b.top < innerHeight - 8 && b.right > 8 && b.left < innerWidth - 8;
  function mark(el) {
    if (at) at.removeAttribute('data-menu-at');
    at = el;
    if (!el) return;
    if (!sheet) { sheet = new CSSStyleSheet(); sheet.replaceSync('[data-menu-at]{outline:3px solid #fff!important;outline-offset:3px!important;box-shadow:0 0 0 7px rgba(8,16,32,.72)!important}'); }
    if (!document.adoptedStyleSheets.includes(sheet)) document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
    el.setAttribute('data-menu-at', '');
    el.focus({ preventScroll: true });
    el.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'smooth' });
  }
  function go(dx, dy) {
    const from = at && box(at), list = [...document.querySelectorAll(all)].filter(el => el !== at).map(el => [el, box(el)]).filter(x => x[1]);
    if (!from || !inside(from)) { const first = list.find(x => inside(x[1])); return first ? mark(first[0]) : roll(dx * innerWidth * 0.6, dy * innerHeight * 0.6, true); }
    const cx = from.left + from.width / 2, cy = from.top + from.height / 2;
    let best = null, least = Infinity;
    for (const [el, b] of list) {
      if (el.contains(at) || at.contains(el)) continue;
      const x = b.left + b.width / 2 - cx, y = b.top + b.height / 2 - cy;
      if ((dx ? x * dx : y * dy) < 4) continue;
      const along = Math.max(0, dx > 0 ? b.left - from.right : dx < 0 ? from.left - b.right : dy > 0 ? b.top - from.bottom : from.top - b.bottom);
      const beside = dx ? Math.max(0, b.top - from.bottom, from.top - b.bottom) : Math.max(0, b.left - from.right, from.left - b.right);
      if (dx && beside > from.height) continue; // left and right stay on the same line
      const cost = along + beside * 3 + Math.abs(dx ? y : x) * 0.3;
      if (cost < least) { least = cost; best = [el, along]; }
    }
    if (best && best[1] < innerHeight * 0.5) mark(best[0]); else if (dy) roll(0, dy * innerHeight * 0.5, true); // nothing near: the page moves first
  }
  function roll(dx, dy, smooth) {
    let el = at && inside(at.getBoundingClientRect()) ? at : document.elementFromPoint(innerWidth / 2, innerHeight / 2);
    while (el && !(el.scrollHeight > el.clientHeight + 4 && /auto|scroll/.test(getComputedStyle(el).overflowY))) el = el.parentElement;
    (el || document.scrollingElement || document.documentElement).scrollBy({ left: dx, top: dy, behavior: smooth ? 'smooth' : 'instant' });
  }
  try {
    chrome.webview.addEventListener('message', e => {
      const [what, x, y] = String(e.data).split(' ');
      if (what === 'media') return media(x, y);
      if (what === 'go') go(+x, +y);
      else if (what === 'roll') roll(+x, +y, false);
      else if (what === 'click' && at && box(at)) { if (writes(at)) at.focus(); else at.click(); }
    });
  } catch { /* not in the app */ }

  /* ---------- The website's own picture, for its tile ---------- */

  const icon = async () => {
    const size = e => /svg/.test(e.type) || /\.svg(\?|$)/.test(e.href) ? 512 : Math.max(0, ...(e.getAttribute('sizes') || '').split(/\s+/).map(s => parseInt(s) || 0)) || (/^apple/i.test(e.rel) ? 180 : 32);
    const list = [...document.querySelectorAll('link[rel~="icon" i],link[rel^="apple-touch-icon" i]')].filter(e => e.href).map(e => [e.href, size(e)]).sort((a, b) => b[1] - a[1]); list.push(['/favicon.ico', 32]);
    for (const [url, n] of list.slice(0, 5)) {
      try {
        const r = await fetch(url); if (!r.ok) continue;
        const i = new Image(); i.src = URL.createObjectURL(await r.blob()); await i.decode();
        const w = i.naturalWidth || 256, h = i.naturalHeight || 256, s = n === 512 ? 256 : Math.min(256, Math.max(w, h)); if (s < 24) continue;
        const c = document.createElement('canvas'), k = s / Math.max(w, h); c.width = c.height = s; c.getContext('2d').drawImage(i, (s - w * k) / 2, (s - h * k) / 2, w * k, h * k); return say('icon ' + c.toDataURL('image/png').split(',')[1]);
      } catch { /* the next one, then */ }
    }
    say('icon');
  };
  if (ICON) { const later = () => setTimeout(icon, 700); if (document.readyState === 'complete') later(); else addEventListener('load', later); }

  /* ---------- Your own pages: the app keeps a copy of what they save ---------- */

  if (!OWN) return;
  try { if (KEPT && localStorage.length === 0) for (const k in KEPT) localStorage.setItem(k, KEPT[k]); } catch { /* it can't save anything */ }
  let last = null;
  const keep = () => { try { const now = JSON.stringify(localStorage); if (now !== last) { if (now !== '{}') say('keep ' + now); last = now; } } catch { /* it can't save anything */ } };
  setInterval(keep, 3000); addEventListener('visibilitychange', keep); addEventListener('pagehide', keep); addEventListener('load', () => setTimeout(keep, 300));
})();

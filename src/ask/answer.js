// Runs in Google's page behind the answer card: reads what its AI says and gives it to the app while it grows.
// Each part is [what it is, its text, a number]: p text, h heading, i item of a list (how deep, or 100 and its number), r row of a table (1: its head), c code.
// In a text, U+E000 and U+E001 stand around what's bold, U+E002 and U+E003 around code.
(() => {
  if (window.top !== window || window.menuAnswer) return;
  Object.defineProperty(window, 'menuAnswer', { value: true });
  const say = t => { try { chrome.webview.postMessage('answer ' + t); } catch { /* not in the app */ } };
  if (/^consent\./.test(location.host)) return say('cookies');
  if (/^\/sorry/.test(location.pathname)) return say('robot');

  const skip = 'button,script,style,noscript,template,svg,iframe,video,[role="button"],[role="list"],[aria-hidden="true"],[data-ignore-copy],[data-skip-highlighting],[aria-live],[hidden]';
  const flow = 'div,p,ul,ol,table,pre,blockquote,section,h1,h2,h3,h4,h5,h6,[role="heading"]';
  const head = '[role="heading"],h1,h2,h3,h4,h5,h6';
  const tidy = s => s.replace(/[\u2060\u200b\ufeff]/g, '').replace(/\s+/g, ' ').replace(/ ([\ue001\ue003])/g, '$1 ').replace(/([\ue000\ue002]) /g, ' $1').trim();

  function one(n) {
    if (n.nodeType === 3) return n.data;
    if (n.nodeType !== 1 || n.matches(skip) || n.matches('ul,ol,table,pre')) return '';
    const sum = n.getAttribute('data-xpm-latex') || (n.tagName === 'MATH' || n.tagName === 'math' ? n.getAttribute('alttext') || n.textContent : '');
    if (sum) return ' ' + plain(sum) + ' ';
    if (n.tagName === 'BR') return ' ';
    const t = [...n.childNodes].map(one).join('');
    if (!t.trim()) return t;
    if (/^(B|STRONG)$/.test(n.tagName)) return '\ue000' + t + '\ue001';
    if (/^(CODE|KBD|SAMP)$/.test(n.tagName)) return '\ue002' + t + '\ue003';
    return t;
  }
  // A formula the way you'd type it.
  const SIGNS = { times: '×', cdot: '·', div: '÷', pm: '±', approx: '≈', neq: '≠', ne: '≠', leq: '≤', le: '≤', geq: '≥', ge: '≥', pi: 'π', phi: 'φ', varphi: 'φ', theta: 'θ', alpha: 'α', beta: 'β', gamma: 'γ', delta: 'δ', Delta: 'Δ', lambda: 'λ', mu: 'μ', sigma: 'σ', Sigma: 'Σ', omega: 'ω', infty: '∞', rightarrow: '→', to: '→', Rightarrow: '⇒', sum: '∑', int: '∫', degree: '°', circ: '°', quad: ' ', qquad: ' ', ldots: '…', dots: '…' };
  function plain(s) {
    for (let i = 0; i < 4; i++) s = s.replace(/\\(?:d|t)?frac\s*\{([^{}]*)\}\s*\{([^{}]*)\}/g, (_, a, b) => (/^[\w.]+$/.test(a) ? a : '(' + a + ')') + '/' + (/^[\w.]+$/.test(b) ? b : '(' + b + ')')).replace(/\\sqrt\s*\{([^{}]*)\}/g, (_, a) => '√' + (/^[\w.]+$/.test(a) ? a : '(' + a + ')')).replace(/\\(?:text|mathrm|mathbf|operatorname|boxed)\s*\{([^{}]*)\}/g, '$1');
    return s.replace(/\\([a-zA-Z]+)/g, (m, w) => SIGNS[w] ?? (/^(left|right|big|Big|displaystyle)$/.test(w) ? '' : w)).replace(/\^\{?2\}?/g, '²').replace(/\^\{?3\}?/g, '³').replace(/\\[,;:! ]/g, ' ').replace(/[{}]/g, '').replace(/\\/g, '');
  }
  function parts(el, out, deep) {
    let loose = '';
    const put = (what, t, n) => { t = tidy(t); if (t && /[^\ue000-\ue003\s.,:;·|]/.test(t)) out.push([what, t, n]); };
    const flush = () => { put('p', loose, 0); loose = ''; };
    for (const n of el.childNodes) {
      if (out.length > 60) return;
      if (n.nodeType === 3) { loose += n.data; continue; }
      if (n.nodeType !== 1 || n.matches(skip)) continue;
      if (n.matches(head)) { flush(); put('h', one(n) || [...n.childNodes].map(one).join(''), 0); }
      else if (n.matches('ul,ol')) {
        flush(); let k = n.start || 1;
        for (const li of n.children) if (li.tagName === 'LI') {
          put('i', [...li.childNodes].map(one).join(''), n.tagName === 'OL' && !deep ? 100 + k++ : deep);
          for (const more of li.querySelectorAll('ul,ol')) if (more.parentElement.closest('li') === li) parts({ childNodes: [more] }, out, deep + 1);
        }
      }
      else if (n.matches('table')) { flush(); for (const row of n.rows) { const t = [...row.cells].map(c => tidy(one(c) || [...c.childNodes].map(one).join(''))); if (t.some(x => x)) out.push(['r', t.join('\t'), row.cells[0] && row.cells[0].tagName === 'TH' && row.rowIndex === 0 ? 1 : 0]); } }
      else if (n.matches('pre')) { flush(); const t = n.textContent.replace(/\s+$/, ''); if (t) out.push(['c', t.slice(0, 1500), 0]); }
      // The line under the answer that says it's from an AI: the card says that itself.
      else if (n.querySelector('a[href*="support.google.com/websearch"]') && n.textContent.length < 900) continue;
      else if (n.querySelector(flow)) { flush(); parts(n, out, deep); }
      else if (n.matches('div,p,section,blockquote')) { flush(); put('p', one(n), 0); }
      else loose += one(n);
    }
    flush();
  }

  let core = '', changed = 0, ended = false; const began = performance.now();
  const place = () => document.querySelector('[data-subtree="aimc"] [data-container-id="main-col"]') || document.querySelector('[data-container-id="main-col"]') || document.querySelector('[data-subtree="aimc"]');
  function read(end) {
    const el = place(); if (!el) return false;
    const out = []; parts(el, out, 0); if (!out.length) return false;
    // Who it's from: the names on the small buttons in the text.
    const from = []; for (const b of el.querySelectorAll('button[data-icl-uuid],button[data-amic]')) { const w = document.createTreeWalker(b, 4); let t; while ((t = w.nextNode()) && !t.data.trim()); const name = t && t.data.trim().slice(0, 40); if (name && !from.includes(name) && from.length < 4) from.push(name); }
    const now = JSON.stringify([out, from]), more = now !== core;
    if (!more && (!end || ended)) return true;
    if (more) { core = now; changed = performance.now(); }
    ended = !more; say(JSON.stringify({ b: out, from, end: ended }));
    return true;
  }
  new MutationObserver(() => read(false)).observe(document, { childList: true, subtree: true, characterData: true });
  const tick = setInterval(() => {
    const now = performance.now();
    if (read(false) && !ended && now - changed > 1100 && document.readyState === 'complete') read(true);
    if (!core && now - began > 9000) { say('none'); clearInterval(tick); }
    if (ended && now - changed > 20000) clearInterval(tick);
  }, 250);
})();

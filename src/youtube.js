// YouTube's ads come along with the video, so no address list can keep them out. This takes them out of what YouTube sends before its
// player sees it, hides the ads around videos, and hurries past one that still gets through.
(() => {
  if (!/(^|\.)youtube(-nocookie)?\.com$/.test(location.hostname)) return;
  const GONE = ['adPlacements', 'adSlots', 'playerAds', 'adBreakHeartbeatParams'];
  const strip = o => {
    if (o && typeof o === 'object') {
      for (const k of GONE) if (k in o) delete o[k];
      if (o.playerResponse) strip(o.playerResponse);
      if (Array.isArray(o)) for (const x of o) if (x && x.playerResponse) strip(x.playerResponse);
    }
    return o;
  };
  const parse = JSON.parse;
  JSON.parse = function (...a) { return strip(parse.apply(this, a)); };
  const json = Response.prototype.json;
  Response.prototype.json = function () { return json.call(this).then(strip); };
  let first;
  Object.defineProperty(window, 'ytInitialPlayerResponse', { configurable: true, get: () => first, set: v => { first = strip(v); } });
  const HIDE = 'ytd-ad-slot-renderer, ytd-in-feed-ad-layout-renderer, ytd-promoted-video-renderer, ytd-promoted-sparkles-web-renderer, ' +
    'ytd-display-ad-renderer, ytd-banner-promo-renderer, ytd-statement-banner-renderer, #masthead-ad, #player-ads, ' +
    'ytd-rich-item-renderer:has(ytd-ad-slot-renderer), .ytp-ad-overlay-container, .ytp-featured-product';
  let quietened = null;
  const look = () => {
    const p = document.querySelector('.html5-video-player');
    const v = p && p.querySelector('video');
    if (!v) return;
    if (p.classList.contains('ad-showing')) {
      if (quietened === null) quietened = v.muted;
      v.muted = true;
      if (isFinite(v.duration) && v.duration > 0 && v.currentTime < v.duration - 0.2) v.currentTime = v.duration;
      p.querySelector('.ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-skip-ad-button')?.click();
    } else if (quietened !== null) {
      v.muted = quietened;
      quietened = null;
    }
  };
  const begin = () => {
    const s = document.createElement('style');
    s.textContent = HIDE + ' { display: none !important }';
    document.documentElement.appendChild(s);
    new MutationObserver(look).observe(document.documentElement, { subtree: true, childList: true, attributes: true, attributeFilter: ['class'] });
  };
  if (document.documentElement) begin(); else addEventListener('DOMContentLoaded', begin);
})();

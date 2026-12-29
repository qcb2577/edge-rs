(function () {
  try {
    var PATTERNS = __PATTERNS__;
    var href = location.href;
    function esc(s) { return s.replace(/[.+?^${}()|[\]\\]/g, '\\$&'); }
    var matched = false;
    for (var i = 0; i < PATTERNS.length; i++) {
      var parts = PATTERNS[i].split('*').map(esc);
      if (new RegExp('^' + parts.join('.*') + '$').test(href)) { matched = true; break; }
    }
    if (!matched) return;

    function run() {
      try {
        window.GM_info = { script: { name: 'LinkSwift', version: '1.1.4' }, scriptHandler: 'Edge-Rust', version: '1.0' };
        window.GM_getValue = function (k, d) { try { var v = localStorage.getItem('gm:' + k); return v === null ? d : JSON.parse(v); } catch (e) { return d; } };
        window.GM_setValue = function (k, v) { try { localStorage.setItem('gm:' + k, JSON.stringify(v)); } catch (e) {} };
        window.GM_deleteValue = function (k) { try { localStorage.removeItem('gm:' + k); } catch (e) {} };
        window.GM_setClipboard = function (t) { try { navigator.clipboard.writeText(t); } catch (e) {} };
        window.GM_registerMenuCommand = function () {};
        window.GM_openInTab = function (u) { window.open(u, '_blank'); };
        window.GM_notification = function (o) { try { console.log('[LinkSwift]', o && o.text); } catch (e) {} };
        window.GM_getResourceText = function (name) { return name === 'SwalDark' ? __CSS_DARK__ : __CSS_LIGHT__; };
        window.GM_getResourceURL = function (name) {
          try {
            var blob = new Blob([name === 'SwalDark' ? __CSS_DARK__ : __CSS_LIGHT__], { type: 'text/css' });
            return URL.createObjectURL(blob);
          } catch (e) { return ''; }
        };
        window.GM_xmlhttpRequest = function (o) {
          try {
            var opts = { method: o.method || 'GET', headers: o.headers || {} };
            if (o.data) opts.body = o.data;
            fetch(o.url, opts).then(function (r) {
              return r.text().then(function (t) {
                if (o.onload) o.onload({ responseText: t, status: r.status, responseHeaders: '' });
              });
            }).catch(function (e) { if (o.onerror) o.onerror(e); });
          } catch (e) {}
        };
        try {
          var st = document.createElement('style');
          st.textContent = window.GM_getResourceText('SwalLigt');
          (document.head || document.documentElement).appendChild(st);
        } catch (e) {}

        __VENDOR_JS__
        if (!window.Swal) window.Swal = window.Sweetalert2 || window.sweetalert2 || document.Sweetalert2;
        __USER_JS__
        window.__lsLoaded = 'ok';
      } catch (e) {
        window.__lsError = String((e && e.stack) || e);
        console.error('LinkSwift init failed', e);
      }
    }

    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', function () { run.call(window); }, { once: true });
    else run.call(window);
  } catch (e) {
    console.error('LinkSwift prelude failed', e);
  }
})();

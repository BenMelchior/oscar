// Sets the dark class before first paint. Lives in its own file so the CSP can forbid inline scripts.
(function () {
  var t = 'system';
  try {
    t = localStorage.getItem('oscar_theme') || 'system';
  } catch (e) {}
  var dark = t === 'system' ? window.matchMedia('(prefers-color-scheme: dark)').matches : t === 'dark';
  document.documentElement.classList.toggle('dark', dark);
})();

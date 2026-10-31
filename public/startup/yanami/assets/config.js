// Aico startup animation config. The parent app writes this localStorage key;
// the 12s animation engine, timings and HUD remain unchanged.
(() => {
  const DEFAULTS = {
    avatar: '/wallpaper/feiyu.png',
    artwork: '/wallpaper/default-wallpaper.webp',
    title: 'Aico',
    caption: 'AICO INITIALIZE / TYPE-0',
    subtitle: '',
  };
  const LEGACY_SUBTITLES = ['本地 AI 创作工作台', '把思考沉淀，等一场相遇'];
  const LEGACY_AVATARS = ['/wallpaper/aico-avatar.png', '/wallpaper/aico-avatar.webp'];
  const LEGACY_ARTWORK = '/wallpaper/default-wallpaper.png';
  let saved = {};
  try {
    saved = JSON.parse(localStorage.getItem('aico.startup.animation.v1') || '{}');
  } catch {
    saved = {};
  }
  const text = (key) => {
    const value = typeof saved[key] === 'string' ? saved[key] : DEFAULTS[key];
    return key === 'subtitle' && LEGACY_SUBTITLES.includes(value) ? DEFAULTS.subtitle : value;
  };
  window.STARTUP_TEXT = {
    introTitle: text('title'),
    introCaption: text('caption'),
    artworkSubtitle: text('subtitle'),
  };
  const asset = (value, fallback, legacy) => {
    const next = typeof value === 'string' && value ? value : fallback;
    return next === legacy ? fallback : next;
  };
  window.AEMEATH_ASSETS = {
    avatar: LEGACY_AVATARS.includes(saved.avatar) ? DEFAULTS.avatar : asset(saved.avatar, DEFAULTS.avatar),
    artwork: asset(saved.artwork, DEFAULTS.artwork, LEGACY_ARTWORK),
  };
  if (Array.isArray(saved.contours) && saved.contours.length) {
    window.CONTOUR_PATHS = saved.contours;
  }
  if (new URLSearchParams(location.search).has('reduced')) {
    window.AEMEATH_REDUCED = true;
  }
  // Aico's native settings panel owns image/text editing; keep the engine's
  // internal settings hooks inert.
  window.imageSettings = {
    load: () => Promise.resolve({}),
    save: () => Promise.resolve(),
    importImage: () => Promise.reject(new Error('startup settings are disabled')),
  };
})();

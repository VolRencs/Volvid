// Volvid landing page: localization, theme, release links and subtle motion.
const REPO = 'VolRencs/Volvid';
const LANG_KEY = 'volvid-lang';
const THEME_KEY = 'volvid-theme';

const root = document.documentElement;
const themeMeta = document.querySelector('meta[name="theme-color"]');
const reduceMotion = window.matchMedia('(prefers-reduced-motion: reduce)');
const lightScheme = window.matchMedia('(prefers-color-scheme: light)');

function readStorage(key) {
  try { return localStorage.getItem(key); } catch (e) { return null; }
}

function writeStorage(key, value) {
  try { localStorage.setItem(key, value); } catch (e) { /* private mode */ }
}

document.querySelectorAll('[data-year]').forEach(el => {
  el.textContent = String(new Date().getFullYear());
});

const I18N = {
  ru: {
    'doc.title': 'Volvid — YouTube-загрузчик для компьютера',
    'nav.label': 'Основная навигация',
    'nav.top': 'Наверх',
    'theme.toLight': 'Включить светлую тему',
    'theme.toDark': 'Включить тёмную тему',
    'hero.eyebrow': 'Открытый код · Rust + GPUI',
    'hero.title': 'Скачивайте <span class="grad">видео, музыку и плейлисты</span> с YouTube',
    'hero.desc': 'Загрузчик для Windows и Linux на Rust, GPUI, ytrust и ffmpeg.',
    'hero.dl': 'Скачать',
    'hero.forWin': 'для Windows',
    'hero.forLin': 'для Linux',
    'hero.github': 'Смотреть на GitHub',
    'hero.release': 'Последний релиз:',
    'shot.guiAlt': 'Volvid — главный экран приложения',
    'feat.eyebrow': 'Возможности',
    'feat.title': 'Всё нужное — в одном окне',
    'feat.sub': 'Основные функции приложения.',
    'f1t': 'Видео, музыка и превью',
    'f1d': 'MP4, WebM, MKV, MP3, M4A, Opus и FLAC.',
    'f2t': 'Очередь загрузок',
    'f2d': 'Пауза, продолжение, отмена и повтор.',
    'f3t': 'Качество',
    'f3d': 'Доступные разрешения и примерный размер из ytrust.',
    'f4t': 'Плейлисты',
    'f4d': 'Фильтр, выбор всех и диапазоны: 1-5, 8, 12-.',
    'f5t': 'Ссылка и поиск',
    'f5d': 'Перетаскивание ссылки, вставка из буфера и поиск по Ctrl+G.',
    'f6t': 'Зависимости',
    'f6d': 'Статус ytrust, ffmpeg, node, cookies браузера и JS-runtime.',
    'f7t': 'Интерфейс',
    'f7d': 'Английский и русский язык, светлая и тёмная темы.',
    'f8t': 'История и дорожки',
    'f8d': 'История загрузок, субтитры и аудиодорожки.',
    'show.eyebrow': 'Интерфейс',
    'show.title': 'Работа с плейлистами',
    'show.desc': 'Фильтр по названию, выбор всех, диапазоны и переход к настройкам загрузки.',
    'c1': 'Фильтр и диапазоны',
    'c2': 'Субтитры и аудиодорожки',
    'c3': 'История загрузок',
    'show.fmt': 'Форматы:',
    'shot.playlistAlt': 'Volvid — экран работы с плейлистом',
    'gallery.eyebrow': 'Экраны',
    'gallery.title': 'Продуманные детали',
    'gallery.sub': 'Настройки загрузки и оформления в том же спокойном слоистом интерфейсе.',
    'shot.configureAlt': 'Volvid — настройки загрузки',
    'gallery.configure': 'Настройки загрузки',
    'shot.settingsAlt': 'Volvid — настройки приложения',
    'gallery.settings': 'Настройки приложения',
    'foot.tagline': 'Бесплатный загрузчик видео с открытым исходным кодом для Windows и Linux.',
    'foot.rel': 'Релизы',
    'foot.src': 'Исходный код',
    'foot.iss': 'Сообщить об ошибке',
    'foot.right': 'Открытый код &nbsp;•&nbsp; Лицензия GPL-3.0'
  },
  en: {
    'doc.title': 'Volvid — YouTube Downloader for Desktop',
    'nav.label': 'Main navigation',
    'nav.top': 'To top',
    'theme.toLight': 'Switch to light theme',
    'theme.toDark': 'Switch to dark theme',
    'hero.eyebrow': 'Open source · Rust + GPUI',
    'hero.title': 'Download <span class="grad">video, music and playlists</span> from YouTube',
    'hero.desc': 'Desktop YouTube downloader for video, audio and playlists. Built with Rust, GPUI, ytrust and ffmpeg.',
    'hero.dl': 'Download',
    'hero.forWin': 'for Windows',
    'hero.forLin': 'for Linux',
    'hero.github': 'View on GitHub',
    'hero.release': 'Latest release:',
    'shot.guiAlt': 'Volvid desktop app — new download screen',
    'feat.eyebrow': 'Features',
    'feat.title': 'Everything you need in one window',
    'feat.sub': 'Main features.',
    'f1t': 'Video, music & thumbnails',
    'f1d': 'MP4, WebM, MKV, MP3, M4A, Opus and FLAC.',
    'f2t': 'Download queue',
    'f2d': 'Pause, resume, cancel and retry downloads.',
    'f3t': 'Quality',
    'f3d': 'Available resolutions and estimated sizes from ytrust.',
    'f4t': 'Playlists',
    'f4d': 'Filter, select all and ranges like 1-5, 8, 12-.',
    'f5t': 'Link and search',
    'f5d': 'Drag and drop, paste from clipboard or search with Ctrl+G.',
    'f6t': 'Dependencies',
    'f6d': 'Status of ytrust, ffmpeg, node, browser cookies and JS runtime.',
    'f7t': 'Interface',
    'f7d': 'English and Russian, light and dark themes.',
    'f8t': 'History & tracks',
    'f8d': 'Download history, subtitles and audio tracks.',
    'show.eyebrow': 'Interface',
    'show.title': 'Playlist workflow',
    'show.desc': 'Filter by title, select all, apply ranges and continue to download settings.',
    'c1': 'Filter and ranges',
    'c2': 'Subtitles and audio tracks',
    'c3': 'Download history',
    'show.fmt': 'Formats:',
    'shot.playlistAlt': 'Volvid playlist screen — filters, ranges and video selection',
    'gallery.eyebrow': 'Screens',
    'gallery.title': 'Designed for focus',
    'gallery.sub': 'Download settings and preferences in the same calm, layered interface.',
    'shot.configureAlt': 'Volvid download settings',
    'gallery.configure': 'Download settings',
    'shot.settingsAlt': 'Volvid app settings',
    'gallery.settings': 'App settings',
    'foot.tagline': 'Free and open-source video downloader for Windows and Linux.',
    'foot.rel': 'Releases',
    'foot.src': 'Source code',
    'foot.iss': 'Report an issue',
    'foot.right': 'Open source &nbsp;•&nbsp; GPL-3.0 License'
  }
};

let lang = readStorage(LANG_KEY);
if (lang !== 'ru' && lang !== 'en') {
  lang = (navigator.language || 'en').toLowerCase().startsWith('ru') ? 'ru' : 'en';
}

let theme = readStorage(THEME_KEY);
if (theme !== 'light' && theme !== 'dark') {
  theme = lightScheme.matches ? 'light' : 'dark';
}

function updateThemeLabel() {
  const btn = document.getElementById('themeToggle');
  if (!btn) return;
  const key = root.dataset.theme === 'light' ? 'theme.toDark' : 'theme.toLight';
  const text = (I18N[lang] && I18N[lang][key]) || 'Toggle theme';
  btn.setAttribute('aria-label', text);
  btn.title = text;
}

function applyTheme(next, persist) {
  theme = next === 'light' ? 'light' : 'dark';
  root.dataset.theme = theme;
  if (themeMeta) themeMeta.setAttribute('content', theme === 'light' ? '#eef2f9' : '#0a0d13');
  if (persist) writeStorage(THEME_KEY, theme);
  updateThemeLabel();
}

function applyLang(next, persist) {
  lang = next === 'en' ? 'en' : 'ru';
  if (persist) writeStorage(LANG_KEY, lang);
  const dict = I18N[lang];
  root.lang = lang;
  document.title = dict['doc.title'];

  document.querySelectorAll('[data-i18n], [data-i18n-html]').forEach(el => {
    const key = el.dataset.i18n || el.dataset.i18nHtml;
    const value = dict[key];
    if (value == null) return;
    if (el.hasAttribute('data-i18n-html')) el.innerHTML = value;
    else el.textContent = value;
  });

  document.querySelectorAll('[data-i18n-aria]').forEach(el => {
    const value = dict[el.dataset.i18nAria];
    if (value != null) el.setAttribute('aria-label', value);
  });

  document.querySelectorAll('[data-i18n-alt]').forEach(el => {
    const value = dict[el.dataset.i18nAlt];
    if (value != null) el.setAttribute('alt', value);
  });

  document.querySelectorAll('[data-lang]').forEach(btn => {
    const active = btn.dataset.lang === lang;
    btn.classList.toggle('on', active);
    btn.setAttribute('aria-pressed', String(active));
  });

  updateThemeLabel();
}

document.querySelectorAll('[data-lang]').forEach(btn => {
  btn.addEventListener('click', () => applyLang(btn.dataset.lang, true));
});

const themeToggle = document.getElementById('themeToggle');
if (themeToggle) {
  themeToggle.addEventListener('click', () => {
    applyTheme(root.dataset.theme === 'light' ? 'dark' : 'light', true);
  });
}

if (lightScheme.addEventListener) {
  lightScheme.addEventListener('change', event => {
    const saved = readStorage(THEME_KEY);
    if (saved !== 'light' && saved !== 'dark') {
      applyTheme(event.matches ? 'light' : 'dark', false);
    }
  });
}

applyTheme(theme, false);
applyLang(lang, false);

// Live version and release links from GitHub (fallback stays if API is unreachable).
async function loadVersion() {
  const versionEls = document.querySelectorAll('[data-volvid-version]');
  try {
    const res = await fetch('https://api.github.com/repos/' + REPO + '/releases/latest', {
      headers: { Accept: 'application/vnd.github+json' }
    });
    if (!res.ok) throw new Error('HTTP ' + res.status);
    const data = await res.json();
    const tag = String(data.tag_name || '').trim();
    if (tag) {
      versionEls.forEach(el => { el.textContent = tag.startsWith('v') ? tag : 'v' + tag; });
    }
    const assets = Array.isArray(data.assets) ? data.assets : [];
    const win = assets.find(a => /\.exe$/i.test(a.name || ''));
    const lin = assets.find(a => /^volvid$/i.test(a.name || ''));
    const page = data.html_url || 'https://github.com/' + REPO + '/releases/latest';
    const dlWin = document.getElementById('dlWin');
    const dlLin = document.getElementById('dlLin');
    if (dlWin) dlWin.href = (win && win.browser_download_url) || page;
    if (dlLin) dlLin.href = (lin && lin.browser_download_url) || page;
  } catch (err) { /* keep static version and links */ }
}

const idle = window.requestIdleCallback || (fn => setTimeout(fn, 1200));
idle(loadVersion);

// Scroll to top for brand buttons.
document.querySelectorAll('[data-scroll-top]').forEach(btn => {
  btn.addEventListener('click', () => {
    window.scrollTo({ top: 0, behavior: reduceMotion.matches ? 'auto' : 'smooth' });
  });
});

// Single lightweight reveal effect; content stays visible without JS or with reduced motion.
(function reveal() {
  const items = document.querySelectorAll('[data-reveal]');
  if (!items.length || reduceMotion.matches || !('IntersectionObserver' in window)) return;

  let cardIndex = 0;
  items.forEach(el => {
    el.classList.add('reveal');
    if (el.classList.contains('feature-card')) {
      el.style.setProperty('--reveal-delay', `${(cardIndex % 4) * 55}ms`);
      cardIndex++;
    }
  });

  const io = new IntersectionObserver(entries => {
    entries.forEach(entry => {
      if (!entry.isIntersecting) return;
      entry.target.classList.add('vis');
      io.unobserve(entry.target);
    });
  }, { threshold: 0.12, rootMargin: '0px 0px -40px 0px' });

  items.forEach(el => io.observe(el));
})();

// First download button matches the visitor's operating system.
(function preferPlatformButton() {
  const box = document.querySelector('.btns');
  const dlWin = document.getElementById('dlWin');
  const dlLin = document.getElementById('dlLin');
  if (!box || !dlWin || !dlLin) return;

  const ghost = box.querySelector('.btn.ghost');
  const platform = String(
    (navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || ''
  ).toLowerCase();
  const first = platform.includes('linux') ? dlLin : dlWin;
  const second = first === dlLin ? dlWin : dlLin;

  box.prepend(first);
  if (ghost) box.appendChild(ghost);
  first.classList.add('primary');
  first.classList.remove('secondary');
  second.classList.add('secondary');
  second.classList.remove('primary');
})();

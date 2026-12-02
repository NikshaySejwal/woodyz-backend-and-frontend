// utils/utm.js
const UTM_KEYS = ['utm_source', 'utm_medium', 'utm_campaign', 'utm_term', 'utm_content'];
const STORAGE_KEY = 'woodyz_utm';

export function captureUtmParams() {
  if (typeof window === 'undefined') return {};

  const params = new URLSearchParams(window.location.search);
  const incoming = {};
  for (const key of UTM_KEYS) {
    const val = params.get(key);
    if (val && val.trim()) {
      incoming[key] = val.trim();
    }
  }

  if (Object.keys(incoming).length > 0) {
    const serialized = JSON.stringify(incoming);
    try {
      window.sessionStorage.setItem(STORAGE_KEY, serialized);
      window.localStorage.setItem(STORAGE_KEY, serialized);
    } catch {
      // Ignore storage quota / privacy mode errors
    }
    return incoming;
  }

  return getUtmParams();
}

export function getUtmParams() {
  if (typeof window === 'undefined') return {};
  try {
    const raw =
      window.sessionStorage.getItem(STORAGE_KEY) ||
      window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw);
    return parsed && typeof parsed === 'object' ? parsed : {};
  } catch {
    return {};
  }
}

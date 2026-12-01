const MEDIA_NAME_PATTERN = /^[a-f0-9-]{8,}\.(png|jpe?g|webp|avif|gif|mp4)$/i;

export function webMediaUrlForName(name: string): string {
  return `/api/data/media?name=${encodeURIComponent(name)}`;
}

/**
 * Web mode stores media as a same-origin URL. Older settings (and the desktop
 * command) store an absolute filesystem path; map that path to the media
 * endpoint so existing wallpaper/video choices keep working after upgrade.
 */
export function webMediaUrlFromPath(path: string | null): string | null {
  if (!path || path.startsWith('data:') || path.startsWith('http')) {
    return path;
  }
  if (path.startsWith('/api/data/media?')) {
    return path;
  }
  const name = path.split(/[\\/]/).pop();
  if (!name || !MEDIA_NAME_PATTERN.test(name)) {
    return path;
  }
  return webMediaUrlForName(name);
}

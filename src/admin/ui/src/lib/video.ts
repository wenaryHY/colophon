export function videoMarkup(url: string) {
  const src = url.replaceAll('&', '&amp;').replaceAll('"', '&quot;').replaceAll('<', '&lt;');
  return `<video src="${src}" controls playsinline preload="metadata"></video>`;
}

// Run from the repository root after installing the E2E dependencies and Chromium.
const fs = require('node:fs');
const { chromium } = require('../e2e/node_modules/playwright');
const svg = fs.readFileSync('src/app-icon.svg', 'utf8');
const themes = ['static', 'themes/default/static', 'themes/scholar-suzhou/static'];
const wordmark = svg.replace('0 0 64 64', '0 0 308 64').replace('</svg>',
  '<text x="74" y="48" font-family="system-ui,sans-serif" font-weight="700" font-size="44" fill="#111111">Colophon</text>\n</svg>');
for (const file of ['src/logo-icon.svg', 'src/admin/ui/public/favicon.svg', ...themes.map(t => t + '/logo-icon.svg')])
  fs.writeFileSync(file, svg);
for (const file of ['src/logo.svg', 'themes/default/static/logo.svg', ...themes.map(t => t + '/logo-full.svg')])
  fs.writeFileSync(file, wordmark);

async function build() {
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage();
    const images = new Map();
    for (const size of [16, 32, 48, 64, 128, 256, 512, 1024]) {
      const png = await page.evaluate(async ({svg, size}) => {
        const img = new Image();
        img.src = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
        await img.decode();
        const canvas = document.createElement('canvas');
        canvas.width = canvas.height = size;
        canvas.getContext('2d').drawImage(img, 0, 0, size, size);
        return canvas.toDataURL().split(',')[1];
      }, {svg, size});
      images.set(size, Buffer.from(png, 'base64'));
    }
    const write = (file, bytes) => fs.writeFileSync('src-tauri/icons/' + file, bytes);
    for (const [name, size] of Object.entries({'32x32':32,'128x128':128,'128x128@2x':256,icon:512,'icon@2x':1024}))
      write(name + '.png', images.get(size));

    // ICO directory followed by PNG payloads.
    const sizes = [16, 32, 48, 64, 128, 256];
    const directory = Buffer.alloc(6 + 16 * sizes.length);
    directory.writeUInt16LE(1, 2);
    directory.writeUInt16LE(sizes.length, 4);
    let offset = directory.length;
    sizes.forEach((size, index) => {
      const at = 6 + index * 16;
      directory[at] = directory[at+1] = size % 256;
      directory.writeUInt16LE(1, at+4);
      directory.writeUInt16LE(32, at+6);
      directory.writeUInt32LE(images.get(size).length, at+8);
      directory.writeUInt32LE(offset, at+12);
      offset += images.get(size).length;
    });
    write('icon.ico', Buffer.concat([directory, ...sizes.map(size => images.get(size))]));
    function chunk(type, data) {
      const header = Buffer.alloc(8);
      header.write(type);
      header.writeUInt32BE(data.length + 8, 4);
      return Buffer.concat([header, data]);
    }
    const types = {icp4:16,icp5:32,icp6:64,ic07:128,ic08:256,ic09:512,ic10:1024};
    write('icon.icns', chunk('icns', Buffer.concat(Object.entries(types).map(([type,size]) => chunk(type, images.get(size))))));
  } finally {
    await browser.close();
  }
}
build().catch(error => {console.error(error); process.exitCode = 1;});

// Builds the README pictures from diagram.mjs and animation.html:
//   assets/how-it-works-dark.svg, assets/how-it-works-light.svg  (the static loop)
//   assets/herdr-projects-loop.mp4, assets/herdr-projects-loop.webp  (the hero animation)
//   assets/social-preview.png  (with --social: the repo's social preview, from social.html)
//
// Needs Node, Google Chrome, ffmpeg, ImageMagick (`magick`, for the animated WebP) and puppeteer-core:
//   npm i --no-save --prefix /tmp/loop-build puppeteer-core
//   NODE_PATH=/tmp/loop-build/node_modules node assets/loop/build.mjs [--svg-only] [--social] [--frame SECONDS]
import { createRequire } from 'node:module';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { diagramSvg, NODES, EDGES, GROUP, THEMES } from './diagram.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const assets = join(here, '..');
const args = process.argv.slice(2);

for (const theme of ['dark', 'light']) {
  writeFileSync(join(assets, `how-it-works-${theme}.svg`), diagramSvg({ theme }) + '\n');
}
console.log('wrote assets/how-it-works-dark.svg and -light.svg');
if (args.includes('--svg-only')) process.exit(0);

const require = createRequire(join(process.env.NODE_PATH || here, 'x.js'));
const puppeteer = require('puppeteer-core');
const chrome = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';

const work = mkdtempSync(join(tmpdir(), 'loop-'));

if (args.includes('--social')) {
  const card = join(work, 'social.html');
  writeFileSync(card, readFileSync(join(here, 'social.html'), 'utf8')
    .replace('<!--SVG-->', diagramSvg({ theme: 'dark', framed: false, title: false })));
  const browser = await puppeteer.launch({ executablePath: chrome, headless: true });
  const tab = await browser.newPage();
  await tab.setViewport({ width: 1280, height: 640, deviceScaleFactor: 1 });
  await tab.goto('file://' + card);
  await (await tab.$('#card')).screenshot({ path: join(assets, 'social-preview.png') });
  await browser.close();
  rmSync(work, { recursive: true, force: true });
  console.log('wrote assets/social-preview.png');
  process.exit(0);
}
const page = readFileSync(join(here, 'animation.html'), 'utf8')
  .replace('<!--SVG-->', diagramSvg({ theme: 'dark', framed: false, title: false }))
  .replace('/*DATA*/null', JSON.stringify({ NODES, EDGES, GROUP, THEME: THEMES.dark }));
const html = join(work, 'animation.html');
writeFileSync(html, page);
console.log(`built page: ${html} (add ?play to watch it)`);

const browser = await puppeteer.launch({ executablePath: chrome, headless: true });
const tab = await browser.newPage();
await tab.setViewport({ width: 1280, height: 800, deviceScaleFactor: 1.5 });
await tab.goto('file://' + html);
const stage = await tab.$('#stage');

const frameAt = args.indexOf('--frame');
if (frameAt >= 0) {
  for (const s of args.slice(frameAt + 1).filter((a) => !a.startsWith('--'))) {
    await tab.evaluate((t) => window.render(t), Number(s));
    const out = join(work, `frame-${s}.png`);
    await stage.screenshot({ path: out });
    console.log(out);
  }
  await browser.close();
  process.exit(0);
}

const fps = 30;
const duration = await tab.evaluate(() => window.DURATION);
const frames = Math.round(duration * fps);
for (let i = 0; i < frames; i++) {
  await tab.evaluate((t) => window.render(t), i / fps);
  await stage.screenshot({ path: join(work, `f${String(i).padStart(4, '0')}.png`) });
}
await browser.close();

const mp4 = join(assets, 'herdr-projects-loop.mp4');
execFileSync('ffmpeg', ['-v', 'error', '-y', '-framerate', String(fps), '-i', join(work, 'f%04d.png'),
  '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-crf', '20', '-preset', 'slow', '-movflags', '+faststart', mp4]);
// The WebP is what the README shows: smaller, 15 frames a second, looping.
const half = [];
for (let i = 0; i < frames; i += 2) half.push(join(work, `f${String(i).padStart(4, '0')}.png`));
execFileSync('magick', ['-delay', String(100 / (fps / 2)), ...half, '-resize', '1280x800', '-loop', '0',
  '-quality', '72', '-define', 'webp:method=6', join(assets, 'herdr-projects-loop.webp')], { maxBuffer: 1 << 26 });
rmSync(work, { recursive: true, force: true });
console.log('wrote assets/herdr-projects-loop.mp4 and .webp');

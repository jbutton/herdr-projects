// The "how it works" loop: one model, drawn as a static SVG (README, light and dark) and as the animated hero
// (animation.html). Coordinates are in a 1140 x 700 box. Run build.mjs after a change.

export const W = 1140;
export const H = 700;

export const THEMES = {
  dark: {
    bg: '#141414', grid: '#1d1d22', frame: '#2a2a33',
    box: '#0f101c', boxLine: '#3b3b55', text: '#ececf1', sub: '#9a9aab', faint: '#5d5d70',
    flow: '#c6a3f7', rework: '#f5a76c', needs: '#f2788f', merged: '#7fd69a', badgeText: '#141414',
  },
  light: {
    bg: '#ffffff', grid: '#f1f1f5', frame: '#d8d8e0',
    box: '#ffffff', boxLine: '#b9b9c8', text: '#1f2328', sub: '#5c6270', faint: '#9a9fab',
    flow: '#7c4ddb', rework: '#cc6a1f', needs: '#cf2d56', merged: '#1f8a45', badgeText: '#ffffff',
  },
};

const SANS = "-apple-system, BlinkMacSystemFont, 'Segoe UI', Helvetica, Arial, sans-serif";
const MONO = "ui-monospace, SFMono-Regular, 'SF Mono', Menlo, Consolas, monospace";

// Nodes. t = second of the animation at which it appears. tone = the colour of its outline.
export const NODES = [
  { id: 'you', x: 70, y: 40, w: 150, h: 56, title: 'You', sub: 'type what you want', t: 0.4 },
  { id: 'auto', x: 238, y: 40, w: 185, h: 56, title: 'Automations', sub: 'schedule · board event', dashed: true, t: 0.7 },
  { id: 'pilot', x: 445, y: 40, w: 150, h: 56, title: 'Autopilot', sub: 'works to a goal', dashed: true, t: 1.0 },
  { id: 'coord', x: 170, y: 165, w: 320, h: 78, title: 'Coordinator', sub: 'turns words into tasks', big: true, t: 1.6 },
  { id: 'claude', x: 85, y: 330, w: 160, h: 54, title: 'Claude Code', t: 3.4 },
  { id: 'codex', x: 260, y: 330, w: 140, h: 54, title: 'Codex', t: 3.6 },
  { id: 'pi', x: 415, y: 330, w: 160, h: 54, title: 'pi · and more', t: 3.8 },
  { id: 'check', x: 50, y: 540, w: 175, h: 64, title: 'Repo check', sub: 'your own test command', t: 6.2 },
  { id: 'pr', x: 280, y: 540, w: 160, h: 64, title: 'Draft PR', sub: 'opens on GitHub', t: 6.9 },
  { id: 'review', x: 495, y: 540, w: 200, h: 64, title: 'Reviewer', sub: 'a second agent', t: 7.6 },
  { id: 'needs', x: 800, y: 300, w: 270, h: 70, title: 'needs you', sub: 'question · permission · sign-in', tone: 'needs', t: 12.75 },
  { id: 'ready', x: 800, y: 540, w: 270, h: 64, title: 'ready to approve', sub: 'passed check and review', tone: 'merged', t: 15.0 },
  { id: 'merged', x: 800, y: 165, w: 270, h: 78, title: 'Merged', sub: 'worktree and branch removed', tone: 'merged', big: true, t: 16.4 },
];

export const GROUP = { x: 50, y: 300, w: 560, h: 130, label: 'coding agents · each on its own branch, in its own worktree', t: 3.2 };

// Edges as orthogonal polylines. kind: flow | rework | needs | merged. n = the step number in its badge.
export const EDGES = [
  { id: 'e-you', kind: 'flow', pts: [[145, 96], [145, 130], [250, 130], [250, 165]], t: 1.2, d: 0.5 },
  { id: 'e-auto', kind: 'flow', dashed: true, pts: [[330, 96], [330, 165]], t: 1.2, d: 0.5 },
  { id: 'e-pilot', kind: 'flow', dashed: true, pts: [[520, 96], [520, 130], [410, 130], [410, 165]], t: 1.2, d: 0.5 },
  { id: 'e-tasks', kind: 'flow', n: 1, label: 'tasks', pts: [[330, 243], [330, 300]], t: 2.6, d: 0.6 },
  { id: 'e-commit', kind: 'flow', n: 2, label: 'commit, merge main', pts: [[137, 430], [137, 540]], t: 5.6, d: 0.6 },
  { id: 'e-pr', kind: 'flow', n: 3, pts: [[225, 572], [280, 572]], t: 6.6, d: 0.3 },
  { id: 'e-review', kind: 'flow', n: 4, pts: [[440, 572], [495, 572]], t: 7.3, d: 0.3 },
  { id: 'e-fix', kind: 'rework', label: 'a failed check or a major finding goes back', pts: [[595, 604], [595, 650], [20, 650], [20, 365], [50, 365]], t: 9.8, d: 1.2 },
  { id: 'e-fixcheck', kind: 'rework', noHead: true, pts: [[137, 604], [137, 650]], t: 9.8, d: 0.3 },
  { id: 'e-ask', kind: 'needs', dashed: true, label: 'asks', pts: [[610, 335], [800, 335]], t: 12.6, d: 0.4 },
  { id: 'e-answer', kind: 'needs', dashed: true, label: 'your answer', pts: [[800, 355], [610, 355]], t: 13.6, d: 0.4 },
  { id: 'e-pass', kind: 'merged', n: 5, label: 'pass', pts: [[695, 572], [800, 572]], t: 14.6, d: 0.4 },
  { id: 'e-yes', kind: 'merged', n: 6, label: 'your yes', pts: [[935, 540], [935, 400], [1100, 400], [1100, 204], [1070, 204]], t: 15.8, d: 0.6 },
];

export const LEGEND = [
  { kind: 'flow', text: 'the work' },
  { kind: 'rework', text: 'back to the agent' },
  { kind: 'needs', text: 'needs you' },
  { kind: 'merged', text: 'passed and merged' },
];

const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;');

export function polylineLength(pts) {
  let len = 0;
  for (let i = 1; i < pts.length; i++) len += Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]);
  return len;
}

export function pointAt(pts, f) {
  let left = polylineLength(pts) * Math.min(Math.max(f, 0), 1);
  for (let i = 1; i < pts.length; i++) {
    const [ax, ay] = pts[i - 1], [bx, by] = pts[i];
    const seg = Math.hypot(bx - ax, by - ay);
    if (left <= seg || i === pts.length - 1) {
      const k = seg ? Math.min(left / seg, 1) : 0;
      return [ax + (bx - ax) * k, ay + (by - ay) * k];
    }
    left -= seg;
  }
  return pts[pts.length - 1];
}

function arrowHead(pts, color) {
  const [ax, ay] = pts[pts.length - 2], [bx, by] = pts[pts.length - 1];
  const a = Math.atan2(by - ay, bx - ax), s = 8;
  const p = (r, d) => `${(bx + Math.cos(a + r) * d).toFixed(1)},${(by + Math.sin(a + r) * d).toFixed(1)}`;
  return `<path class="head" d="M${p(Math.PI - 0.5, s)} L${bx},${by} L${p(Math.PI + 0.5, s)}" fill="none" stroke="${color}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>`;
}

// Where an edge's badge and label sit: the middle of its longest segment.
function labelSpot(pts) {
  let best = 0, bi = 1;
  for (let i = 1; i < pts.length; i++) {
    const l = Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]);
    if (l > best) { best = l; bi = i; }
  }
  const [ax, ay] = pts[bi - 1], [bx, by] = pts[bi];
  return { x: (ax + bx) / 2, y: (ay + by) / 2, vertical: ax === bx };
}

const LABEL_AT = {
  // Hand-placed labels where the middle of the longest segment would collide.
  'e-fix': { x: 300, y: 650, below: true },
  'e-pr': { x: 252, y: 572, badgeOnly: true },
  'e-review': { x: 467, y: 572, badgeOnly: true },
  'e-ask': { x: 705, y: 335, above: true },
  'e-answer': { x: 705, y: 355, below: true },
  'e-pass': { x: 747, y: 572 },
  'e-yes': { x: 935, y: 470 },
};

function edgeSvg(e, c) {
  const color = c[e.kind];
  const d = 'M' + e.pts.map((p) => p.join(',')).join(' L');
  const spot = LABEL_AT[e.id] || labelSpot(e.pts);
  let deco = '';
  if (e.n) {
    deco += `<circle cx="${spot.x}" cy="${spot.y}" r="11" fill="${color}"/>` +
      `<text x="${spot.x}" y="${spot.y}" dy="0.35em" text-anchor="middle" font-family="${SANS}" font-size="12" font-weight="700" fill="${c.badgeText}">${e.n}</text>`;
  }
  if (e.label && !spot.badgeOnly) {
    let x, y, anchor;
    if (spot.above) { x = spot.x; y = spot.y - 10; anchor = 'middle'; }
    else if (spot.below) { x = spot.x; y = spot.y + 20; anchor = 'middle'; }
    else if (spot.vertical !== false && (spot.vertical || e.pts[0][0] === e.pts[1][0])) { x = spot.x + (e.n ? 20 : 10); y = spot.y + 4; anchor = 'start'; }
    else { x = spot.x; y = spot.y - 18; anchor = 'middle'; }
    deco += `<text x="${x}" y="${y}" text-anchor="${anchor}" font-family="${MONO}" font-size="14" fill="${c.sub}">${esc(e.label)}</text>`;
  }
  return `<g class="edge" id="${e.id}" data-kind="${e.kind}">` +
    `<path class="line" d="${d}" fill="none" stroke="${color}" stroke-width="2" stroke-linejoin="round"${e.dashed ? ' stroke-dasharray="6 6"' : ''} pathLength="1000"/>` +
    (e.noHead ? '' : arrowHead(e.pts, color)) + `<g class="deco">${deco}</g></g>`;
}

function nodeSvg(n, c) {
  const line = n.tone ? c[n.tone] : n.big ? c.flow : c.boxLine;
  const cx = n.x + n.w / 2;
  const ty = n.sub ? n.y + n.h / 2 - (n.big ? 9 : 8) : n.y + n.h / 2;
  const glow = n.big || n.tone ? `<rect x="${n.x - 4}" y="${n.y - 4}" width="${n.w + 8}" height="${n.h + 8}" rx="13" fill="none" stroke="${line}" stroke-opacity="0.18" stroke-width="3"/>` : '';
  return `<g class="node" id="${n.id}">${glow}` +
    `<rect x="${n.x}" y="${n.y}" width="${n.w}" height="${n.h}" rx="10" fill="${c.box}" stroke="${line}" stroke-width="${n.big ? 2 : 1.5}"${n.dashed ? ' stroke-dasharray="6 5"' : ''}/>` +
    `<text x="${cx}" y="${ty}" dy="0.35em" text-anchor="middle" font-family="${n.tone === 'needs' || n.tone === 'merged' && !n.big ? MONO : SANS}" font-size="${n.big ? 23 : 17}" font-weight="${n.big ? 700 : 600}" fill="${n.tone && !n.big ? c[n.tone] : c.text}">${esc(n.title)}</text>` +
    (n.sub ? `<text x="${cx}" y="${n.y + n.h / 2 + (n.big ? 15 : 13)}" dy="0.35em" text-anchor="middle" font-family="${MONO}" font-size="13" fill="${c.sub}">${esc(n.sub)}</text>` : '') +
    `</g>`;
}

// The whole diagram. framed: the rounded card and grid behind it (static README image). legend: the key at the bottom.
export function diagramSvg({ theme = 'dark', framed = true, legend = true, title = true } = {}) {
  const c = THEMES[theme];
  const total = legend ? H + 40 : H;
  const g = GROUP;
  let grid = '';
  if (framed) {
    for (let x = 30; x < W; x += 30) grid += `M${x},0 V${total} `;
    for (let y = 30; y < total; y += 30) grid += `M0,${y} H${W} `;
  }
  const legendSvg = legend
    ? `<g id="legend" transform="translate(50 ${H + 8})">` + LEGEND.map((l, i) =>
        `<g transform="translate(${i * 190} 0)"><rect y="-5" width="22" height="10" rx="5" fill="${c[l.kind]}"/>` +
        `<text x="32" y="0" dy="0.35em" font-family="${SANS}" font-size="14" fill="${c.sub}">${esc(l.text)}</text></g>`).join('') + '</g>'
    : '';
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${total}" width="${W}" height="${total}" role="img"` +
    ` aria-labelledby="loop-title loop-desc">` +
    (title ? `<title id="loop-title">How herdr-projects works</title><desc id="loop-desc">Work comes from you, automations or autopilot to the Coordinator, which makes tasks. Each task gets a coding agent on its own branch in its own worktree. Its work is committed, main is merged in, the repo check runs, a draft pull request opens and a second agent reviews it. A failed check or a major finding goes back to the agent. An agent that needs an answer, a permission or a sign-in shows under needs you. Work that passes waits in ready to approve until you say yes, then merges and its worktree and branch are removed.</desc>` : '') +
    (framed ? `<rect x="1" y="1" width="${W - 2}" height="${total - 2}" rx="18" fill="${c.bg}" stroke="${c.frame}" stroke-width="2"/><clipPath id="loop-frame"><rect x="2" y="2" width="${W - 4}" height="${total - 4}" rx="17"/></clipPath><path d="${grid}" stroke="${c.grid}" stroke-width="1" clip-path="url(#loop-frame)"/>` : '') +
    `<g class="group" id="group"><rect x="${g.x}" y="${g.y}" width="${g.w}" height="${g.h}" rx="14" fill="${c.flow}" fill-opacity="0.04" stroke="${c.faint}" stroke-width="1.5" stroke-dasharray="7 6"/>` +
    `<text x="${g.x + g.w - 16}" y="${g.y + g.h - 18}" text-anchor="end" font-family="${MONO}" font-size="14" fill="${c.sub}">${esc(g.label)}</text></g>` +
    EDGES.map((e) => edgeSvg(e, c)).join('') +
    NODES.map((n) => nodeSvg(n, c)).join('') +
    legendSvg +
    `</svg>`;
}

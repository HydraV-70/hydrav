import init, { run_hydrav, check_hydrav, format_hydrav, hydrav_version }
  from './pkg/hydrav_playground.js';

const src = document.getElementById('src');
const out = document.getElementById('out');
const status = document.getElementById('status');
let ready = false;

async function boot() {
  await init();
  ready = true;
  document.getElementById('ver').textContent = 'v' + hydrav_version();
  status.textContent = 'ready';
}
boot().catch(e => { out.textContent = 'Failed to load WASM: ' + e; });

function guard() {
  if (!ready) { status.textContent = 'still loading…'; return false; }
  return true;
}

document.getElementById('run').addEventListener('click', () => {
  if (!guard()) return;
  const t0 = performance.now();
  out.textContent = run_hydrav(src.value) || '(no output)';
  status.textContent = `ran in ${(performance.now() - t0).toFixed(1)} ms`;
});

document.getElementById('check').addEventListener('click', () => {
  if (!guard()) return;
  const msg = check_hydrav(src.value);
  out.textContent = msg ? 'hydrav error: ' + msg : 'No mistakes found.';
  status.textContent = msg ? 'issues found' : 'clean';
});

document.getElementById('fmt').addEventListener('click', () => {
  if (!guard()) return;
  src.value = format_hydrav(src.value);
  status.textContent = 'formatted';
});

src.addEventListener('keydown', (e) => {
  if (e.key === 'Tab') {
    e.preventDefault();
    const s = src.selectionStart, t = src.selectionEnd;
    src.value = src.value.slice(0, s) + '    ' + src.value.slice(t);
    src.selectionStart = src.selectionEnd = s + 4;
  }
  if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
    e.preventDefault();
    document.getElementById('run').click();
  }
});
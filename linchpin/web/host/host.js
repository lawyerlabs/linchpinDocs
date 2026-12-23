// Page-mode host for linchpinDocs. Trunk hashes the .js/.wasm file names on
// every build, so the names are fetched from ./assets.json instead of being
// hardcoded here. This page is for tests; the Linchpin PWA has its own.
const canvas = document.getElementById('wordcraft_canvas');
const loading = document.getElementById('wordcraft_loading');

function showError(message) {
  loading.textContent = 'Could not load the editor: ' + message;
  loading.classList.add('error');
}

canvas.addEventListener('wordcraft:ready', () => {
  loading.hidden = true;
});

canvas.addEventListener('wordcraft:failed', (event) => {
  showError((event.detail && event.detail.message) || 'the app failed to start');
});

try {
  const assets = await (await fetch('./assets.json')).json();
  const { default: init } = await import('./' + assets.js);
  const wasm = await init({ module_or_path: './' + assets.wasm });
  // For the smoke test's memory measurement.
  window.editorMemoryBytes = () => wasm.memory.buffer.byteLength;
} catch (error) {
  showError(error && error.message ? error.message : String(error));
}

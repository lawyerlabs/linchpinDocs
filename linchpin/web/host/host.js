// Page-mode host for linchpinDocs. Trunk hashes the .js/.wasm file names on
// every build, so the names are fetched from ./assets.json instead of being
// hardcoded here.
const canvas = document.getElementById('wordcraft_canvas');
const loading = document.getElementById('wordcraft_loading');

function showError(message) {
  loading.textContent = 'Could not load linchpinDocs: ' + message;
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
  await init({ module_or_path: './' + assets.wasm });
} catch (error) {
  showError(error && error.message ? error.message : String(error));
}

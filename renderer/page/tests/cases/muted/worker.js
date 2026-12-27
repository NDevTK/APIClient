import('./sheet.css', { with: { type: 'css' } }).then(() => postMessage('loaded'), e => postMessage(e.name + ': ' + e.message));

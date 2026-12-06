import './lib/theme.css';
import { mount } from 'svelte';
import App from './App.svelte';

// Im Browser ohne Tauri (nur Entwicklung): Backend simulieren
if (import.meta.env.DEV && !('__TAURI_INTERNALS__' in window && (window as any).__TAURI_INTERNALS__?.invoke)) {
  await import('./dev/mock');
}

const app = mount(App, { target: document.getElementById('app')! });

export default app;

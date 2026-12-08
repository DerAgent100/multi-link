import '../lib/theme.css';
import { mount } from 'svelte';
import LogWindow from './LogWindow.svelte';

const win = mount(LogWindow, { target: document.getElementById('logwin')! });

export default win;

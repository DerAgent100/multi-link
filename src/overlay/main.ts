import '../lib/theme.css';
import { mount } from 'svelte';
import Overlay from './Overlay.svelte';

document.body.style.background = 'transparent';
const overlay = mount(Overlay, { target: document.getElementById('overlay')! });

export default overlay;

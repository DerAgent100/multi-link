import '../lib/theme.css';
import { mount } from 'svelte';
import InvPanel from './InvPanel.svelte';

document.body.style.background = 'transparent';
const panel = mount(InvPanel, { target: document.getElementById('invpanel')! });

export default panel;

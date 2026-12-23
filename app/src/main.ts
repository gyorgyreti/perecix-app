import { mount } from 'svelte';
import './lib/perecix-logo.js';
import './base.css';
import App from './App.svelte';

mount(App, { target: document.getElementById('app')! });

window.addEventListener('contextmenu', (e) => e.preventDefault());

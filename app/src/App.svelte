<script lang="ts">
  import { onMount } from 'svelte';
  import Card, { type Work } from './lib/Card.svelte';
  import HomeGuide from './lib/HomeGuide.svelte';
  import Icon from './lib/Icon.svelte';
  import { api, type AppView, type Failure, type Info, type Settings } from './lib/api';
  import { fill, messages, type Language } from './lib/messages';
  import { PerecixLogo } from './lib/perecix-logo.js';

  let apps = $state<AppView[]>([]);
  let info = $state<Info>({ language: 'auto', theme: 'auto', watch: null, os: '', version: '' });
  let view = $state<'apps' | 'home' | 'settings'>('apps');
  let work = $state<Record<string, Work>>({});
  let failures = $state<Record<string, Failure>>({});
  let checking = $state(false);
  let loaded = $state(false);
  let removing = $state<AppView | null>(null);
  let dialog = $state<HTMLDialogElement>();

  const night = matchMedia('(prefers-color-scheme: dark)');
  let systemDark = $state(night.matches);
  const language = $derived<Language>(info.language === 'auto' ? (navigator.language.toLowerCase().startsWith('hu') ? 'hu' : 'en') : info.language);
  const theme = $derived<'light' | 'dark'>(info.theme === 'auto' ? (systemDark ? 'dark' : 'light') : info.theme);
  const m = $derived(messages[language]);
  const desktop = $derived(['windows', 'macos', 'linux'].includes(info.os));

  const self = $derived(apps.find((a) => a.kind === 'self'));
  const shown = $derived(apps.filter((a) => a.kind !== 'self'));
  const updates = $derived(shown.filter((a) => a.update));
  const busy = $derived(Object.keys(work).length > 0);
  const offline = $derived(shown.some((a) => a.error === 'offline'));

  $effect(() => {
    document.documentElement.lang = language;
    document.documentElement.dataset.theme = theme;
  });

  /** An app that is newer than this program brings the drawing of its mark with it. */
  function take(list: AppView[]) {
    for (const a of list) if (a.logo && !PerecixLogo.has(a.id)) PerecixLogo.add(a.id, a.logo);
    apps = list;
  }

  const code = (e: unknown): Failure => (typeof e === 'string' && e in m.failure ? (e as Failure) : 'install');

  function save(change: Partial<Settings>) {
    Object.assign(info, change);
    api.save({ language: info.language, theme: info.theme, watch: info.watch }, language === 'hu');
  }

  async function check() {
    if (checking) return;
    checking = true;
    try { take(await api.check()); } finally { checking = false; }
  }

  /** One after the other: the system runs one installer at a time. */
  async function install(list: AppView[]) {
    if (busy) return;
    for (const a of list) { work[a.id] = { step: 'waiting' }; delete failures[a.id]; }
    for (const a of list) {
      work[a.id] = { step: 'downloading', percent: 0 };
      try { take(await api.install(a.id)); } catch (e) { failures[a.id] = code(e); }
      delete work[a.id];
    }
  }

  async function remove(a: AppView) {
    removing = null;
    delete failures[a.id];
    work[a.id] = { step: 'removing' };
    try { take(await api.uninstall(a.id)); } catch (e) { failures[a.id] = code(e); }
    delete work[a.id];
  }

  async function open(a: AppView) {
    delete failures[a.id];
    try { await api.launch(a.id); } catch (e) { failures[a.id] = code(e); }
  }

  $effect(() => { if (removing) dialog?.showModal(); else dialog?.close(); });

  onMount(() => {
    night.addEventListener('change', (e) => (systemDark = e.matches));
    api.onProgress(({ id, percent }) => { work[id] = percent === null ? { step: 'installing' } : { step: 'downloading', percent }; });
    api.onChanged(async () => (take(await api.apps())));
    // Apps can come and go outside this window.
    window.addEventListener('focus', async () => { if (!busy && !checking) take(await api.apps()); });
    (async () => {
      info = await api.settings();
      save({}); // the tray learns the language in use
      take(await api.apps());
      loaded = true;
      await check();
    })();
  });
</script>

<div class="page">
  <header>
    {#if view === 'apps'}
      <perecix-logo variant="logo" status={checking ? 'loading' : offline ? 'offline' : 'default'} {theme}></perecix-logo>
      <span class="space"></span>
      <button class="icon" aria-label={m.check} title={m.check} disabled={checking || busy} onclick={check}><Icon name="refresh" /></button>
      <button class="icon" aria-label={m.settings} title={m.settings} onclick={() => (view = 'settings')}><Icon name="settings" /></button>
    {:else}
      <button class="btn" onclick={() => (view = 'apps')}><Icon name="back" />{m.back}</button>
    {/if}
  </header>

  <main>
    {#if view === 'home'}
      <HomeGuide {m} {theme} onpage={() => api.page('home')} />
    {:else if view === 'settings'}
      <h1>{m.settings}</h1>
      <div class="set">
        <label for="language">{m.language}</label>
        <select id="language" value={info.language} onchange={(e) => save({ language: e.currentTarget.value as Settings['language'] })}>
          <option value="auto">{m.auto}</option><option value="hu">Magyar</option><option value="en">English</option>
        </select>
      </div>
      <div class="set">
        <label for="theme">{m.theme}</label>
        <select id="theme" value={info.theme} onchange={(e) => save({ theme: e.currentTarget.value as Settings['theme'] })}>
          <option value="auto">{m.auto}</option><option value="light">{m.light}</option><option value="dark">{m.dark}</option>
        </select>
      </div>
      {#if desktop}
        <div class="set">
          <label for="watch">{m.watch}<small>{m.watchMore}</small></label>
          <input id="watch" type="checkbox" role="switch" checked={info.watch === true} onchange={(e) => save({ watch: e.currentTarget.checked })} />
        </div>
      {/if}
      <p class="foot">Perecix {info.version} <button class="link" onclick={() => api.page('perecix')}>perecix.hu</button></p>
    {:else}
      {#if self?.update}
        <section class="bar">
          <p><b>{fill(m.self, { v: self.latest! })}</b><br />{failures.perecix ? m.failure[failures.perecix] : work.perecix ? (work.perecix.step === 'downloading' ? fill(m.downloading, { n: work.perecix.percent ?? 0 }) : m.installing) : m.selfMore}</p>
          <button class="btn primary" disabled={busy} onclick={() => install([self])}>{m.update}</button>
        </section>
      {/if}
      {#if updates.length > 1}
        <section class="bar">
          <p><b>{m.updates}</b></p>
          <button class="btn primary" disabled={busy} onclick={() => install(updates)}>{m.updateAll}</button>
        </section>
      {/if}
      <p class="summary" role="status">{checking ? m.checking : offline ? m.offline : loaded && shown.some((a) => a.installed) && !updates.length ? m.allFresh : updates.length === 1 ? m.updates : ''}</p>
      <ul class="cards">
        {#each shown as a (a.id)}
          <Card app={a} {m} {language} os={info.os} {theme} work={work[a.id]} failure={failures[a.id]} {busy}
            oninstall={() => install([a])} onopen={() => open(a)} onremove={() => (removing = a)} onguide={() => { if (a.id === 'home') view = 'home'; else api.page(a.id); }} onpage={(r) => api.page(a.id, r)} />
        {/each}
      </ul>
      {#if desktop && loaded && info.watch === null && shown.some((a) => a.installed)}
        <section class="bar ask">
          <p><b>{m.ask}</b><br />{m.askMore}</p>
          <span><button class="btn" onclick={() => save({ watch: false })}>{m.no}</button> <button class="btn primary" onclick={() => save({ watch: true })}>{m.yes}</button></span>
        </section>
      {/if}
    {/if}
  </main>
</div>

<dialog bind:this={dialog} onclose={() => (removing = null)} aria-labelledby="remove-title">
  {#if removing}
    <h2 id="remove-title">{fill(m.removeAsk, { name: 'Perecix ' + removing.id[0].toUpperCase() + removing.id.slice(1) })}</h2>
    <p>{m.removeMore}</p>
    <div><button class="btn" onclick={() => (removing = null)}>{m.cancel}</button><button class="btn danger" onclick={() => removing && remove(removing)}>{m.remove}</button></div>
  {/if}
</dialog>

<style>
  .page { max-width: 820px; margin: 0 auto; padding: 0 24px 32px; }
  header { position: sticky; top: 0; z-index: 3; display: flex; align-items: center; gap: 4px; height: 72px; background: var(--bg); }
  header perecix-logo { width: 148px; --perecix-ink: var(--text); }
  .space { flex: 1; }
  h1 { font-size: 26px; margin: 4px 0 18px; }
  .summary { min-height: 22px; margin-bottom: 10px; color: var(--muted); }
  .cards { list-style: none; padding: 0; display: grid; gap: 12px; }
  .bar { display: flex; align-items: center; justify-content: space-between; gap: 12px 20px; flex-wrap: wrap; padding: 14px 18px; margin-bottom: 12px; border-radius: 14px; background: var(--accent-soft); color: var(--accent-ink); }
  .bar p { flex: 1 1 260px; }
  .bar .btn:not(.primary) { color: var(--text); }
  .ask { margin: 12px 0 0; }
  .set { display: flex; align-items: center; justify-content: space-between; gap: 20px; padding: 14px 0; border-bottom: 1px solid var(--border); }
  .set small { display: block; color: var(--muted); font-size: 13px; }
  select { min-height: 36px; padding: 0 10px; border: 1px solid var(--border-strong); border-radius: 9px; background: var(--surface); }
  input[role='switch'] { appearance: none; -webkit-appearance: none; flex: none; width: 44px; height: 26px; margin: 0; border-radius: 13px; background: var(--border-strong); position: relative; cursor: pointer; transition: background 0.15s; }
  input[role='switch']::after { content: ''; position: absolute; left: 3px; top: 3px; width: 20px; height: 20px; border-radius: 50%; background: #fff; transition: transform 0.15s; }
  input[role='switch']:checked { background: var(--accent-line); }
  input[role='switch']:checked::after { transform: translateX(18px); }
  .foot { margin-top: 20px; color: var(--muted); }
  dialog { width: min(400px, calc(100vw - 32px)); padding: 22px; border: 1px solid var(--border-strong); border-radius: 16px; background: var(--surface); color: var(--text); }
  dialog::backdrop { background: var(--shade); }
  dialog h2 { font-size: 18px; margin-bottom: 6px; }
  dialog div { display: flex; justify-content: flex-end; gap: 8px; margin-top: 18px; }
  @media (max-width: 620px) { .page { padding: 0 16px 24px; } }
  @media (prefers-reduced-motion: reduce) { input[role='switch'], input[role='switch']::after { transition: none; } }
</style>

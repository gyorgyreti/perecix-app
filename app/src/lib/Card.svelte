<script lang="ts">
  import Icon from './Icon.svelte';
  import type { AppView, Failure } from './api';
  import { fill, type Language, type Messages } from './messages';
  import { PerecixLogo, type PerecixStatus } from './perecix-logo.js';

  export type Work = { step: 'waiting' | 'downloading' | 'installing' | 'removing'; percent?: number };
  let { app, m, language, os, theme, work, failure, busy, oninstall, onopen, onremove, onguide, onpage }: {
    app: AppView; m: Messages; language: Language; os: string; theme: 'light' | 'dark'; work?: Work; failure?: Failure; busy: boolean;
    oninstall: () => void; onopen: () => void; onremove: () => void; onguide: () => void; onpage: (releases: boolean) => void;
  } = $props();

  const short = $derived(app.id[0].toUpperCase() + app.id.slice(1));
  const name = $derived('Perecix ' + short);
  const blocked = $derived(app.unavailable !== null && app.kind === 'app');
  const status = $derived<PerecixStatus>(work ? (work.step === 'downloading' ? 'loading' : 'updating') : failure ? 'error' : 'default');
  const line = $derived.by(() => {
    if (work?.step === 'downloading') return fill(m.downloading, { n: work.percent ?? 0 });
    if (work) return m[work.step];
    if (app.unavailable) return fill(m.reason[app.unavailable], { os: m.os[os] ?? os });
    if (app.installed) return fill(app.latest && !app.update ? m.upToDate : m.installed, { v: app.installed });
    if (app.error) return m.failure[app.error];
    return app.latest ? fill(m.version, { v: app.latest }) : '';
  });
  const runsOn = $derived.by(() => {
    const on = (t: string) => app.targets.includes(t);
    return [on('windows-x86_64') && 'Windows', on('darwin-x86_64') ? 'Mac' : on('darwin-aarch64') && m.appleSilicon, on('android') && 'Android', on('ios') && 'iPhone'].filter(Boolean);
  });
  const extra = $derived(
    work ? '' : app.unavailable === 'no-release' ? m.noReleaseMore
    : blocked ? fill(m.worksOn, { list: runsOn.join(', ') }) : os === 'android' && app.kind === 'app' ? m.androidNote : '');

  let menu = $state(false);
  let box = $state<HTMLElement>();
  const pick = (f: () => void) => () => { menu = false; f(); };
</script>

<svelte:window onclick={(e) => { if (menu && !box?.contains(e.target as Node)) menu = false; }} onkeydown={(e) => { if (e.key === 'Escape') menu = false; }} />

<li class={["card", { blocked }]} data-app={app.id}>
  <perecix-logo variant={(PerecixLogo.has(app.id) ? app.id : 'mark') as 'safe'} {status} {theme} aria-hidden="true"></perecix-logo>
  <div class="text">
    <h2>Perecix <span>{short}</span></h2>
    <p>{app.about[language] ?? app.about.en ?? ''}</p>
    <p class={["state", { tag: app.unavailable }]} role="status">{line}</p>
    {#if extra}<p class="extra">{extra}</p>{/if}
    {#if work?.step === 'downloading'}<progress max="100" value={work.percent ?? 0} aria-label={line}></progress>{/if}
    {#if failure}<p class="failure" role="alert">{m.failure[failure]}</p>{/if}
  </div>
  <div class="actions">
    {#if app.kind === 'guide'}
      <button class="btn" onclick={onguide}>{m.guide}</button>
    {:else if !work && app.installed}
      {#if app.update}<button class="btn primary" disabled={busy} onclick={oninstall}>{fill(m.updateTo, { v: app.latest! })}</button>{/if}
      <button class="btn" onclick={onopen}>{m.open}</button>
    {:else if !work && !blocked}
      <button class="btn primary" disabled={busy} onclick={oninstall}>{failure ? m.retry : os === 'android' ? m.download : m.install}</button>
    {/if}
    <span class="menu" bind:this={box}>
      <button class="icon" aria-label={fill(m.menu, { name })} aria-haspopup="menu" aria-expanded={menu} onclick={() => (menu = !menu)}><Icon name="more" /></button>
      {#if menu}
        <span class="list" role="menu">
          <button role="menuitem" onclick={pick(() => onpage(false))}>{m.website}</button>
          {#if app.kind === 'app' && app.unavailable !== 'no-release'}<button role="menuitem" onclick={pick(() => onpage(true))}>{m.whatsNew}</button>{/if}
          {#if app.installed}<button role="menuitem" class="danger" disabled={busy} onclick={pick(onremove)}>{m.remove}</button>{/if}
        </span>
      {/if}
    </span>
  </div>
</li>

<style>
  .card { display: grid; grid-template-columns: 52px 1fr auto; gap: 4px 18px; align-items: center; padding: 18px; background: var(--surface); border: 1px solid var(--border); border-radius: 14px; }
  perecix-logo { width: 52px; --perecix-ink: var(--text); }
  .blocked { background: none; }
  .blocked perecix-logo, .blocked h2, .blocked .text > p:first-of-type { opacity: 0.62; }
  h2 { font-size: 17px; line-height: 1.3; font-weight: 700; }
  h2 span { font-weight: 400; }
  .state { margin-top: 5px; color: var(--muted); font-size: 13px; }
  .state.tag { display: inline-block; padding: 1px 9px; border-radius: 11px; background: var(--accent-soft); color: var(--accent-ink); }
  .extra { margin-top: 3px; color: var(--muted); font-size: 13px; }
  .failure { margin-top: 8px; padding: 7px 10px; border-radius: 8px; background: var(--danger-bg); color: var(--danger); font-size: 13px; }
  progress { display: block; width: 100%; max-width: 320px; height: 6px; margin-top: 8px; accent-color: var(--accent-line); }
  .actions { display: flex; gap: 8px; align-items: center; }
  .menu { position: relative; }
  .list { position: absolute; right: 0; top: calc(100% + 4px); z-index: 2; min-width: 160px; padding: 5px; display: grid; background: var(--surface); border: 1px solid var(--border-strong); border-radius: 11px; box-shadow: 0 12px 32px var(--shade); }
  .list button { border: 0; background: none; text-align: left; padding: 8px 10px; border-radius: 7px; }
  .list button:hover:not(:disabled) { background: var(--accent-softer); }
  .list .danger { color: var(--danger); }
  @media (max-width: 620px) {
    .card { grid-template-columns: 44px 1fr; padding: 16px; }
    perecix-logo { width: 44px; align-self: start; }
    .card { position: relative; }
    h2 { padding-right: 40px; }
    .actions { grid-column: 1 / -1; flex-wrap: wrap; }
    .actions .btn { flex: 1; margin-top: 10px; }
    .menu { position: absolute; right: 8px; top: 8px; }
  }
</style>

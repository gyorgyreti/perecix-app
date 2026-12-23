<script lang="ts">
  import type { Messages } from './messages';
  let { m, theme, onpage }: { m: Messages; theme: 'light' | 'dark'; onpage: () => void } = $props();
</script>

<article>
  <perecix-logo variant="home" {theme} aria-hidden="true"></perecix-logo>
  <h1>{m.home.title}</h1>
  <p class="lead">{m.home.lead}</p>
  <p class="soon">{m.home.soon}</p>
  <h2>{m.home.needTitle}</h2>
  <ul>{#each m.home.need as n}<li>{n}</li>{/each}</ul>
  <h2>{m.home.howTitle}</h2>
  <ol>{#each m.home.how as [title, text]}<li><b>{title}</b><br />{text}</li>{/each}</ol>
  <button class="btn" onclick={onpage}>{m.more.replace('{name}', 'Perecix Home')}</button>
</article>

<style>
  article { max-width: 600px; }
  perecix-logo { width: 64px; --perecix-ink: var(--text); }
  h1 { margin: 10px 0 8px; font-size: 26px; line-height: 1.25; }
  .lead { font-size: 16px; color: var(--muted); }
  .soon { margin-top: 16px; padding: 12px 14px; border-radius: 10px; background: var(--accent-soft); color: var(--accent-ink); }
  h2 { margin: 26px 0 8px; font-size: 17px; }
  ul, ol { padding-left: 22px; display: grid; gap: 9px; }
  li::marker { color: var(--accent-line); font-weight: 700; }
  .btn { margin-top: 26px; }
</style>

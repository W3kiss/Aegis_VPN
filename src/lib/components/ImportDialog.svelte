<script lang="ts">
  import { api } from '$lib/api';
  import { vpn } from '$lib/store.svelte';
  import Icon from './Icon.svelte';

  let text = $state('');
  let busy = $state(false);
  let error = $state<string | null>(null);
  let area: HTMLTextAreaElement | undefined = $state();

  $effect(() => {
    area?.focus();
  });

  function close() {
    vpn.importOpen = false;
  }

  async function paste() {
    try {
      text = await navigator.clipboard.readText();
    } catch {
      error = 'Нет доступа к буферу обмена — вставь вручную (Ctrl+V).';
    }
  }

  async function submit() {
    busy = true;
    error = null;
    try {
      const r = await api.importText(text);
      const where = r.subscription ? ` из подписки «${r.subscription}»` : '';
      vpn.notify(`Добавлено серверов: ${r.added}${where}${r.skipped.length ? `, пропущено: ${r.skipped.length}` : ''}`);
      vpn.nav = 'servers';
      close();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && close()} />

<div class="backdrop" role="presentation" onclick={close}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="imp-title" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    <h2 id="imp-title">Добавить серверы</h2>
    <p>Ссылка на подписку или одна/несколько ссылок: <code>vless://</code>, <code>vmess://</code>, <code>trojan://</code>, <code>ss://</code>, <code>hy2://</code>.</p>
    <textarea bind:this={area} bind:value={text} rows="6" placeholder="https://example.com/sub/…  или  vless://…" spellcheck="false"></textarea>
    {#if error}<p class="err" role="alert"><Icon name="alert" size={15} />{error}</p>{/if}
    <div class="buttons">
      <button class="ghost" onclick={paste}><Icon name="clipboard" size={16} />Вставить</button>
      <span class="sp"></span>
      <button class="ghost" onclick={close}>Отмена</button>
      <button class="primary" onclick={submit} disabled={busy || !text.trim()}>{busy ? 'Загружаю…' : 'Импортировать'}</button>
    </div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; background: rgba(8, 7, 14, 0.66); display: grid; place-items: center; z-index: 10; animation: fade 0.15s; }
  .dialog { width: min(560px, calc(100vw - 48px)); background: color-mix(in srgb, var(--panel-bg) 92%, var(--bg)); border: var(--panel-border); -webkit-backdrop-filter: blur(24px); backdrop-filter: blur(24px); border-radius: 18px; padding: 22px; display: flex; flex-direction: column; gap: 12px; box-shadow: 0 30px 80px rgba(0, 0, 0, 0.5); animation: pop 0.18s; }
  h2 { margin: 0; font-size: 18px; }
  p { margin: 0; color: var(--muted); font-size: 13px; }
  textarea { width: 100%; padding: 12px; border-radius: 12px; border: 1px solid var(--line); background: var(--bg); outline: none; resize: vertical; font-family: ui-monospace, 'Cascadia Mono', Consolas, monospace; font-size: 12.5px; }
  textarea:focus { border-color: var(--accent); }
  .err { color: #ff9aa8; display: flex; gap: 6px; align-items: flex-start; }
  .buttons { display: flex; gap: 8px; align-items: center; }
  .sp { flex: 1; }
  .ghost, .primary { height: 38px; padding: 0 16px; border-radius: 10px; font-weight: 600; display: inline-flex; align-items: center; gap: 7px; }
  .ghost { background: var(--panel-2); }
  .ghost:hover { background: var(--panel-3); }
  .primary { background: var(--accent-grad); color: var(--accent-ink); }
  .primary:disabled { opacity: 0.5; cursor: default; }
  code { background: var(--panel-2); padding: 1px 6px; border-radius: 6px; font-size: 12px; }
  @keyframes fade { from { opacity: 0; } }
  @keyframes pop { from { opacity: 0; transform: translateY(8px) scale(0.98); } }
</style>

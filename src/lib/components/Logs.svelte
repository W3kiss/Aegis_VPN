<script lang="ts">
  import { vpn } from '$lib/store.svelte';
  import Icon from './Icon.svelte';

  let box: HTMLDivElement | undefined = $state();

  $effect(() => {
    vpn.logs.length;
    if (box) box.scrollTop = box.scrollHeight;
  });

  async function copy() {
    try {
      await navigator.clipboard.writeText(vpn.logs.join('\n'));
      vpn.notify('Журнал скопирован');
    } catch {
      vpn.notify('Не удалось скопировать', 'err');
    }
  }

  const tone = (l: string) => (/FATAL|ERROR/.test(l) ? 'bad' : /WARN/.test(l) ? 'warn' : '');
</script>

<div class="wrap">
  <div class="tools">
    <p>Журнал ядра sing-box</p>
    <button onclick={copy} disabled={vpn.logs.length === 0}><Icon name="clipboard" size={15} />Копировать</button>
  </div>
  <div class="log" bind:this={box}>
    {#each vpn.logs as line, i (i)}
      <div class={tone(line)}>{line}</div>
    {:else}
      <div class="muted">Пока пусто — подключись, и здесь появятся записи.</div>
    {/each}
  </div>
</div>

<style>
  .wrap { display: flex; flex-direction: column; gap: 10px; height: 100%; min-height: 240px; }
  .tools { display: flex; justify-content: space-between; align-items: center; }
  .tools p { margin: 0; color: var(--muted); font-size: 12.5px; }
  .tools button { display: inline-flex; gap: 6px; align-items: center; padding: 8px 12px; border-radius: 9px; background: var(--panel-2); }
  .tools button:hover:not(:disabled) { background: var(--panel-3); }
  .tools button:disabled { opacity: 0.5; cursor: default; }
  .log { flex: 1; min-height: 0; overflow: auto; background: color-mix(in srgb, var(--bg) 70%, transparent); border: 1px solid var(--line); border-radius: 12px; padding: 12px; font-family: var(--mono); font-size: 11.5px; line-height: 1.55; user-select: text; white-space: pre-wrap; word-break: break-all; }
  .bad { color: var(--bad); }
  .warn { color: var(--warn); }
  .muted { color: var(--muted); }
</style>

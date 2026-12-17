<script lang="ts">
  import '../app.css';
  import { applyTheme, vpn } from '$lib/store.svelte';

  let { children } = $props();

  // Тема из локального кеша (чтобы не мигало) до загрузки настроек из ядра
  if (typeof localStorage !== 'undefined') {
    try {
      const t = localStorage.getItem('aegis-theme');
      if (t) applyTheme(t);
    } catch {
      /* ignore */
    }
  }

  $effect(() => {
    applyTheme(vpn.snap.settings.theme);
  });
</script>

<div class="bgfx" aria-hidden="true">
  <div class="fx-emerald"></div>
  <div class="fx-glass"><i></i><i></i><i></i></div>
  <div class="fx-starlight"><div class="stars s1"></div><div class="stars s2"></div></div>
  <div class="fx-crimson"></div>
</div>

{@render children()}

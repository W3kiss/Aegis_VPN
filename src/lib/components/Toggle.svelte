<script lang="ts">
  let {
    checked,
    onchange,
    label
  }: { checked: boolean; onchange: (value: boolean) => void; label: string } = $props();
</script>

<button class="toggle" class:on={checked} role="switch" aria-checked={checked} aria-label={label} onclick={() => onchange(!checked)}>
  <span></span>
</button>

<style>
  .toggle {
    width: 42px;
    height: 24px;
    border-radius: 12px;
    background: var(--panel-3);
    position: relative;
    flex: none;
    transition: background 0.3s;
  }
  .toggle span {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #fff;
    transition: transform 0.2s;
  }
  .toggle.on {
    background: var(--accent-grad);
  }
  .toggle.on span {
    transform: translateX(18px);
  }
</style>

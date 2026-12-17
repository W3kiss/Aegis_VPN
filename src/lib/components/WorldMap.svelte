<script lang="ts">
  import { BORDERS_PATH, COUNTRY_CENTER, COUNTRY_PATHS, MAP_H, MAP_W, project } from '$lib/map';

  let { code, on }: { code: string | null; on: boolean } = $props();

  let cw = $state(700);
  let ch = $state(480);

  const clamp = (v: number, lo: number, hi: number) => (lo > hi ? (lo + hi) / 2 : Math.min(hi, Math.max(lo, v)));

  const mapW = $derived(Math.max(cw * 1.7, 1400));
  const mapH = $derived((mapW * MAP_H) / MAP_W);
  const pt = $derived(code && COUNTRY_CENTER[code] ? project(COUNTRY_CENTER[code][0], COUNTRY_CENTER[code][1]) : null);
  const focus = $derived(pt ?? { x: 0.5, y: 0.33 });
  const tx = $derived(clamp(cw / 2 - focus.x * mapW, cw - mapW, 0));
  const ty = $derived(clamp(ch * 0.52 - focus.y * mapH, ch - mapH, ch * 0.3));
  const paths = Object.entries(COUNTRY_PATHS);
</script>

<div class="map" class:on bind:clientWidth={cw} bind:clientHeight={ch} aria-hidden="true">
  <div class="layer" style:width="{mapW}px" style:height="{mapH}px" style:transform="translate3d({tx}px, {ty}px, 0)">
    <svg viewBox="0 0 {MAP_W} {MAP_H}" width="100%" height="100%">
      <g class="land">
        {#each paths as [k, d] (k)}
          <path {d} class:hi={k === code} />
        {/each}
      </g>
      <path d={BORDERS_PATH} class="borders" />
    </svg>
    {#if pt}
      <div class="marker" style:left="{pt.x * 100}%" style:top="{pt.y * 100}%">
        <span class="ring r1"></span><span class="ring r2"></span><span class="ring r3"></span>
        <svg class="orbit" viewBox="-70 -70 140 140" width="140" height="140"><ellipse rx="62" ry="22" /></svg>
        <span class="dot"></span>
      </div>
    {/if}
  </div>
</div>

<style>
  .map {
    position: absolute;
    inset: 0;
    overflow: hidden;
    -webkit-mask-image: radial-gradient(ellipse 85% 80% at 50% 46%, #000 45%, transparent 100%);
    mask-image: radial-gradient(ellipse 85% 80% at 50% 46%, #000 45%, transparent 100%);
  }
  .layer {
    position: absolute;
    left: 0;
    top: 0;
    transition: transform 0.95s cubic-bezier(0.22, 0.8, 0.2, 1);
    will-change: transform;
  }
  svg {
    display: block;
  }
  .land path {
    fill: var(--map-fill);
    transition: fill 0.5s ease;
  }
  .land path.hi {
    fill: var(--map-hi);
  }
  .borders {
    fill: none;
    stroke: var(--map-stroke);
    stroke-width: 0.6;
    stroke-linejoin: round;
    transition: stroke 0.5s ease;
  }

  .marker {
    position: absolute;
    width: 0;
    height: 0;
  }
  .dot {
    position: absolute;
    left: -7px;
    top: -7px;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 0 0 4px rgba(var(--glow), 0.55), 0 0 26px 6px rgba(var(--glow), 0.8);
    opacity: 0.55;
    transition: opacity 0.4s, box-shadow 0.4s;
  }
  .on .dot {
    opacity: 1;
  }
  .ring {
    position: absolute;
    left: -20px;
    top: -20px;
    width: 40px;
    height: 40px;
    border-radius: 50%;
    border: 1.5px solid rgba(var(--glow), 0.7);
    background: radial-gradient(circle, rgba(var(--glow), 0.28), transparent 70%);
    opacity: 0;
  }
  .r2 { animation-delay: 0.9s !important; }
  .r3 { animation-delay: 1.8s !important; }
  .ring { animation: pulse 2.7s ease-out infinite; }
  .map:not(.on) .ring { animation-duration: 4.5s; filter: saturate(0.2); }
  @keyframes pulse {
    0% { transform: scale(0.35); opacity: 0.85; }
    100% { transform: scale(3.6); opacity: 0; }
  }

  .orbit {
    position: absolute;
    left: -70px;
    top: -70px;
    display: none;
    animation: spin 9s linear infinite;
    overflow: visible;
  }
  .orbit ellipse {
    fill: none;
    stroke: rgba(var(--glow), 0.75);
    stroke-width: 1.2;
    stroke-dasharray: 3 7;
    filter: drop-shadow(0 0 4px rgba(var(--glow), 0.9));
  }
  :global([data-theme='starlight']) .orbit {
    display: block;
  }
  @keyframes spin {
    to { transform: rotate(360deg); }
  }
</style>

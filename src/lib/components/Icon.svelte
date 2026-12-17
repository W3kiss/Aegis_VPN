<script lang="ts">
  type Name =
    | 'shield' | 'shield-check' | 'power' | 'plus' | 'trash' | 'refresh' | 'settings' | 'server'
    | 'link' | 'terminal' | 'minus' | 'square' | 'x' | 'down' | 'up' | 'lock' | 'globe' | 'clipboard'
    | 'alert' | 'bolt' | 'check' | 'search' | 'split' | 'palette' | 'folder' | 'list' | 'chevron';

  let { name, size = 18 }: { name: Name; size?: number } = $props();

  const paths: Record<Name, string> = {
    shield: 'M12 3 5 6v5c0 4.5 3 8.3 7 10 4-1.7 7-5.5 7-10V6l-7-3Z',
    'shield-check': 'M12 3 5 6v5c0 4.5 3 8.3 7 10 4-1.7 7-5.5 7-10V6l-7-3Zm-3 9 2.2 2.2L15.5 10',
    power: 'M12 3v8M6.4 6.6a8 8 0 1 0 11.2 0',
    plus: 'M12 5v14M5 12h14',
    trash: 'M4 7h16M10 11v6M14 11v6M6 7l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12M9 7V4h6v3',
    refresh: 'M20 11a8 8 0 0 0-14.5-3M4 4v4h4M4 13a8 8 0 0 0 14.5 3M20 20v-4h-4',
    settings: 'M4 6h10M18 6h2M4 12h2M10 12h10M4 18h12M20 18h0M16 4v4M8 10v4M18 16v4',
    server: 'M4 5h16v6H4zM4 13h16v6H4zM8 8h.01M8 16h.01',
    link: 'M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3A4 4 0 0 0 11 18.7l1-1',
    terminal: 'm5 8 4 4-4 4M12 17h7',
    minus: 'M5 12h14',
    square: 'M6 6h12v12H6z',
    x: 'M6 6l12 12M18 6 6 18',
    down: 'M12 5v14m0 0 5-5m-5 5-5-5',
    up: 'M12 19V5m0 0 5 5m-5-5-5 5',
    lock: 'M7 11V8a5 5 0 0 1 10 0v3M6 11h12v9H6z',
    globe: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Zm-9 9h18M12 3c2.5 2.5 3.5 5.5 3.5 9s-1 6.5-3.5 9c-2.5-2.5-3.5-5.5-3.5-9S9.500 5.500 12 3Z',
    clipboard: 'M9 4h6v3H9zM7 5H6a1 1 0 0 0-1 1v14a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V6a1 1 0 0 0-1-1h-1',
    alert: 'M12 4 3 20h18L12 4Zm0 6v5m0 3h.01',
    bolt: 'M13 3 5 14h6l-1 7 8-11h-6l1-7Z',
    check: 'm5 12 4.5 4.5L19 7',
    search: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14Zm9 16-4-4',
    split: 'M4 4h6v6H4zM14 14h6v6h-6zM10 7h3a2 2 0 0 1 2 2v5',
    palette: 'M12 3a9 9 0 1 0 0 18c1.2 0 2-.8 2-1.8 0-.5-.2-.9-.5-1.2-.3-.3-.5-.7-.5-1.2 0-1 .8-1.8 1.8-1.8H17a4 4 0 0 0 4-4c0-4.4-4-8-9-8ZM7.5 11h.01M10 7.5h.01M14 7.5h.01M16.5 11h.01',
    folder: 'M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z',
    list: 'M8 6h13M8 12h13M8 18h13M3 6h.01M3 12h.01M3 18h.01',
    chevron: 'm9 6 6 6-6 6'
  };
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={paths[name]} />
</svg>

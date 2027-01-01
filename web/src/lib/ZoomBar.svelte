<script lang="ts">
  import plus from '../../../crates/cardinal/assets/ui-icons/plus.svg?raw';
  import minus from '../../../crates/cardinal/assets/ui-icons/minus.svg?raw';
  import maximize from '../../../crates/cardinal/assets/ui-icons/maximize.svg?raw';
  import { tr } from './i18n';

  let { zoom, onzoom, onfit }: { zoom: number; onzoom: (factor: number) => void; onfit: () => void } = $props();

  /** The levels the buttons step through; each view clamps them to its own range. */
  const LEVELS = [0.05, 0.1, 0.25, 0.5, 0.75, 1, 1.25, 1.5, 2, 3, 4, 6, 8, 12, 16];

  function step(up: boolean) {
    const next = up
      ? (LEVELS.find((level) => level > zoom * 1.001) ?? zoom)
      : ([...LEVELS].reverse().find((level) => level < zoom * 0.999) ?? zoom);
    onzoom(next / zoom);
  }
</script>

<div class="bar">
  <button aria-label={tr('settings.keys.zoom_out')} title={tr('settings.keys.zoom_out')} onclick={() => step(false)}>
    {@html minus}
  </button>
  <span class="level">{Math.round(zoom * 100)}%</span>
  <button aria-label={tr('settings.keys.zoom_in')} title={tr('settings.keys.zoom_in')} onclick={() => step(true)}>
    {@html plus}
  </button>
  <span class="rule"></span>
  <button aria-label={tr('menu.fit')} title={tr('menu.fit')} onclick={onfit}>{@html maximize}</button>
</div>

<style>
  .bar {
    position: absolute;
    right: 16px;
    bottom: max(16px, env(safe-area-inset-bottom));
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 4px;
    border: 1px solid var(--hairline-strong);
    border-radius: var(--radius-menu);
    background: var(--raised);
    box-shadow: 0 1px 2px rgb(0 0 0 / 0.06), 0 4px 12px rgb(0 0 0 / 0.06);
  }
  button {
    display: grid;
    place-items: center;
    width: var(--control);
    height: var(--control);
    padding: 0;
    border: 0;
    border-radius: var(--radius-control);
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    transition: background-color 120ms ease, color 120ms ease;
  }
  button:hover {
    background: var(--recessed);
    color: var(--text);
  }
  button :global(svg) {
    width: 16px;
    height: 16px;
  }
  .level {
    min-width: 44px;
    text-align: center;
    font: 400 12px/16px 'Ancolia Mono', monospace;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }
  .rule {
    width: 1px;
    height: 16px;
    margin: 0 4px;
    background: var(--hairline-strong);
  }
  @media (pointer: coarse) {
    button {
      width: 44px;
      height: 44px;
    }
  }
</style>

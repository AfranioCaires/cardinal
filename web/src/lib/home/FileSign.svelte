<script lang="ts">
  /** The sign of a file that is written rather than drawn: a slide for a presentation `width` wide, or a page. */
  let { kind, width = 48 }: { kind: 'paper' | 'presentation' | string; width?: number } = $props();
  const unit = $derived(width / 48);
</script>

{#if kind === 'presentation'}
  <span class="slide" style:width="{width}px" style:height="{30 * unit}px" style:--unit="{unit}px" aria-hidden="true">
    <span class="frame"></span>
    <span class="title"></span>
    <span class="line"></span>
    <span class="picture"></span>
  </span>
{:else}
  <span class="page" aria-hidden="true">
    <span class="heading"></span>
    <span style:top="14px" style:width="20px"></span>
    <span style:top="19px" style:width="20px"></span>
    <span style:top="24px" style:width="16px"></span>
    <span style:top="29px" style:width="20px"></span>
  </span>
{/if}

<style>
  .slide,
  .page {
    position: relative;
    flex: none;
    display: block;
  }
  .slide span {
    position: absolute;
  }
  .frame {
    inset: 0;
    border: 1px solid color-mix(in srgb, var(--ink) 35%, transparent);
    border-radius: calc(2 * var(--unit));
  }
  .title {
    left: calc(5 * var(--unit));
    top: calc(6 * var(--unit));
    width: calc(22 * var(--unit));
    height: calc(3 * var(--unit));
    border-radius: var(--unit);
    background: var(--ink);
  }
  .line {
    left: calc(5 * var(--unit));
    top: calc(12 * var(--unit));
    width: calc(14 * var(--unit));
    height: calc(2 * var(--unit));
    border-radius: var(--unit);
    background: color-mix(in srgb, var(--ink) 40%, transparent);
  }
  .picture {
    left: calc(28 * var(--unit));
    top: calc(13 * var(--unit));
    width: calc(14 * var(--unit));
    height: calc(10 * var(--unit));
    border: 1px solid color-mix(in srgb, var(--ink) 60%, transparent);
    border-radius: calc(1.5 * var(--unit));
  }
  .page {
    width: 32px;
    height: 44px;
    border: 1px solid color-mix(in srgb, var(--ink) 35%, transparent);
    border-radius: 2px;
  }
  .page span {
    position: absolute;
    left: 5px;
    height: 2px;
    border-radius: 1px;
    background: color-mix(in srgb, var(--ink) 40%, transparent);
  }
  .page .heading {
    top: 6px;
    width: 14px;
    height: 3px;
    background: var(--ink);
  }
</style>

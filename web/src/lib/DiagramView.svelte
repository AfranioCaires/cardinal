<script lang="ts">
  import { onMount } from 'svelte';
  import type { Reader, Shape } from './core';
  import { attach } from './gestures';
  import { Images, paint, type View } from './painter';
  import ZoomBar from './ZoomBar.svelte';

  let { reader, model, dark, sheet }: { reader: Reader; model: string; dark: boolean; sheet: string } = $props();

  const MIN_ZOOM = 0.05;
  const MAX_ZOOM = 16;
  const FIT_MARGIN = 48;

  let host: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let size = $state({ w: 0, h: 0 });
  let view: View = $state({ ox: 0, oy: 0, zoom: 1 });
  let frame = 0;
  let fitted = '';

  const images = new Images(
    (key) => reader.image(key) ?? undefined,
    () => redraw(),
  );

  function redraw() {
    if (!frame) frame = requestAnimationFrame(draw);
  }

  function draw() {
    frame = 0;
    const ratio = window.devicePixelRatio || 1;
    const { w, h } = size;
    if (!w || !h) return;
    const width = Math.round(w * ratio);
    const height = Math.round(h * ratio);
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
    }
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    ctx.fillStyle = sheet;
    ctx.fillRect(0, 0, w, h);
    const { ox, oy, zoom } = view;
    const shapes: Shape[] = JSON.parse(reader.scene(model, -ox / zoom, -oy / zoom, w / zoom, h / zoom, zoom, dark));
    paint(ctx, shapes, view, images);
  }

  function fit() {
    const bounds = reader.bounds(model, dark);
    const { w, h } = size;
    if (bounds.length < 4 || !w || !h) return;
    const [x, y, bw, bh] = bounds;
    const margin = Math.min(FIT_MARGIN, w / 8, h / 8);
    const zoom = Math.min(Math.max(Math.min((w - margin * 2) / Math.max(bw, 1), (h - margin * 2) / Math.max(bh, 1)), MIN_ZOOM), 1);
    view = { ox: (w - bw * zoom) / 2 - x * zoom, oy: (h - bh * zoom) / 2 - y * zoom, zoom };
  }

  function zoomAt(factor: number, x: number, y: number) {
    const zoom = Math.min(Math.max(view.zoom * factor, MIN_ZOOM), MAX_ZOOM);
    const applied = zoom / view.zoom;
    view = { ox: x - (x - view.ox) * applied, oy: y - (y - view.oy) * applied, zoom };
  }

  onMount(() => {
    const observer = new ResizeObserver(([entry]) => {
      if (!entry) return;
      size = { w: entry.contentRect.width, h: entry.contentRect.height };
    });
    observer.observe(host);
    const detach = attach(canvas, {
      pan: (dx, dy) => (view = { ...view, ox: view.ox + dx, oy: view.oy + dy }),
      zoom: zoomAt,
    });
    const fonts = () => redraw();
    document.fonts.addEventListener('loadingdone', fonts);
    const media = matchMedia(`(resolution: ${window.devicePixelRatio}dppx)`);
    media.addEventListener('change', fonts);
    return () => {
      observer.disconnect();
      detach();
      document.fonts.removeEventListener('loadingdone', fonts);
      media.removeEventListener('change', fonts);
      cancelAnimationFrame(frame);
    };
  });

  $effect(() => {
    const key = `${model}`;
    if (size.w && size.h && fitted !== key) {
      fitted = key;
      fit();
    }
  });

  $effect(() => {
    void [view, size, dark, sheet, model];
    redraw();
  });
</script>

<div class="host" bind:this={host}>
  <canvas bind:this={canvas}></canvas>
  <ZoomBar zoom={view.zoom} onzoom={(factor) => zoomAt(factor, size.w / 2, size.h / 2)} onfit={fit} />
</div>

<style>
  .host {
    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    touch-action: none;
    cursor: grab;
  }
  canvas:active {
    cursor: grabbing;
  }
</style>

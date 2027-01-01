<script lang="ts">
  import { tr } from '../i18n';
  import type { Properties, Swatch } from './board';
  import { icons } from './icons';

  // The body of the sheet of properties (crates/cardinal/src/phone/props.rs): every change lands at once.
  let { props, onset }: { props: Properties; onset: (name: string, value: string) => void } = $props();

  const dashes = [tr('phone.dash_solid'), tr('phone.dash_dashed'), tr('phone.dash_dotted')];
  const heads = [tr('phone.arrows_none'), tr('phone.arrows_start'), tr('phone.arrows_end'), tr('phone.arrows_both')];
  const courses = [tr('inspector.sketch.arrow_sharp'), tr('inspector.sketch.arrow_curved'), tr('inspector.sketch.arrow_elbow')];
  const aligns = [tr('canvas.format.align_left'), tr('canvas.format.align_center'), tr('canvas.format.align_right')];
  const measures: [string, string][] = [
    ['x', tr('phone.x')],
    ['y', tr('phone.y')],
    ['w', tr('phone.w')],
    ['h', tr('phone.h')],
  ];

  /** The text as typed, kept while the field has the focus so the element's own text does not overwrite it. */
  let typing: string | null = $state(null);
</script>

{#snippet swatches(name: string, options: Swatch[], chosen: string | null)}
  <div class="swatches">
    {#each options as option (option.value)}
      <button
        class="swatch"
        class:on={option.value === chosen}
        aria-label={option.name}
        aria-pressed={option.value === chosen}
        onclick={() => onset(name, option.value)}
      >
        <span style:background={option.color ?? 'transparent'} class:none={!option.color}></span>
      </button>
    {/each}
  </div>
{/snippet}

{#snippet track(name: string, labels: string[], chosen: number | null | undefined, glyphs: string[] = [], words = true, mono = false)}
  <div class="track" class:mono>
    {#each labels as label, i (label)}
      <button class:on={chosen === i} aria-pressed={chosen === i} aria-label={label} onclick={() => onset(name, String(i))}>
        {#if glyphs[i]}<span class="glyph">{@html glyphs[i]}</span>{/if}
        {#if words}<span>{label}</span>{/if}
      </button>
    {/each}
  </div>
{/snippet}

<div class="body">
  {#if props.text !== null}
    <section>
      <h3>{tr('phone.text')}</h3>
      <textarea
        rows="1"
        value={typing ?? props.text}
        onfocus={() => (typing = props.text)}
        onblur={() => (typing = null)}
        oninput={(event) => {
          typing = event.currentTarget.value;
          onset('text', typing);
        }}
      ></textarea>
    </section>
  {/if}
  {#if props.fills}
    <section>
      <h3>{tr('inspector.color_fill')}</h3>
      {@render swatches('fill', props.fills, props.fill)}
    </section>
  {/if}
  <section>
    <h3>{tr('phone.line')}</h3>
    {@render track('dash', dashes, props.dash, icons.dashes)}
  </section>
  {#if props.heads !== undefined}
    <section>
      <h3>{tr('phone.arrows')}</h3>
      {@render track('heads', heads, props.heads)}
    </section>
  {/if}
  {#if props.course !== undefined}
    <section>
      <h3>{tr('inspector.line_path')}</h3>
      {@render track('course', courses, props.course)}
    </section>
  {/if}
  {#if props.size !== null}
    <div class="size">
      <span>{tr('phone.text_size')}</span>
      <div class="stepper">
        <button aria-label={tr('canvas.format.smaller')} onclick={() => onset('size', 'down')}>{@html icons.minus}</button>
        <span>{String(props.size).replace('.', ',')}</span>
        <button aria-label={tr('canvas.format.bigger')} onclick={() => onset('size', 'up')}>{@html icons.plus}</button>
      </div>
    </div>
  {/if}
  <section>
    <h3>{tr('phone.line_color')}</h3>
    {@render swatches('border', props.borders, props.border)}
  </section>
  <section>
    <h3>{tr('canvas.format.width')}</h3>
    {@render track('width', props.widths, props.width, [], true, true)}
  </section>
  {#if props.align !== null}
    <section>
      <h3>{tr('phone.align')}</h3>
      {@render track('align', aligns, props.align, icons.aligns, false)}
    </section>
  {/if}
  {#if props.measures}
    <section>
      <h3>{tr('phone.place_and_size')}</h3>
      <div class="measures">
        {#each measures as [name, letter], i (name)}
          <label>
            <span>{letter}</span>
            <input
              inputmode="decimal"
              value={props.measures[i]}
              onchange={(event) => onset(name, event.currentTarget.value)}
            />
          </label>
        {/each}
      </div>
    </section>
  {/if}
</div>

<style>
  .body {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 4px 16px 16px;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  h3 {
    margin: 0;
    font: 400 13px/18px var(--phone-font);
    color: var(--text-muted);
  }
  textarea,
  input {
    width: 100%;
    border: 1px solid var(--hairline-strong);
    border-radius: 8px;
    background: var(--chrome);
    color: var(--text);
    font: 400 16px/22px var(--phone-font);
    touch-action: manipulation;
    user-select: text;
  }
  textarea {
    min-height: 44px;
    padding: 10px 12px;
    resize: none;
    field-sizing: content;
  }
  .swatches {
    display: flex;
  }
  .swatch {
    flex: 1;
    min-width: 0;
    display: grid;
    place-items: center;
    height: 44px;
    padding: 0;
    border: 0;
    background: transparent;
  }
  .swatch span {
    position: relative;
    width: 32px;
    height: 32px;
    border-radius: 8px;
    box-shadow: inset 0 0 0 1px var(--swatch-edge);
  }
  .swatch.on span::after {
    content: '';
    position: absolute;
    inset: -4px;
    border: 2px solid var(--accent);
    border-radius: 10px;
  }
  .swatch span.none {
    background: linear-gradient(
      to top right,
      transparent calc(50% - 1.75px),
      var(--danger) calc(50% - 1.75px),
      var(--danger) calc(50% + 1.75px),
      transparent calc(50% + 1.75px)
    ) !important;
  }
  .track {
    display: flex;
    gap: 4px;
    height: 44px;
    padding: 4px;
    border-radius: 8px;
    background: var(--recessed);
  }
  .track button {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    padding: 0;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--text-muted);
    font: 400 14px/18px var(--phone-font);
    white-space: nowrap;
    transition: background-color 120ms ease, color 120ms ease;
  }
  .track.mono button {
    font-family: 'Ancolia Mono', monospace;
  }
  .track button.on {
    background: var(--chosen);
    box-shadow: var(--chosen-shadow);
    color: var(--text);
  }
  .glyph {
    display: grid;
    width: 20px;
    height: 20px;
  }
  .glyph :global(svg) {
    width: 100%;
    height: 100%;
  }
  .size {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font: 400 16px/22px var(--phone-font);
  }
  .stepper {
    display: flex;
    align-items: center;
    width: 148px;
    height: 44px;
    overflow: hidden;
    border: 1px solid var(--hairline-strong);
    border-radius: 8px;
  }
  .stepper > * {
    flex: 1;
    height: 100%;
  }
  .stepper button {
    display: grid;
    place-items: center;
    padding: 0;
    border: 0;
    background: transparent;
  }
  .stepper button :global(svg) {
    width: 20px;
    height: 20px;
  }
  .stepper span {
    display: grid;
    place-items: center;
    border-inline: 1px solid var(--hairline-strong);
    font: 400 16px/22px 'Ancolia Mono', monospace;
  }
  .measures {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .measures label {
    position: relative;
    display: flex;
    align-items: center;
  }
  .measures label span {
    position: absolute;
    left: 12px;
    width: 14px;
    font: 400 14px/18px 'Ancolia Mono', monospace;
    color: var(--text-muted);
  }
  .measures input {
    height: 44px;
    padding: 0 12px 0 32px;
    font-family: 'Ancolia Mono', monospace;
  }
</style>

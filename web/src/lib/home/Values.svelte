<script lang="ts">
  let { text, values }: { text: string; values: string[] } = $props();

  /** `text` in runs, each of `values` found in it, in order, a run of its own set in the mono family. */
  const runs = $derived.by(() => {
    const out: { text: string; value: boolean }[] = [];
    let from = 0;
    for (const value of values) {
      const at = value ? text.indexOf(value, from) : -1;
      if (at < 0) continue;
      if (at > from) out.push({ text: text.slice(from, at), value: false });
      out.push({ text: value, value: true });
      from = at + value.length;
    }
    if (from < text.length) out.push({ text: text.slice(from), value: false });
    return out;
  });
</script>

{#each runs as run, i (i)}<span class={{ mono: run.value }}>{run.text}</span>{/each}

<style>
  span {
    white-space: pre-wrap;
  }
  .mono {
    font-family: 'Ancolia Mono', ui-monospace, monospace;
  }
</style>

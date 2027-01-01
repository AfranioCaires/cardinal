/** `text` in runs, each of `values` found in it, in order, a run of its own set in the mono family. */
export function Values({ text, values }: { text: string; values: string[] }) {
  const runs: { text: string; value: boolean }[] = [];
  let from = 0;
  for (const value of values) {
    const at = value ? text.indexOf(value, from) : -1;
    if (at < 0) continue;
    if (at > from) runs.push({ text: text.slice(from, at), value: false });
    runs.push({ text: value, value: true });
    from = at + value.length;
  }
  if (from < text.length) runs.push({ text: text.slice(from), value: false });
  return (
    <>
      {runs.map((run, i) => (
        <span key={i} className={run.value ? 'font-mono whitespace-pre-wrap' : 'whitespace-pre-wrap'}>
          {run.text}
        </span>
      ))}
    </>
  );
}

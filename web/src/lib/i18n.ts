// The interface's words come from the core's catalogs (crates/cardinal-i18n/locales), by the desktop's `tr!` keys, in
// the language chosen. Until the core has loaded, the words of the first screen are the pt-BR ones.
let words: Record<string, string> = {
  'phone.files': 'Arquivos',
  'phone.search': 'Buscar',
  'phone.sort_recent': 'Recentes',
  'phone.open_file': 'Abrir arquivo',
  'phone.new': 'Novo',
  'phone.settings': 'Ajustes',
};

/** Replaces the words with those of the language the core was set to. */
export function setWords(next: Record<string, string>) {
  words = next;
}

/** The text of `key`, with each `{name}` replaced from `args`; the key itself when it is missing. */
export function tr(key: string, args: Record<string, string | number> = {}): string {
  const text = words[key] ?? key;
  return text.replace(/\{(\w+)\}/g, (whole, name) => (name in args ? String(args[name]) : whole));
}

/** The name of a model's kind, as the sidebar shows it. */
export function kindLabel(kind: string): string {
  return kind === 'paper' ? tr('paper.kind') : tr(`core.diagram_kind.${kind}`);
}

/** The keys of the names short enough for a tile or a list line on a phone, by diagram kind. */
const SHORT: Record<string, string> = {
  flowchart: 'phone.kind_flowchart',
  system_design: 'phone.kind_architecture',
  mind_map: 'phone.kind_mind_map',
  sequence: 'phone.kind_sequence',
  free: 'phone.kind_whiteboard',
  c4: 'phone.kind_c4',
  state: 'phone.kind_states',
  bpmn: 'phone.kind_bpmn',
  org_chart: 'phone.kind_org_chart',
};

/** The name of diagram kind `kind` short enough for a tile. */
export function shortLabel(kind: string): string {
  const key = SHORT[kind];
  return key ? tr(key) : kindLabel(kind);
}

/** What a stored file holds, as its row in the list names it. */
export function fileKind(kind: string): string {
  if (kind === 'paper') return tr('phone.document');
  if (kind === 'presentation') return tr('phone.presentation');
  if (kind === 'state') return tr('phone.kind_state_machine');
  return shortLabel(kind);
}

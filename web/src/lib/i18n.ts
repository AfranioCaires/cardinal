// The reader's strings, keyed as the desktop's `tr!` keys and copied from crates/cardinal-i18n/locales/pt-BR.
const PT_BR: Record<string, string> = {
  'phone.open_file': 'Abrir arquivo',
  'phone.open_failed_name': 'Não foi possível abrir “{name}”',
  'phone.open_unreadable': 'O arquivo está danificado ou é de um tipo que o Cardinal não lê.',
  'shell.items.diagrams': 'Diagramas',
  'shell.items.documents': 'Documentos',
  'paper.kind': 'Documento',
  'paper.laying_out': 'Montando as páginas…',
  'paper.layout_failed': 'Não foi possível montar as páginas: {error}',
  'paper.page_of': 'Página {page} de {pages}',
  'menu.fit': 'Ajustar à tela',
  'settings.keys.zoom_in': 'Aproximar',
  'settings.keys.zoom_out': 'Afastar',
  'core.diagram_kind.conceptual': 'Conceitual',
  'core.diagram_kind.logical': 'Lógico',
  'core.diagram_kind.document': 'NoSQL',
  'core.diagram_kind.flowchart': 'Fluxograma',
  'core.diagram_kind.activity': 'Atividades',
  'core.diagram_kind.wbs': 'EAP',
  'core.diagram_kind.free': 'Livre',
  'core.diagram_kind.class': 'UML de classes',
  'core.diagram_kind.use_case': 'UML de casos de uso',
  'core.diagram_kind.sequence': 'UML de sequência',
  'core.diagram_kind.state': 'UML de estados',
  'core.diagram_kind.system_design': 'System design',
  'core.diagram_kind.excalidraw': 'Excalidraw',
  'core.diagram_kind.wireframe': 'Wireframe',
  'core.diagram_kind.org_chart': 'Organograma',
  'core.diagram_kind.tree': 'Árvore',
  'core.diagram_kind.mind_map': 'Mapa mental',
  'core.diagram_kind.network': 'Rede',
  'core.diagram_kind.c4': 'Modelo C4',
  'core.diagram_kind.dfd': 'Fluxo de dados',
  'core.diagram_kind.event_storming': 'Event Storming',
  'core.diagram_kind.bpmn': 'Processo BPMN',
};

/** The pt-BR text of `key`, with each `{name}` replaced from `args`; the key itself when it is missing. */
export function tr(key: string, args: Record<string, string | number> = {}): string {
  const text = PT_BR[key] ?? key;
  return text.replace(/\{(\w+)\}/g, (whole, name) => (name in args ? String(args[name]) : whole));
}

/** The name of a model's kind, as the sidebar shows it. */
export function kindLabel(kind: string): string {
  return kind === 'paper' ? tr('paper.kind') : tr(`core.diagram_kind.${kind}`);
}

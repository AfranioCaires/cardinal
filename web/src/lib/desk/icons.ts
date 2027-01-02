// The desktop editor's icons, from the desktop's own asset set.
import markSource from '../../../../crates/cardinal/assets/logo/cardinal-mark-mono.svg?raw';
import close from '../../../../crates/cardinal/assets/ui-icons/x.svg?raw';
import sliders from '../../../../crates/cardinal/assets/ui-icons/sliders.svg?raw';
import panelOpen from '../../../../crates/cardinal/assets/ui-icons/panel-right-open.svg?raw';
import panelClose from '../../../../crates/cardinal/assets/ui-icons/panel-right-close.svg?raw';
import magnet from '../../../../crates/cardinal/assets/ui-icons/magnet.svg?raw';
import smaller from '../../../../crates/cardinal/assets/ui-icons/a-arrow-down.svg?raw';
import bigger from '../../../../crates/cardinal/assets/ui-icons/a-arrow-up.svg?raw';
import rotate from '../../../../crates/cardinal/assets/ui-icons/rotate-cw.svg?raw';
import straighten from '../../../../crates/cardinal/assets/ui-icons/square.svg?raw';
import alignLeft from '../../../../crates/cardinal/assets/ui-icons/align-left.svg?raw';
import alignCenter from '../../../../crates/cardinal/assets/ui-icons/align-center.svg?raw';
import alignRight from '../../../../crates/cardinal/assets/ui-icons/align-right.svg?raw';
import folder from '../../../../crates/cardinal/assets/ui-icons/folder.svg?raw';
import settings from '../../../../crates/cardinal/assets/ui-icons/settings.svg?raw';
import panelLeftOpen from '../../../../crates/cardinal/assets/ui-icons/panel-left-open.svg?raw';
import panelLeftClose from '../../../../crates/cardinal/assets/ui-icons/panel-left-close.svg?raw';
import layers from '../../../../crates/cardinal/assets/ui-icons/layers.svg?raw';
import comments from '../../../../crates/cardinal/assets/ui-icons/message-square.svg?raw';
import database from '../../../../crates/cardinal/assets/ui-icons/database.svg?raw';
import shield from '../../../../crates/cardinal/assets/ui-icons/shield-check.svg?raw';
import fileCode from '../../../../crates/cardinal/assets/ui-icons/file-code.svg?raw';
import bold from '../../../../crates/cardinal/assets/ui-icons/bold.svg?raw';
import italic from '../../../../crates/cardinal/assets/ui-icons/italic.svg?raw';
import underline from '../../../../crates/cardinal/assets/ui-icons/underline.svg?raw';
import strike from '../../../../crates/cardinal/assets/ui-icons/strikethrough.svg?raw';
import baseline from '../../../../crates/cardinal/assets/ui-icons/baseline.svg?raw';
import highlighter from '../../../../crates/cardinal/assets/ui-icons/highlighter.svg?raw';
import wrap from '../../../../crates/cardinal/assets/ui-icons/wrap-text.svg?raw';
import clearFormat from '../../../../crates/cardinal/assets/ui-icons/remove-formatting.svg?raw';
import eye from '../../../../crates/cardinal/assets/ui-icons/eye.svg?raw';
import eyeOff from '../../../../crates/cardinal/assets/ui-icons/eye-off.svg?raw';
import lock from '../../../../crates/cardinal/assets/ui-icons/lock.svg?raw';
import lockOpen from '../../../../crates/cardinal/assets/ui-icons/lock-open.svg?raw';
import minus from '../../../../crates/cardinal/assets/ui-icons/minus.svg?raw';
import pencil from '../../../../crates/cardinal/assets/ui-icons/pencil.svg?raw';
import copy from '../../../../crates/cardinal/assets/ui-icons/copy.svg?raw';
import image from '../../../../crates/cardinal/assets/ui-icons/image.svg?raw';
import files from '../../../../crates/cardinal/assets/ui-icons/files.svg?raw';
import search from '../../../../crates/cardinal/assets/ui-icons/search.svg?raw';
import replace from '../../../../crates/cardinal/assets/ui-icons/replace.svg?raw';
import maximize from '../../../../crates/cardinal/assets/ui-icons/maximize.svg?raw';
import plus from '../../../../crates/cardinal/assets/ui-icons/plus.svg?raw';
import up from '../../../../crates/cardinal/assets/ui-icons/chevron-up.svg?raw';
import down from '../../../../crates/cardinal/assets/ui-icons/chevron-down.svg?raw';
import trash from '../../../../crates/cardinal/assets/ui-icons/trash.svg?raw';
import folderOpen from '../../../../crates/cardinal/assets/ui-icons/folder-open.svg?raw';
import palette from '../../../../crates/cardinal/assets/ui-icons/palette.svg?raw';
import download from '../../../../crates/cardinal/assets/ui-icons/download.svg?raw';
import layoutDashboard from '../../../../crates/cardinal/assets/ui-icons/layout-dashboard.svg?raw';
import imagePlus from '../../../../crates/cardinal/assets/ui-icons/image-plus.svg?raw';
import server from '../../../../crates/cardinal/assets/ui-icons/server.svg?raw';
import shapes from '../../../../crates/cardinal/assets/ui-icons/shapes.svg?raw';
import scanEye from '../../../../crates/cardinal/assets/ui-icons/scan-eye.svg?raw';
import chevronRight from '../../../../crates/cardinal/assets/ui-icons/chevron-right.svg?raw';
import more from '../../../../crates/cardinal/assets/ui-icons/more-horizontal.svg?raw';
import pin from '../../../../crates/cardinal/assets/ui-icons/pin.svg?raw';
import bookmarkPlus from '../../../../crates/cardinal/assets/ui-icons/bookmark-plus.svg?raw';

/** The kit's link glyph (Lucide, ISC), which the desktop's own icon set does not redraw, at the set's 1.5 stroke. */
const link =
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/></svg>';

/** The kit's turn glyphs (Lucide, ISC), which the desktop's own set does not redraw, restroked to the set's 1.5. */
const lucide = (paths: string) =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">${paths}</svg>`;
const rotateLeft = lucide('<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/>');
const upright = lucide('<path d="M20 9V7a2 2 0 0 0-2-2h-6"/><path d="m15 2-3 3 3 3"/><path d="M20 13v5a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h2"/>');

/** The logo's mono mark drawn in the colour of the text around it. */
const mark = markSource.replace('#171A21', 'currentColor').replace(/<title>.*<\/title>/, '');

export const deskIcons = {
  mark,
  close,
  sliders,
  magnet,
  panelOpen,
  panelClose,
  smaller,
  bigger,
  rotate,
  rotateLeft,
  upright,
  straighten,
  aligns: [alignLeft, alignCenter, alignRight],
  folder,
  settings,
  panelLeftOpen,
  panelLeftClose,
  layers,
  comments,
  database,
  shield,
  fileCode,
  bold,
  italic,
  underline,
  strike,
  baseline,
  highlighter,
  wrap,
  clearFormat,
  eye,
  eyeOff,
  lock,
  lockOpen,
  minus,
  pencil,
  link,
  files,
  maximize,
  copy,
  image,
  plus,
  up,
  down,
  trash,
  folderOpen,
  palette,
  download,
  bookmarkPlus,
  layoutDashboard,
  imagePlus,
  search,
  replace,
  server,
  shapes,
  scanEye,
  chevronRight,
  more,
  pin,
};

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
import plus from '../../../../crates/cardinal/assets/ui-icons/plus.svg?raw';
import up from '../../../../crates/cardinal/assets/ui-icons/chevron-up.svg?raw';
import down from '../../../../crates/cardinal/assets/ui-icons/chevron-down.svg?raw';
import trash from '../../../../crates/cardinal/assets/ui-icons/trash.svg?raw';
import folderOpen from '../../../../crates/cardinal/assets/ui-icons/folder-open.svg?raw';
import palette from '../../../../crates/cardinal/assets/ui-icons/palette.svg?raw';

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
  plus,
  up,
  down,
  trash,
  folderOpen,
  palette,
};

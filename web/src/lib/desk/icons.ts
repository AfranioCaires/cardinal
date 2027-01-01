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
};

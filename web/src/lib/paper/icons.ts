// The document editor's icons: the desktop's own asset set, and the Lucide ones the desktop serves restroked to
// the set's 1.5 units (crates/cardinal/src/assets.rs).
import bold from '../../../../crates/cardinal/assets/ui-icons/bold.svg?raw';
import italic from '../../../../crates/cardinal/assets/ui-icons/italic.svg?raw';
import underline from '../../../../crates/cardinal/assets/ui-icons/underline.svg?raw';
import baseline from '../../../../crates/cardinal/assets/ui-icons/baseline.svg?raw';
import highlighter from '../../../../crates/cardinal/assets/ui-icons/highlighter.svg?raw';
import alignStart from '../../../../crates/cardinal/assets/ui-icons/align-left.svg?raw';
import alignCenter from '../../../../crates/cardinal/assets/ui-icons/align-center.svg?raw';
import alignEnd from '../../../../crates/cardinal/assets/ui-icons/align-right.svg?raw';
import alignJustify from '../../../../crates/cardinal/assets/ui-icons/align-justify.svg?raw';
import minus from '../../../../crates/cardinal/assets/ui-icons/minus.svg?raw';
import eyeOff from '../../../../crates/cardinal/assets/ui-icons/eye-off.svg?raw';
import eye from '../../../../crates/cardinal/assets/ui-icons/eye.svg?raw';
import triangleAlert from '../../../../crates/cardinal/assets/ui-icons/triangle-alert.svg?raw';
import list from '../../../../crates/cardinal/assets/ui-icons/list.svg?raw';
import listOrdered from '../../../../crates/cardinal/assets/ui-icons/list-ordered.svg?raw';
import chevron from '../../../../crates/cardinal/assets/ui-icons/chevron-down.svg?raw';
import check from '../../../../crates/cardinal/assets/ui-icons/check.svg?raw';
import info from '../../../../crates/cardinal/assets/ui-icons/info.svg?raw';
import code from '../../../../crates/cardinal/assets/ui-icons/square-code.svg?raw';
import separator from '../../../../crates/cardinal/assets/ui-icons/separator-horizontal.svg?raw';
import toc from '../../../../crates/cardinal/assets/ui-icons/table-of-contents.svg?raw';
import table from '../../../../crates/cardinal/assets/ui-icons/table.svg?raw';
import image from '../../../../crates/cardinal/assets/ui-icons/image.svg?raw';
import asterisk from '../../../../crates/cardinal/assets/ui-icons/asterisk.svg?raw';
import network from '../../../../crates/cardinal/assets/ui-icons/network.svg?raw';
import bookOpen from '../../../../crates/cardinal/assets/ui-icons/book-open.svg?raw';
import fileCode from '../../../../crates/cardinal/assets/ui-icons/file-code.svg?raw';
import shieldCheck from '../../../../crates/cardinal/assets/ui-icons/shield-check.svg?raw';
import layoutGrid from '../../../../crates/cardinal/assets/ui-icons/layout-grid.svg?raw';
import files from '../../../../crates/cardinal/assets/ui-icons/files.svg?raw';
import heading from './lucide/heading.svg?raw';
import quote from './lucide/quote.svg?raw';
import filePlus from './lucide/file-plus.svg?raw';
import link from './lucide/link.svg?raw';
import unlink from './lucide/unlink.svg?raw';
import copy from './lucide/copy.svg?raw';
import rotateCcw from './lucide/rotate-ccw.svg?raw';
import crosshair from './lucide/crosshair.svg?raw';
import sliders from '../../../../crates/cardinal/assets/ui-icons/sliders.svg?raw';
import comments from '../../../../crates/cardinal/assets/ui-icons/message-square.svg?raw';
import panelOpen from '../../../../crates/cardinal/assets/ui-icons/panel-right-open.svg?raw';
import panelClose from '../../../../crates/cardinal/assets/ui-icons/panel-right-close.svg?raw';
import externalLink from '../../../../crates/cardinal/assets/ui-icons/external-link.svg?raw';
import trash from '../../../../crates/cardinal/assets/ui-icons/trash.svg?raw';
import search from '../../../../crates/cardinal/assets/ui-icons/search.svg?raw';
import fileText from '../../../../crates/cardinal/assets/ui-icons/file-text.svg?raw';
import arrowLeft from '../../../../crates/cardinal/assets/ui-icons/arrow-left.svg?raw';
import x from '../../../../crates/cardinal/assets/ui-icons/x.svg?raw';

export const paperIcons = { bold, italic, underline, baseline, highlighter, alignStart, alignCenter, alignEnd, alignJustify, list, listOrdered, chevron, check, info, code, separator, toc, table, image, asterisk, network, bookOpen, fileCode, shieldCheck, layoutGrid, files, heading, quote, filePlus, link, unlink, copy, rotateCcw, sliders, comments, panelOpen, panelClose, externalLink, trash, search, fileText, arrowLeft, x, triangleAlert, minus, eyeOff, eye, crosshair };

/** The icon of an Insert menu item, by the name the core gives it. */
export const itemIcons: Record<string, string> = {
  'heading': heading,
  'list': list,
  'list-ordered': listOrdered,
  'quote': quote,
  'info': info,
  'code': code,
  'separator-horizontal': separator,
  'file-plus': filePlus,
  'table-of-contents': toc,
  'table': table,
  'image': image,
  'asterisk': asterisk,
  'network': network,
  'book-open': bookOpen,
  'file-code': fileCode,
  'shield-check': shieldCheck,
  'layout-grid': layoutGrid,
  'files': files,
};

/** The icon of a block as the comments name it, by the kind the core gives it. */
export const blockIcons: Record<string, string> = { heading, network, table, image, code, 'file-text': fileText };

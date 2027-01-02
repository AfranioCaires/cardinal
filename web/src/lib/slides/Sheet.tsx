import type { CSSProperties, ReactNode } from 'react';
import { tr } from '../i18n';
import type { Region } from './deck';

// A slide drawn as the desktop's slide view draws it (crates/cardinal/src/slides/stage.rs `render_slide_view`): the
// title, the text columns, the diagram and the footer in the regions the core places, in the aesthetic's colours.

export interface Run {
  text: string;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  strike: boolean;
  color: string | null;
}

export interface Row {
  marker: string | null;
  indent: number;
  size: number;
  face: 'display' | 'ui' | 'mono';
  semibold: boolean;
  muted: boolean;
  italic: boolean;
  runs: Run[];
  callout: [string, string] | null;
}

export interface Sheet {
  width: number;
  height: number;
  title: { bounds: Region; runs: Run[]; large: boolean; size: number } | null;
  columns: { region: 'body' | 'aside'; bounds: Region; rows: Row[] }[];
  /** `frame` is what of the diagram the drawing shows and `area` the one being chosen, in diagram units. */
  diagram: { bounds: Region; svg: string | null; label: string; frame: Region | null; area: Region | null; cropping: boolean } | null;
  footer: { bounds: Region; text: string; number: string } | null;
  look: { ink: string; muted: string; rule: string; paper: string } | null;
  small: number;
  rule_gap: number;
}

/** The families of theme.rs `DISPLAY_FONT`, `UI_FONT` and `MONO_FONT`. */
const FACES = { display: "'Geist', 'Inter', sans-serif", ui: "'Inter', sans-serif", mono: "'Ancolia Mono', monospace" };
/** The body size, for the gap between a column's blocks and its placeholder (cardinal_paper::slides `BODY`, in px). */
const BODY_PX = 20 / 0.75;

function Runs({ runs }: { runs: Run[] }) {
  return (
    <>
      {runs.map((run, i) => {
        const line = [run.underline && 'underline', run.strike && 'line-through'].filter(Boolean).join(' ');
        return (
          <span
            key={i}
            style={{
              fontWeight: run.bold ? 700 : undefined,
              fontStyle: run.italic ? 'italic' : undefined,
              textDecorationLine: line || undefined,
              textDecorationThickness: line ? 1 : undefined,
              color: run.color ?? undefined,
            }}
          >
            {run.text}
          </span>
        );
      })}
    </>
  );
}

function at(region: Region, scale: number): CSSProperties {
  return { position: 'absolute', left: region.x * scale, top: region.y * scale, width: region.w * scale, height: region.h * scale };
}

/**
 * Slide `sheet` at `scale` screen pixels per slide pixel. In the editor (`editor`) empty regions show what goes in
 * them, and the region named by `hidden` is left for the box written over it.
 */
export function SlideSheet({ sheet, scale, editor = false, hidden = null, children }: { sheet: Sheet; scale: number; editor?: boolean; hidden?: string | null; children?: ReactNode }) {
  const ink = sheet.look?.ink ?? 'var(--text)';
  const muted = sheet.look?.muted ?? 'var(--text-muted)';
  const rule = sheet.look?.rule ?? 'var(--hairline)';
  const title = sheet.title;
  return (
    <div className="relative flex-none overflow-hidden" style={{ width: sheet.width * scale, height: sheet.height * scale, background: sheet.look?.paper ?? 'var(--sheet)' }}>
      {title && hidden !== 'title' && (
        <div
          className="flex flex-col justify-end"
          style={{ ...at(title.bounds, scale), fontFamily: FACES.display, fontWeight: 600, fontSize: title.size * scale, lineHeight: `${title.size * scale * 1.15}px`, color: ink }}
        >
          {title.runs.some((run) => run.text.trim()) ? (
            <div>
              <Runs runs={title.runs} />
            </div>
          ) : (
            editor && <div style={{ color: muted }}>{tr('slides.title')}</div>
          )}
        </div>
      )}
      {title?.large &&
        [title.bounds.y, title.bounds.y + title.bounds.h + sheet.rule_gap].map((y) => (
          <div key={y} className="absolute h-px" style={{ left: title.bounds.x * scale, top: y * scale, width: title.bounds.w * scale, background: rule }} />
        ))}
      {sheet.columns.map((column) =>
        hidden === column.region ? null : (
          <div key={column.region} className="flex flex-col overflow-hidden" style={{ ...at(column.bounds, scale), gap: BODY_PX * 0.5 * scale }}>
            {column.rows.length === 0 && editor && <div style={{ fontFamily: FACES.ui, fontSize: BODY_PX * scale, color: muted }}>{tr('slides.text')}</div>}
            {column.rows.map((row, i) => {
              const content = (
                <div className="min-w-0 flex-1">
                  <Runs runs={row.runs} />
                </div>
              );
              return (
                <div
                  key={i}
                  className="flex"
                  style={{
                    gap: 10 * scale,
                    paddingLeft: row.indent * scale,
                    fontFamily: FACES[row.face],
                    fontWeight: row.semibold ? 600 : 400,
                    fontStyle: row.italic ? 'italic' : undefined,
                    fontSize: row.size * scale,
                    lineHeight: `${row.size * scale * 1.35}px`,
                    color: row.muted ? muted : ink,
                  }}
                >
                  {row.marker && <div className="flex-none">{row.marker}</div>}
                  {row.callout ? (
                    <div className="flex min-w-0 flex-1 flex-col" style={{ gap: 4 * scale, padding: 10 * scale, background: row.callout[1] }}>
                      <div style={{ fontSize: sheet.small * scale, fontWeight: 700 }}>{row.callout[0]}</div>
                      <div className="flex">{content}</div>
                    </div>
                  ) : (
                    content
                  )}
                </div>
              );
            })}
          </div>
        ),
      )}
      {sheet.diagram &&
        (sheet.diagram.svg ? (
          <div className="[&>svg]:block [&>svg]:size-full" style={at(sheet.diagram.bounds, scale)} dangerouslySetInnerHTML={{ __html: sheet.diagram.svg }} />
        ) : (
          <div
            className="flex items-center justify-center border border-dashed"
            style={{ ...at(sheet.diagram.bounds, scale), borderColor: rule, fontFamily: FACES.mono, fontSize: sheet.small * scale, color: muted }}
          >
            {sheet.diagram.label}
          </div>
        ))}
      {sheet.footer && (
        <div
          className="flex justify-between border-t"
          style={{ ...at(sheet.footer.bounds, scale), borderColor: rule, paddingTop: 6 * scale, fontFamily: FACES.mono, fontSize: sheet.small * scale, color: muted }}
        >
          <span>{sheet.footer.text}</span>
          <span>{sheet.footer.number}</span>
        </div>
      )}
      {children}
    </div>
  );
}

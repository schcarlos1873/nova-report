import { memo, useEffect, useState } from 'react';
import { Group, Image as KImage, Line, Rect, Text } from 'react-konva';
import type Konva from 'konva';
import type { MatrixValue, ReportElement } from '../../domain/types';
import { PT_TO_MM, mmToPx } from '../../domain/geometry';
import { useBarcodePreview, useSvgImage } from '../../state/barcodes';
import { t, useI18n } from '../../i18n';

interface Props {
  el: ReportElement;
  x: number;
  y: number;
  zoom: number;
  selected: boolean;
  onSelect: (id: string, additive: boolean) => void;
  onDragStart: (e: Konva.KonvaEventObject<DragEvent>) => void;
  onDragMove: (e: Konva.KonvaEventObject<DragEvent>) => void;
  onDragEnd: (e: Konva.KonvaEventObject<DragEvent>) => void;
  onTransformEnd: (e: Konva.KonvaEventObject<Event>) => void;
  onDblClick: (id: string) => void;
}

function useDataImage(src: string) {
  const [img, setImg] = useState<HTMLImageElement>();
  useEffect(() => {
    if (!src.startsWith('data:')) return setImg(undefined);
    const i = new window.Image();
    i.onload = () => setImg(i);
    i.src = src;
  }, [src]);
  return img;
}

function fontStyle(el: ReportElement) {
  const parts = [el.style.italic ? 'italic' : '', el.style.bold ? 'bold' : ''].filter(Boolean);
  return parts.length ? parts.join(' ') : 'normal';
}

/** Renderização WYSIWYG de um elemento: 1 mm na tela = 1 mm no PDF (no zoom 100%). */
function ElementNodeImpl({ el, x, y, zoom, selected, onSelect, onDragStart, onDragMove, onDragEnd, onTransformEnd, onDblClick }: Props) {
  useI18n((s) => s.locale); // memo: assina o idioma para atualizar os textos
  const w = mmToPx(el.width, zoom);
  const h = mmToPx(el.height, zoom);
  const s = el.style;
  const fontPx = mmToPx(s.fontSize * PT_TO_MM, zoom);
  const pad = mmToPx(s.padding, zoom);
  const strokePx = Math.max(s.borderWidth * (96 / 72) * zoom, 0);
  const img = useDataImage(el.type === 'image' ? el.source : '');

  let body: React.ReactNode = null;
  switch (el.type) {
    case 'label':
    case 'expression': {
      const isExpr = el.type === 'expression';
      // no designer, `Fields.x` é exibido como `{x}` (estilo Crystal) para economizar espaço
      const text = isExpr ? `{${el.expression.replace(/Fields\./g, '')}}` : el.text;
      body = (
        <>
          <Rect width={w} height={h} fill={s.background ?? (isExpr ? 'rgba(37,99,235,0.04)' : undefined)}
            stroke={s.borderWidth > 0 ? s.borderColor : undefined} strokeWidth={strokePx} />
          <Text
            x={pad} y={pad} width={Math.max(w - 2 * pad, 1)} height={Math.max(h - 2 * pad, 1)}
            text={text} fontFamily={s.fontFamily} fontSize={fontPx} fontStyle={fontStyle(el)}
            textDecoration={s.underline ? 'underline' : ''} fill={s.color}
            align={s.align === 'justify' ? 'left' : s.align} verticalAlign={s.verticalAlign}
            wrap={el.canGrow ? 'word' : 'none'} ellipsis listening={false} perfectDrawEnabled={false}
          />
        </>
      );
      break;
    }
    case 'chart':
      body = <><Rect width={w} height={h} fill="#f4f7fa" stroke="#839bb2" />
        <Text width={w} height={h} align="center" verticalAlign="middle" fontSize={fontPx}
          text={[el.title || t('element.chart'), t(`chart.${el.chartType}`), el.dataSource].filter(Boolean).join('\n')} /></>;
      break;
    case 'image':
      body = img ? (
        <KImage image={img} width={w} height={h} />
      ) : (
        <>
          <Rect width={w} height={h} fill="#F1F5F9" stroke="#94A3B8" dash={[4, 3]} strokeWidth={1} />
          <Text width={w} height={h} text={el.source ? `🖼 ${el.source.split(/[\\/]/).pop()}` : '🖼 imagem'}
            align="center" verticalAlign="middle" fontSize={11} fill="#64748B" listening={false} />
        </>
      );
      break;
    case 'line': {
      const pts = el.direction === 'vertical' ? [0, 0, 0, h] : el.direction === 'diagonal' ? [0, 0, w, h] : [0, 0, w, 0];
      body = (
        <>
          {/* área de clique maior que o traço */}
          <Rect x={-3} y={-3} width={Math.max(w, 1) + 6} height={Math.max(h, 1) + 6} fill="transparent" />
          <Line points={pts} stroke={s.borderColor} strokeWidth={Math.max(strokePx, 1)} />
        </>
      );
      break;
    }
    case 'rectangle':
      body = (
        <Rect width={w} height={h} fill={s.background} cornerRadius={mmToPx(el.radius ?? 0, zoom)}
          stroke={s.borderWidth > 0 ? s.borderColor : '#CBD5E1'} strokeWidth={s.borderWidth > 0 ? strokePx : 1}
          dash={s.borderWidth > 0 ? undefined : [3, 3]} />
      );
      break;
    case 'barcode':
      body = <BarcodeBody el={el} w={w} h={h} selected={selected} />;
      break;
    case 'table': {
      const rowH = mmToPx(Math.max(s.fontSize * PT_TO_MM * 1.9, 4), zoom);
      let cx = 0;
      body = (
        <>
          <Rect width={w} height={h} stroke="#94A3B8" dash={[4, 3]} strokeWidth={1} />
          {el.columns.map((c, i) => {
            const cw = mmToPx(c.width, zoom);
            const node = (
              <Group key={i} x={cx}>
                <Rect width={cw} height={rowH} fill={el.headerBackground ?? '#E2E8F0'} stroke="#CBD5E1" strokeWidth={0.5} />
                <Text x={3} width={cw - 6} height={rowH} text={c.header} fontStyle="bold" fontSize={fontPx}
                  verticalAlign="middle" align={c.align === 'justify' ? 'left' : (c.align ?? 'left')} ellipsis wrap="none" />
                {[1, 2].map((r) => (
                  <Group key={r} y={rowH * r}>
                    <Rect width={cw} height={rowH} fill={r === 2 && el.zebraBackground ? el.zebraBackground : undefined}
                      stroke="#E2E8F0" strokeWidth={0.5} />
                    <Text x={3} width={cw - 6} height={rowH} text={`{${c.expression.replace(/Fields\./g, '')}}`} fontSize={fontPx} fill="#1D4ED8"
                      opacity={r === 1 ? 1 : 0.45} verticalAlign="middle" align={c.align === 'justify' ? 'left' : (c.align ?? 'left')}
                      ellipsis wrap="none" />
                  </Group>
                ))}
              </Group>
            );
            cx += cw;
            return node;
          })}
          <Text y={h - 14} x={4} text={`⟳ ${el.dataSource || t('canvas.noData')}`} fontSize={10} fill="#64748B" />
        </>
      );
      break;
    }
    case 'matrix': {
      // Esquema (não calculado): cabeçalhos de linha à esquerda, níveis de coluna no topo, uma
      // coluna de dados por medida e, se houver total, uma coluna/linha de total destacada.
      const rowH = mmToPx(Math.max(s.fontSize * PT_TO_MM * 1.9, 4), zoom);
      const rhw = mmToPx(el.rowHeaderWidth ?? 35, zoom);
      const hdrBg = el.headerBackground ?? '#E2E8F0';
      const totBg = el.totalBackground ?? '#F1F5F9';
      const strip = (e: string) => e.replace(/Fields\./g, '');
      const nr = el.rowGroups.length;
      const colTotal = el.columnGroups.some((g) => g.total);
      const rowTotal = el.rowGroups.some((g) => g.total);
      const headerRows = Math.max(el.columnGroups.length + (el.values.length > 1 || el.columnGroups.length === 0 ? 1 : 0), 1);
      const measures: MatrixValue[] = el.values.length ? el.values : [{ caption: '?', expression: '', width: 22 }];
      const blocks = colTotal ? 2 : 1;
      const cells: React.ReactNode[] = [];
      const box = (key: string, x: number, y: number, cw: number, text: string, bg?: string, opts: { bold?: boolean; fill?: string; align?: 'left' | 'center' | 'right' } = {}) =>
        cells.push(
          <Group key={key} x={x} y={y}>
            <Rect width={cw} height={rowH} fill={bg} stroke="#CBD5E1" strokeWidth={0.5} />
            <Text x={3} width={Math.max(cw - 6, 0)} height={rowH} text={text} fontSize={fontPx} fontStyle={opts.bold ? 'bold' : 'normal'}
              fill={opts.fill ?? '#0F172A'} verticalAlign="middle" align={opts.align ?? 'left'} ellipsis wrap="none" />
          </Group>,
        );
      const leftW = nr * rhw;
      if (nr > 0) {
        if (headerRows > 1) box('corner', 0, 0, leftW, el.cornerText ?? '', hdrBg, { bold: true });
        el.rowGroups.forEach((g, i) => box(`rl${i}`, i * rhw, (headerRows - 1) * rowH, rhw, g.label || g.name, hdrBg, { bold: true }));
      }
      const blockW = measures.reduce((sum, v) => sum + mmToPx(v.width ?? 22, zoom), 0);
      for (let b = 0; b < blocks; b++) {
        const bx = leftW + b * blockW;
        const isTotal = b === 1;
        el.columnGroups.forEach((g, l) => {
          if (isTotal && l > 0) return;
          const text = isTotal ? (el.columnGroups.find((x) => x.total)?.totalLabel || 'Total') : `[${strip(g.expression)}]`;
          box(`ch${b}.${l}`, bx, l * rowH, blockW, text, isTotal ? totBg : hdrBg, { bold: true, align: 'center', fill: isTotal ? undefined : '#1D4ED8' });
        });
        let vx = bx;
        measures.forEach((v, k) => {
          const vw = mmToPx(v.width ?? 22, zoom);
          if (headerRows > el.columnGroups.length) box(`mh${b}.${k}`, vx, (headerRows - 1) * rowH, vw, v.caption, isTotal ? totBg : hdrBg, { bold: true, align: 'center' });
          box(`d${b}.${k}`, vx, headerRows * rowH, vw, `${v.aggregate ?? 'sum'}(${strip(v.expression)})`, isTotal ? totBg : undefined,
            { fill: '#1D4ED8', align: v.align === 'justify' ? 'left' : (v.align ?? 'right'), bold: isTotal });
          if (rowTotal) box(`t${b}.${k}`, vx, (headerRows + 1) * rowH, vw, 'Σ', totBg, { bold: true, align: v.align === 'justify' ? 'left' : (v.align ?? 'right') });
          vx += vw;
        });
      }
      el.rowGroups.forEach((g, i) => box(`rv${i}`, i * rhw, headerRows * rowH, rhw, `[${strip(g.expression)}]`, hdrBg, { fill: '#1D4ED8' }));
      if (rowTotal && nr > 0) box('rt', 0, (headerRows + 1) * rowH, leftW, el.rowGroups.find((g) => g.total)?.totalLabel || 'Total', totBg, { bold: true });
      body = (
        <>
          <Rect width={w} height={h} stroke="#94A3B8" dash={[4, 3]} strokeWidth={1} />
          {cells}
          <Text y={h - 14} x={4} text={`⊞ ${el.dataSource || t('canvas.noData')} · ${t('canvas.dynamicGroups')}`} fontSize={10} fill="#64748B" />
        </>
      );
      break;
    }
  }

  return (
    <Group
      id={el.id}
      name="element"
      x={x}
      y={y}
      draggable
      onMouseDown={(e) => {
        e.cancelBubble = true;
        if (!selected || e.evt.shiftKey) onSelect(el.id, e.evt.shiftKey || e.evt.metaKey);
      }}
      onDblClick={() => onDblClick(el.id)}
      onDragStart={onDragStart}
      onDragMove={onDragMove}
      onDragEnd={onDragEnd}
      onTransformEnd={onTransformEnd}
    >
      {/* hitbox explícita: Groups não têm tamanho próprio */}
      <Rect width={Math.max(w, 2)} height={Math.max(h, 2)} fill="transparent" />
      {body}
      {selected && <Rect width={w} height={h} stroke="#2563EB" strokeWidth={1} dash={[2, 2]} listening={false} />}
    </Group>
  );
}

/** Barcode no canvas: SVG da mesma engine do PDF; placeholder enquanto calcula ou se inválido. */
function BarcodeBody({ el, w, h, selected }: { el: ReportElement; w: number; h: number; selected: boolean }) {
  const { preview, error, loading } = useBarcodePreview(el);
  const img = useSvgImage(preview?.svg);
  const invalid = !!error || (preview && !preview.valid);
  return (
    <>
      {img ? <KImage image={img} width={w} height={h} listening={false} /> : (
        <>
          <Rect width={w} height={h} fill="#F8FAFC" stroke="#94A3B8" strokeWidth={1} dash={[3, 3]} />
          <Text width={w} height={h} align="center" verticalAlign="middle" fontSize={10} fill="#64748B"
            text={loading ? t('canvas.computing') : error ?? t('canvas.barcode')} listening={false} />
        </>
      )}
      {invalid && !selected && <Rect width={w} height={h} stroke="#DC2626" strokeWidth={1.5} dash={[4, 2]} listening={false} />}
      {preview?.sample && (
        <>
          <Rect x={Math.max(w - 44, 0)} y={-7} width={44} height={13} fill="#FEF3C7" stroke="#F59E0B" strokeWidth={1} cornerRadius={3} listening={false} />
          <Text x={Math.max(w - 44, 0)} y={-5} width={44} align="center" text={t('canvas.sample')} fontSize={9} fill="#92400E" listening={false} />
        </>
      )}
    </>
  );
}

export const ElementNode = memo(ElementNodeImpl);

// Monta os nós da árvore "Dados do Relatório" a partir da definição (função pura, sem React).
import type { MenuItem } from '../../components/ContextMenu';
import type { TreeNode } from '../../components/TreeView';
import type { ImageResource, ParameterDef, ReportDefinition } from '../../domain/types';
import type { FieldInfo } from '../../state/uiStore';
import { beginDrag, endDrag, isDate, isNumeric, type DropPayload } from '../designer/dnd';

import { t } from '../../i18n';
/** Campos internos: atalhos somente leitura (não podem ser criados, alterados nem excluídos). */
// função (e não constante): os textos são traduzidos no idioma atual a cada montagem da árvore
export const internalFields = (): { expression: string; hint: string; format?: string }[] => [
  { expression: 'TODAY()', hint: t('tree.today'), format: 'date:%d/%m/%Y' },
  { expression: 'NOW()', hint: t('tree.now'), format: 'date:%d/%m/%Y %H:%M' },
  { expression: 'RECORD_NUMBER()', hint: t('tree.recordNumber') },
  { expression: 'PAGE_NUMBER()', hint: t('tree.pageNumber') },
  { expression: 'TOTAL_PAGES()', hint: t('tree.totalPages') },
  { expression: '"Página " + PAGE_NUMBER() + " de " + TOTAL_PAGES()', hint: t('tree.pageOf') },
  { expression: 'Report.Title', hint: t('tree.reportTitle') },
  { expression: 'Report.Description', hint: t('tree.reportDescription') },
  { expression: 'Report.Author', hint: t('tree.reportAuthor') },
  { expression: 'Report.FileName', hint: t('tree.fileName') },
  { expression: 'Report.FilePath', hint: t('tree.filePath') },
  { expression: 'Report.RecordCount', hint: t('tree.recordCount') },
  { expression: 'Report.ExecutionTime', hint: t('tree.executionTime'), format: 'date:%d/%m/%Y %H:%M' },
  { expression: 'USER_NAME()', hint: t('tree.userName') },
];

/** Ações que a árvore dispara; implementadas pelo painel (diálogos e comandos). */
export interface TreeActions {
  addParameter: () => void;
  editParameter: (name: string) => void;
  removeParameter: (name: string) => void;
  addImage: () => void;
  editImage: (name: string) => void;
  removeImage: (name: string) => void;
  addDataSource: () => void;
  editDataSource: (id: string) => void;
  removeDataSource: (id: string) => void;
  openConnections: () => void;
  addDataset: (dataSource?: string) => void;
  editDataset: (name: string) => void;
  removeDataset: (name: string) => void;
  runDataset: (name: string) => void;
  refreshFields: (name?: string) => void;
  addGroup: () => void;
  editGroup: (name: string) => void;
  removeGroup: (name: string) => void;
  moveGroupUp: (name: string) => void;
}

const drag = (payload: DropPayload) => ({
  onDragStart: (e: React.DragEvent) => beginDrag(e, payload),
  onDragEnd: endDrag,
});

const typeGlyph = (t?: string) => (isNumeric(t) ? '#' : isDate(t) ? '◷' : 'a');

function paramExpression(p: ParameterDef) {
  return p.multiValue ? `JOIN(Params.${p.name}, ", ")` : `Params.${p.name}`;
}

const PARAM_FORMAT: Partial<Record<ParameterDef['type'], string>> = {
  date: 'date:%d/%m/%Y',
  datetime: 'date:%d/%m/%Y %H:%M',
};

export function imageLabel(img: ImageResource) {
  const ext = img.mimeType?.split('/')[1]?.replace('svg+xml', 'svg').replace('jpeg', 'jpg')
    ?? (img.kind === 'file' || img.kind === 'url' ? img.value?.split(/[?#]/)[0].match(/\.([a-z0-9]{1,5})$/i)?.[1]?.toLowerCase() : undefined);
  const kind = t(({ file: 'tree.kindLocal', url: 'tree.kindUrl', embedded: 'tree.kindEmbedded', database: 'tree.kindDatabase' } as const)[img.kind]);
  return ext ? `${ext} · ${kind}` : kind;
}

export function buildTree(report: ReportDefinition, fields: Record<string, FieldInfo[]>, a: TreeActions): TreeNode[] {
  const detailQuery = report.bands.find((b) => b.type === 'detail')?.dataSource;
  const groups = report.groups ?? [];
  const images = report.images ?? [];
  const hasQueries = report.dataSources.some((d) => d.queries.length);

  const internal: TreeNode = {
    id: 'internal',
    label: t('tree.internal'),
    icon: '⚙',
    defaultOpen: false,
    children: internalFields().map((f) => ({
      id: `internal:${f.expression}`,
      label: <span className="mono">{f.expression}</span>,
      title: t('tree.dragHint', { hint: f.hint }),
      icon: 'ƒ',
      ...drag({ expression: f.expression, format: f.format, label: f.expression }),
    })),
  };

  const params: TreeNode = {
    id: 'params',
    label: t('tree.parameters'),
    icon: '⌥',
    menu: [{ label: t('tree.addParameter'), icon: '+', onSelect: a.addParameter }],
    onActivate: a.addParameter,
    children: report.parameters.map((p) => ({
      id: `param:${p.name}`,
      label: <span className="mono">{p.name}</span>,
      title: t('tree.paramDragHint', { name: p.label || p.name }),
      icon: '◇',
      detail: p.multiValue ? `${p.type}[]` : p.type,
      onActivate: () => a.editParameter(p.name),
      onDelete: () => a.removeParameter(p.name),
      menu: [
        { label: t('tree.parameterProps'), icon: '✎', onSelect: () => a.editParameter(p.name), shortcut: '↵' },
        { label: t('tree.remove'), icon: '✕', danger: true, separator: true, onSelect: () => a.removeParameter(p.name), shortcut: 'Del' },
      ],
      ...drag({ expression: paramExpression(p), format: p.multiValue ? undefined : PARAM_FORMAT[p.type], label: `Params.${p.name}` }),
    })),
  };

  const imgs: TreeNode = {
    id: 'images',
    label: t('tree.images'),
    icon: '🖼',
    menu: [{ label: t('tree.addImage'), icon: '+', onSelect: a.addImage }],
    onActivate: a.addImage,
    children: images.map((img) => ({
      id: `image:${img.name}`,
      label: img.name,
      title: t('tree.dragToReport'),
      icon: '▣',
      detail: imageLabel(img),
      onActivate: () => a.editImage(img.name),
      onDelete: () => a.removeImage(img.name),
      menu: [
        { label: t('tree.imageProps'), icon: '✎', onSelect: () => a.editImage(img.name), shortcut: '↵' },
        { label: t('tree.remove'), icon: '✕', danger: true, separator: true, onSelect: () => a.removeImage(img.name), shortcut: 'Del' },
      ],
      ...drag({ imageRef: img.name, label: img.name }),
    })),
  };

  const sources: TreeNode = {
    id: 'sources',
    label: t('tree.dataSources'),
    icon: '🗄',
    menu: [
      { label: t('tree.addDataSource'), icon: '+', onSelect: a.addDataSource },
      { label: t('tree.manageConnections'), icon: '🔌', separator: true, onSelect: a.openConnections },
    ],
    onActivate: a.addDataSource,
    children: report.dataSources.map((ds) => ({
      id: `ds:${ds.id}`,
      label: <span className="mono">{ds.id}</span>,
      icon: '⛁',
      detail: ds.connectionRef ?? ds.provider,
      title: `${ds.provider}${ds.connectionRef ? t('tree.connection', { name: ds.connectionRef }) : ''}`,
      onActivate: () => a.editDataSource(ds.id),
      onDelete: () => a.removeDataSource(ds.id),
      menu: [
        { label: t('tree.sourceProps'), icon: '✎', onSelect: () => a.editDataSource(ds.id), shortcut: '↵' },
        { label: t('tree.addDataset'), icon: '+', onSelect: () => a.addDataset(ds.id) },
        { label: t('tree.remove'), icon: '✕', danger: true, separator: true, onSelect: () => a.removeDataSource(ds.id), shortcut: 'Del' },
      ],
    })),
  };

  const datasets: TreeNode = {
    id: 'datasets',
    label: t('tree.datasets'),
    icon: '☷',
    menu: [
      { label: t('tree.addDataset'), icon: '+', onSelect: () => a.addDataset(), disabled: !report.dataSources.length },
      { label: t('tree.refreshAll'), icon: '⟳', separator: true, onSelect: () => a.refreshFields(), disabled: !hasQueries },
    ],
    onActivate: report.dataSources.length ? () => a.addDataset() : undefined,
    children: report.dataSources.flatMap((ds) =>
      ds.queries.map((q) => {
        const known = fields[q.name];
        const proc = q.kind === 'storedProcedure';
        return {
          id: `q:${q.name}`,
          label: q.name,
          icon: proc ? 'ƒ' : '▦',
          detail: proc ? 'procedure' : ds.id,
          title: proc ? t('tree.procIn', { proc: q.procedure ?? '', ds: ds.id }) : t('tree.sqlIn', { ds: ds.id }),
          defaultOpen: q.name === detailQuery,
          onActivate: () => a.editDataset(q.name),
          onDelete: () => a.removeDataset(q.name),
          menu: [
            { label: t('tree.datasetProps'), icon: '✎', onSelect: () => a.editDataset(q.name), shortcut: '↵' },
            { label: t('tree.run'), icon: '▶', onSelect: () => a.runDataset(q.name) },
            { label: t('tree.refreshFields'), icon: '⟳', onSelect: () => a.refreshFields(q.name) },
            { label: t('tree.remove'), icon: '✕', danger: true, separator: true, onSelect: () => a.removeDataset(q.name), shortcut: 'Del' },
          ] satisfies MenuItem[],
          children: known
            ? known.map((f) => ({
                id: `q:${q.name}:f:${f.name}`,
                label: f.name,
                icon: <span className="field-type">{typeGlyph(f.dataType)}</span>,
                detail: f.dataType,
                title: t('tree.fieldDragHint', { type: f.dataType }),
                ...drag({ field: f.name, query: q.name, dataType: f.dataType }),
              }))
            : [
                {
                  id: `q:${q.name}:pending`,
                  label: t('tree.loadFields'),
                  icon: '⟳',
                  muted: true,
                  title: t('tree.loadFieldsTip'),
                  onActivate: () => a.refreshFields(q.name),
                },
              ],
        } satisfies TreeNode;
      }),
    ),
  };

  const grp: TreeNode = {
    id: 'groups',
    label: t('tree.groups'),
    icon: '⧉',
    defaultOpen: groups.length > 0,
    menu: [{ label: t('tree.addGroup'), icon: '+', onSelect: a.addGroup }],
    onActivate: a.addGroup,
    children: groups.map((g, i) => ({
      id: `group:${g.name}`,
      label: <span className="mono">{g.name}</span>,
      icon: '⧉',
      detail: g.expression,
      onActivate: () => a.editGroup(g.name),
      onDelete: () => a.removeGroup(g.name),
      menu: [
        { label: t('tree.groupProps'), icon: '✎', onSelect: () => a.editGroup(g.name), shortcut: '↵' },
        { label: t('tree.moveUp'), icon: '↑', disabled: i === 0, onSelect: () => a.moveGroupUp(g.name) },
        { label: t('tree.remove'), icon: '✕', danger: true, separator: true, onSelect: () => a.removeGroup(g.name), shortcut: 'Del' },
      ],
    })),
  };

  return [internal, params, imgs, sources, datasets, grp];
}

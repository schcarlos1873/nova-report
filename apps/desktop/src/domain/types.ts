// Espelho TypeScript do formato `.nrep` (crate nova-domain). Mantido em sincronia com o serde (camelCase).

export type BandType =
  | 'reportHeader'
  | 'pageHeader'
  | 'groupHeader'
  | 'detail'
  | 'groupFooter'
  | 'pageFooter'
  | 'reportFooter';

export type Align = 'left' | 'center' | 'right' | 'justify';
export type VerticalAlign = 'top' | 'middle' | 'bottom';
export type PaperSize = 'A3' | 'A4' | 'A5' | 'Letter' | 'Legal' | 'Custom';
export type Orientation = 'portrait' | 'landscape';
export type ParamType = 'string' | 'int' | 'float' | 'bool' | 'date' | 'datetime';
export type ProviderKind = 'sqlite' | 'postgres' | 'mysql' | 'mssql' | 'odbc' | 'csv' | 'json' | 'rest' | 'grpc';

export interface Style {
  fontFamily: string;
  fontSize: number;
  bold: boolean;
  italic: boolean;
  underline: boolean;
  color: string;
  background?: string;
  align: Align;
  verticalAlign: VerticalAlign;
  borderWidth: number;
  borderColor: string;
  padding: number;
}

export interface TableColumn {
  header: string;
  expression: string;
  width: number;
  align?: Align;
  format?: string;
  footer?: string;
}

export type MatrixAggregate = 'sum' | 'avg' | 'min' | 'max' | 'count' | 'distinctCount';

export interface MatrixGroup {
  name: string;
  expression: string;
  label?: string;
  sort?: 'asc' | 'desc';
  /** Total depois das instâncias do grupo, no escopo do grupo pai. */
  total?: boolean;
  totalLabel?: string;
}

export interface MatrixValue {
  caption: string;
  expression: string;
  aggregate?: MatrixAggregate;
  format?: string;
  align?: Align;
  width?: number;
}

export interface MatrixSpec {
  dataSource: string;
  rowGroups: MatrixGroup[];
  columnGroups: MatrixGroup[];
  values: MatrixValue[];
  cornerText?: string;
  rowHeaderWidth?: number;
  headerBackground?: string;
  totalBackground?: string;
  emptyText?: string;
  nullLabel?: string;
  maxColumns?: number;
  repeatHeader?: boolean;
}

/** Galeria equivalente à do SSRS, agrupada por família (variações 3D não são suportadas). */
export const CHART_FAMILIES = {
  column: ['column', 'stackedColumn', 'percentColumn'],
  bar: ['bar', 'stackedBar', 'percentBar'],
  line: ['line', 'smoothLine', 'steppedLine', 'lineMarkers'],
  area: ['area', 'smoothArea', 'stackedArea', 'percentArea'],
  shape: ['pie', 'explodedPie', 'doughnut', 'explodedDoughnut', 'funnel', 'pyramid'],
  range: ['range', 'smoothRange', 'rangeColumn', 'rangeBar', 'stock', 'candlestick', 'errorBar', 'boxPlot'],
  scatter: ['scatter', 'bubble'],
  polar: ['polar', 'radar'],
} as const;
export type ChartFamily = keyof typeof CHART_FAMILIES;
export type ChartType = typeof CHART_FAMILIES[ChartFamily][number];
export const CHART_TYPES: readonly ChartType[] = Object.values(CHART_FAMILIES).flat();

/** Valores fixos por série, na ordem (espelha `ChartType::value_roles` no domínio Rust). */
export const CHART_VALUE_ROLES: Partial<Record<ChartType, readonly ChartRole[]>> = {
  range: ['low', 'high'], smoothRange: ['low', 'high'], rangeColumn: ['low', 'high'], rangeBar: ['low', 'high'],
  stock: ['open', 'high', 'low', 'close'], candlestick: ['open', 'high', 'low', 'close'],
  errorBar: ['value', 'lower', 'upper'], boxPlot: ['sample'], bubble: ['y', 'size'],
};
export type ChartRole = 'low' | 'high' | 'open' | 'close' | 'value' | 'lower' | 'upper' | 'sample' | 'y' | 'size';
/** Formas: uma série; as fatias são as categorias. */
export const isSingleSeriesChart = (t: ChartType) => (CHART_FAMILIES.shape as readonly string[]).includes(t);
/** A categoria é coordenada numérica (X ou ângulo em graus). */
export const isNumericCategoryChart = (t: ChartType) => t === 'scatter' || t === 'bubble' || t === 'polar';

export type ElementKind =
  | { type: 'label'; text: string }
  | { type: 'expression'; expression: string; format?: string }
  | { type: 'image'; source: string; fit?: 'contain' | 'cover' | 'stretch' }
  | { type: 'line'; direction?: 'horizontal' | 'vertical' | 'diagonal' }
  | { type: 'rectangle'; radius?: number }
  | {
      type: 'table';
      dataSource: string;
      columns: TableColumn[];
      repeatHeader?: boolean;
      headerBackground?: string;
      zebraBackground?: string;
    }
  | ({ type: 'matrix' } & MatrixSpec)
  | { type: 'chart'; chartType: ChartType; dataSource: string;
      categoryField: string; valueField: string; seriesField?: string; aggregate: MatrixAggregate;
      categoryLevels?: string[]; seriesLevels?: string[]; valueCaption?: string; rowFilter?: string;
      additionalValues?: { field: string; caption: string; aggregate: MatrixAggregate }[];
      title?: string; legend?: boolean; categoryTitle?: string; valueTitle?: string; dataLabels?: boolean }
  | ({ type: 'barcode' } & BarcodeSpec);

/** Elemento Barcode do `.nrep` (docs/barcode/SRS.md §5.1). Edição completa na fase 6. */
export interface BarcodeSpec {
  symbology: { extension: string; id: string; minVersion?: string; profile?: string | null };
  valueKind?: 'text' | 'expression';
  value: string;
  options?: Record<string, unknown>;
  size?: { mode?: 'xdim' | 'fit' | 'stretch'; xdim?: number };
  rotation?: 0 | 90 | 180 | 270;
  layout?: { kind: 'linear' } | { kind: 'circular'; innerRadius: number; outerRadius: number; startAngle?: number };
  hrt?: { show?: boolean; position?: 'below' | 'above'; text?: string; fontFamily?: string; fontSize?: number };
  foreground?: string;
  background?: string;
  render?: 'vector' | 'font';
}

export type ElementType = ElementKind['type'];

export type ReportElement = ElementKind & {
  id: string;
  x: number;
  y: number;
  width: number;
  height: number;
  style: Style;
  visible?: string;
  colorExpression?: string;
  backgroundExpression?: string;
  canGrow?: boolean;
};

export interface Band {
  id: string;
  type: BandType;
  height: number;
  group?: string;
  dataSource?: string;
  keepTogether?: boolean;
  pageBreakAfter?: boolean;
  visible?: string;
  elements: ReportElement[];
}

export type QueryKind = 'text' | 'storedProcedure';

export interface ProcedureParam {
  /** Nome na procedure (`@param1`). */
  name: string;
  /** `:parametro` do relatório ou literal SQL. */
  value: string;
  passNull?: boolean;
}

export interface QueryDef {
  name: string;
  sql: string;
  /** Ausente = `text`. */
  kind?: QueryKind;
  procedure?: string;
  procedureParams?: ProcedureParam[];
}

export type ImageKind = 'file' | 'url' | 'embedded' | 'database';

export interface ImageResource {
  name: string;
  kind: ImageKind;
  /** file: caminho; url: http(s); embedded: data URI. */
  value?: string;
  mimeType?: string;
  /** database: query e campo lidos a cada registro. */
  query?: string;
  field?: string;
}

/** `source` de um elemento imagem que aponta para `images`. */
export const IMAGE_REF_PREFIX = 'image:';

export interface DataSourceDef {
  id: string;
  provider: ProviderKind;
  connectionRef?: string;
  connectionStringRef?: string;
  options?: Record<string, string>;
  queries: QueryDef[];
}

export interface AvailableValues {
  /** Query do relatório que lista os valores. */
  query: string;
  valueField: string;
  labelField?: string;
}

export interface ParameterDef {
  name: string;
  type: ParamType;
  label: string;
  required: boolean;
  defaultValue?: unknown;
  /** Vários valores: `:nome` vira lista na SQL (`IN (:nome)`) e `Params.nome` um array. */
  multiValue?: boolean;
  /** Filtro em cascata: a lista recarrega (e o valor é limpo) quando um destes muda. */
  dependsOn?: string[];
  availableValues?: AvailableValues;
}

export interface ParameterOption {
  value: string | number | boolean;
  label: string;
}

export interface ParameterValues {
  values: ParameterOption[];
  truncated: boolean;
  /** Rótulos dos parâmetros de `dependsOn` ainda vazios. */
  waitingFor: string[];
}

export interface GroupDef {
  name: string;
  expression: string;
  pageBreakBetween?: boolean;
}

export interface ReportMeta {
  /** Idioma de formatação do relatório (`pt-BR` | `en-US` | `es-ES`); ausente = pt-BR. */
  locale?: string;
  title: string;
  description?: string;
  author?: string;
  paperSize: PaperSize;
  customSize?: { width: number; height: number };
  orientation: Orientation;
  margins: { top: number; bottom: number; left: number; right: number };
}

export interface ReportDefinition {
  $schema: string;
  schemaVersion: string;
  meta: ReportMeta;
  dataSources: DataSourceDef[];
  parameters: ParameterDef[];
  images?: ImageResource[];
  groups?: GroupDef[];
  bands: Band[];
}

export interface ValidationIssue {
  /** Código estável para tradução (`issue.<code>`); ausente = só `message` (pt-BR). */
  code?: string;
  params?: Record<string, string>;
  severity: 'error' | 'warning';
  path: string;
  message: string;
}

// ---- conexões

export interface ConnectionProfile {
  alias: string;
  provider: ProviderKind;
  host?: string;
  port?: number;
  database?: string;
  username?: string;
  path?: string;
  connectionString?: string;
  useTls: boolean;
  options?: Record<string, string>;
}

export type DiagLevel = 'info' | 'ok' | 'warn' | 'error';

export interface DiagStep {
  tMs: number;
  level: DiagLevel;
  message: string;
}

/** Relatório do modo diagnóstico de conexão. */
export interface ConnectionDiagnostics {
  ok: boolean;
  elapsedMs: number;
  error?: string;
  environment: string;
  steps: DiagStep[];
}

export interface DriverDescriptor {
  id: ProviderKind;
  name: string;
  tier: string;
  defaultPort?: number;
  fields: string[];
  supportsIntrospection: boolean;
}

export interface ColumnMetadata {
  name: string;
  nativeType: string;
  arrowType: string;
  nullable: boolean;
  isPrimaryKey: boolean;
  isForeignKey: boolean;
  defaultValue?: string;
}

export interface TableMetadata {
  schema: string;
  name: string;
  kind: 'TABLE' | 'VIEW';
  comment?: string;
  columns: ColumnMetadata[];
}

export interface DatabaseTree {
  databaseName: string;
  schemas: { name: string; tables: TableMetadata[]; views: TableMetadata[]; procedures: { schema: string; name: string }[] }[];
}

export type CellValue = string | number | boolean | null;

export interface QueryPreview {
  columns: { name: string; dataType: string }[];
  rows: CellValue[][];
  elapsedMs: number;
}

export interface RenderStats {
  dataMs: number;
  layoutMs: number;
  compileMs: number;
  totalMs: number;
  dataCached: boolean;
  rows: Record<string, number>;
}

export interface PreviewResult {
  pageCount: number;
  pagesSvg: string[];
  pageWidthMm: number;
  pageHeightMm: number;
  renderTimeMs: number;
  stats: RenderStats;
  warnings: string[];
}

export type ExportFormat = 'pdf' | 'xlsx' | 'csv' | 'typst';

export interface AppInfo {
  version: string;
  fonts: string[];
  /** Família e origem ("embutida", "sistema", "projeto", "usuário", "extensão <id>"). */
  fontCatalog?: FontFamilyEntry[];
  drivers: DriverDescriptor[];
}

export interface FontFamilyEntry {
  family: string;
  origin: string;
}

// ---- extensões (docs/barcode/SRS.md §5.4) ----
export type ExtensionState = 'active' | 'disabled' | 'blocked' | 'error' | 'shadowed';
export type ExtensionOrigin = 'explicit' | 'project' | 'user' | 'builtin';
export type SymbologyCategory = 'linear' | 'matrix' | 'stacked' | 'composite' | 'postal';

export interface ExtensionDiagnostic {
  severity: 'error' | 'warning';
  message: string;
  file?: string;
}

export interface SymbologyDescriptor {
  extension: string;
  id: string;
  label: string;
  category: SymbologyCategory;
  standard?: string;
  aliases?: string[];
  minXdim?: number;
  supportsCircular: boolean;
  supportsHrt: boolean;
  experimental: boolean;
  /** JSON Schema das opções (gera o formulário de propriedades). */
  inputSchema?: JsonSchema;
  defaults?: Record<string, unknown>;
  /** Valor de amostra válido declarado pela extensão. */
  sample?: string;
}

/** Subconjunto de JSON Schema usado pelos `inputSchema` das extensões. */
export interface JsonSchema {
  type?: 'object' | 'string' | 'number' | 'integer' | 'boolean';
  title?: string;
  description?: string;
  enum?: (string | number)[];
  minimum?: number;
  maximum?: number;
  default?: unknown;
  properties?: Record<string, JsonSchema>;
  additionalProperties?: boolean;
}

/** SVG do barcode para o canvas (`render_barcode_preview`). */
export interface BarcodePreview {
  svg: string;
  warnings: string[];
  valid: boolean;
  sample: boolean;
}

export interface ExtensionInfo {
  id: string;
  displayName: string;
  version: string;
  publisher: string;
  license: string;
  kind: string;
  description?: string;
  origin: ExtensionOrigin;
  location: string;
  state: ExtensionState;
  integrity?: string;
  diagnostics: ExtensionDiagnostic[];
  symbologies: SymbologyDescriptor[];
  fonts: { path: string; family: string; license?: string }[];
}

export interface ExtensionsSnapshot {
  extensions: ExtensionInfo[];
  warnings: string[];
  searchDirs: string[];
}

export interface ExtensionValidationReport {
  valid: boolean;
  extension: ExtensionInfo;
}

export interface InstallReport {
  installed: boolean;
  path?: string;
  replaced: boolean;
  validation: ExtensionValidationReport;
}

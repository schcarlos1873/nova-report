// Modo navegador (somente `vite dev` fora do Tauri): simula o backend via mockIPC para
// desenvolver/inspecionar a UI sem o processo Rust. Nunca incluído no build de produção.
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import demo from '../../../../examples/vendas_por_regiao.nrep?raw';
import cascata from '../../../../examples/vendas_cascata.nrep?raw';
import zintManifest from '../../../../crates/nova-extensions/builtin/nova.barcode-zint/extension.json?raw';
import { blankReport } from '../domain/factory';
import type { ReportDefinition, SymbologyDescriptor } from '../domain/types';

export const demoReport = JSON.parse(demo) as ReportDefinition;
// recursos que o exemplo em disco não tem: imagens e um conjunto de dados por stored procedure
demoReport.images = [
  { name: 'logo', kind: 'file', value: 'logo.svg' },
  { name: 'pslogo', kind: 'embedded', mimeType: 'image/svg+xml', value: `data:image/svg+xml;base64,${btoa('<svg xmlns="http://www.w3.org/2000/svg" width="80" height="40"><rect width="80" height="40" rx="6" fill="#2563eb"/><text x="40" y="26" font-size="16" fill="#fff" text-anchor="middle" font-family="sans-serif">PS</text></svg>')}` },
];
demoReport.dataSources.push({
  id: 'ds_faturamento',
  provider: 'mssql',
  connectionStringRef: 'ENV_ERP',
  queries: [{ name: 'NovosPedidos', sql: '', kind: 'storedProcedure', procedure: 'dbo.get_new_orders', procedureParams: [{ name: '@inicio', value: ':data_inicio' }, { name: '@status', value: '', passNull: true }] }],
});
export const cascadeReport = JSON.parse(cascata) as ReportDefinition;

// catálogo real da extensão embutida (mesmo manifesto que o Rust embute no binário)
type ManifestSymbology = Omit<SymbologyDescriptor, 'extension' | 'experimental' | 'sample'> & { engineSymbology?: string; samples?: string };
const ZINT_SYMBOLOGIES: SymbologyDescriptor[] = (JSON.parse(zintManifest) as { contributes: { symbologies: ManifestSymbology[] } }).contributes.symbologies.map(
  ({ engineSymbology: _e, samples, ...s }) => ({ extension: 'nova.barcode-zint', experimental: false, ...s, sample: samples }),
);

// dados mínimos do vendas.db para simular a cascata Região → Cliente
const REGIOES = [{ value: 4, label: 'Centro-Oeste' }, { value: 3, label: 'Nordeste' }, { value: 1, label: 'Sudeste' }, { value: 2, label: 'Sul' }];
const CLIENTES = [
  { value: 1, label: 'Acme Indústria Ltda (São Paulo)', regiao: 1 }, { value: 2, label: 'Beta Comércio S.A. (Rio de Janeiro)', regiao: 1 },
  { value: 3, label: 'Casa & Cia (Curitiba)', regiao: 2 }, { value: 4, label: 'Delta Tecnologia (Porto Alegre)', regiao: 2 },
  { value: 5, label: 'Esperança Alimentos (Recife)', regiao: 3 }, { value: 6, label: 'Farol Distribuidora (Salvador)', regiao: 3 },
  { value: 7, label: 'Goiás Agro (Goiânia)', regiao: 4 }, { value: 8, label: 'Horizonte Serviços (Belo Horizonte)', regiao: 1 },
  { value: 9, label: 'Ipê Móveis (Florianópolis)', regiao: 2 }, { value: 10, label: 'Jangada Pescados (Fortaleza)', regiao: 3 },
];

const FIELDS = ['regiao', 'cliente', 'cidade', 'pedido', 'data', 'produto', 'quantidade', 'valor_total', 'status'];

export function installDevMock() {
  mockWindows('main');
  mockIPC((cmd, args) => {
    switch (cmd) {
      case 'parameter_values': {
        const a = args as { name: string; params: Record<string, unknown> };
        if (a.name === 'regioes') return { values: REGIOES, truncated: false, waitingFor: [] };
        const sel = a.params.regioes as number[] | undefined;
        const regs = sel === undefined ? [1, 2, 3, 4] : sel;
        if (!regs.length) return { values: [], truncated: false, waitingFor: ['Regiões'] };
        return { values: CLIENTES.filter((c) => regs.includes(c.regiao)).map(({ value, label }) => ({ value, label })), truncated: false, waitingFor: [] };
      }
      case 'app_info':
        return {
          version: '0.1.0-dev',
          fonts: ['Arial', 'Helvetica', 'Inter', 'Libertinus Serif', 'DejaVu Sans Mono', 'OCR-B', 'Nova Mono'],
          fontCatalog: [
            { family: 'Arial', origin: 'sistema' }, { family: 'DejaVu Sans Mono', origin: 'embutida' }, { family: 'Helvetica', origin: 'sistema' },
            { family: 'Inter', origin: 'sistema' }, { family: 'Libertinus Serif', origin: 'embutida' }, { family: 'OCR-B', origin: 'projeto' },
            { family: 'Nova Mono', origin: 'extensão nova.fonts' },
          ],
          drivers: [
            { id: 'sqlite', name: 'SQLite', tier: '1-nativo', fields: ['path'], supportsIntrospection: true },
            { id: 'postgres', name: 'PostgreSQL', tier: '1-nativo', defaultPort: 5432, fields: ['host', 'port', 'database', 'username', 'password', 'useTls', 'connectionString'], supportsIntrospection: true },
          ],
        };
      case 'list_extensions':
      case 'reload_extensions':
      case 'set_extension_enabled':
        return {
          extensions: [
            {
              id: 'nova.barcode-zint', displayName: 'Barcodes (Zint)', version: '1.0.0', publisher: 'nova',
              license: 'BSD-3-Clause AND MIT', kind: 'wasm-encoder', origin: 'builtin', location: '(embutida)',
              state: 'active', diagnostics: [], fonts: [], integrity: 'sha256-mock',
              description: 'Zint 2.16.0 compilado para WASM (mock do navegador).',
              symbologies: ZINT_SYMBOLOGIES,
            },
            {
              id: 'nova.test-binary', displayName: 'Codificador de teste (binário)', version: '1.0.0', publisher: 'nova',
              license: 'MIT', kind: 'wasm-encoder', origin: 'project', location: './extensions/nova.test-binary-1.0.0',
              state: 'active', diagnostics: [], fonts: [],
              symbologies: [{ extension: 'nova.test-binary', id: 'binary', label: 'Binário (teste)', category: 'linear', supportsCircular: false, supportsHrt: false, experimental: true }],
            },
          ],
          warnings: [],
          searchDirs: ['./extensions (projeto)', '~/NovaReport/extensions (usuário)', '(embutidas)'],
        };
      case 'render_barcode_preview': {
        // desenho simulado: barras pseudoaleatórias a partir do valor (o app real usa o Zint)
        const { element, sample } = args as { element: { width: number; height: number; value: string; valueKind?: string; symbology: { id: string }; hrt?: { show?: boolean } } ; sample?: string };
        const value = element.valueKind === 'expression' ? sample ?? '0123' : element.value;
        if (!value) return { svg: '', warnings: ['TOO_LONG: valor vazio'], valid: false, sample: false };
        const w = element.width, h = element.height;
        const square = !(ZINT_SYMBOLOGIES.find((x) => x.id === element.symbology.id)?.category === 'linear' || element.symbology.id === 'binary');
        let body = '';
        if (square) {
          const n = 21, s = Math.min(w, h) / n;
          for (let i = 0; i < n * n; i++) if ((value.charCodeAt(i % value.length) * (i + 7)) % 3 === 0) body += `<rect x="${(i % n) * s}" y="${Math.floor(i / n) * s}" width="${s}" height="${s}"/>`;
        } else {
          const hrt = element.hrt?.show !== false;
          const bh = hrt ? h - 3 : h;
          let x = 0;
          for (let i = 0; x < w - 1; i++) { const bw = 0.33 * (1 + (value.charCodeAt(i % value.length) + i) % 3); if (i % 2 === 0) body += `<rect x="${x}" y="0" width="${bw}" height="${bh}"/>`; x += bw; }
          if (hrt) body += `<text x="${w / 2}" y="${h - 0.4}" font-size="2.6" text-anchor="middle" font-family="monospace">${value}</text>`;
        }
        return { svg: `<svg xmlns="http://www.w3.org/2000/svg" width="${w}mm" height="${h}mm" viewBox="0 0 ${w} ${h}">${body}</svg>`, warnings: [], valid: true, sample: element.valueKind === 'expression' };
      }
      case 'install_extension':
        return { report: { installed: false, replaced: false, validation: { valid: false, extension: { id: 'mock', displayName: 'mock', version: '0.0.0', publisher: '', license: '', kind: '', origin: 'user', location: '', state: 'error', diagnostics: [{ severity: 'error', message: 'instalação indisponível no modo navegador' }], symbologies: [], fonts: [] } } }, snapshot: { extensions: [], warnings: [], searchDirs: [] } };
      case 'validate_extension':
        return { valid: false, extension: { id: 'mock', displayName: 'mock', version: '', publisher: '', license: '', kind: '', origin: 'explicit', location: '', state: 'error', diagnostics: [{ severity: 'error', message: 'validação indisponível no modo navegador' }], symbologies: [], fonts: [] } };
      case 'list_connections':
        return [{ alias: 'ERP_LOCAL', provider: 'sqlite', path: 'vendas.db', useTls: false }];
      case 'new_report':
        return blankReport();
      case 'validate_report':
        return [];
      case 'check_expression':
        return null;
      case 'read_file_data_uri':
        return `data:image/svg+xml;base64,${btoa('<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><circle cx="20" cy="20" r="18" fill="#16a34a"/></svg>')}`;
      case 'preview_report_query':
        return { columns: FIELDS.map((name) => ({ name, dataType: 'str' })), rows: [], elapsedMs: 1 };
      case 'fetch_schema_tree':
        return {
          databaseName: 'vendas.db',
          schemas: [{ name: 'main', tables: [{ schema: 'main', name: 'pedidos', kind: 'TABLE', columns: [] }], views: [], procedures: [] }],
        };
      case 'render_report_preview':
        return {
          pageCount: 1,
          pagesSvg: ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 595 842" width="595pt" height="842pt"><text x="40" y="60">Pré-visualização simulada (modo navegador)</text></svg>'],
          pageWidthMm: 210,
          pageHeightMm: 297,
          renderTimeMs: 1,
          stats: { dataMs: 0, layoutMs: 0, compileMs: 0, totalMs: 1, dataCached: false, rows: {} },
          warnings: [],
        };
      default:
        return null;
    }
  });
}

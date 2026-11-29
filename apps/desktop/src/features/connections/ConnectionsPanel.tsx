import { useEffect, useRef, useState } from 'react';
import type { ConnectionDiagnostics, ConnectionProfile, DatabaseTree, DriverDescriptor, QueryPreview, TableMetadata } from '../../domain/types';
import { DataGrid, Field, Modal, NumberInput, Section, Select, TextInput, Toggle } from '../../components/ui';
import { api } from '../../infra/api';
import { dialogs } from '../../infra/dialogs';
import { useReport } from '../../state/reportStore';
import { useUi } from '../../state/uiStore';
import { t as tt } from '../../i18n';

export async function refreshConnections() {
  try {
    useUi.getState().set({ connections: await api.listConnections() });
  } catch (e) {
    useUi.getState().notify((e as Error).message, 'error');
  }
}

export function ConnectionsPanel() {
  const connections = useUi((s) => s.connections);
  const [editing, setEditing] = useState<ConnectionProfile | null>(null);
  const [isNew, setIsNew] = useState(false);
  const [openAlias, setOpenAlias] = useState<string>();

  useEffect(() => {
    refreshConnections();
  }, []);

  return (
    <div className="connections">
      <Section
        title={tt('conn.title')}
        actions={
          <button
            className="link"
            onClick={() => {
              setIsNew(true);
              setEditing({ alias: '', provider: 'postgres', useTls: false, host: 'localhost' });
            }}
          >
            + Nova
          </button>
        }
      >
        {connections.length === 0 && <p className="muted small">{tt('conn.empty')}</p>}
        {connections.map((c) => (
          <div key={c.alias} className="conn">
            <div className="conn-row">
              <button className="tree-toggle" onClick={() => setOpenAlias(openAlias === c.alias ? undefined : c.alias)}>
                {openAlias === c.alias ? '▾' : '▸'}
              </button>
              <span className={`db-badge db-${c.provider}`}>{c.provider}</span>
              <strong className="conn-alias" onDoubleClick={() => { setIsNew(false); setEditing(c); }}>{c.alias}</strong>
              <span className="spacer" />
              <button className="icon-btn" title={tt('conn.edit')} onClick={() => { setIsNew(false); setEditing(c); }}>✎</button>
            </div>
            {openAlias === c.alias && <SchemaTree alias={c.alias} profile={c} />}
          </div>
        ))}
      </Section>
      {editing && <ConnectionDialog initial={editing} isNew={isNew} onClose={() => setEditing(null)} />}
    </div>
  );
}

function ConnectionDialog({ initial, isNew, onClose }: { initial: ConnectionProfile; isNew: boolean; onClose: () => void }) {
  const drivers = useUi((s) => s.info?.drivers) ?? [];
  const notify = useUi((s) => s.notify);
  const [p, setP] = useState<ConnectionProfile>(initial);
  const [password, setPassword] = useState('');
  const [status, setStatus] = useState<{ ok: boolean; msg: string }>();
  const [busy, setBusy] = useState(false);
  const [elapsed, setElapsed] = useState(0);
  const [report, setReport] = useState<ConnectionDiagnostics>();
  const testId = useRef<string | undefined>(undefined);
  const driver: DriverDescriptor | undefined = drivers.find((d) => d.id === p.provider);
  const has = (f: string) => driver?.fields.includes(f);
  const patch = (x: Partial<ConnectionProfile>) => setP((cur) => ({ ...cur, ...x }));

  // cronômetro do "Testando…": o usuário vê que a tentativa continua viva
  useEffect(() => {
    if (!busy) return;
    const started = Date.now();
    setElapsed(0);
    const t = setInterval(() => setElapsed(Math.floor((Date.now() - started) / 1000)), 1000);
    return () => clearInterval(t);
  }, [busy]);

  // fechar o diálogo no meio do teste cancela a tentativa no backend
  useEffect(() => () => {
    if (testId.current) void api.cancelConnectionTest(testId.current).catch(() => {});
  }, []);

  const test = (diagnose = false) => async () => {
    const id = `${Date.now()}-${Math.random().toString(36).slice(2)}`;
    testId.current = id;
    setBusy(true);
    setStatus(undefined);
    try {
      if (diagnose) {
        const r = await api.diagnoseConnection(p, password || undefined, id);
        if (testId.current !== id) return;
        setReport(r);
        setStatus(r.ok ? { ok: true, msg: tt('conn.connectedIn', { ms: r.elapsedMs }) } : { ok: false, msg: r.error ?? tt('conn.failed') });
      } else {
        const ms = await api.testConnection(p, password || undefined, id);
        if (testId.current === id) setStatus({ ok: true, msg: tt('conn.connectedIn', { ms }) });
      }
    } catch (e) {
      if (testId.current === id) setStatus({ ok: false, msg: (e as Error).message });
    } finally {
      if (testId.current === id) {
        testId.current = undefined;
        setBusy(false);
      }
    }
  };

  const cancelTest = () => {
    const id = testId.current;
    if (!id) return;
    testId.current = undefined;
    setBusy(false);
    setStatus({ ok: false, msg: tt('conn.cancelled') });
    void api.cancelConnectionTest(id).catch(() => {});
  };

  const timeoutSecs = p.options?.connectTimeout;
  const setTimeoutSecs = (v: number) =>
    setP((cur) => {
      const options = { ...(cur.options ?? {}) };
      if (v > 0 && v !== 15) options.connectTimeout = String(v);
      else delete options.connectTimeout;
      return { ...cur, options: Object.keys(options).length ? options : undefined };
    });

  const save = async () => {
    try {
      await api.saveConnection(p, password || undefined);
      await refreshConnections();
      notify(tt('conn.saved', { alias: p.alias }), 'success');
      onClose();
    } catch (e) {
      setStatus({ ok: false, msg: (e as Error).message });
    }
  };

  const remove = async () => {
    if (!(await dialogs.confirm(tt('conn.confirmDelete', { alias: p.alias })))) return;
    await api.deleteConnection(p.alias);
    await refreshConnections();
    onClose();
  };

  return (
    <Modal
      title={isNew ? tt('conn.newTitle') : tt('conn.editTitle', { alias: initial.alias })}
      onClose={onClose}
      footer={
        <>
          {status && <span className={`conn-status ${status.ok ? 'ok' : 'err'}`}>{status.msg}</span>}
          {busy && <span className="muted">Testando… {elapsed}s</span>}
          <span className="spacer" />
          {!isNew && <button className="danger" onClick={remove}>{tt('conn.delete')}</button>}
          {busy ? (
            <button onClick={cancelTest}>{tt('dlg.cancel')}</button>
          ) : (
            <>
              <button title={tt('conn.diagnoseTip')} onClick={test(true)}>{tt('conn.diagnose')}</button>
              <button onClick={test()}>{tt('conn.test')}</button>
            </>
          )}
          <button className="primary" disabled={!p.alias.trim()} onClick={save}>{tt('conn.save')}</button>
        </>
      }
    >
      <div className="form">
        <Field label={tt('conn.alias')}>
          <TextInput value={p.alias} mono live onCommit={(v) => patch({ alias: v.replace(/\s+/g, '_') })} />
        </Field>
        <Field label={tt('conn.driver')}>
          <Select
            value={p.provider}
            options={drivers.map((d) => ({ value: d.id, label: `${d.name} · tier ${d.tier}` }))}
            onChange={(v) => patch({ provider: v, port: drivers.find((d) => d.id === v)?.defaultPort })}
          />
        </Field>
        {has('host') && (
          <div className="grid2">
            <Field label={tt('conn.host')} hint={p.provider === 'mssql' ? 'Instância nomeada: HOST\\INSTANCIA (porta via SQL Browser)' : undefined}>
              <TextInput value={p.host ?? ''} live onCommit={(v) => patch({ host: v || undefined })}
                placeholder={p.provider === 'mssql' ? tt('conn.instancePh') : ''} />
            </Field>
            <Field label={tt('conn.port')}><NumberInput value={p.port ?? driver?.defaultPort ?? 0} step={1} onCommit={(v) => patch({ port: v || undefined })} /></Field>
          </div>
        )}
        {has('database') && (
          <Field label={p.provider === 'odbc' ? 'DSN' : tt('conn.database')}>
            <TextInput value={p.database ?? ''} live onCommit={(v) => patch({ database: v || undefined })} />
          </Field>
        )}
        {has('path') && (
          <Field label={p.provider === 'rest' ? tt('conn.baseUrl') : tt('conn.file')}>
            <span className="row">
              <TextInput value={p.path ?? ''} mono live onCommit={(v) => patch({ path: v || undefined })} />
              {p.provider !== 'rest' && (
                <button onClick={async () => {
                  const f = await dialogs.pickFile(p.provider === 'sqlite' ? ['db', 'sqlite', 'sqlite3'] : [p.provider]);
                  if (f) patch({ path: f });
                }}>…</button>
              )}
            </span>
          </Field>
        )}
        {has('username') && (
          <div className="grid2">
            <Field label={tt('conn.user')}><TextInput value={p.username ?? ''} live onCommit={(v) => patch({ username: v || undefined })} /></Field>
            <Field label={p.provider === 'rest' ? 'Token / senha' : 'Senha'} hint={tt('conn.passwordHint')}>
              <input type="password" value={password} placeholder={isNew ? '' : '•••• (inalterada)'} onChange={(e) => setPassword(e.target.value)} />
            </Field>
          </div>
        )}
        {has('connectionString') && (
          <Field label={tt('conn.connString')} hint="Use {PASSWORD} como marcador da senha">
            <TextInput value={p.connectionString ?? ''} mono live onCommit={(v) => patch({ connectionString: v || undefined })}
              placeholder={p.provider === 'odbc' ? 'Driver={Oracle};Dbq=...;Uid=...;Pwd={PASSWORD}' : ''} />
          </Field>
        )}
        {has('useTls') && <Toggle label={tt('conn.tls')} checked={p.useTls} onChange={(v) => patch({ useTls: v })} />}
        {has('connectTimeout') && (
          <Field label={tt('conn.timeout')} hint={tt('conn.timeoutHint')}>
            <NumberInput value={timeoutSecs ? Number(timeoutSecs) : 15} step={1} min={1} max={600} onCommit={(v) => setTimeoutSecs(Math.round(v))} />
          </Field>
        )}
      </div>
      {report && <DiagnosticsReport report={report} onClose={() => setReport(undefined)} />}
    </Modal>
  );
}

const LEVEL_ICON = { info: '·', ok: '✔', warn: '⚠', error: '✖' } as const;

function diagnosticsText(r: ConnectionDiagnostics) {
  const lines = r.steps.map((s) => `[${String(s.tMs).padStart(6)} ms] ${LEVEL_ICON[s.level]} ${s.message}`);
  return [tt('conn.diagReportTitle', { env: r.environment }), tt('conn.diagDate', { date: new Date().toISOString() }), '', ...lines].join('\n');
}

function DiagnosticsReport({ report, onClose }: { report: ConnectionDiagnostics; onClose: () => void }) {
  const notify = useUi((s) => s.notify);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(diagnosticsText(report));
      notify(tt('conn.diagCopied'), 'success');
    } catch (e) {
      notify(tt('conn.copyFailed', { error: (e as Error).message }), 'error');
    }
  };
  return (
    <Modal
      title={tt('conn.diagTitle', { status: tt(report.ok ? 'conn.connected' : 'conn.failedLower') })}
      onClose={onClose}
      wide
      footer={
        <>
          <span className="muted small">{report.environment}</span>
          <span className="spacer" />
          <button onClick={copy}>{tt('conn.copy')}</button>
          <button className="primary" onClick={onClose}>{tt('app.close')}</button>
        </>
      }
    >
      <ol className="diag-steps">
        {report.steps.map((s, i) => (
          <li key={i} className={`diag-${s.level}`}>
            <span className="diag-t">{s.tMs} ms</span>
            <span className="diag-icon">{LEVEL_ICON[s.level]}</span>
            <span className="diag-msg">{s.message}</span>
          </li>
        ))}
      </ol>
    </Modal>
  );
}

function SchemaTree({ alias, profile }: { alias: string; profile: ConnectionProfile }) {
  const [tree, setTree] = useState<DatabaseTree>();
  const [error, setError] = useState<string>();
  const [open, setOpen] = useState<Record<string, boolean>>({});
  const [preview, setPreview] = useState<{ title: string; data: QueryPreview }>();
  const update = useReport((s) => s.update);
  const notify = useUi((s) => s.notify);

  useEffect(() => {
    api.schemaTree(alias).then(setTree, (e: Error) => setError(e.message));
  }, [alias]);

  if (error) return <p className="err small">{error}</p>;
  if (!tree) return <p className="muted small">{tt('conn.loadingSchema')}</p>;

  const showData = async (t: TableMetadata) => {
    try {
      const sql = await api.selectAllSql(alias, t.schema, t.name);
      setPreview({ title: `${t.schema}.${t.name}`, data: await api.previewSql(alias, sql, {}, 200) });
    } catch (e) {
      notify((e as Error).message, 'error');
    }
  };

  /** Cria (ou reutiliza) uma fonte de dados com SELECT da tabela. */
  const addQuery = async (t: TableMetadata) => {
    const sql = await api.selectAllSql(alias, t.schema, t.name);
    update((d) => {
      let ds = d.dataSources.find((x) => x.connectionRef === alias);
      if (!ds) {
        ds = { id: `ds_${alias}`.toLowerCase(), provider: profile.provider, connectionRef: alias, queries: [] };
        d.dataSources.push(ds);
      }
      const names = new Set(d.dataSources.flatMap((x) => x.queries.map((q) => q.name)));
      let name = t.name.replace(/\W/g, '_');
      for (let n = 2; names.has(name); n++) name = `${t.name.replace(/\W/g, '_')}_${n}`;
      ds.queries.push({ name, sql });
      const detail = d.bands.find((b) => b.type === 'detail');
      if (detail && !detail.dataSource) detail.dataSource = name;
    });
    useUi.getState().set({
      fields: { ...useUi.getState().fields, [t.name]: t.columns.map((c) => ({ name: c.name, dataType: c.arrowType })) },
    });
    notify(tt('conn.queryAdded', { name: t.name }), 'success');
  };

  const addProcedure = (schema: string, name: string) => {
    update((d) => {
      let ds = d.dataSources.find((x) => x.connectionRef === alias);
      if (!ds) {
        ds = { id: `ds_${alias}`.toLowerCase(), provider: profile.provider, connectionRef: alias, queries: [] };
        d.dataSources.push(ds);
      }
      const names = new Set(d.dataSources.flatMap((x) => x.queries.map((q) => q.name)));
      let qname = name.replace(/\W/g, '_');
      for (let n = 2; names.has(qname); n++) qname = `${name.replace(/\W/g, '_')}_${n}`;
      const procedure = schema && !['main', 'public'].includes(schema) ? `${schema}.${name}` : name;
      ds.queries.push({ name: qname, sql: '', kind: 'storedProcedure', procedure });
    });
    notify(tt('conn.procAdded', { name }), 'success');
  };

  const node = (key: string, label: React.ReactNode, children?: React.ReactNode, extra?: React.ReactNode) => (
    <div className="tree-node" key={key}>
      <div className="tree-label">
        {children ? (
          <button className="tree-toggle" onClick={() => setOpen((o) => ({ ...o, [key]: !o[key] }))}>{open[key] ? '▾' : '▸'}</button>
        ) : (
          <span className="tree-toggle" />
        )}
        {label}
        {extra}
      </div>
      {open[key] && children && <div className="tree-children">{children}</div>}
    </div>
  );

  const tableNode = (t: TableMetadata) =>
    node(
      `${t.schema}.${t.name}`,
      <span className="tree-text">{t.kind === 'VIEW' ? '◫' : '▦'} {t.name}</span>,
      t.columns.map((c) =>
        node(
          `${t.schema}.${t.name}.${c.name}`,
          <span className="tree-text">
            {c.isPrimaryKey ? '🔑' : c.isForeignKey ? '🔗' : '·'} {c.name} <small className="muted">{c.nativeType}</small>
          </span>,
        ),
      ),
      <span className="tree-actions">
        <button className="link" title={tt('conn.viewData')} onClick={() => showData(t)}>dados</button>
        <button className="link" title={tt('conn.addQueryTip')} onClick={() => addQuery(t)}>{tt('conn.addQuery')}</button>
      </span>,
    );

  return (
    <div className="tree">
      {tree.schemas.map((s) =>
        node(
          `schema:${s.name}`,
          <span className="tree-text">🗂 {s.name}</span>,
          <>
            {s.tables.length > 0 && node(`${s.name}:tables`, <span className="tree-text">Tabelas ({s.tables.length})</span>, s.tables.map(tableNode))}
            {s.views.length > 0 && node(`${s.name}:views`, <span className="tree-text">Views ({s.views.length})</span>, s.views.map(tableNode))}
            {s.procedures.length > 0 &&
              node(`${s.name}:procs`, <span className="tree-text">Procedures ({s.procedures.length})</span>,
                s.procedures.map((p) =>
                  node(`${s.name}:p:${p.name}`, <span className="tree-text">ƒ {p.name}</span>, undefined,
                    <span className="tree-actions">
                      <button className="link" title={tt('conn.addDatasetTip')} onClick={() => addProcedure(p.schema, p.name)}>{tt('conn.addDataset')}</button>
                    </span>)))}
          </>,
        ),
      )}
      {preview && (
        <Modal title={`${preview.title} · ${preview.data.rows.length} linha(s) em ${preview.data.elapsedMs} ms`} wide onClose={() => setPreview(undefined)}>
          <DataGrid columns={preview.data.columns} rows={preview.data.rows} />
        </Modal>
      )}
    </div>
  );
}

/** Gerenciador de conexões (aberto pela Ribbon ou pelo menu da Fonte de Dados). */
export function ConnectionsDialog({ onClose }: { onClose: () => void }) {
  return (
    <Modal title={tt('conn.title')} wide onClose={onClose} footer={<><span className="spacer" /><button onClick={onClose}>{tt('app.close')}</button></>}>
      <ConnectionsPanel />
    </Modal>
  );
}

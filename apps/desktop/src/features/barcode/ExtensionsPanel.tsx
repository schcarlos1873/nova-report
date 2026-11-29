// Painel de Extensões (mockup aprovado, fluxo 5; SRS RF-BC-EXT-06): lista, detalhes,
// ativar/desativar por estação, recarregar, validar pasta e diagnósticos.
import { useEffect, useState } from 'react';
import type { ExtensionInfo, ExtensionState, ExtensionValidationReport } from '../../domain/types';
import { Modal } from '../../components/ui';
import { api } from '../../infra/api';
import { dialogs } from '../../infra/dialogs';
import { useExtensions } from '../../state/barcodes';
import { useReport } from '../../state/reportStore';
import { useUi } from '../../state/uiStore';
import { t, useI18n, type MessageKey } from '../../i18n';

// funções (e não constantes): textos traduzidos no idioma atual a cada render
const STATE_STYLE: Record<ExtensionState, { key: MessageKey; cls: string; icon: string }> = {
  active: { key: 'ext.active', cls: 'on', icon: '●' },
  disabled: { key: 'ext.disabled', cls: 'off', icon: '○' },
  blocked: { key: 'ext.blocked', cls: 'bad', icon: '⊘' },
  error: { key: 'ext.error', cls: 'bad', icon: '✖' },
  shadowed: { key: 'ext.shadowed', cls: 'off', icon: '◌' },
};
const stateOf = (s: ExtensionState) => ({ ...STATE_STYLE[s], label: t(STATE_STYLE[s].key) });
const ORIGIN_KEY: Record<ExtensionInfo['origin'], MessageKey> = {
  explicit: 'ext.originExplicit',
  project: 'ext.originProject',
  user: 'ext.originUser',
  builtin: 'ext.originBuiltin',
};
const originOf = (o: ExtensionInfo['origin']) => t(ORIGIN_KEY[o]);

export function ExtensionsPanel() {
  useI18n((s) => s.locale); // re-renderiza ao trocar o idioma
  const { snapshot, loading, error, load, reload, setEnabled, install } = useExtensions();
  const filePath = useReport((s) => s.filePath);
  const [sel, setSel] = useState<string>();
  const [filter, setFilter] = useState('');
  const [validation, setValidation] = useState<ExtensionValidationReport>();
  const close = () => useUi.getState().set({ showExtensions: false });

  useEffect(() => void (snapshot || load()), [snapshot, load]);
  const list = (snapshot?.extensions ?? []).filter((e) =>
    [e.id, e.displayName, e.publisher].some((t) => t.toLowerCase().includes(filter.toLowerCase())),
  );
  const key = (e: ExtensionInfo) => `${e.id}@${e.version}@${e.location}`;
  const current = validation?.extension ?? list.find((e) => key(e) === sel) ?? list[0];

  const toggle = async (e: ExtensionInfo) => {
    try {
      await setEnabled(e.id, e.state !== 'active');
      useUi.getState().notify(t(e.state === 'active' ? 'ext.disabledToast' : 'ext.enabledToast', { name: e.displayName }));
    } catch (err) {
      useUi.getState().notify((err as Error).message, 'error');
    }
  };
  const doInstall = async (zip: boolean) => {
    const path = zip ? await dialogs.pickFile(['zip']) : await dialogs.pickFolder();
    if (!path) return;
    try {
      const r = await install(path);
      const name = r.validation.extension.displayName;
      const version = r.validation.extension.version;
      if (r.installed) {
        useUi.getState().notify(t(r.replaced ? 'ext.updated' : 'ext.installed2', { name, version }), 'success');
        setValidation(undefined);
        setSel(`${r.validation.extension.id}@${version}@${r.path}`);
      } else {
        useUi.getState().notify(t('ext.notInstalled'), 'error');
        setValidation(r.validation);
      }
    } catch (e) {
      useUi.getState().notify((e as Error).message, 'error');
    }
  };
  const validateFolder = async () => {
    const dir = await dialogs.pickFolder();
    if (!dir) return;
    setValidation(await api.validateExtension(dir));
  };

  return (
    <Modal
      title={t('ext.title')}
      wide
      onClose={close}
      footer={
        <>
          <span className="small muted ext-dirs">{t('ext.dirs', { dirs: (snapshot?.searchDirs ?? []).join(' → ') })}</span>
          <span className="spacer" />
          <button className="primary" onClick={close}>{t('app.close')}</button>
        </>
      }
    >
      <div className="row" style={{ marginBottom: 10 }}>
        <input type="search" placeholder={t('ext.filter')} aria-label={t('ext.filter')} value={filter} onChange={(e) => setFilter(e.target.value)} style={{ maxWidth: 260 }} />
        <span className="spacer" />
        <button disabled={loading} onClick={() => reload(filePath)}>{t('ext.reload')}</button>
        <button disabled={loading} onClick={() => doInstall(false)}>{t('ext.installFolder')}</button>
        <button disabled={loading} onClick={() => doInstall(true)}>{t('ext.installZip')}</button>
        <button onClick={validateFolder}>{t('ext.validateFolder')}</button>
      </div>
      {error && <p className="err">{error}</p>}
      {snapshot?.warnings.length ? (
        <ul className="ext-warn small">{snapshot.warnings.map((w) => <li key={w}>⚠ {w}</li>)}</ul>
      ) : null}
      <div className="ext-layout">
        <ul className="ext-list" role="listbox" aria-label={t('ext.installed')}>
          {list.map((e) => {
            const st = stateOf(e.state);
            return (
              <li
                key={key(e)}
                role="option"
                tabIndex={0}
                aria-selected={!validation && current && key(current) === key(e)}
                className="ext-item"
                onClick={() => (setValidation(undefined), setSel(key(e)))}
                onKeyDown={(ev) => (ev.key === 'Enter' || ev.key === ' ') && (ev.preventDefault(), setValidation(undefined), setSel(key(e)))}
              >
                <span className="ext-logo" aria-hidden>{e.kind === 'font-pack' || e.kind === 'font-encoder' ? 'Aa' : '|||'}</span>
                <span className="ext-name">
                  <b>{e.displayName}</b> <span className="small muted">{e.version}</span>
                  <br />
                  <span className="small muted">{e.id} · {originOf(e.origin)}</span>
                </span>
                <span className={`ext-state ${st.cls}`}>{st.icon} {st.label}</span>
              </li>
            );
          })}
          {!list.length && <li className="muted small" style={{ padding: 10 }}>{t('ext.none')}</li>}
        </ul>
        {current && <Details e={current} validation={validation} onToggle={toggle} />}
      </div>
    </Modal>
  );
}

function Details({ e, validation, onToggle }: { e: ExtensionInfo; validation?: ExtensionValidationReport; onToggle: (e: ExtensionInfo) => void }) {
  const st = stateOf(e.state);
  const errors = e.diagnostics.filter((d) => d.severity === 'error');
  const warnings = e.diagnostics.filter((d) => d.severity === 'warning');
  const canToggle = !validation && (e.state === 'active' || e.state === 'disabled');
  return (
    <div className="ext-detail">
      <div className="row" style={{ marginBottom: 8 }}>
        <h3 style={{ margin: 0 }}>{e.displayName || e.id}</h3>
        <span className={`ext-state ${st.cls}`}>{st.icon} {validation ? t(validation.valid ? 'ext.valid' : 'ext.invalid') : st.label}</span>
        <span className="spacer" />
        {canToggle && <button onClick={() => onToggle(e)}>{t(e.state === 'active' ? 'ext.disable' : 'ext.enable')}</button>}
      </div>
      {errors.length > 0 && (
        <div className="ext-diag" role="alert">
          {errors.map((d, i) => (
            <div key={i}>✖ {d.message}{d.file && <span className="mono"> [{d.file}]</span>}</div>
          ))}
        </div>
      )}
      {warnings.map((d, i) => (
        <p key={i} className="small" style={{ color: 'var(--warn)', margin: '4px 0' }}>⚠ {d.message}{d.file && ` [${d.file}]`}</p>
      ))}
      {e.description && <p>{e.description}</p>}
      <dl className="kv">
        <dt>{t('ext.id')}</dt><dd className="mono">{e.id}</dd>
        <dt>{t('ext.version')}</dt><dd>{e.version}</dd>
        <dt>{t('ext.publisher')}</dt><dd>{e.publisher}</dd>
        <dt>{t('ext.license')}</dt><dd><b>{e.license}</b></dd>
        <dt>{t('ext.kind')}</dt><dd className="mono">{e.kind}</dd>
        <dt>{t('ext.origin')}</dt><dd>{originOf(e.origin)} · <span className="mono">{e.location}</span></dd>
        <dt>{t('ext.integrity')}</dt><dd className="mono">{e.integrity ?? '—'}</dd>
        <dt>{t('ext.sandbox')}</dt><dd>{t('ext.sandboxDesc')}</dd>
      </dl>
      {e.symbologies.length > 0 && (
        <>
          <h4 className="sub">{t('ext.symbologies', { n: e.symbologies.length })}</h4>
          <table className="data-grid">
            <thead><tr><th>{t('ext.symbology')}</th><th>{t('ext.id2')}</th><th>{t('ext.standard')}</th></tr></thead>
            <tbody>
              {e.symbologies.map((s) => (
                <tr key={s.id}><td>{s.label}{s.experimental && ` ${t('bc.experimental')}`}</td><td className="mono">{s.id}</td><td>{s.standard ?? '—'}</td></tr>
              ))}
            </tbody>
          </table>
        </>
      )}
      {e.fonts.length > 0 && (
        <>
          <h4 className="sub">{t('ext.fonts')}</h4>
          <ul className="small">{e.fonts.map((f) => <li key={f.path}>{f.family} <span className="mono muted">{f.path}</span></li>)}</ul>
        </>
      )}
    </div>
  );
}

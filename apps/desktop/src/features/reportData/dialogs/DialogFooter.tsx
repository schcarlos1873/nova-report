import { t } from '../../../i18n';
/** Rodapé padrão dos diálogos: Ok grava e fecha, Cancelar só fecha. */
export function DialogFooter({ onOk, onCancel, error, okLabel }: { onOk: () => void; onCancel: () => void; error?: string; okLabel?: string }) {
  return (
    <>
      {error && <span className="err small">{error}</span>}
      <span className="spacer" />
      <button className="primary" disabled={!!error} onClick={onOk}>{okLabel ?? t('dlg.ok')}</button>
      <button onClick={onCancel}>{t('dlg.cancel')}</button>
    </>
  );
}

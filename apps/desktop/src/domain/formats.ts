import { t, type MessageKey } from '../i18n';

/** Formatos de exibição aceitos pela engine (`format` de expressões e colunas de tabela). */
export const FORMATS: { value: string; key: MessageKey }[] = [
  { value: '', key: 'format.none' },
  { value: 'currency:BRL', key: 'format.currencyBRL' },
  { value: 'currency:USD', key: 'format.currencyUSD' },
  { value: 'number:2', key: 'format.number2' },
  { value: 'number:0', key: 'format.number0' },
  { value: 'percent:1', key: 'format.percent' },
  { value: 'date:%d/%m/%Y', key: 'format.date' },
  { value: 'date:%d/%m/%Y %H:%M', key: 'format.dateTime' },
  { value: 'upper', key: 'format.upper' },
];

/** Opções de formato com rótulo no idioma atual. */
export const formatOptions = () => FORMATS.map((f) => ({ value: f.value, label: t(f.key) }));

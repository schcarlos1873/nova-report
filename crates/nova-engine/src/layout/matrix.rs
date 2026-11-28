//! Cálculo da região Matrix: agrupa o dataset por eixo (linhas × colunas), agrega cada medida
//! no escopo da interseção e projeta o resultado em uma tabela com cabeçalhos mesclados.
//!
//! Regras:
//! * a ordem dos membros vem da chave (números antes de textos; nulos sempre por último),
//!   nunca da ordem do banco;
//! * um total de grupo agrega o escopo do grupo pai (no grupo mais externo, o eixo inteiro);
//! * interseções sem registros exibem `emptyText`; valores não numéricos em agregações
//!   numéricas produzem `#ERRO` e aviso — nunca zero silencioso.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use nova_domain::report::{Align, MatrixAggregate, MatrixGroup, MatrixSpec, SortDirection};
use rhai::Dynamic;

use crate::expression::{FormulaEngine, dynamic_to_f64, dynamic_to_string, format};
use crate::render::TableCell;

/// Chave de agrupamento com ordem total determinística.
#[derive(Debug, Clone)]
enum Key {
    Num(f64),
    Text(String),
    Null,
}

impl Key {
    fn from_dynamic(v: &Dynamic) -> Self {
        if v.is_unit() {
            Key::Null
        } else if let Ok(i) = v.as_int() {
            Key::Num(i as f64)
        } else if let Ok(f) = v.as_float() {
            Key::Num(f)
        } else {
            Key::Text(dynamic_to_string(v))
        }
    }
    fn rank(&self) -> u8 {
        match self {
            Key::Num(_) => 0,
            Key::Text(_) => 1,
            Key::Null => 2,
        }
    }
}

impl Ord for Key {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Key::Num(a), Key::Num(b)) => a.total_cmp(b),
            (Key::Text(a), Key::Text(b)) => a.cmp(b),
            _ => self.rank().cmp(&other.rank()),
        }
    }
}
impl PartialOrd for Key {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Key {}

#[derive(Default)]
struct Node {
    display: String,
    children: BTreeMap<Key, Node>,
}

impl Node {
    fn insert(&mut self, path: &[(Key, String)]) {
        if let Some(((k, d), rest)) = path.split_first() {
            let child = self.children.entry(k.clone()).or_insert_with(|| Node { display: d.clone(), ..Default::default() });
            child.insert(rest);
        }
    }
}

/// Membro de um eixo: folha (caminho completo) ou total (caminho do escopo pai).
#[derive(Debug, Clone)]
struct Entry {
    path: Vec<Key>,
    labels: Vec<String>,
    total: bool,
}

fn flatten(node: &Node, groups: &[MatrixGroup], path: &mut Vec<Key>, labels: &mut Vec<String>, out: &mut Vec<Entry>) {
    let level = path.len();
    if level == groups.len() {
        out.push(Entry { path: path.clone(), labels: labels.clone(), total: false });
        return;
    }
    if node.children.is_empty() {
        return;
    }
    let mut members: Vec<(&Key, &Node)> = node.children.iter().filter(|(k, _)| !matches!(k, Key::Null)).collect();
    if groups[level].sort == SortDirection::Desc {
        members.reverse();
    }
    // nulos sempre por último, independentemente da direção
    members.extend(node.children.iter().filter(|(k, _)| matches!(k, Key::Null)));
    for (k, child) in members {
        path.push(k.clone());
        labels.push(child.display.clone());
        flatten(child, groups, path, labels, out);
        path.pop();
        labels.pop();
    }
    if groups[level].total {
        out.push(Entry { path: path.clone(), labels: labels.clone(), total: true });
    }
}

#[derive(Default, Clone)]
struct Acc {
    rows: usize,
    count: usize,
    sum: f64,
    min: Option<f64>,
    max: Option<f64>,
    distinct: BTreeSet<String>,
    error: bool,
}

impl Acc {
    fn push(&mut self, v: &Dynamic, agg: MatrixAggregate) {
        self.rows += 1;
        if v.is_unit() {
            return;
        }
        self.count += 1;
        match agg {
            MatrixAggregate::Count => {}
            MatrixAggregate::DistinctCount => {
                self.distinct.insert(format!("{v:?}"));
            }
            _ => match dynamic_to_f64(v) {
                Some(n) => {
                    self.sum += n;
                    self.min = Some(self.min.map_or(n, |m| m.min(n)));
                    self.max = Some(self.max.map_or(n, |m| m.max(n)));
                }
                None => self.error = true,
            },
        }
    }

    /// `Ok(None)`: interseção sem registros (ou só nulos numa agregação numérica).
    fn result(&self, agg: MatrixAggregate) -> Result<Option<f64>, ()> {
        if self.error {
            return Err(());
        }
        if self.rows == 0 {
            return Ok(None);
        }
        Ok(match agg {
            MatrixAggregate::Count => Some(self.count as f64),
            MatrixAggregate::DistinctCount => Some(self.distinct.len() as f64),
            _ if self.count == 0 => None,
            MatrixAggregate::Sum => Some(self.sum),
            MatrixAggregate::Avg => Some(self.sum / self.count as f64),
            MatrixAggregate::Min => self.min,
            MatrixAggregate::Max => self.max,
        })
    }
}

/// Resultado tabular pronto para virar `RenderedElement::Table`.
#[derive(Debug, Clone)]
pub(super) struct MatrixTable {
    pub columns_width_mm: Vec<f64>,
    pub headers: Vec<Vec<TableCell>>,
    pub rows: Vec<Vec<TableCell>>,
    pub warnings: Vec<String>,
}

pub(super) struct CellStyle {
    pub text_color: String,
}

/// Calcula a matriz sobre o dataset já carregado no `engine` (linhas `0..height`).
pub(super) fn build(engine: &mut FormulaEngine, spec: &MatrixSpec, height: usize, style: &CellStyle) -> Result<MatrixTable, String> {
    if spec.values.is_empty() {
        return Err("matriz sem valores".into());
    }
    let mut warnings = Vec::new();
    let nr = spec.row_groups.len();
    let nc = spec.column_groups.len();
    let nv = spec.values.len();

    // Passo único sobre os registros: chaves dos dois eixos e acumuladores por prefixo.
    let mut row_tree = Node::default();
    let mut col_tree = Node::default();
    let mut accs: BTreeMap<(Vec<Key>, Vec<Key>), Vec<Acc>> = BTreeMap::new();
    let mut value_errors = 0usize;
    let eval_path = |engine: &mut FormulaEngine, groups: &[MatrixGroup]| -> Result<Vec<(Key, String)>, String> {
        groups
            .iter()
            .map(|g| {
                let v = engine.eval(&g.expression).map_err(|e| format!("grupo '{}': {e}", g.name))?;
                let key = Key::from_dynamic(&v);
                let display = if matches!(key, Key::Null) { spec.null_label.clone() } else { dynamic_to_string(&v) };
                Ok((key, display))
            })
            .collect()
    };
    for r in 0..height {
        engine.set_row(Some(r));
        let rp = eval_path(engine, &spec.row_groups)?;
        let cp = eval_path(engine, &spec.column_groups)?;
        // `None` = erro de avaliação: a célula vira `#ERRO` (nunca zero).
        let vals: Vec<Option<Dynamic>> = spec
            .values
            .iter()
            .map(|v| match engine.eval(&v.expression) {
                Ok(d) => Some(d),
                Err(e) => {
                    if value_errors < 5 {
                        warnings.push(format!("valor '{}': {e}", v.caption));
                    }
                    value_errors += 1;
                    None
                }
            })
            .collect();
        row_tree.insert(&rp);
        col_tree.insert(&cp);
        let rk: Vec<Key> = rp.into_iter().map(|(k, _)| k).collect();
        let ck: Vec<Key> = cp.into_iter().map(|(k, _)| k).collect();
        for i in 0..=nr {
            for j in 0..=nc {
                let acc = accs.entry((rk[..i].to_vec(), ck[..j].to_vec())).or_insert_with(|| vec![Acc::default(); nv]);
                for (k, v) in vals.iter().enumerate() {
                    match v {
                        Some(v) => acc[k].push(v, spec.values[k].aggregate),
                        None => {
                            acc[k].rows += 1;
                            acc[k].error = true;
                        }
                    }
                }
            }
        }
    }

    let mut row_entries = Vec::new();
    flatten(&row_tree, &spec.row_groups, &mut vec![], &mut vec![], &mut row_entries);
    let mut col_entries = Vec::new();
    flatten(&col_tree, &spec.column_groups, &mut vec![], &mut vec![], &mut col_entries);
    if height == 0 {
        row_entries.clear();
        col_entries.clear();
        if nc == 0 {
            col_entries.push(Entry { path: vec![], labels: vec![], total: false });
        }
    }

    let max_entries = (spec.max_columns / nv).max(1);
    if col_entries.len() > max_entries {
        warnings.push(format!(
            "matriz limitada a {} de {} colunas dinâmicas (maxColumns = {})",
            max_entries * nv,
            col_entries.len() * nv,
            spec.max_columns
        ));
        col_entries.truncate(max_entries);
    }

    let cell = |text: String, colspan: usize, rowspan: usize, align: Align, bold: bool, bg: Option<&str>| TableCell {
        text,
        colspan,
        rowspan,
        align: super::processor::align_str(align).into(),
        bold,
        bg_color_hex: bg.map(String::from),
        text_color_hex: style.text_color.clone(),
    };
    let hdr = Some(spec.header_background.as_str());
    let tot = Some(spec.total_background.as_str());

    // Cabeçalho: um nível por grupo de coluna + linha de medidas (se necessária).
    let measure_row = nv > 1 || nc == 0;
    let header_rows = nc + usize::from(measure_row);
    let mut headers: Vec<Vec<TableCell>> = vec![Vec::new(); header_rows];
    if nr > 0 {
        let labels_row = header_rows - 1;
        if header_rows > 1 {
            headers[0].push(cell(spec.corner_text.clone().unwrap_or_default(), nr, header_rows - 1, Align::Left, true, hdr));
        }
        for g in &spec.row_groups {
            headers[labels_row].push(cell(g.display_label().to_string(), 1, 1, Align::Left, true, hdr));
        }
    }
    for (l, header) in headers.iter_mut().enumerate().take(nc) {
        let mut i = 0;
        while i < col_entries.len() {
            let e = &col_entries[i];
            if e.path.len() > l {
                let mut j = i + 1;
                while j < col_entries.len() && col_entries[j].path.len() > l && col_entries[j].path[..=l] == e.path[..=l] {
                    j += 1;
                }
                header.push(cell(e.labels[l].clone(), (j - i) * nv, 1, Align::Center, true, hdr));
                i = j;
            } else {
                if e.path.len() == l && e.total {
                    let label = spec.column_groups[l].display_total_label().to_string();
                    header.push(cell(label, nv, nc - l, Align::Center, true, tot));
                }
                i += 1;
            }
        }
    }
    if measure_row {
        let row = headers.last_mut().expect("linha de medidas");
        for e in &col_entries {
            for v in &spec.values {
                row.push(cell(v.caption.clone(), 1, 1, Align::Center, true, if e.total { tot } else { hdr }));
            }
        }
    }

    // Corpo.
    let mut rows = Vec::with_capacity(row_entries.len());
    let mut cell_errors = 0usize;
    for (i, e) in row_entries.iter().enumerate() {
        let mut row = Vec::new();
        for l in 0..nr {
            if e.path.len() > l {
                let starts = i == 0 || {
                    let p = &row_entries[i - 1];
                    p.path.len() <= l || p.path[..=l] != e.path[..=l]
                };
                if starts {
                    let span = row_entries[i..]
                        .iter()
                        .take_while(|x| x.path.len() > l && x.path[..=l] == e.path[..=l])
                        .count();
                    row.push(cell(e.labels[l].clone(), 1, span, Align::Left, false, hdr));
                }
            } else {
                if e.total {
                    let label = spec.row_groups[l].display_total_label().to_string();
                    row.push(cell(label, nr - l, 1, Align::Left, true, tot));
                }
                break;
            }
        }
        for ce in &col_entries {
            let acc = accs.get(&(e.path.clone(), ce.path.clone()));
            let is_total = e.total || ce.total;
            for (k, v) in spec.values.iter().enumerate() {
                let text = match acc.map(|a| a[k].result(v.aggregate)) {
                    None | Some(Ok(None)) => spec.empty_text.clone(),
                    Some(Ok(Some(n))) => {
                        let plain = if matches!(v.aggregate, MatrixAggregate::Count | MatrixAggregate::DistinctCount) {
                            format!("{}", n as i64)
                        } else {
                            format::plain_float(n)
                        };
                        match v.format.as_deref() {
                            Some(s) if !s.trim().is_empty() => format::apply_spec(&plain, Some(n), s),
                            _ => plain,
                        }
                    }
                    Some(Err(())) => {
                        cell_errors += 1;
                        "#ERRO".into()
                    }
                };
                row.push(cell(text, 1, 1, v.align, is_total, if is_total { tot } else { None }));
            }
        }
        rows.push(row);
    }
    if cell_errors > 0 && value_errors == 0 {
        warnings.push(format!("{cell_errors} célula(s) da matriz com valores não numéricos para a agregação"));
    }
    if height == 0 {
        let span = nr + col_entries.len() * nv;
        let text = if spec.empty_text.is_empty() { "Sem dados".to_string() } else { spec.empty_text.clone() };
        rows.push(vec![cell(text, span.max(1), 1, Align::Center, false, None)]);
    }

    let mut columns_width_mm = vec![spec.row_header_width; nr];
    for _ in &col_entries {
        columns_width_mm.extend(spec.values.iter().map(|v| v.width));
    }
    if columns_width_mm.is_empty() {
        columns_width_mm.push(spec.row_header_width);
    }
    Ok(MatrixTable { columns_width_mm, headers, rows, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_sort_numbers_then_text_then_nulls() {
        let mut v = vec![Key::Null, Key::Text("b".into()), Key::Num(10.0), Key::Text("a".into()), Key::Num(2.0)];
        v.sort();
        assert_eq!(v, vec![Key::Num(2.0), Key::Num(10.0), Key::Text("a".into()), Key::Text("b".into()), Key::Null]);
    }

    #[test]
    fn acc_distinguishes_empty_from_zero_and_errors() {
        let mut a = Acc::default();
        assert_eq!(a.result(MatrixAggregate::Sum), Ok(None));
        a.push(&Dynamic::UNIT, MatrixAggregate::Sum);
        assert_eq!(a.result(MatrixAggregate::Sum), Ok(None));
        assert_eq!(a.result(MatrixAggregate::Count), Ok(Some(0.0)));
        a.push(&Dynamic::from(3_i64), MatrixAggregate::Sum);
        a.push(&Dynamic::from(1.5_f64), MatrixAggregate::Sum);
        assert_eq!(a.result(MatrixAggregate::Sum), Ok(Some(4.5)));
        a.push(&Dynamic::from(rhai::ImmutableString::from("abc")), MatrixAggregate::Sum);
        assert_eq!(a.result(MatrixAggregate::Sum), Err(()));
    }
}

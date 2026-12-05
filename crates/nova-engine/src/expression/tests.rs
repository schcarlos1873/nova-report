use std::collections::HashMap;

use nova_domain::ParamValue;

use super::*;
use crate::data::{CellValue, ColumnKind, DataFrameBuilder};

fn sample() -> DataFrame {
    let mut b = DataFrameBuilder::new(vec![
        ("cliente".into(), ColumnKind::Text),
        ("valor".into(), ColumnKind::Float),
        ("qtd".into(), ColumnKind::Int),
    ]);
    b.push_row(vec![CellValue::Text("Ana".into()), CellValue::Float(10.5), CellValue::Int(1)]);
    b.push_row(vec![CellValue::Text("Bruno".into()), CellValue::Float(20.0), CellValue::Int(2)]);
    b.push_row(vec![CellValue::Text("Ana".into()), CellValue::Float(-5.0), CellValue::Int(3)]);
    b.finish().unwrap()
}

fn engine() -> FormulaEngine {
    let mut params = HashMap::new();
    params.insert("minimo".into(), ParamValue::Float(0.0));
    let mut e = FormulaEngine::new(&params, "Teste");
    e.set_dataset(Some(sample()));
    e
}

#[test]
fn fields_and_spec_format_namespace() {
    let mut e = engine();
    e.set_row(Some(0));
    assert_eq!(e.eval_string("Fields.cliente").unwrap(), "Ana");
    assert_eq!(e.eval_string("Format.currency(Fields.valor, 'BRL')").unwrap(), "R$ 10,50");
    assert_eq!(e.eval_string("Fields.qtd * 2.5").unwrap(), "2.5");
}

#[test]
fn aggregates_follow_current_range() {
    let mut e = engine();
    assert_eq!(e.eval_string("SUM(\"valor\")").unwrap(), "25.5");
    assert_eq!(e.eval_string("Group.Sum_valor").unwrap(), "25.5");
    e.set_range(1, 2);
    assert_eq!(e.eval_string("SUM(\"valor\")").unwrap(), "15");
    assert_eq!(e.eval_string("COUNT()").unwrap(), "2");
    assert_eq!(e.eval_string("DISTINCT_COUNT(\"cliente\")").unwrap(), "2");
    e.set_row(Some(1));
    assert_eq!(e.eval_string("RUNNING_SUM(\"valor\")").unwrap(), "20");
    assert_eq!(e.eval_string("RECORD_NUMBER()").unwrap(), "1");
}

#[test]
fn min_max_handle_numbers_and_dates() {
    let d = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
    let dt = |s: &str| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap();
    let mut b = DataFrameBuilder::new(vec![
        ("inicio".into(), ColumnKind::DateTime),
        ("dia".into(), ColumnKind::Date),
        ("peso".into(), ColumnKind::Float),
    ]);
    b.push_row(vec![CellValue::DateTime(dt("2026-10-02 08:30:00")), CellValue::Date(d("2026-10-02")), CellValue::Float(3.0)]);
    b.push_row(vec![CellValue::DateTime(dt("2026-10-01 22:15:00")), CellValue::Null, CellValue::Float(-1.5)]);
    b.push_row(vec![CellValue::DateTime(dt("2026-10-04 06:00:00")), CellValue::Date(d("2026-10-03")), CellValue::Float(7.0)]);
    let mut e = FormulaEngine::new(&HashMap::new(), "Teste");
    e.set_dataset(Some(b.finish().unwrap()));

    assert_eq!(e.eval_string("MIN(\"peso\")").unwrap(), "-1.5");
    assert_eq!(e.eval_string("MAX(\"peso\")").unwrap(), "7");
    assert_eq!(e.eval_string("MIN(\"inicio\")").unwrap(), "2026-10-01 22:15:00");
    assert_eq!(e.eval_string("MAX(\"inicio\")").unwrap(), "2026-10-04 06:00:00");
    assert_eq!(e.eval_string("MIN(\"dia\")").unwrap(), "2026-10-02");
    assert_eq!(e.eval_string("FORMAT_DATE(MAX(\"inicio\"), \"%d/%m/%Y %H:%M\")").unwrap(), "04/10/2026 06:00");
    e.set_range(0, 2);
    assert_eq!(e.eval_string("MAX(\"inicio\")").unwrap(), "2026-10-02 08:30:00");
}

#[test]
fn conditionals_params_and_sandbox() {
    let mut e = engine();
    e.set_row(Some(2));
    assert_eq!(e.eval_string("IIF(Fields.valor < Params.minimo, \"#DC2626\", \"#000000\")").unwrap(), "#DC2626");
    assert!(!e.eval_bool("Fields.valor > 0").unwrap());
    // loop infinito é interrompido pelo limite de operações
    assert!(e.eval("loop { }").is_err());
    assert!(e.check("1 +").is_err());
}

#[test]
fn preprocess_single_quotes() {
    assert_eq!(preprocess("f('BRL', \"it's\")"), "f(\"BRL\", \"it's\")");
    assert_eq!(preprocess("'d''x'"), "\"d'x\"");
}

#[test]
fn multi_value_params_are_arrays() {
    let params = HashMap::from([
        ("maq".to_string(), ParamValue::List(vec![ParamValue::Text("M1".into()), ParamValue::Text("M2".into())])),
        ("vazio".to_string(), ParamValue::List(vec![])),
    ]);
    let mut e = FormulaEngine::new(&params, "Teste");
    assert_eq!(e.eval_string("JOIN(Params.maq, \", \")").unwrap(), "M1, M2");
    assert_eq!(e.eval_string("Params.maq.len()").unwrap(), "2");
    assert_eq!(e.eval_string("CONTAINS(Params.maq, \"M2\")").unwrap(), "true");
    assert_eq!(e.eval_string("JOIN(Params.vazio, \", \")").unwrap(), "");
}

#[test]
fn param_labels_follow_params_shape() {
    let params = HashMap::from([
        ("fab".to_string(), ParamValue::List(vec![ParamValue::Int(1), ParamValue::Int(2)])),
        ("turno".to_string(), ParamValue::Int(3)),
        ("obs".to_string(), ParamValue::Text("livre".into())),
    ]);
    let mut e = FormulaEngine::new(&params, "Teste");
    e.set_param_labels(&HashMap::from([
        ("fab".to_string(), ParamValue::List(vec![ParamValue::Text("Norte".into()), ParamValue::Text("Sul".into())])),
        ("turno".to_string(), ParamValue::Text("Noite".into())),
    ]));
    assert_eq!(e.eval_string("JOIN(ParamLabels.fab, \", \")").unwrap(), "Norte, Sul");
    assert_eq!(e.eval_string("ParamLabels.turno").unwrap(), "Noite");
    assert_eq!(e.eval_string("Params.turno.Label").unwrap(), "Noite");
    assert_eq!(e.eval_string("JOIN(Params.fab.Label, '/')").unwrap(), "Norte/Sul");
    // sem lista de valores, o rótulo é o próprio valor
    assert_eq!(e.eval_string("ParamLabels.obs").unwrap(), "livre");
    assert_eq!(e.eval_string("Params.turno").unwrap(), "3");
}

#[test]
fn preprocess_param_label_alias() {
    assert_eq!(preprocess("Params.fab.Label"), "ParamLabels.fab");
    assert_eq!(preprocess("JOIN(Params.fab.Label, ', ')"), "JOIN(ParamLabels.fab, \", \")");
    // dentro de strings e em nomes parecidos, nada muda
    assert_eq!(preprocess("'Params.fab.Label'"), "\"Params.fab.Label\"");
    assert_eq!(preprocess("\"a\\\"Params.x.Label\""), "\"a\\\"Params.x.Label\"");
    assert_eq!(preprocess("Params.fab.Labels"), "Params.fab.Labels");
    assert_eq!(preprocess("MyParams.fab.Label"), "MyParams.fab.Label");
}

#[test]
fn report_info_and_user_name() {
    let mut e = FormulaEngine::new(&HashMap::new(), "Teste");
    e.set_report_info("FileName", "vendas.nrep");
    assert_eq!(e.eval_string("Report.FileName").unwrap(), "vendas.nrep");
    assert_eq!(e.eval_string("Report.Author").unwrap(), "");
    assert_eq!(e.eval_string("Report.ExecutionTime").unwrap().len(), 19);
    assert!(e.eval("USER_NAME()").is_ok());
}

#[test]
fn equality_semantics_used_by_the_chart_filter_index() {
    // O índice do filtro `Fields.x == Parent.y` precisa reproduzir o `==` do Rhai.
    let mut e = engine();
    e.set_row(Some(0));
    for (expr, expected) in [("1 == 1.0", true), ("1 == \"1\"", false), ("Fields.nao_existe == ()", true), ("Fields.qtd == 1.0", true), ("Parent.x == ()", true)] {
        assert_eq!(e.eval_bool(expr).unwrap(), expected, "{expr}");
    }
    assert_eq!(e.equality_key("qtd"), Some("n:1".into()));
    assert_eq!(e.equality_key("cliente"), Some("s:Ana".into()));
    assert_eq!(e.equality_key("nao_existe"), Some("u".into()));
    e.set_row(Some(1));
    assert_eq!(e.equality_key("valor"), Some("n:20".into()), "20.0 e 20 têm a mesma chave");
}

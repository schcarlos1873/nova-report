//! Caso de uso: ciclo de vida de documentos `.nrep`.

use std::path::Path;
use std::sync::Arc;

use nova_domain::ParamValue;
use nova_domain::barcode::{EncodeErrorCode, EncodeRequest};
use nova_domain::ports::{BarcodeEncoder, ReportRepository};
use nova_domain::report::{ReportDefinition, ValidationIssue};
use nova_engine::expression::FormulaEngine;

use crate::AppResult;

#[derive(Clone)]
pub struct DocumentService {
    repository: Arc<dyn ReportRepository>,
    barcodes: Option<Arc<dyn BarcodeEncoder>>,
}

impl DocumentService {
    pub fn new(repository: Arc<dyn ReportRepository>) -> Self {
        Self { repository, barcodes: None }
    }

    /// Com codificador: valida simbologia existente e valores fixos em tempo de design (RF-BC-VAL-01/03).
    pub fn with_barcodes(mut self, encoder: Arc<dyn BarcodeEncoder>) -> Self {
        self.barcodes = Some(encoder);
        self
    }

    pub fn new_report(&self, title: &str) -> ReportDefinition {
        ReportDefinition::new_blank(title)
    }

    pub fn open(&self, path: &Path) -> AppResult<(ReportDefinition, Vec<ValidationIssue>)> {
        let mut def = self.repository.load(path)?;
        def.source_path = Some(path.to_path_buf());
        let issues = self.validate(&def);
        Ok((def, issues))
    }

    /// Salva sempre em JSON canônico. Erros de validação não impedem salvar (rascunhos).
    pub fn save(&self, path: &Path, def: &ReportDefinition) -> AppResult<Vec<ValidationIssue>> {
        self.repository.save(path, def)?;
        Ok(self.validate(def))
    }

    /// Regras do domínio + sintaxe de todas as expressões.
    pub fn validate(&self, def: &ReportDefinition) -> Vec<ValidationIssue> {
        use nova_domain::report::{ElementKind, Severity};
        let mut issues = def.validate();
        let mut barcode_checks = Vec::new();
        let engine = FormulaEngine::new(&std::collections::HashMap::<String, ParamValue>::new(), "");
        let mut check = |path: String, expr: &str| {
            if let Err(e) = engine.check(expr) {
                issues.push(ValidationIssue { severity: Severity::Error, path, message: e.to_string(), code: None, params: Default::default() });
            }
        };
        for g in &def.groups {
            check(format!("groups[{}]", g.name), &g.expression);
        }
        for b in &def.bands {
            if let Some(v) = &b.visible {
                check(format!("bands[{}].visible", b.id), v);
            }
            for el in &b.elements {
                let p = format!("bands[{}].elements[{}]", b.id, el.id);
                for expr in [&el.visible, &el.color_expression, &el.background_expression].into_iter().flatten() {
                    check(p.clone(), expr);
                }
                match &el.kind {
                    ElementKind::Expression { expression, .. } => check(p.clone(), expression),
                    ElementKind::Chart(c) if !c.row_filter.trim().is_empty() => check(format!("{p}.rowFilter"), &c.row_filter),
                    ElementKind::Table(t) => {
                        for c in &t.columns {
                            check(format!("{p}.columns[{}]", c.header), &c.expression);
                            if let Some(f) = &c.footer {
                                check(format!("{p}.columns[{}].footer", c.header), f);
                            }
                        }
                    }
                    ElementKind::Matrix(m) => {
                        for (sub, expr) in m.expressions() {
                            if !expr.trim().is_empty() {
                                check(format!("{p}.{sub}"), expr);
                            }
                        }
                    }
                    ElementKind::Barcode(bc) => {
                        for (sub, expr) in bc.expressions() {
                            check(format!("{p}.{sub}"), expr);
                        }
                        barcode_checks.push((p.clone(), bc.clone()));
                    }
                    _ => {}
                }
            }
        }
        issues.extend(self.validate_barcodes(&barcode_checks));
        issues
    }

    /// Simbologia ausente vira aviso (o relatório abre com placeholder, RF-BC-MISS-01);
    /// valor fixo que o motor recusa vira erro com a mensagem e a posição do motor.
    fn validate_barcodes(&self, items: &[(String, nova_domain::report::BarcodeSpec)]) -> Vec<ValidationIssue> {
        use nova_domain::report::{Severity, ValueKind};
        let mut out = Vec::new();
        let Some(encoder) = &self.barcodes else { return out };
        let available = encoder.symbologies();
        for (path, bc) in items {
            let sym = &bc.symbology;
            if !available.iter().any(|d| d.extension == sym.extension && d.id == sym.id) {
                out.push(ValidationIssue {
                    severity: Severity::Warning,
                    path: path.clone(),
                    message: format!("simbologia `{}` da extensão `{}` indisponível: será exibido um placeholder", sym.id, sym.extension),
                    code: Some("barcodeUnavailable".into()),
                    params: [("id".to_string(), sym.id.clone()), ("extension".to_string(), sym.extension.clone())].into(),
                });
                continue;
            }
            if bc.value_kind != ValueKind::Text || bc.value.is_empty() {
                continue;
            }
            let req = EncodeRequest {
                extension: sym.extension.clone(),
                symbology: sym.id.clone(),
                data: bc.value.as_bytes().to_vec(),
                options: bc.options.clone(),
            };
            if let Err(e) = encoder.encode(&req) {
                let severity = if e.code == EncodeErrorCode::ExtensionUnavailable { Severity::Warning } else { Severity::Error };
                out.push(ValidationIssue {
                    severity,
                    path: format!("{path}.value"),
                    message: e.to_string(),
                    code: Some("barcodeEncode".into()),
                    params: [("code".to_string(), e.code.as_str().to_string()), ("message".to_string(), e.message.clone())].into(),
                });
            }
        }
        out
    }

    pub fn check_expression(&self, expr: &str) -> Result<(), String> {
        FormulaEngine::new(&Default::default(), "").check(expr).map_err(|e| e.to_string())
    }
}

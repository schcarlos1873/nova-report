//! Renderização: modelo intermediário avaliado → código Typst → documento paginado.

mod compiler;
mod model;
mod transpiler;
mod world;

pub use compiler::{CompiledReport, ReportCompiler};
pub use model::{BarcodeShape, BarcodeText, PageConfig, RenderedBand, RenderedElement, RenderedReport, TableCell};
pub use transpiler::TypstTranspiler;
#[cfg(test)]
pub(crate) use transpiler::FALLBACK_FONTS;
pub use world::{ExtraFont, FontFamilyEntry, FontLibrary, InMemoryReportWorld};

//! `World` do Typst totalmente em memória: fonte principal + assets virtuais + fontes.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_kit::fonts::FontStore;

static LIBRARY: LazyLock<LazyHash<Library>> = LazyLock::new(|| LazyHash::new(Library::default()));

/// Fonte adicional já lida do disco: pastas `fonts/` (projeto/usuário) ou extensões.
#[derive(Debug, Clone)]
pub struct ExtraFont {
    /// Origem mostrada no seletor (ex.: `"projeto"`, `"extensão nova.barcode-fonts"`).
    pub origin: String,
    /// Caminho ou nome do arquivo, para mensagens.
    pub name: String,
    pub data: Vec<u8>,
}

/// Família disponível e de onde veio (seletor de fontes do designer).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct FontFamilyEntry {
    pub family: String,
    pub origin: String,
}

/// Catálogo de fontes carregado uma única vez e compartilhado entre compilações.
pub struct FontLibrary {
    store: FontStore,
    catalog: Vec<FontFamilyEntry>,
    warnings: Vec<String>,
}

const ORIGIN_EMBEDDED: &str = "embutida";
const ORIGIN_SYSTEM: &str = "sistema";

impl FontLibrary {
    /// Fontes embutidas (Libertinus, New Computer Modern, DejaVu Sans Mono) e,
    /// opcionalmente, as fontes do sistema operacional.
    pub fn load(include_system: bool) -> Self {
        Self::load_with(include_system, Vec::new())
    }

    /// Como [`FontLibrary::load`], mais fontes de `fonts/` e de extensões (RF-BC-FNT-01).
    ///
    /// Ordem no catálogo: embutidas → adicionais (na ordem recebida) → sistema. Uma fonte
    /// adicional com a mesma família e variante de uma já carregada é ignorada com aviso;
    /// arquivos que não são fontes também viram aviso, nunca erro.
    pub fn load_with(include_system: bool, extra: Vec<ExtraFont>) -> Self {
        let mut store = FontStore::new();
        let mut catalog = Vec::new();
        let mut warnings = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let key = |info: &typst::text::FontInfo| (info.family.to_lowercase(), format!("{:?}", info.variant));

        for (font, info) in typst_kit::fonts::embedded() {
            seen.insert(key(&info));
            catalog.push(FontFamilyEntry { family: info.family.clone(), origin: ORIGIN_EMBEDDED.into() });
            store.push((font, info));
        }
        for f in extra {
            let fonts: Vec<Font> = Font::iter(Bytes::new(f.data)).collect();
            if fonts.is_empty() {
                warnings.push(format!("{} ({}): arquivo ignorado, não é uma fonte TTF/OTF válida", f.name, f.origin));
            }
            for font in fonts {
                let info = font.info().clone();
                if !seen.insert(key(&info)) {
                    warnings.push(format!(
                        "{} ({}): fonte duplicada ignorada, \"{}\" {:?} já foi carregada",
                        f.name, f.origin, info.family, info.variant
                    ));
                    continue;
                }
                catalog.push(FontFamilyEntry { family: info.family.clone(), origin: f.origin.clone() });
                store.push((font, info));
            }
        }
        if include_system {
            for (path, info) in typst_kit::fonts::system() {
                catalog.push(FontFamilyEntry { family: info.family.clone(), origin: ORIGIN_SYSTEM.into() });
                store.push((path, info));
            }
        }
        // uma linha por família, mantendo a origem de maior precedência
        let mut families = std::collections::HashSet::new();
        catalog.retain(|e| families.insert(e.family.to_lowercase()));
        catalog.sort_by(|a, b| a.family.to_lowercase().cmp(&b.family.to_lowercase()));
        Self { store, catalog, warnings }
    }

    /// Família e origem de cada fonte disponível, em ordem alfabética.
    pub fn catalog(&self) -> &[FontFamilyEntry] {
        &self.catalog
    }

    /// Avisos da carga (fontes duplicadas ou inválidas).
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    pub fn len(&self) -> usize {
        self.store.book().families().count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Famílias disponíveis (para o seletor de fontes do designer).
    pub fn families(&self) -> Vec<String> {
        let mut v: Vec<String> = self.store.book().families().map(|(name, _)| name.to_string()).collect();
        v.sort();
        v.dedup();
        v
    }
}

pub struct InMemoryReportWorld {
    fonts: Arc<FontLibrary>,
    main_id: FileId,
    main: Source,
    assets: HashMap<FileId, Bytes>,
}

fn file_id(path: &str) -> FileId {
    let vpath = VirtualPath::new(path).unwrap_or_else(|_| VirtualPath::new("/invalid").expect("caminho fixo válido"));
    FileId::new(RootedPath::new(VirtualRoot::Project, vpath))
}

impl InMemoryReportWorld {
    pub fn new(source: String, assets: impl IntoIterator<Item = (String, Vec<u8>)>, fonts: Arc<FontLibrary>) -> Self {
        let main_id = file_id("/main.typ");
        let assets = assets.into_iter().map(|(path, data)| (file_id(&path), Bytes::new(data))).collect();
        Self { fonts, main_id, main: Source::new(main_id, source), assets }
    }
}

impl World for InMemoryReportWorld {
    fn library(&self) -> &LazyHash<Library> {
        &LIBRARY
    }

    fn book(&self) -> &LazyHash<FontBook> {
        self.fonts.store.book()
    }

    fn main(&self) -> FileId {
        self.main_id
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main_id { Ok(self.main.clone()) } else { Err(FileError::NotSource) }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if id == self.main_id {
            return Ok(Bytes::from_string(self.main.text().to_string()));
        }
        self.assets
            .get(&id)
            .cloned()
            .ok_or_else(|| FileError::NotFound(std::path::PathBuf::from(id.vpath().get_without_slash())))
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.store.font(index)
    }

    fn today(&self, _offset: Option<typst::foundations::Duration>) -> Option<Datetime> {
        use chrono::Datelike;
        let now = chrono::Local::now();
        Datetime::from_ymd(now.year(), now.month() as u8, now.day() as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn embedded_bytes(family: &str) -> Vec<u8> {
        typst_assets::fonts()
            .find(|data| Font::iter(Bytes::new(data.to_vec())).any(|f| f.info().family == family))
            .expect("fonte embutida presente")
            .to_vec()
    }

    #[test]
    fn extra_fonts_are_deduplicated_and_invalid_files_warned() {
        let dejavu = embedded_bytes("DejaVu Sans Mono");
        let lib = FontLibrary::load_with(
            false,
            vec![
                ExtraFont { origin: "projeto".into(), name: "fonts/DejaVuSansMono.ttf".into(), data: dejavu },
                ExtraFont { origin: "usuário".into(), name: "fonts/leia.ttf".into(), data: b"nao sou fonte".to_vec() },
            ],
        );
        assert_eq!(lib.warnings().len(), 2, "{:?}", lib.warnings());
        assert!(lib.warnings()[0].contains("duplicada"));
        assert!(lib.warnings()[1].contains("não é uma fonte"));
        let base = FontLibrary::load(false);
        assert_eq!(lib.len(), base.len(), "a duplicada não cria família nova");
        let entry = lib.catalog().iter().find(|e| e.family == "DejaVu Sans Mono").unwrap();
        assert_eq!(entry.origin, "embutida", "a origem de maior precedência fica no catálogo");
    }

    #[test]
    fn extra_font_appears_with_its_origin_and_compiles() {
        // a mesma fonte embutida, com o nome de família alterado, simula uma fonte de `fonts/`
        let mut data = embedded_bytes("DejaVu Sans Mono");
        let needle = b"DejaVu Sans Mono";
        let replacement = b"NovaTeste Mono!!"; // mesmo tamanho: o arquivo continua válido
        let mut n = 0;
        let mut i = 0;
        while i + needle.len() <= data.len() {
            if &data[i..i + needle.len()] == needle {
                data[i..i + needle.len()].copy_from_slice(replacement);
                n += 1;
            }
            i += 1;
        }
        assert!(n > 0);
        let lib = Arc::new(FontLibrary::load_with(
            false,
            vec![ExtraFont { origin: "projeto".into(), name: "fonts/NovaTeste.ttf".into(), data }],
        ));
        let entry = lib.catalog().iter().find(|e| e.origin == "projeto");
        // a família vem da tabela `name`; o texto ASCII substituído é a família legível
        let entry = entry.expect("fonte do projeto no catálogo").clone();
        assert!(lib.families().contains(&entry.family), "{entry:?}");

        let world = InMemoryReportWorld::new(
            format!("#set text(font: \"{}\")\nOlá", entry.family),
            Vec::<(String, Vec<u8>)>::new(),
            lib,
        );
        let doc = typst::compile::<typst_layout::PagedDocument>(&world);
        assert!(doc.warnings.is_empty(), "{:?}", doc.warnings);
        let doc = doc.output.expect("compila com a fonte do projeto");
        fn families(frame: &typst::layout::Frame, out: &mut Vec<String>) {
            for (_, item) in frame.items() {
                match item {
                    typst::layout::FrameItem::Text(t) => out.push(t.font.info().family.clone()),
                    typst::layout::FrameItem::Group(g) => families(&g.frame, out),
                    _ => {}
                }
            }
        }
        let mut used = Vec::new();
        families(&doc.pages()[0].frame, &mut used);
        assert_eq!(used, vec![entry.family.clone()], "o texto foi composto com a fonte do projeto");
        // e o PDF é gerado com ela (subconjunto embutido pelo typst-pdf)
        assert!(typst_pdf::pdf(&doc, &typst_pdf::PdfOptions::default()).is_ok());
    }
}

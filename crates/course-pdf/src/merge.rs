//! Consolidação dos PDFs das partes em um só (RF-08).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use lopdf::{dictionary, Dictionary, Document, Object, ObjectId};

use crate::error::Error;

/// Atributos que uma página pode herdar do nó pai, perdido no merge.
const INHERITABLE: [&[u8]; 4] = [b"Resources", b"MediaBox", b"CropBox", b"Rotate"];

/// Reúne PDFs na ordem recebida.
pub trait PdfMerger {
    fn merge(&self, parts: &[PathBuf], output: &Path) -> Result<(), Error>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct LopdfMerger;

impl PdfMerger for LopdfMerger {
    fn merge(&self, parts: &[PathBuf], output: &Path) -> Result<(), Error> {
        let mut merged = Document::with_version("1.7");
        let mut pages = Vec::new();
        for part in parts {
            pages.extend(append(&mut merged, part)?);
        }
        finish(&mut merged, &pages)?;
        merged.save(output).map_err(|e| failure(output, e))?;
        check_page_count(output, pages.len())
    }
}

fn failure(path: &Path, cause: impl std::fmt::Display) -> Error {
    let file = path.file_name().unwrap_or_default().to_string_lossy();
    Error::Merge {
        detail: format!("{file}: {cause}"),
    }
}

/// Copia os objetos de uma parte e devolve suas páginas em ordem.
fn append(merged: &mut Document, path: &Path) -> Result<Vec<ObjectId>, Error> {
    let mut part = Document::load(path).map_err(|e| failure(path, e))?;
    part.renumber_objects_with(merged.max_id + 1);
    let pages: Vec<ObjectId> = part.get_pages().into_values().collect();
    if pages.is_empty() {
        return Err(failure(path, "PDF sem páginas"));
    }
    let destinations = named_destinations(&part);
    for page in &pages {
        flatten_page(&mut part, *page).map_err(|e| failure(path, e))?;
        resolve_links(&mut part, *page, &destinations);
    }
    merged.max_id = part.max_id;
    merged.objects.extend(part.objects);
    Ok(pages)
}

fn flatten_page(part: &mut Document, id: ObjectId) -> lopdf::Result<()> {
    let inherited = inherited_attributes(part, id)?;
    let page = part.get_dictionary_mut(id)?;
    for (key, value) in inherited {
        page.set(key, value);
    }
    // A árvore de estrutura de cada parte não sobrevive ao merge.
    page.remove(b"StructParents");
    Ok(())
}

fn inherited_attributes(part: &Document, id: ObjectId) -> lopdf::Result<BTreeMap<Vec<u8>, Object>> {
    let mut found = BTreeMap::new();
    let mut node = part.get_dictionary(id)?;
    while let Ok(parent) = node.get(b"Parent").and_then(Object::as_reference) {
        node = part.get_dictionary(parent)?;
        for key in INHERITABLE {
            if let Ok(value) = node.get(key) {
                found.entry(key.to_vec()).or_insert_with(|| value.clone());
            }
        }
    }
    let page = part.get_dictionary(id)?;
    found.retain(|key, _| !page.has(key));
    Ok(found)
}

/// Destinos nomeados da parte. O catálogo que os guarda não vai para o consolidado,
/// e nomes iguais em lições diferentes colidiriam.
fn named_destinations(part: &Document) -> BTreeMap<Vec<u8>, Object> {
    let mut found = BTreeMap::new();
    let root = part.catalog().and_then(|catalog| {
        let names = part.dereference(catalog.get(b"Names")?)?.1.as_dict()?;
        part.dereference(names.get(b"Dests")?)?.1.as_dict()
    });
    if let Ok(root) = root {
        collect_names(part, root, &mut found);
    }
    found
}

fn collect_names(part: &Document, node: &Dictionary, found: &mut BTreeMap<Vec<u8>, Object>) {
    let entries = |key: &[u8]| {
        let value = node.get(key).and_then(|value| part.dereference(value));
        value.ok().and_then(|(_, value)| value.as_array().ok())
    };
    for pair in entries(b"Names").map_or(&[][..], Vec::as_slice).chunks(2) {
        if let [Object::String(name, _), target] = pair {
            found.insert(name.clone(), target.clone());
        }
    }
    for kid in entries(b"Kids").into_iter().flatten() {
        if let Ok(kid) = part.dereference(kid).and_then(|(_, kid)| kid.as_dict()) {
            collect_names(part, kid, found);
        }
    }
}

/// Troca destinos nomeados por explícitos nos links da página.
fn resolve_links(part: &mut Document, page: ObjectId, destinations: &BTreeMap<Vec<u8>, Object>) {
    for id in annotation_ids(part, page) {
        let Ok(annotation) = part.get_dictionary_mut(id) else {
            continue;
        };
        annotation.remove(b"StructParent");
        let target = match annotation.get(b"Dest") {
            Ok(Object::String(name, _)) => destinations.get(name),
            _ => None,
        };
        if let Some(target) = target {
            annotation.set("Dest", target.clone());
        }
    }
}

fn annotation_ids(part: &Document, page: ObjectId) -> Vec<ObjectId> {
    let annotations = part.get_dictionary(page).and_then(|page| {
        let annotations = part.dereference(page.get(b"Annots")?)?.1;
        annotations.as_array()
    });
    let annotations = annotations.map_or(&[][..], Vec::as_slice);
    annotations
        .iter()
        .filter_map(|a| a.as_reference().ok())
        .collect()
}

fn finish(merged: &mut Document, pages: &[ObjectId]) -> Result<(), Error> {
    let tree = merged.new_object_id();
    for page in pages {
        let page = merged
            .get_dictionary_mut(*page)
            .map_err(|e| failure(Path::new("consolidado"), e))?;
        page.set("Parent", tree);
    }
    let kids: Vec<Object> = pages.iter().map(|id| Object::Reference(*id)).collect();
    let node = dictionary! { "Type" => "Pages", "Count" => pages.len() as i64, "Kids" => kids };
    merged.objects.insert(tree, node.into());
    let catalog = merged.add_object(dictionary! { "Type" => "Catalog", "Pages" => tree });
    merged.trailer.set("Root", catalog);
    merged.prune_objects();
    merged.renumber_objects();
    merged.compress();
    Ok(())
}

/// Relê o arquivo gravado: um consolidado ilegível nunca pode ser publicado (PRD §6).
fn check_page_count(output: &Path, expected: usize) -> Result<(), Error> {
    let written = Document::load(output).map_err(|e| failure(output, e))?;
    let found = written.get_pages().len();
    if found != expected {
        let cause = format!("esperadas {expected} páginas, encontradas {found}");
        return Err(failure(output, cause));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{page_widths, write_pdf};

    #[test]
    fn keeps_the_received_order_regardless_of_file_names() {
        let folder = tempfile::tempdir().unwrap();
        let parts = [
            ("9.pdf", vec![100, 101]),
            ("1.pdf", vec![200]),
            ("5.pdf", vec![300]),
        ];
        let paths = parts.map(|(name, widths)| {
            let path = folder.path().join(name);
            write_pdf(&path, &widths);
            path
        });
        let output = folder.path().join("final.pdf");
        LopdfMerger.merge(&paths, &output).unwrap();
        assert_eq!(page_widths(&output), [100, 101, 200, 300]);
    }

    #[test]
    fn unreadable_part_is_a_merge_error_naming_the_file() {
        let folder = tempfile::tempdir().unwrap();
        let broken = folder.path().join("parte.pdf");
        std::fs::write(&broken, "não é pdf").unwrap();
        let error = LopdfMerger
            .merge(&[broken], &folder.path().join("final.pdf"))
            .unwrap_err();
        assert!(matches!(error, Error::Merge { detail } if detail.contains("parte.pdf")));
    }
}

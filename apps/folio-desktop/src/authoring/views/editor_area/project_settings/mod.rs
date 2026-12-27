//! Project Settings: Files & Order (`Archivos y orden`) backed by `.folio/pdf.toml`.

mod order;
mod render;

pub(crate) use folio_authoring::workspace::{
    ProjectOrderFileItem, compare_by_part_and_name, describe_uncommitted_order_change,
    is_orderable_doc_path,
};

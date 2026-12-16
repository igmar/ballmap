//! Spreadsheet input (`.xls`, `.xlsx`, `.xlsm`, `.ods`): every sheet as rows of text cells, via calamine.
use anyhow::{Context, Result};
use calamine::{open_workbook_auto, Data, Reader};

/// One sheet: its name and its rows. A cell is its text with white space collapsed; a number that is a whole
/// number is written without a decimal point (a pin number `1.0` is `1`).
#[derive(Debug, Clone)]
pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<String>>,
}

/// True for the file extensions that are read as workbooks.
pub fn is_workbook_path(path: &str) -> bool {
    let p = path.to_ascii_lowercase();
    [".xls", ".xlsx", ".xlsm", ".ods"].iter().any(|e| p.ends_with(e))
}

fn cell_text(d: &Data) -> String {
    let s = match d {
        Data::Empty => String::new(),
        Data::String(s) => s.clone(),
        Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", *f as i64),
        Data::Int(i) => i.to_string(),
        other => other.to_string(),
    };
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn read_workbook(path: &str) -> Result<Vec<Sheet>> {
    let mut wb = open_workbook_auto(path).with_context(|| format!("{path}: not a readable workbook"))?;
    let mut out = vec![];
    for name in wb.sheet_names() {
        let range = wb.worksheet_range(&name).with_context(|| format!("{path}: sheet {name:?}"))?;
        let rows = range.rows().map(|r| r.iter().map(cell_text).collect()).collect();
        out.push(Sheet { name, rows });
    }
    Ok(out)
}

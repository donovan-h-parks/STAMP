//! Selecting several rows of a table, as in file managers and most
//! applications: a click selects a row alone (or, on a selected row,
//! deselects it), Ctrl+click (Command+click on macOS) adds or removes a
//! row, and Shift+click selects the rows from the one last clicked to the
//! one clicked.

use eframe::egui::Modifiers;

/// Change `selection` for a click on the row `clicked`, with the keys held
/// in `modifiers`. `anchor` is the row a Shift+click counts from: the last
/// row clicked without Shift. `order` is the rows of the table in the order
/// shown, needed only for Shift+click (without it, a Shift+click selects
/// the row alone).
///
/// - A click selects the row alone; on a row that is selected, it
///   deselects the row, leaving any others selected.
/// - Ctrl+click (Command+click on macOS) adds the row, or removes it if it
///   is selected.
/// - Shift+click selects the rows from the anchor to the row clicked; with
///   Ctrl (Command) too, it adds them to those selected.
///
/// Returns the current row: the one clicked, or after a click removed it,
/// the last one still selected (None when none is).
pub fn click_row(
    selection: &mut Vec<String>,
    anchor: &mut Option<String>,
    clicked: &str,
    modifiers: Modifiers,
    order: &[String],
) -> Option<String> {
    if modifiers.shift {
        let at = |row: &str| order.iter().position(|r| r == row);
        if let (Some(from), Some(to)) = (anchor.as_deref().and_then(at), at(clicked)) {
            let range = &order[from.min(to)..=from.max(to)];
            if !modifiers.command {
                selection.clear();
            }
            for row in range {
                if !selection.contains(row) {
                    selection.push(row.clone());
                }
            }
            // The row clicked last, so that it is the current one.
            selection.retain(|r| r != clicked);
            selection.push(clicked.to_string());
            return Some(clicked.to_string());
        }
    }
    *anchor = Some(clicked.to_string());
    if let Some(at) = selection.iter().position(|r| r == clicked) {
        selection.remove(at);
        return selection.last().cloned();
    }
    if modifiers.command {
        selection.push(clicked.to_string());
    } else {
        selection.clear();
        selection.push(clicked.to_string());
    }
    Some(clicked.to_string())
}

/// The rows selected, given the current one and the rows last selected by
/// [`click_row`]: those rows if they hold the current one, otherwise the
/// current one alone (it was chosen some other way, such as by a click in
/// a plot or the assistant), and none without a current row.
pub fn effective(current: Option<&str>, selection: &[String]) -> Vec<String> {
    match current {
        None => Vec::new(),
        Some(current) if selection.iter().any(|r| r == current) => selection.to_vec(),
        Some(current) => vec![current.to_string()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    const CTRL: Modifiers = Modifiers {
        alt: false,
        ctrl: true,
        shift: false,
        mac_cmd: false,
        command: true,
    };
    const SHIFT: Modifiers = Modifiers {
        alt: false,
        ctrl: false,
        shift: true,
        mac_cmd: false,
        command: false,
    };

    #[test]
    fn clicks_select_add_remove_and_extend() {
        let order = rows(&["a", "b", "c", "d", "e"]);
        let mut selection = Vec::new();
        let mut anchor = None;
        // A click selects the row alone.
        let current = click_row(&mut selection, &mut anchor, "b", Modifiers::NONE, &order);
        assert_eq!(
            (selection.clone(), current),
            (rows(&["b"]), Some("b".into()))
        );
        // Ctrl+click adds.
        let current = click_row(&mut selection, &mut anchor, "d", CTRL, &order);
        assert_eq!(
            (selection.clone(), current),
            (rows(&["b", "d"]), Some("d".into()))
        );
        // Shift+click selects from the last row clicked (d) to this one.
        let current = click_row(&mut selection, &mut anchor, "e", SHIFT, &order);
        assert_eq!(
            (selection.clone(), current),
            (rows(&["d", "e"]), Some("e".into()))
        );
        // Again from d, upwards; the anchor stays where it was.
        click_row(&mut selection, &mut anchor, "b", SHIFT, &order);
        assert_eq!(selection, rows(&["c", "d", "b"]));
        assert_eq!(anchor.as_deref(), Some("d"));
        // Ctrl+Shift adds a range to the rows selected.
        click_row(&mut selection, &mut anchor, "a", CTRL, &order);
        let both = Modifiers {
            shift: true,
            ..CTRL
        };
        click_row(&mut selection, &mut anchor, "a", both, &order);
        assert!(selection.contains(&"a".to_string()));
        // Ctrl+click removes a selected row; the current one is then the
        // last still selected.
        let mut selection = rows(&["b", "d"]);
        let current = click_row(&mut selection, &mut anchor, "d", CTRL, &order);
        assert_eq!(
            (selection.clone(), current),
            (rows(&["b"]), Some("b".into()))
        );
        let current = click_row(&mut selection, &mut anchor, "b", CTRL, &order);
        assert_eq!((selection.clone(), current), (Vec::new(), None));
        // A plain click on a selected row deselects it too, leaving the
        // others; on another row it selects that row alone.
        let mut selection = rows(&["b", "d"]);
        let current = click_row(&mut selection, &mut anchor, "b", Modifiers::NONE, &order);
        assert_eq!(
            (selection.clone(), current),
            (rows(&["d"]), Some("d".into()))
        );
        let current = click_row(&mut selection, &mut anchor, "d", Modifiers::NONE, &order);
        assert_eq!((selection.clone(), current), (Vec::new(), None));
        click_row(&mut selection, &mut anchor, "a", Modifiers::NONE, &order);
        click_row(&mut selection, &mut anchor, "c", Modifiers::NONE, &order);
        assert_eq!(selection, rows(&["c"]));
        // Without the order (or an anchor in it) Shift+click selects one.
        let mut selection = rows(&["a", "b"]);
        let mut anchor = Some("a".to_string());
        click_row(&mut selection, &mut anchor, "c", SHIFT, &[]);
        assert_eq!(selection, rows(&["c"]));
    }

    #[test]
    fn a_row_chosen_elsewhere_replaces_the_selection() {
        let selection = rows(&["a", "b"]);
        assert_eq!(effective(Some("b"), &selection), selection);
        assert_eq!(effective(Some("z"), &selection), rows(&["z"]));
        assert!(effective(None, &selection).is_empty());
    }
}

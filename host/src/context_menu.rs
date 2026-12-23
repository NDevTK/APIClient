//! The menu a right click opens over the page: what it offers there, from the record the page's instance states after a
//! `contextmenu` event the page left alone. The rows are Chrome 159's for the same place, less those for what this host
//! does not have (a second tab, printing, translation). The record's strings are the page's, so a row's words are never
//! one of them.

/// One of the menu's choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Back,
    Forward,
    Reload,
    /// Puts the link's address on the clipboard.
    CopyLink,
    /// An editing command, by Blink's name, which the document's focus performs.
    Command(&'static str),
}

/// One row: its words, the key that does the same, whether it does anything now, and whether a line stands above it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub item: Item,
    pub words: &'static str,
    pub key: &'static str,
    pub enabled: bool,
    pub parted: bool,
}

/// A menu the zone shows, numbered, so a choice made on one it has since replaced is told apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Menu {
    pub number: u32,
    pub rows: Vec<Row>,
}

/// The most rows a menu has: a link in an editable text.
pub const MOST_ROWS: usize = 8;

/// The place a right click was over, as the page's instance states it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Place {
    /// The address of the link there.
    pub link: Option<String>,
    pub editable: bool,
    pub can_cut: bool,
    pub can_copy: bool,
    pub can_paste: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub can_select_all: bool,
}

impl Place {
    /// The record of a `contextmenu` notice, or None for one that is not its fields.
    pub fn parse(record: &str) -> Option<Place> {
        let v: serde_json::Value = serde_json::from_str(record).ok()?;
        let flag = |name: &str| v.get(name)?.as_bool();
        // The place itself is the pointer's, which the window knows; the page's word for it moves nothing.
        v.get("x")?.as_f64().zip(v.get("y")?.as_f64())?;
        Some(Place {
            link: match v.get("link")? {
                serde_json::Value::Null => None,
                l => Some(l.as_str()?.to_owned()),
            },
            editable: flag("editable")?,
            can_cut: flag("canCut")?,
            can_copy: flag("canCopy")?,
            can_paste: flag("canPaste")?,
            can_undo: flag("canUndo")?,
            can_redo: flag("canRedo")?,
            can_select_all: flag("canSelectAll")?,
        })
    }

    /// The rows the menu has there, `can_back` and `can_forward` being the session history's.
    pub fn rows(&self, can_back: bool, can_forward: bool) -> Vec<Row> {
        let mut rows: Vec<Row> = Vec::new();
        let mut group = |of: &[(Item, &'static str, &'static str, bool)]| {
            for (k, &(item, words, key, enabled)) in of.iter().enumerate() {
                let parted = k == 0 && !rows.is_empty();
                rows.push(Row {
                    item,
                    words,
                    key,
                    enabled,
                    parted,
                });
            }
        };
        let command = Item::Command;
        if self.link.is_some() {
            group(&[(Item::CopyLink, "Copy link address", "", true)]);
        }
        if self.editable {
            group(&[
                (command("Undo"), "Undo", "Ctrl+Z", self.can_undo),
                (command("Redo"), "Redo", "Ctrl+Shift+Z", self.can_redo),
            ]);
            group(&[
                (command("Cut"), "Cut", "Ctrl+X", self.can_cut),
                (command("Copy"), "Copy", "Ctrl+C", self.can_copy),
                (command("Paste"), "Paste", "Ctrl+V", self.can_paste),
                (
                    command("PasteAndMatchStyle"),
                    "Paste as plain text",
                    "Ctrl+Shift+V",
                    self.can_paste,
                ),
                (
                    command("SelectAll"),
                    "Select all",
                    "Ctrl+A",
                    self.can_select_all,
                ),
            ]);
        } else if self.can_copy {
            group(&[(command("Copy"), "Copy", "Ctrl+C", true)]);
        } else if self.link.is_none() {
            group(&[
                (Item::Back, "Back", "", can_back),
                (Item::Forward, "Forward", "", can_forward),
                (Item::Reload, "Reload", "", true),
            ]);
        }
        debug_assert!(
            rows.len() <= MOST_ROWS,
            "a menu of {} rows, past MOST_ROWS",
            rows.len()
        );
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(rows: &[Row]) -> Vec<(&'static str, bool, bool)> {
        rows.iter()
            .map(|r| (r.words, r.enabled, r.parted))
            .collect()
    }

    #[test]
    fn the_rows_are_the_places() {
        let page = Place::default();
        let on = |p: &Place| words(&p.rows(true, false));
        assert_eq!(
            on(&page),
            [
                ("Back", true, false),
                ("Forward", false, false),
                ("Reload", true, false)
            ]
        );
        let selected = Place {
            can_copy: true,
            ..Place::default()
        };
        assert_eq!(on(&selected), [("Copy", true, false)]);
        let link = Place {
            link: Some("https://a.example/".to_owned()),
            ..selected
        };
        assert_eq!(
            on(&link),
            [("Copy link address", true, false), ("Copy", true, true)]
        );
        let field = Place {
            editable: true,
            can_paste: true,
            can_select_all: true,
            ..link
        };
        let rows = on(&field);
        assert_eq!(rows.len(), MOST_ROWS);
        assert_eq!(rows[1], ("Undo", false, true));
        assert_eq!(rows[3], ("Cut", false, true));
        assert_eq!(rows[7], ("Select all", true, false));
    }

    #[test]
    fn a_place_is_all_of_its_fields() {
        let all = r#"{"x":1.5,"y":2,"link":null,"editable":true,"canCut":false,"canCopy":false,"canPaste":true,
                      "canUndo":false,"canRedo":false,"canSelectAll":true}"#;
        let p = Place::parse(all).expect("a whole record");
        assert!(p.editable && p.can_paste && p.can_select_all && !p.can_cut);
        assert_eq!(p.link, None);
        assert_eq!(Place::parse(&all.replace("\"canCut\":false,", "")), None);
        assert_eq!(Place::parse(&all.replace("null", "7")), None);
        assert_eq!(Place::parse("[]"), None);
    }
}

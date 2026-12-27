//! css-tables-3 §2.2 Fixup: the anonymous parts of a table around boxes that stand where such a part is missing. What is between two parts
//! and only white space is gone before, since it makes no line.

use super::{
    BoxNode, BoxStyle, Builder, Content, Filled, Inner, LEGEND, Outer, Path, ShownId, Styled,
};
use crate::fields::attribute;
use crate::store::{BoxId, Contents, One};
use crate::style::{Part, TextStyle};
use crate::table::model::{Span, Table};
use renderer_content::store::Name;
use renderer_css::style::Style;
use renderer_dom::node::Node;
use renderer_dom::{QName, Tree};
use renderer_heap::{Mem, Ref};
use renderer_js::store::Store;
use std::sync::Arc;

/// Whether only parts of a table are in it, so that all else is in a cell.
pub(super) fn has_parts_alone(style: &BoxStyle) -> bool {
    match style.inner {
        Inner::Table => true,
        Inner::Part(part) => !matches!(part, Part::Caption | Part::Cell),
        _ => false,
    }
}

/// HTML §4.9.11 Attributes common to td and th elements, and §4.9.4 for `span`, of an element that is what its box is.
pub(super) fn span(
    store: &Store,
    mem: &Mem,
    r: Ref<Node>,
    style: &BoxStyle,
    is_quirky: bool,
) -> Option<Span> {
    let name = mem.get(r).name();
    let is = |local: &str| name == QName::html(store.name(local));
    // HTML §2.3.4.2: digits behind white space, and nothing else counts.
    let number = |name: &str| {
        let value = attribute(store, mem, r, name)?;
        let value = value.trim_ascii_start().trim_start_matches('+');
        let end = value.find(|c: char| !c.is_ascii_digit());
        let digits = &value[..end.unwrap_or(value.len())];
        (!digits.is_empty()).then(|| digits.parse().unwrap_or(u32::MAX))
    };
    let columns = |name: &str| {
        number(name)
            .filter(|count| *count > 0)
            .unwrap_or(1)
            .min(1000)
    };
    let span = match style.part()? {
        Part::Cell if is("td") || is("th") => Span {
            columns: columns("colspan"),
            rows: number("rowspan").unwrap_or(1).min(65534),
            is_whole: is_quirky && attribute(store, mem, r, "nowrap").is_some(),
        },
        Part::Column if is("col") => Span {
            columns: columns("span"),
            ..Span::default()
        },
        Part::Columns if name == QName::html(Name::COLGROUP) => Span {
            columns: columns("span"),
            ..Span::default()
        },
        _ => return None,
    };
    (span != Span::default()).then_some(span)
}

/// A box that is there, or one made around some: with the ways to those that were children of the element, from it.
struct Kid {
    id: BoxId,
    shown: Option<ShownId>,
    /// Each by the number that it had.
    olds: Vec<(u32, Vec<u32>)>,
}

/// What makes the boxes around, with the values that they inherit.
struct Maker<'a> {
    builder: &'a mut Builder,
    contents: &'a mut Contents,
    element: Ref<Node>,
    around: &'a Style,
    text: One<TextStyle>,
    /// The element is an inline box.
    is_inline: bool,
}

impl Maker<'_> {
    fn part(&self, kid: &Kid) -> Option<Part> {
        self.contents.get(kid.id).style.part()
    }

    /// One around these.
    fn wrap(&mut self, inner: Inner, kids: Vec<Kid>) -> Kid {
        let outer = match self.is_inline && inner == Inner::Table {
            true => Outer::Inline,
            false => Outer::Block,
        };
        self.wrap_in(BoxStyle::of_table(inner, outer, self.around), kids)
    }

    fn wrap_in(&mut self, style: BoxStyle, kids: Vec<Kid>) -> Kid {
        let shown = self.builder.show(None, self.element);
        self.builder
            .set_kids(shown, kids.iter().map(|kid| kid.shown).collect());
        let mut olds = Vec::new();
        for (at, kid) in kids.iter().enumerate() {
            for (old, way) in &kid.olds {
                let mut way = way.clone();
                way.push(at as u32);
                olds.push((*old, way));
            }
        }
        let ids: Vec<BoxId> = kids.iter().map(|kid| kid.id).collect();
        let (style, content) = match style.inner {
            Inner::Table => {
                let table = Table::new(self.contents, &style, ids);
                let style = BoxStyle {
                    border: table.border,
                    ..style
                };
                (style, Content::Table(Arc::new(table)))
            }
            _ if style.columns.is_some() => (style, Content::Columns(ids)),
            Inner::Part(Part::Cell) | Inner::FlowRoot => (style, Content::Blocks(ids)),
            Inner::Flex => (style, Content::Flex(ids)),
            Inner::Grid => (style, Content::Grid(ids)),
            _ => (style, Content::Part(ids)),
        };
        let style = self.contents.styles.own(style);
        let id = self.contents.put(BoxNode {
            style,
            text: self.text.clone(),
            content,
            field: None,
            span: None,
        });
        Kid {
            id,
            shown: Some(shown),
            olds,
        }
    }

    /// Those that belong where they are, and one around each run of the others.
    fn group(
        &mut self,
        kids: Vec<Kid>,
        belongs: impl Fn(Option<Part>) -> bool,
        wrap: impl Fn(&mut Self, Vec<Kid>) -> Kid,
    ) -> Vec<Kid> {
        let (mut all, mut others) = (Vec::new(), Vec::new());
        for kid in kids {
            match belongs(self.part(&kid)) {
                true => {
                    if !others.is_empty() {
                        all.push(wrap(self, std::mem::take(&mut others)));
                    }
                    all.push(kid);
                }
                false => others.push(kid),
            }
        }
        if !others.is_empty() {
            all.push(wrap(self, others));
        }
        all
    }

    fn cells(&mut self, kids: Vec<Kid>) -> Vec<Kid> {
        let is_one = |part| part == Some(Part::Cell);
        self.group(kids, is_one, |own, kids| {
            let kids = own.group(kids, |part| part.is_none(), Self::table_of_parts);
            own.wrap(Inner::Part(Part::Cell), kids)
        })
    }

    /// The table around parts of which none is a cell.
    fn table_of_parts(&mut self, kids: Vec<Kid>) -> Kid {
        let is_one = |part| part != Some(Part::Row);
        let sections = self.group(kids, is_one, |own, rows| {
            own.wrap(Inner::Part(Part::Body), rows)
        });
        self.wrap(Inner::Table, sections)
    }

    fn rows(&mut self, kids: Vec<Kid>) -> Vec<Kid> {
        let is_one = |part| part == Some(Part::Row);
        self.group(kids, is_one, |own, kids| {
            let cells = own.cells(kids);
            own.wrap(Inner::Part(Part::Row), cells)
        })
    }

    /// What is in a table. As in Chrome 159 a row is in a section always.
    fn sections(&mut self, kids: Vec<Kid>) -> Vec<Kid> {
        let is_one = |part| !matches!(part, None | Some(Part::Row | Part::Cell));
        self.group(kids, is_one, |own, kids| {
            let rows = own.rows(kids);
            own.wrap(Inner::Part(Part::Body), rows)
        })
    }

    /// css-multicol-1 §6: the content of a multi-column container, in a strip between any two boxes that span its columns.
    fn strips(&mut self, of: &BoxStyle, kids: Vec<Kid>) -> Vec<Kid> {
        let (mut all, mut open) = (Vec::new(), Vec::new());
        for kid in kids {
            let style = &self.contents.get(kid.id).style;
            let spans = style.breaks.spans && !style.is_floating() && !style.is_out_of_flow();
            if !spans {
                open.push(kid);
                continue;
            }
            if !open.is_empty() {
                all.push(self.wrap_in(of.strip(), std::mem::take(&mut open)));
            }
            all.push(kid);
        }
        if !open.is_empty() {
            all.push(self.wrap_in(of.strip(), open));
        }
        all
    }

    /// HTML §15.3.12: the rendered legend, if there is one, and the anonymous fieldset content box around all else.
    fn fieldset(
        &mut self,
        legend: Option<(BoxId, ShownId)>,
        content: BoxStyle,
        kids: Vec<Kid>,
    ) -> Vec<Kid> {
        let legend = legend.map(|(id, shown)| Kid {
            id,
            shown: Some(shown),
            olds: vec![(LEGEND, Vec::new())],
        });
        let content = self.wrap_in(content, kids);
        legend.into_iter().chain([content]).collect()
    }

    /// What is in any other box.
    fn tables(&mut self, kids: Vec<Kid>) -> Vec<Kid> {
        self.group(
            kids,
            |part| part.is_none(),
            |own, kids| {
                let sections = own.sections(kids);
                own.wrap(Inner::Table, sections)
            },
        )
    }
}

impl Builder {
    /// css-tables-3 §2.2.1 step 3: the table in a line around a part that stands in an inline box.
    ///
    /// Residual. Not covered: parts that stand there beside each other are of one table. The next diff builds: the runs of them where the
    /// inline box ends. Absence shows as: cells in a `span` that are not equally high.
    pub(super) fn table_in_line(
        &mut self,
        contents: &mut Contents,
        part: BoxId,
        styled: &Styled,
        shown: ShownId,
    ) -> (BoxId, Option<ShownId>, Path) {
        let open = self.stack.last().expect("it is in an inline box");
        let (element, around) = (open.element, open.style.clone());
        let mut maker = Maker {
            builder: self,
            contents,
            element,
            around: &around,
            text: styled.text.clone(),
            is_inline: true,
        };
        let part = Kid {
            id: part,
            shown: Some(shown),
            olds: vec![(0, Vec::new())],
        };
        let mut tables = maker.tables(vec![part]);
        let mut table = tables.pop().expect("one is around it");
        let (_, mut way) = table.olds.pop().expect("it has the part");
        way.reverse();
        (table.id, table.shown, Path::Through(way.into()))
    }

    /// Puts the boxes around that are missing between an element's box and its children: parts of a table, the strips of columns, and the
    /// content box of a fieldset.
    pub(super) fn fix_up(
        &mut self,
        contents: &mut Contents,
        (element, style, placed): (Ref<Node>, &Style, Ref<Node>),
        filled: &mut Filled,
    ) {
        let own = filled.inside.inner;
        let is_fine = |part: Option<Part>| match own {
            Inner::Table => !matches!(part, None | Some(Part::Row | Part::Cell)),
            Inner::Part(Part::Head | Part::Body | Part::Foot) => part == Some(Part::Row),
            Inner::Part(Part::Row) => part == Some(Part::Cell),
            Inner::Part(Part::Columns) => part == Some(Part::Column),
            Inner::Part(Part::Column) => false,
            _ => part.is_none(),
        };
        let mut parts = filled.kids.iter().map(|id| contents.get(*id).style.part());
        let is_of_columns = filled.inside.columns.is_some();
        let content = filled.styled.own.inside.clone();
        if parts.all(is_fine) && !is_of_columns && content.is_none() {
            return;
        }
        let kids = std::mem::take(&mut filled.kids);
        let shown = std::mem::take(&mut filled.shown);
        let kids = kids.into_iter().zip(shown).enumerate();
        let mut kids: Vec<Kid> = kids
            .map(|(old, (id, shown))| Kid {
                id,
                shown,
                olds: vec![(old as u32, Vec::new())],
            })
            .collect();
        // §2.2.1 step 1: what is in a column or a group of them and is none.
        if matches!(own, Inner::Part(Part::Columns | Part::Column)) {
            kids.retain(|kid| is_fine(contents.get(kid.id).style.part()));
        }
        let mut maker = Maker {
            builder: self,
            contents,
            element,
            around: style,
            text: filled.styled.text.clone(),
            is_inline: false,
        };
        let kids = match own {
            Inner::Table => maker.sections(kids),
            Inner::Part(Part::Head | Part::Body | Part::Foot) => maker.rows(kids),
            Inner::Part(Part::Row) => maker.cells(kids),
            Inner::Part(Part::Columns | Part::Column) => kids,
            _ => maker.tables(kids),
        };
        let kids = match is_of_columns {
            true => maker.strips(&filled.inside, kids),
            false => kids,
        };
        let kids = match content {
            Some(content) => maker.fieldset(filled.legend, BoxStyle::clone(&content), kids),
            None => kids,
        };
        let mut ways = Vec::new();
        for (at, kid) in kids.into_iter().enumerate() {
            for (old, mut way) in kid.olds {
                way.push(at as u32);
                way.reverse();
                ways.push((old, way));
            }
            filled.kids.push(kid.id);
            filled.shown.push(kid.shown);
        }
        // A pseudo-element has no children that are looked for.
        if placed.is_none() {
            return;
        }
        ways.sort_unstable();
        self.boxes.move_placed(element, |old| {
            let at = ways.binary_search_by_key(&old, |way| way.0).ok()?;
            Some(match &ways[at].1[..] {
                [one] => Path::Kid(*one),
                way => Path::Through(way.into()),
            })
        });
    }
}

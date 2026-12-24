//! DOM §4.9.1 Interface NamedNodeMap: an element's attribute list, as one record of names and values.

use crate::name::QName;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_js::object::{More, tag};

/// Attributes a record holds itself: more are in the list its one cell names.
const DIRECT: usize = 15;

record! {
    /// Names and values by turns, in the order they were added. While `shared` is set, more than the element names this
    /// record, and who writes an attribute copies it first.
    pub struct Attributes = 17 {
        shared: u16,
        count: u32,
        row: [Value],
    }
}

impl Attributes {
    /// The attributes `pairs`, names and values by turns, and behind them those of `more`; none if there is none. `shared`
    /// says that the record gets another holder than its element.
    pub fn of(mem: &mut Mem, pairs: &[Value], more: List, shared: bool) -> Ref<Attributes> {
        debug_assert!(
            pairs.len().is_multiple_of(2) && more.len().is_multiple_of(2),
            "a name without a value"
        );
        if pairs.is_empty() {
            return Ref::NONE;
        }
        let count = pairs.len() as u32 / 2 + more.len() / 2;
        if count as usize <= DIRECT {
            let (r, new) = mem.make::<Attributes>(count as usize * 2);
            (new.count, new.shared) = (count, u16::from(shared));
            new.row[..pairs.len()].copy_from_slice(pairs);
            for i in 0..more.len() {
                let value = more.get(mem, i).expect("inside the list");
                mem.edit(r).row[pairs.len() + i as usize] = value;
            }
            return r;
        }
        Self::many(mem, pairs, more, count, shared)
    }

    /// `of` for more than a record holds itself.
    #[inline(never)]
    fn many(
        mem: &mut Mem,
        pairs: &[Value],
        more: List,
        count: u32,
        shared: bool,
    ) -> Ref<Attributes> {
        let mut all = List::with_room(mem, count * 2);
        for value in pairs {
            all = all.push(mem, *value);
        }
        for i in 0..more.len() {
            let value = more.get(mem, i).expect("inside the list");
            all = all.push(mem, value);
        }
        let all = More::of(mem, all);
        let (r, new) = mem.make::<Attributes>(1);
        (new.count, new.shared) = (count, u16::from(shared));
        new.row[0] = Value::handle::<{ tag::MORE }, _>(all);
        r
    }

    pub fn len(mem: &Mem, r: Ref<Attributes>) -> u32 {
        r.some().map_or(0, |r| mem.get(r).count)
    }

    /// The attribute `index`.
    pub fn get(mem: &Mem, r: Ref<Attributes>, index: u32) -> Option<(QName, Value)> {
        let attributes = mem.get(r.some()?);
        if index >= attributes.count {
            return None;
        }
        let at = index * 2;
        let (name, value) = if attributes.count as usize <= DIRECT {
            (attributes.row[at as usize], attributes.row[at as usize + 1])
        } else {
            let more = attributes.row[0].as_handle::<{ tag::MORE }, More>();
            let all = mem.get(more.expect("many attributes are a list")).cells();
            (all.get(mem, at)?, all.get(mem, at + 1)?)
        };
        let name = QName::of_value(name).expect("an attribute's name stands before its value");
        Some((name, value))
    }

    pub fn all(mem: &Mem, r: Ref<Attributes>) -> impl Iterator<Item = (QName, Value)> + '_ {
        (0..Self::len(mem, r)).filter_map(move |i| Self::get(mem, r, i))
    }

    pub fn find(mem: &Mem, r: Ref<Attributes>, name: QName) -> Option<Value> {
        Self::all(mem, r).find(|a| a.0 == name).map(|a| a.1)
    }

    /// The attributes with `name` added at their end.
    pub fn with(mem: &mut Mem, r: Ref<Attributes>, name: QName, value: Value) -> Ref<Attributes> {
        let pairs: Vec<Value> = Self::all(mem, r)
            .flat_map(|(name, value)| [name.value(), value])
            .chain([name.value(), value])
            .collect();
        Self::of(mem, &pairs, List::default(), false)
    }
}

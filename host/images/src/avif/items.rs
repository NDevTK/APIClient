//! The items of an AVIF file (ISO/IEC 14496-12 §8.11 "Metadata support", ISO/IEC 23008-12 §6 "Image properties"), as far as Chrome
//! reads them for a picture.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::Arc;

use super::Part;
use super::boxes::Boxes;
use super::properties::Properties;

#[derive(Default)]
pub struct Item {
    pub kind: [u8; 4],
    /// Where its bytes are: whether in the `idat` box, and there or in the file.
    is_inside: bool,
    extents: Vec<(u64, u64)>,
    pub properties: Properties,
    /// The items this one is made of, in their order.
    pub parts: Vec<u32>,
    /// The item that this one is an auxiliary of.
    pub auxiliary_of: Option<u32>,
    /// Whether its colours are multiplied by the alpha of an item.
    pub multiplied_by: Option<u32>,
}

#[derive(Default)]
pub struct Items {
    pub primary: u32,
    pub all: BTreeMap<u32, Item>,
    /// The `idat` box's place in the file.
    inside: Range<usize>,
    /// The first item that is alpha, by the item it is that of.
    alphas: BTreeMap<u32, u32>,
    /// How many bytes were put together from parts of the file: no more than it has, however many items share them.
    joined: Cell<usize>,
}

impl Items {
    /// Reads a `meta` box.
    pub fn read(mut of: Boxes) -> Option<Items> {
        let mut items = Items::default();
        of.version()?;
        let (mut is_picture, mut properties, mut associations) = (false, Vec::new(), Vec::new());
        let mut has_primary = false;
        of.each(|mut of| {
            match &of.name {
                b"hdlr" => {
                    of.of.version()?;
                    let before = of.of.u32()?;
                    is_picture = of.of.take(4)? == b"pict";
                    // What is reserved is zero, and the name has an end.
                    if before != 0 || of.of.take(12)? != [0; 12] || !of.of.rest().contains(&0) {
                        return None;
                    }
                }
                b"pitm" => {
                    let (version, _) = of.of.version()?;
                    items.primary = of.of.number(if version == 0 { 2 } else { 4 })? as u32;
                    has_primary = true;
                }
                b"iloc" => items.locations(of.of)?,
                b"iinf" => items.infos(of.of)?,
                b"iref" => items.references(of.of)?,
                b"idat" => items.inside = of.of.place(),
                b"iprp" => of.of.each(|mut of| match &of.name {
                    b"ipco" => of.of.each(|of| {
                        properties.push(of);
                        Some(())
                    }),
                    b"ipma" => {
                        associations.push(of.of);
                        Some(())
                    }
                    _ => Some(()),
                })?,
                _ => (),
            }
            Some(())
        })?;
        for of in associations {
            items.associations(of, &properties)?;
        }
        for (id, of) in &items.all {
            let is_alpha = of.properties.is_alpha && !of.properties.is_strange;
            if let Some(whose) = of.auxiliary_of.filter(|_| is_alpha)
                && matches!(&of.kind, b"av01" | b"grid")
            {
                items.alphas.entry(whose).or_insert(*id);
            }
        }
        (is_picture && has_primary).then_some(items)
    }

    fn item(&mut self, id: u32) -> &mut Item {
        self.all.entry(id).or_default()
    }

    /// §8.11.3 "The Item Location Box".
    fn locations(&mut self, mut of: Boxes) -> Option<()> {
        let (version, _) = of.version()?;
        let sizes = of.u16()?;
        let [offset, length, base, index] =
            [12, 8, 4, 0].map(|shift| usize::from(sizes >> shift & 15));
        let has_index = version == 1 || version == 2;
        let id_size = if version < 2 { 2 } else { 4 };
        if version > 2
            || [offset, length, base]
                .iter()
                .any(|size| ![0, 4, 8].contains(size))
        {
            return None;
        }
        for _ in 0..of.number(id_size)? {
            let id = of.number(id_size)? as u32;
            let method = if has_index { of.u16()? & 15 } else { 0 };
            let _data_reference = of.u16()?;
            let base = of.number(base)?;
            let mut extents = Vec::new();
            let count = of.u16()?;
            if count > 1 && offset + length == 0 {
                return None;
            }
            for _ in 0..count {
                if has_index {
                    of.number(index)?;
                }
                let at = of.number(offset)?.checked_add(base)?;
                extents.push((at, of.number(length)?));
            }
            if method > 1 {
                return None;
            }
            let item = self.item(id);
            (item.is_inside, item.extents) = (method == 1, extents);
        }
        Some(())
    }

    /// §8.11.6 "Item Information Box".
    fn infos(&mut self, mut of: Boxes) -> Option<()> {
        let (version, _) = of.version()?;
        for _ in 0..of.number(if version == 0 { 2 } else { 4 })? {
            let mut of = of.whole().filter(|of| of.name == *b"infe")?.of;
            let (version, _) = of.version()?;
            if version < 2 {
                return None;
            }
            let id = of.number(if version == 2 { 2 } else { 4 })? as u32;
            let _protection = of.u16()?;
            self.item(id).kind = of.take(4)?.try_into().ok()?;
            if !of.rest().contains(&0) {
                // Its name does not end.
                return None;
            }
        }
        Some(())
    }

    /// §8.11.12 "Item Reference Box".
    fn references(&mut self, mut of: Boxes) -> Option<()> {
        let (version, _) = of.version()?;
        let size = if version == 0 { 2 } else { 4 };
        of.each(|mut of| {
            let from = of.of.number(size)? as u32;
            for _ in 0..of.of.u16()? {
                let to = of.of.number(size)? as u32;
                match &of.name {
                    b"dimg" => self.item(from).parts.push(to),
                    b"auxl" => self.item(from).auxiliary_of = Some(to),
                    b"prem" => self.item(from).multiplied_by = Some(to),
                    _ => (),
                }
            }
            Some(())
        })
    }

    /// ISO/IEC 23008-12 §9.3 "Item Properties Box": which of the properties are whose.
    fn associations(&mut self, mut of: Boxes, properties: &[super::boxes::Box]) -> Option<()> {
        let (version, flags) = of.version()?;
        let mut last = 0;
        for _ in 0..of.u32()? {
            let id = of.number(if version == 0 { 2 } else { 4 })? as u32;
            // They are in the order of their numbers.
            if id <= last {
                return None;
            }
            last = id;
            for _ in 0..of.u8()? {
                let (is_essential, number) = match flags & 1 {
                    0 => (0x80, of.u8()?.into()),
                    _ => (0x8000, of.u16()?),
                };
                let (is_essential, number) =
                    (number & is_essential != 0, number & (is_essential - 1));
                let Some(number) = usize::from(number).checked_sub(1) else {
                    continue;
                };
                self.item(id)
                    .properties
                    .add(properties.get(number)?, is_essential)?;
            }
        }
        Some(())
    }

    /// The item that is an item's alpha.
    pub fn alpha_of(&self, id: u32) -> Option<(u32, &Item)> {
        let alpha = *self.alphas.get(&id)?;
        Some((alpha, &self.all[&alpha]))
    }

    /// An item's bytes: a part of the file, or of what its parts are together. None is an item that has none, or that says to have
    /// more than the file, and Err one whose bytes the file ends before.
    pub fn bytes(&self, file: &Arc<[u8]>, item: &Item) -> Option<Result<Part, ()>> {
        let (base, end) = match item.is_inside {
            true => (self.inside.start, self.inside.end),
            false => (0, file.len()),
        };
        let mut places = Vec::new();
        let (mut count, mut is_cut) = (0, false);
        for (at, length) in &item.extents {
            let (at, length) = (usize::try_from(*at).ok()?, usize::try_from(*length).ok()?);
            let from = base.checked_add(at)?;
            let to = from.checked_add(length)?;
            count += length;
            if count > file.len() {
                return None;
            }
            is_cut |= to > end;
            places.push(from..to);
        }
        if count == 0 {
            return None;
        }
        if is_cut {
            return Some(Err(()));
        }
        Some(Ok(match &places[..] {
            [one] => (file.clone(), one.clone()),
            many => {
                self.joined.set(self.joined.get() + count);
                if self.joined.get() > file.len() {
                    return None;
                }
                let all: Vec<u8> = many
                    .iter()
                    .flat_map(|of| &file[of.clone()])
                    .copied()
                    .collect();
                let end = all.len();
                (all.into(), 0..end)
            }
        }))
    }
}

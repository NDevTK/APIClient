//! What a message holds that the solver spells as a JSON text. net_stack's parser reads it into the attack's own type, since a page can
//! see the order of its keys, which base::Value does not keep.

use apiclient_net_stack::base::json::json_reader::ABSOLUTE_MAX_DEPTH;
use apiclient_net_stack::third_party::serde_json_lenient::de::{
    Deserializer, MapAccess, SeqAccess, Visitor,
};
use apiclient_net_stack::third_party::serde_json_lenient::error::{Error, Result};
use apiclient_net_stack::third_party::serde_json_lenient::read::SliceRead;
use apiclient_view::attack::{Data, Real};

/// The value, or none for a text that is no JSON or nests deeper than base's JSONReader goes.
pub fn read(text: &str) -> Option<Data> {
    let mut from = Deserializer::new(SliceRead::new(
        text.as_bytes(),
        true,
        false,
        false,
        false,
        false,
    ));
    from.set_ignore_trailing_commas(false);
    let mut into = None;
    let taker = Taker {
        into: &mut into,
        room: ABSOLUTE_MAX_DEPTH,
    };
    from.deserialize_any(taker).ok()?;
    from.end().ok()?;
    into
}

struct Taker<'v> {
    into: &'v mut Option<Data>,
    /// How many containers may still open in each other.
    room: usize,
}

impl Taker<'_> {
    fn takes(self, value: Data) -> Result<()> {
        *self.into = Some(value);
        Ok(())
    }

    fn room_inside(&self) -> Result<usize> {
        let room = self.room.checked_sub(1);
        room.ok_or_else(|| Error::custom("recursion limit exceeded"))
    }
}

impl Visitor for Taker<'_> {
    fn visit_unit(self) -> Result<()> {
        self.takes(Data::Null)
    }

    fn visit_bool(self, value: bool) -> Result<()> {
        self.takes(Data::Bool(value))
    }

    fn visit_i64(self, value: i64) -> Result<()> {
        self.takes(Data::Number(Real::of(value as f64)))
    }

    fn visit_u64(self, value: u64) -> Result<()> {
        self.takes(Data::Number(Real::of(value as f64)))
    }

    fn visit_f64(self, value: f64) -> Result<()> {
        self.takes(Data::Number(Real::of(value)))
    }

    fn visit_str(self, value: &str) -> Result<()> {
        self.takes(Data::Text(value.to_owned()))
    }

    fn visit_seq(self, seq: &mut SeqAccess<'_, '_>) -> Result<()> {
        let room = self.room_inside()?;
        let mut all = Vec::new();
        let mut one = None;
        while seq.next_element(Taker {
            into: &mut one,
            room,
        })? {
            all.push(one.take().expect("an element was visited"));
        }
        self.takes(Data::List(all))
    }

    fn visit_map(self, map: &mut MapAccess<'_, '_>) -> Result<()> {
        let room = self.room_inside()?;
        let mut all = Vec::new();
        while let Some(key) = map.next_key()? {
            let mut one = None;
            map.next_value(Taker {
                into: &mut one,
                room,
            })?;
            all.push((key, one.expect("a value was visited")));
        }
        self.takes(Data::Object(all))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_the_value_that_it_spells() {
        let number = |v: f64| Data::Number(Real::of(v));
        let of = |key: &str, value| (key.to_owned(), value);
        let read_all = read(
            " {\"z\": [1, -2.5e3, -0, [], {}],\n\"a\": \"\\u00e9\\n/\", \"\": null, \"t\":true} ",
        );
        let list = vec![
            number(1.0),
            number(-2500.0),
            number(-0.0),
            Data::List(vec![]),
            Data::Object(vec![]),
        ];
        let expected = vec![
            of("z", Data::List(list)),
            of("a", Data::Text("\u{e9}\n/".to_owned())),
            of("", Data::Null),
            of("t", Data::Bool(true)),
        ];
        assert_eq!(read_all, Some(Data::Object(expected)));
        for wrong in ["", "[1,]", "[1", "{a:1}", "1 2"] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
        let nested = |deep: usize| read(&("[".repeat(deep) + &"]".repeat(deep)));
        assert!(nested(ABSOLUTE_MAX_DEPTH).is_some() && nested(100_000).is_none());
    }
}

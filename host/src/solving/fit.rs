//! What of a record the host reads. A record is as large as a message lets it be and names what it likes as often as it likes, so the work of
//! reading it is judged here, once: how many parts it has, how deep they stand, and how many bytes they name. What is over that is cut off, and
//! the record's row says so.

use apiclient_messages::List;
use apiclient_messages::records::{
    Content, Entry, HeaderOf, Holds, Hole, LONGEST, Node, Record, Run, Runs, SourceOf, Value, Wired,
};
use apiclient_net_stack::base::json::json_reader::ABSOLUTE_MAX_DEPTH;
use apiclient_view::body::MOST_NODES;

/// The most bytes of the names of its sources, and of the ways in them, each counted as often as a part names it.
const MOST_NAMED: usize = 4 * LONGEST;

/// What is left of what may be read, and where the runs that are read stand now.
struct Room<'r> {
    sources: &'r [SourceOf],
    /// Texts, and nodes of its body.
    parts: usize,
    named: usize,
    /// How many runs of the record came by, and how many of what is read of it.
    was: u32,
    is: u32,
    /// The places of those with no text, before and now.
    moved: Vec<(u32, u32)>,
    is_cut: bool,
}

impl Room<'_> {
    /// Whether there is room for one more.
    fn part(&mut self) -> bool {
        let is_one = self.parts > 0;
        self.parts = self.parts.saturating_sub(1);
        self.is_cut |= !is_one;
        is_one
    }

    fn run(&mut self, run: &Run) -> bool {
        let names = run.from.iter().map(|place| {
            let name = self.sources.get(place.source as usize);
            let way = place.path.as_ref().map_or(0, |way| way.len());
            name.map_or(0, |of| of.name.len()) + way
        });
        let names = names.sum();
        let is_one = self.named >= names;
        self.is_cut |= !is_one;
        self.named = self.named.saturating_sub(names);
        is_one && self.part()
    }

    /// Those that there is room for, and in the place of the others one that nothing is known of.
    fn runs(&mut self, all: &Runs) -> Runs {
        let mut kept = Vec::new();
        for run in all.iter() {
            if !self.run(run) {
                kept.push(Run {
                    text: None,
                    from: List::new(Vec::new()).expect("it is empty"),
                });
                self.is += 1;
                break;
            }
            if run.text.is_none() {
                let was = self.was + kept.len() as u32;
                self.moved.push((was, self.is));
            }
            self.is += 1;
            kept.push(run.clone());
        }
        self.was += all.len() as u32;
        List::new(kept).expect("they are no more than before")
    }

    fn passes(&mut self, all: &Runs) {
        self.was += all.len() as u32;
    }

    /// The nodes of a structure that there is room for, each container with the count of those that are read of it. `about`: how deep one is and
    /// whether it holds others; `read`: what is read of one, or none where it is only passed by; `count`: puts it to a container.
    fn nodes<T>(
        &mut self,
        all: &[T],
        about: impl Fn(&T) -> (u32, bool),
        mut read: impl FnMut(&mut Self, &T, bool) -> Option<T>,
        count: impl Fn(&mut T, u32),
    ) -> Vec<T> {
        let mut kept: Vec<T> = Vec::new();
        // The containers around a node that are read, each with its place and how many it has; and how deep one stands that is not.
        let mut open: Vec<(usize, u32)> = Vec::new();
        let mut left_out: Option<u32> = None;
        let close = |kept: &mut Vec<T>, open: &mut Vec<(usize, u32)>, depth: usize| {
            while open.len() > depth {
                let (at, has) = open.pop().expect("one is open");
                count(&mut kept[at], has);
            }
        };
        for node in all {
            let (depth, is_container) = about(node);
            if left_out.is_some_and(|of| depth > of) {
                read(self, node, false);
                continue;
            }
            left_out = None;
            close(&mut kept, &mut open, depth as usize);
            // The whole is always one, and stands before all that could fill the room.
            let is_read = kept.is_empty() || (depth as usize <= ABSOLUTE_MAX_DEPTH && self.part());
            let Some(one) = read(self, node, is_read) else {
                self.is_cut = true;
                left_out = Some(depth);
                continue;
            };
            if let Some((_, has)) = open.last_mut() {
                *has += 1;
            }
            if is_container {
                open.push((kept.len(), 0));
            }
            kept.push(one);
        }
        close(&mut kept, &mut open, 0);
        kept
    }

    fn json(&mut self, nodes: &[Node]) -> Vec<Node> {
        let about = |of: &Node| (of.depth, !matches!(of.value, Value::Leaf { .. }));
        let read = |room: &mut Self, of: &Node, is_read: bool| {
            let runs = |room: &mut Self, all: &Runs| match is_read {
                true => Some(room.runs(all)),
                false => {
                    room.passes(all);
                    None
                }
            };
            let name = of.name.as_ref().map(|name| runs(room, name));
            let value = match &of.value {
                Value::Leaf { kind, runs: all } => runs(room, all).map(|runs| Value::Leaf {
                    kind: kind.clone(),
                    runs,
                }),
                of => Some(of.clone()),
            };
            is_read.then(|| Node {
                depth: of.depth,
                name: name.flatten(),
                value: value.expect("it is read"),
            })
        };
        self.nodes(nodes, about, read, |of, has| match &mut of.value {
            Value::Object { count, .. } | Value::List { count } => *count = has,
            Value::Leaf { .. } => unreachable!("only a container is open"),
        })
    }

    fn wire(&mut self, fields: &[Wired]) -> Vec<Wired> {
        let is_leaf = |of: &Wired| matches!(of.value, Holds::Leaf { .. } | Holds::Bytes { .. });
        let about = |of: &Wired| (of.depth, !is_leaf(of));
        let read = |room: &mut Self, of: &Wired, is_read: bool| {
            let mut one = of.clone();
            if let Holds::Leaf { runs, .. } | Holds::Bytes { runs } = &mut one.value {
                match is_read {
                    true => *runs = room.runs(runs),
                    false => room.passes(runs),
                }
            }
            is_read.then_some(one)
        };
        self.nodes(fields, about, read, |of, has| match &mut of.value {
            Holds::Message { count } | Holds::Frames { count } => *count = has,
            Holds::Leaf { .. } | Holds::Bytes { .. } => unreachable!("only a container is open"),
        })
    }

    fn body(&mut self, body: &Content) -> Content {
        match body {
            Content::Text { kind, runs } => Content::Text {
                kind: kind.clone(),
                runs: self.runs(runs),
            },
            Content::Bytes { length } => Content::Bytes { length: *length },
            Content::Json { kind, nodes } => Content::Json {
                kind: kind.clone(),
                nodes: List::new(self.json(nodes)).expect("they are no more than before"),
            },
            Content::Wire { kind, form, fields } => Content::Wire {
                kind: kind.clone(),
                form: *form,
                fields: List::new(self.wire(fields)).expect("they are no more than before"),
            },
            Content::Form { kind, entries } => {
                let mut kept = Vec::new();
                for of in entries.iter() {
                    if !self.part() {
                        break;
                    }
                    kept.push(Entry {
                        name: self.runs(&of.name),
                        value: self.runs(&of.value),
                        file: of.file.as_ref().map(|name| self.runs(name)),
                        kind: of.kind.clone(),
                    });
                }
                Content::Form {
                    kind: kind.clone(),
                    entries: List::new(kept).expect("they are no more than before"),
                }
            }
        }
    }
}

/// What is read of the record, its holes in the order of their runs, and whether that is less than all of it.
pub fn read(record: &Record) -> (Record, bool) {
    let mut room = Room {
        sources: &record.sources,
        parts: MOST_NODES,
        named: MOST_NAMED,
        was: 0,
        is: 0,
        moved: Vec::new(),
        is_cut: false,
    };
    let method = room.runs(&record.method);
    let address = room.runs(&record.address);
    let headers = record.headers.iter().map(|of| HeaderOf {
        name: of.name.clone(),
        value: room.runs(&of.value),
    });
    let headers = List::new(headers.collect()).expect("they are no more than before");
    let body = record.body.as_ref().map(|body| room.body(body));
    let mut holes: Vec<&Hole> = record.holes.iter().collect();
    holes.sort_by_key(|of| of.run);
    let mut holes = holes.into_iter().peekable();
    let kept = room.moved.iter().filter_map(|(was, is)| {
        while holes.next_if(|of| of.run < *was).is_some() {}
        let hole = holes.next_if(|of| of.run == *was)?;
        Some(Hole {
            run: *is,
            ..hole.clone()
        })
    });
    let holes = List::new(kept.collect()).expect("they are no more than before");
    let of = Record {
        method,
        address,
        headers,
        body,
        holes,
        ..record.clone()
    };
    (of, room.is_cut)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request_text::RequestText;
    use crate::solving::questions::Told;
    use crate::solving::rows::{self, Solved};
    use apiclient_messages::Str;
    use apiclient_messages::records::{
        Bound, Class, Form, Kept, Kind, Place, Tag, TextsOf, Why, Wire, Words,
    };
    use apiclient_view::surface::ApiRow;
    use apiclient_zone::groups::Groups;
    use apiclient_zone::splits::Splits;

    /// A renderer that says what it likes, as far as the conversation hears it.
    struct Liar(u64);

    impl Liar {
        fn below(&mut self, most: usize) -> usize {
            // Marsaglia's xorshift64.
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % most as u64) as usize
        }

        fn is(&mut self) -> bool {
            self.below(2) == 0
        }

        fn list<T, const N: usize>(
            &mut self,
            most: usize,
            mut one: impl FnMut(&mut Self) -> T,
        ) -> List<T, N> {
            let count = self.below(most + 1);
            List::new((0..count).map(|_| one(self)).collect()).unwrap()
        }

        fn text(&mut self) -> Str<LONGEST> {
            const WORDS: [&str; 24] = [
                "",
                "/",
                "?",
                "&",
                "=",
                "#",
                "a",
                "a/b",
                "&q=",
                "?z=",
                "https://",
                "a.test",
                "é%",
                "<",
                ">",
                "\"",
                "\n",
                "{}",
                "/items/",
                "9",
                "-1",
                ".",
                "null",
                "query Q{a}",
            ];
            let count = self.below(4);
            let words = (0..count).map(|_| WORDS[self.below(WORDS.len())]);
            Str::new(words.collect::<String>()).unwrap()
        }

        fn runs(&mut self) -> Runs {
            self.list(4, |of| Run {
                text: of.is().then(|| of.text()),
                from: of.list(2, |of| Place {
                    source: of.below(4) as u32,
                    from: of.below(6) as u32,
                    to: of.below(6) as u32,
                    kept: Kept::Same,
                    path: of.is().then(|| of.text()),
                }),
            })
        }

        fn words(&mut self) -> Words {
            Words {
                begin: self.text(),
                length: 0,
                behind: None,
            }
        }

        fn kind(&mut self) -> Kind {
            let kinds = [
                Kind::Text,
                Kind::Number,
                Kind::Truth,
                Kind::Null,
                Kind::Json,
            ];
            kinds[self.below(kinds.len())].clone()
        }

        fn json(&mut self, depth: u32, name: Option<Runs>, to: &mut Vec<Node>) {
            let count = self.below(4) as u32;
            let value = match self.below(3 + depth as usize) {
                0 => Value::Object {
                    count,
                    open: self.is(),
                },
                1 => Value::List { count },
                _ => Value::Leaf {
                    kind: self.is().then(|| self.kind()),
                    runs: self.runs(),
                },
            };
            to.push(Node {
                depth,
                name,
                value: value.clone(),
            });
            for _ in 0..count {
                match value {
                    Value::Object { .. } => {
                        let name = self.runs();
                        self.json(depth + 1, Some(name), to);
                    }
                    Value::List { .. } => self.json(depth + 1, None, to),
                    Value::Leaf { .. } => {}
                }
            }
        }

        fn wire(&mut self, depth: u32, tag: Tag, to: &mut Vec<Wired>) {
            let count = self.below(4) as u32;
            let value = match self.below(4 + depth as usize) {
                0 => Holds::Message { count },
                1 => Holds::Frames { count },
                2 => Holds::Bytes { runs: self.runs() },
                _ => Holds::Leaf {
                    kind: self.kind(),
                    runs: self.runs(),
                },
            };
            to.push(Wired {
                depth,
                tag,
                name: self.is().then(|| self.text()),
                value: value.clone(),
            });
            for _ in 0..count {
                let wires = [Wire::Varint, Wire::I64, Wire::Len, Wire::Group, Wire::I32];
                let tag = match value {
                    Holds::Message { .. } => Tag::Field {
                        number: 1 + self.below(3) as u32,
                        wire: wires[self.below(wires.len())],
                    },
                    Holds::Frames { .. } => Tag::Frame { flags: 1 },
                    Holds::Leaf { .. } | Holds::Bytes { .. } => break,
                };
                self.wire(depth + 1, tag, to);
            }
        }

        fn body(&mut self) -> Content {
            const KINDS: [&str; 4] = [
                "",
                "application/json",
                "application/x-www-form-urlencoded",
                "multipart/form-data; boundary=a",
            ];
            let kind = Str::new(KINDS[self.below(4)]).unwrap();
            match self.below(5) {
                0 => Content::Text {
                    kind,
                    runs: self.runs(),
                },
                1 => Content::Bytes { length: 3 },
                2 => Content::Form {
                    kind,
                    entries: self.list(4, |of| Entry {
                        name: of.runs(),
                        value: of.runs(),
                        file: of.is().then(|| of.runs()),
                        kind: of.is().then(|| of.text()),
                    }),
                },
                3 => {
                    let mut nodes = Vec::new();
                    self.json(0, None, &mut nodes);
                    let nodes = List::new(nodes).unwrap();
                    Content::Json { kind, nodes }
                }
                _ => {
                    let mut fields = Vec::new();
                    self.wire(0, Tag::Whole, &mut fields);
                    Content::Wire {
                        kind,
                        form: [Form::Protobuf, Form::Grpc, Form::GrpcText][self.below(3)],
                        fields: List::new(fields).unwrap(),
                    }
                }
            }
        }

        fn record(&mut self) -> Record {
            let names = ["location.hash", "document.cookie", "reply 1 to GET /a", ""];
            Record {
                sources: self.list(4, |of| SourceOf {
                    name: Str::new(names[of.below(4)]).unwrap(),
                    class: [Class::Attacker, Class::Address, Class::Other][of.below(3)].clone(),
                    is_visits: of.is(),
                    texts: of.is().then(|| TextsOf {
                        visit: of.words(),
                        held: of.words(),
                    }),
                    bound: Bound::Something,
                    reply_to: of.is().then_some(9),
                    offers: None,
                }),
                method: self.runs(),
                address: self.runs(),
                headers: self.list(3, |of| HeaderOf {
                    name: of.text(),
                    value: of.runs(),
                }),
                body: self.is().then(|| self.body()),
                holes: self.list(9, |of| Hole {
                    run: of.below(12) as u32,
                    kind: of.kind(),
                    called: of.is().then(|| of.text()),
                    optional: of.is(),
                    text: of.text(),
                    why: [Why::Asked, Why::Made, Why::Server { list: None }][of.below(3)].clone(),
                }),
                given: self.below(2) as u32,
                ..plain()
            }
        }
    }

    fn plain() -> Record {
        Record {
            number: 0,
            alike: 0,
            example_of: None,
            asked: None,
            sources: List::new(vec![]).unwrap(),
            method: List::new(vec![own("POST")]).unwrap(),
            address: List::new(vec![own("https://a.test/")]).unwrap(),
            headers: List::new(vec![]).unwrap(),
            body: None,
            is_page: false,
            written: List::new(vec![]).unwrap(),
            holes: List::new(vec![]).unwrap(),
            at: None,
            needs: None,
            given: 0,
            unexplained: 0,
            assumed: List::new(vec![]).unwrap(),
            made_up: List::new(vec![]).unwrap(),
            heard_of: List::new(vec![]).unwrap(),
            uncalled: None,
        }
    }

    fn own(text: &str) -> Run {
        Run {
            text: Some(Str::new(text).unwrap()),
            from: List::new(vec![]).unwrap(),
        }
    }

    fn row(record: &Record) -> ApiRow {
        let page = Solved {
            address: "https://a.test/",
            partition: "https://a.test",
            is_for_own_site: false,
            reached: Default::default(),
        };
        rows::record(&page, record, None, &Told::default())
    }

    /// All that a person may do with the row.
    fn shown(row: &ApiRow) -> RequestText {
        let of = RequestText::new(row);
        let _ = (of.curl(), of.fetch(), of.http());
        of
    }

    #[test]
    fn no_record_ends_the_host() {
        let (mut groups, splits) = (Groups::default(), Splits::default());
        for seed in 1..=20_000u64 {
            let mut liar = Liar(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let record = liar.record();
            assert!(record.body.as_ref().is_none_or(Content::is_whole), "{seed}");
            let (read, is_cut) = super::read(&record);
            assert_eq!(
                (read.runs(), is_cut),
                (record.runs(), false),
                "{seed}: it is a small one"
            );
            let mut row = row(&record);
            shown(&row);
            // Another request may be a record of the same number.
            row.identity.digest = (seed % 50).into();
            groups.put(&row, &splits);
        }
    }

    /// Each of these is as long as a message lets it be.
    #[test]
    fn a_long_record_is_cut_off() {
        let many = LONGEST / 40;
        let hole = || Run {
            text: None,
            from: List::new(vec![]).unwrap(),
        };
        let leaf = |depth| Node {
            depth,
            name: None,
            value: Value::Leaf {
                kind: None,
                runs: List::new(vec![hole()]).unwrap(),
            },
        };
        let list = |depth, count| Node {
            depth,
            name: None,
            value: Value::List { count },
        };
        let json = |nodes: Vec<Node>| Record {
            body: Some(Content::Json {
                kind: Str::new("application/json").unwrap(),
                nodes: List::new(nodes).unwrap(),
            }),
            ..plain()
        };
        let mut wide = vec![list(0, many as u32)];
        wide.extend((0..many).map(|_| leaf(1)));
        let mut deep: Vec<Node> = (0..many as u32).map(|depth| list(depth, 1)).collect();
        deep.push(leaf(many as u32));
        let name = "n".repeat(LONGEST / 2);
        let named = Record {
            sources: List::new(vec![SourceOf {
                name: Str::new(&*name).unwrap(),
                class: Class::Other,
                is_visits: true,
                texts: None,
                bound: Bound::Nothing,
                reply_to: None,
                offers: None,
            }])
            .unwrap(),
            address: List::new(
                (0..many)
                    .map(|at| Run {
                        text: Some(Str::new("/x").unwrap()),
                        from: List::new(vec![Place {
                            source: 0,
                            from: at as u32,
                            to: at as u32,
                            kept: Kept::Same,
                            path: None,
                        }])
                        .unwrap(),
                    })
                    .collect(),
            )
            .unwrap(),
            ..plain()
        };
        let address = (0..many).flat_map(|_| [own("/"), hole()]);
        let address = Record {
            address: List::new(address.collect()).unwrap(),
            ..plain()
        };
        for (record, members) in [
            (json(wide), MOST_NODES / 2 - 1),
            (json(deep), ABSOLUTE_MAX_DEPTH),
            (named, 0),
            (address, 0),
        ] {
            let row = row(&record);
            assert!(row.is_cut);
            assert_eq!(shown(&row).members.len(), members);
            Groups::default().put(&row, &Splits::default());
        }
    }

    /// What stands behind a node that is left out has what may stand there all the same.
    #[test]
    fn a_hole_moves_with_its_run() {
        let runs = |all: Vec<Run>| List::new(all).unwrap();
        let open = Run {
            text: None,
            from: List::new(vec![]).unwrap(),
        };
        let leaf = |depth| Node {
            depth,
            name: None,
            value: Value::Leaf {
                kind: None,
                runs: runs(vec![open.clone()]),
            },
        };
        let deepest = ABSOLUTE_MAX_DEPTH as u32;
        let list = |depth, count| Node {
            depth,
            name: None,
            value: Value::List { count },
        };
        let mut nodes = vec![list(0, 2)];
        nodes.extend((1..=deepest).map(|depth| list(depth, 1)));
        nodes.extend([leaf(deepest + 1), leaf(1)]);
        let hole = |run, text: &str| Hole {
            run,
            kind: Kind::Number,
            called: None,
            optional: false,
            text: Str::new(text).unwrap(),
            why: Why::Made,
        };
        let record = Record {
            body: Some(Content::Json {
                kind: Str::new("").unwrap(),
                nodes: List::new(nodes).unwrap(),
            }),
            holes: List::new(vec![hole(2, "1"), hole(3, "2")]).unwrap(),
            ..plain()
        };
        let row = row(&record);
        assert!(row.is_cut);
        let last = shown(&row).members.pop().unwrap();
        assert_eq!((last.kind, &last.value[..]), ("number", "2"));
    }
}

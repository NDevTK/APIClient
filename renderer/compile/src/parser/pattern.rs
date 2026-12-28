//! Patterns: ECMAScript §14.3.3 Destructuring Binding Patterns, which are read as such, and §13.15.5 Destructuring
//! Assignment and §15.3 Arrow Function Definitions, whose patterns are read as literals first.

use super::goal::{Goal, Make};
use super::{Parser, STRICT_NAME, Step};
use crate::lexer::{Token, Unit, mark};
use renderer_base::Work;
use renderer_content::store::{Name, Store};
use renderer_content::tree::{At, Declared, List, Node, PropertyKind};

/// A piece of an expression that has to become a pattern. `declares` is for a parameter, and without it the pattern
/// assigns.
#[derive(Clone, Copy, Debug)]
pub enum Convert {
    Target {
        at: At,
        declares: bool,
    },
    /// A target that may have an initializer.
    Element {
        at: At,
        declares: bool,
    },
    Items {
        list: List,
        next: u32,
        object: bool,
        declares: bool,
    },
}

const INVALID: &str = "Invalid destructuring assignment target";
const REST_LAST: &str = "Rest element must be last element";

impl<U: Unit> Parser<U> {
    pub(super) fn binding_target(&mut self, store: &Store, declared: Declared) -> Step {
        let start = self.start();
        if matches!(declared, Declared::Using | Declared::AwaitUsing) && self.word().is_none() {
            return self.unexpected(store);
        }
        let at = self.at();
        if self.is(mark("[")) {
            self.goals.push(Goal::BindingItem {
                start,
                at,
                declared,
            });
        } else if self.is(mark("{")) {
            self.goals.push(Goal::BindingProperty {
                start,
                at,
                declared,
            });
        } else {
            let name = self.check_binding(store, declared)?;
            let node = self.declare(store, name, declared, self.at())?;
            self.done.push(node);
        }
        self.advance()
    }

    pub(super) fn binding_initializer(&mut self) -> Step {
        if !self.is(mark("=")) {
            return Ok(());
        }
        self.context.expressions |= self.context.in_parameters;
        let (make, at, no_in) = (Make::Default, self.at(), false);
        self.plan(&[Goal::Assignment { no_in }, Goal::Make { make, at }]);
        self.advance()
    }

    pub(super) fn binding_item(
        &mut self,
        work: &mut Work,
        [start, at]: [u32; 2],
        declared: Declared,
    ) -> Step {
        if self.is(mark("]")) {
            let list = self.list(start, work);
            self.push(Node::ArrayPattern(list), at);
            return self.advance();
        }
        self.goals.push(Goal::BindingItem {
            start,
            at,
            declared,
        });
        if self.is(mark(",")) {
            self.done.push(0);
            return self.advance();
        }
        if self.is(mark("...")) {
            self.binding_rest(Goal::BindingTarget(declared), mark("]"));
            return self.advance();
        }
        self.plan(&[
            Goal::BindingTarget(declared),
            Goal::BindingInitializer,
            Goal::BindingItemNext,
        ]);
        Ok(())
    }

    /// Plans the target behind `...`, which `end` has to follow.
    pub(super) fn binding_rest(&mut self, target: Goal, end: u32) {
        let (make, at) = (Make::Rest, self.at());
        self.plan(&[target, Goal::Make { make, at }, Goal::BindingRestEnds(end)]);
    }

    pub(super) fn binding_rest_name(&mut self, store: &Store, declared: Declared) -> Step {
        if !matches!(self.lexer.token, Token::Word(_)) {
            return self.error("`...` must be followed by an identifier in declaration contexts");
        }
        self.binding_target(store, declared)
    }

    pub(super) fn binding_rest_ends(&mut self, end: u32) -> Step {
        if self.is(end) {
            return Ok(());
        }
        let assigns = self.is(mark("="));
        self.error(if end == mark(")") && assigns {
            "Rest parameter may not have a default initializer"
        } else if assigns {
            INVALID
        } else if end == mark(")") {
            "Rest parameter must be last formal parameter"
        } else {
            REST_LAST
        })
    }

    pub(super) fn binding_property(
        &mut self,
        store: &Store,
        work: &mut Work,
        [start, at]: [u32; 2],
        declared: Declared,
    ) -> Step {
        if self.is(mark("}")) {
            let list = self.list(start, work);
            self.push(Node::ObjectPattern(list), at);
            return self.advance();
        }
        self.goals.push(Goal::BindingProperty {
            start,
            at,
            declared,
        });
        let at = self.at();
        if self.is(mark("...")) {
            self.binding_rest(Goal::BindingRestName(declared), mark("}"));
            return self.advance();
        }
        self.goals.push(Goal::BindingPropertyNext);
        match self.lexer.token {
            Token::Word(name) => {
                self.not_a_name = self.check_binding(store, declared).err();
                self.goals
                    .push(Goal::BindingAfterKey { name, at, declared });
                return self.advance();
            }
            Token::Mark(t) if t == mark("[") => {
                self.context.expressions |= self.context.in_parameters;
                let make = Make::Computed;
                self.plan(&[
                    Goal::Assignment { no_in: false },
                    Goal::Make { make, at },
                    Goal::Expect(mark("]")),
                    Goal::BindingColon(declared),
                ]);
                return self.advance();
            }
            _ => {}
        }
        if !self.literal_key() {
            return self.unexpected(store);
        }
        self.goals.push(Goal::BindingColon(declared));
        self.advance()
    }

    /// Reads a property name that is a text or a number, if one stands here.
    pub(super) fn literal_key(&mut self) -> bool {
        let node = match self.lexer.token {
            Token::Text(name) => Node::Text(name),
            Token::Number(value) => Node::Number(value),
            Token::BigInt(digits) => Node::BigInt(digits),
            _ => return false,
        };
        self.push(node, self.at());
        true
    }

    pub(super) fn binding_after_key(
        &mut self,
        store: &Store,
        name: Name,
        at: u32,
        declared: Declared,
    ) -> Step {
        self.push(Node::Text(name), at);
        if self.is(mark(":")) {
            return self.binding_colon(store, declared);
        }
        if let Some(error) = self.not_a_name.take() {
            return Err(error);
        }
        let node = self.declare(store, name, declared, at)?;
        self.done.push(node);
        let make = Make::Property(PropertyKind::Shorthand);
        self.plan(&[Goal::BindingInitializer, Goal::Make { make, at }]);
        Ok(())
    }

    pub(super) fn binding_colon(&mut self, store: &Store, declared: Declared) -> Step {
        let (make, at) = (Make::Property(PropertyKind::Value), self.at());
        self.plan(&[
            Goal::BindingTarget(declared),
            Goal::BindingInitializer,
            Goal::Make { make, at },
        ]);
        self.expect(store, mark(":"))
    }

    /// Checks what an assignment writes to, and plans the conversion of a literal into its pattern.
    pub(super) fn assignment_target(&mut self, at: At, place: u32, reason: &'static str) -> Step {
        if !matches!(self.tree.node(at), Node::Array(_) | Node::Object(_)) {
            return self.simple_target(at, place, reason);
        }
        let declares = false;
        self.convert.push(Convert::Target { at, declares });
        self.goals.push(Goal::Convert);
        Ok(())
    }

    pub(super) fn converts(&mut self, store: &Store, work: &mut Work) -> Step {
        while let Some(next) = self.convert.pop() {
            match next {
                Convert::Target { at, declares } => self.convert_target(store, at, declares)?,
                Convert::Element { at, declares } => self.convert_element(at, declares),
                Convert::Items {
                    list,
                    next,
                    object,
                    declares,
                } => self.convert_item(list, next, object, declares)?,
            }
            work.charge(1);
            if work.is_done() && !self.convert.is_empty() {
                self.goals.push(Goal::Convert);
                break;
            }
        }
        Ok(())
    }

    fn convert_target(&mut self, store: &Store, at: At, declares: bool) -> Step {
        let place = self.tree.places[at as usize];
        let (next, object) = (0, matches!(self.tree.node(at), Node::Object(_)));
        match self.tree.node(at) {
            Node::Identifier { name, .. } if name != Name::THIS && name != Name::NEW_TARGET => {
                if self.context.strict && matches!(name, Name::EVAL | Name::ARGUMENTS) {
                    return Self::error_at(place, STRICT_NAME);
                }
                if declares {
                    self.bind(store, name, Declared::Parameter, place)?;
                }
                return Ok(());
            }
            Node::Member { .. } | Node::Index { .. } | Node::PrivateMember { .. } if !declares => {
                return Ok(());
            }
            Node::Group(inner) if !declares => {
                let call = matches!(
                    self.tree.node(self.tree.bare(inner)),
                    Node::Call { .. } | Node::Eval(_)
                );
                if !call {
                    return self.simple_target(inner, place, INVALID);
                }
            }
            Node::Array(list) => {
                self.tree.nodes[at as usize] = Node::ArrayPattern(list);
                self.uncover(at);
                self.convert.push(Convert::Items {
                    list,
                    next,
                    object,
                    declares,
                });
                return Ok(());
            }
            Node::Object(list) => {
                self.tree.nodes[at as usize] = Node::ObjectPattern(list);
                self.uncover(at);
                self.convert.push(Convert::Items {
                    list,
                    next,
                    object,
                    declares,
                });
                return Ok(());
            }
            node @ (Node::ArrayPattern(list) | Node::ObjectPattern(list)) => {
                if declares {
                    self.convert.push(Convert::Items {
                        list,
                        next,
                        object: matches!(node, Node::ObjectPattern(_)),
                        declares,
                    });
                }
                return Ok(());
            }
            _ => {}
        }
        Self::error_at(place, INVALID)
    }

    fn convert_element(&mut self, at: At, declares: bool) {
        let node = self.tree.node(at);
        let at = match node {
            Node::Assign { target, value } | Node::Default { target, value } => {
                self.tree.nodes[at as usize] = Node::Default { target, value };
                self.context.expressions |= declares;
                target
            }
            _ => at,
        };
        self.convert.push(Convert::Target { at, declares });
    }

    fn convert_item(&mut self, list: List, next: u32, object: bool, declares: bool) -> Step {
        let Some(&at) = self.tree.items(list).get(next as usize) else {
            return Ok(());
        };
        let place = self.tree.places[at as usize];
        self.convert.push(Convert::Items {
            list,
            next: next + 1,
            object,
            declares,
        });
        match self.tree.node(at) {
            Node::Nothing => {}
            Node::Spread(target) | Node::Rest(target) => {
                if next + 1 != list.count || self.late_commas.contains_key(&at) {
                    return Self::error_at(place, REST_LAST);
                }
                let of = self.tree.node(target);
                let name = matches!(of, Node::Identifier { .. });
                let pattern = matches!(
                    of,
                    Node::Array(_)
                        | Node::Object(_)
                        | Node::ArrayPattern(_)
                        | Node::ObjectPattern(_)
                );
                if object && (pattern || (declares && !name)) {
                    return Self::error_at(
                        place,
                        if declares {
                            "`...` must be followed by an identifier in declaration contexts"
                        } else {
                            "`...` must be followed by an assignable reference in assignment contexts"
                        },
                    );
                }
                self.tree.nodes[at as usize] = Node::Rest(target);
                let at = target;
                self.convert.push(Convert::Target { at, declares });
            }
            Node::Property { key, value, kind } if object => {
                if !matches!(kind, PropertyKind::Value | PropertyKind::Shorthand) {
                    return Self::error_at(place, INVALID);
                }
                let computed = matches!(self.tree.node(key), Node::Computed(_));
                self.context.expressions |= declares && computed;
                let at = value;
                self.convert.push(Convert::Element { at, declares });
            }
            _ => self.convert.push(Convert::Element { at, declares }),
        }
        Ok(())
    }

    /// The literal became a pattern, which has no error its text would have as an expression.
    fn uncover(&mut self, literal: At) {
        if let Ok(at) = self.covers.binary_search_by_key(&literal, |c| c.literal) {
            self.covers[at].reason = None;
        }
    }
}

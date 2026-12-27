//! ECMAScript §16.2 Modules: import and export declarations.

use super::goal::{Goal, Part, Place};
use super::{Parser, Step};
use crate::lexer::{SyntaxError, Token, Unit, mark};
use renderer_base::Work;
use renderer_content::store::{Name, Store};
use renderer_content::tree::{
    At, Declared, Export, Exported, Import, Node, Part as ModulePart, Request,
};

/// A name in the braces of an export.
#[derive(Clone, Debug)]
struct Specifier {
    local: Name,
    exported: Name,
    at: u32,
    /// Why the local name can be no binding of this module.
    not_a_name: Option<SyntaxError>,
}

/// An import or an export declaration that is read.
#[derive(Clone, Debug, Default)]
pub struct Clause {
    specifier: Option<Name>,
    attributes: Vec<(Name, Name)>,
    imports: Vec<(ModulePart, At)>,
    exports: Vec<Specifier>,
    /// `export *`, and the name it has.
    star: Option<(Option<Name>, u32)>,
    is_default: bool,
}

impl<U: Unit> Parser<U> {
    /// Behind an `import` that is no call and no `import.meta`.
    pub(super) fn begin_import(&mut self, store: &Store) -> Step {
        self.clause = Clause::default();
        match self.lexer.token {
            Token::Text(_) => {
                self.plan(&[Goal::ModuleText, Goal::Attributes, Goal::ClauseEnds]);
                Ok(())
            }
            Token::Word(_) => {
                let name = Name::DEFAULT;
                self.plan(&[Goal::ImportBinding { name }, Goal::ImportAfterDefault]);
                Ok(())
            }
            _ => self.import_clause(store),
        }
    }

    pub(super) fn import_after_default(&mut self) -> Step {
        if self.is(mark(",")) {
            self.goals.push(Goal::ImportClause);
            return self.advance();
        }
        self.goals.push(Goal::FromClause);
        Ok(())
    }

    pub(super) fn import_clause(&mut self, store: &Store) -> Step {
        if self.is(mark("*")) {
            self.goals.push(Goal::ImportNamespace);
        } else if self.is(mark("{")) {
            self.goals.push(Goal::ImportSpecifier);
        } else {
            return self.unexpected(store);
        }
        self.advance()
    }

    pub(super) fn import_namespace(&mut self, store: &Store) -> Step {
        if !self.is_word(Name::AS) {
            return self.unexpected(store);
        }
        self.plan(&[Goal::ImportNamespaceName, Goal::FromClause]);
        self.advance()
    }

    fn import(&mut self, store: &Store, name: Option<Name>, local: Name, at: u32) -> Step {
        let local = self.declare(store, local, Declared::Import, at)?;
        let part = name.map_or(ModulePart::Namespace, ModulePart::Name);
        self.clause.imports.push((part, local));
        Ok(())
    }

    pub(super) fn import_binding(&mut self, store: &Store, name: Option<Name>) -> Step {
        let local = self.check_binding(store, Declared::Import)?;
        self.import(store, name, local, self.at())?;
        self.advance()
    }

    /// ModuleExportName: a word or a text without a lone surrogate.
    fn module_name(&self, store: &Store) -> Result<(Name, bool), SyntaxError> {
        match self.lexer.token {
            Token::Word(name) => Ok((name, false)),
            Token::Text(name) => {
                let units = store.text(name).units();
                if char::decode_utf16(units).any(|c| c.is_err()) {
                    return self.error(
                        "Invalid module export name: contains unpaired surrogate character",
                    );
                }
                Ok((name, true))
            }
            _ => self.unexpected(store),
        }
    }

    pub(super) fn import_specifier(&mut self, store: &Store) -> Step {
        if self.is(mark("}")) {
            self.goals.push(Goal::FromClause);
            return self.advance();
        }
        let at = self.at();
        let (name, is_text) = self.module_name(store)?;
        self.not_a_name = self.check_binding(store, Declared::Import).err();
        self.goals.push(Goal::ImportAfterName { name, at, is_text });
        self.advance()
    }

    pub(super) fn import_after_name(
        &mut self,
        store: &Store,
        name: Name,
        at: u32,
        is_text: bool,
    ) -> Step {
        self.plan(&[Goal::ImportSpecifierNext, Goal::ImportSpecifier]);
        if self.is_word(Name::AS) {
            self.goals.push(Goal::ImportBinding { name });
            return self.advance();
        }
        if is_text {
            return self.unexpected(store);
        }
        if let Some(error) = self.not_a_name.take() {
            return Err(error);
        }
        self.import(store, Some(name), name, at)
    }

    pub(super) fn clause_from(&mut self, store: &Store) -> Step {
        if !self.is_word(Name::FROM) {
            return self.unexpected(store);
        }
        self.plan(&[Goal::ModuleText, Goal::Attributes, Goal::ClauseEnds]);
        self.advance()
    }

    pub(super) fn module_text(&mut self, store: &Store) -> Step {
        let Token::Text(name) = self.lexer.token else {
            return self.unexpected(store);
        };
        self.clause.specifier = Some(name);
        self.advance()
    }

    pub(super) fn attributes(&mut self) -> Step {
        if self.is_word(Name::WITH) {
            self.goals.push(Goal::AttributesOpen);
            return self.advance();
        }
        Ok(())
    }

    pub(super) fn attribute(&mut self, store: &Store) -> Step {
        if self.is(mark("}")) {
            return self.advance();
        }
        let (Token::Word(key) | Token::Text(key)) = self.lexer.token else {
            return self.unexpected(store);
        };
        if self
            .clause
            .attributes
            .iter()
            .any(|(known, _)| *known == key)
        {
            let text = store.text(key);
            return self.error(format!("Import attributes has a duplicate key '{text}'"));
        }
        self.plan(&[
            Goal::AttributeColon { key },
            Goal::AttributeNext,
            Goal::Attribute,
        ]);
        self.advance()
    }

    pub(super) fn attribute_value(&mut self, store: &Store, key: Name) -> Step {
        let Token::Text(value) = self.lexer.token else {
            return self.unexpected(store);
        };
        self.clause.attributes.push((key, value));
        self.advance()
    }

    /// ECMAScript §16.2.1.4 Static Semantics: ModuleRequests: one for each specifier with its attributes.
    fn request(&mut self) -> u32 {
        let specifier = self.clause.specifier.expect("a clause names its module");
        let mut attributes = std::mem::take(&mut self.clause.attributes);
        attributes.sort_unstable_by_key(|(key, _)| key.0);
        let request = Request {
            specifier,
            attributes,
        };
        let requests = &mut self.tree.module.requests;
        let known = self.requested.entry(specifier).or_default();
        if let Some(&same) = known.iter().find(|r| requests[**r as usize] == request) {
            return same;
        }
        let number = super::number(requests.len());
        known.push(number);
        requests.push(request);
        number
    }

    pub(super) fn clause_ends(&mut self, store: &Store) -> Step {
        let request = self.request();
        let clause = std::mem::take(&mut self.clause);
        for (part, local) in clause.imports {
            self.tree.module.imports.push(Import {
                request,
                part,
                local,
            });
        }
        for specifier in clause.exports {
            let part = ModulePart::Name(specifier.local);
            let what = Exported::From { request, part };
            self.export(store, specifier.exported, specifier.at, what)?;
        }
        match clause.star {
            Some((Some(name), at)) => {
                let part = ModulePart::Namespace;
                self.export(store, name, at, Exported::From { request, part })?;
            }
            Some((None, _)) => {
                let part = ModulePart::Namespace;
                let what = Exported::From { request, part };
                self.tree.module.exports.push(Export { name: None, what });
            }
            None => {}
        }
        self.done.push(0);
        self.semicolon(store)
    }

    fn export(&mut self, store: &Store, name: Name, at: u32, what: Exported) -> Step {
        if self.exported.insert(name, at).is_some() {
            let text = store.text(name);
            return Self::error_at(at, format!("Duplicate export of '{text}'"));
        }
        let name = Some(name);
        self.tree.module.exports.push(Export { name, what });
        Ok(())
    }

    pub(super) fn after_export(&mut self, store: &Store) -> Step {
        self.clause = Clause::default();
        if self.is(mark("*")) {
            self.goals.push(Goal::ExportStar);
            return self.advance();
        }
        if self.is(mark("{")) {
            self.goals.push(Goal::ExportSpecifier);
            return self.advance();
        }
        let declares = match self.lexer.token {
            Token::Word(Name::DEFAULT) if !self.lexer.escaped => {
                self.goals.push(Goal::ExportDefault);
                return self.advance();
            }
            Token::Word(
                Name::VAR | Name::LET | Name::CONST | Name::CLASS | Name::FUNCTION | Name::ASYNC,
            ) => !self.lexer.escaped,
            _ => false,
        };
        if !declares {
            return self.unexpected(store);
        }
        self.plan(&[Goal::Statement(Place::List), Goal::ExportDeclared]);
        Ok(())
    }

    pub(super) fn export_star(&mut self) -> Step {
        if self.is_word(Name::AS) {
            self.goals.push(Goal::ExportStarName);
            return self.advance();
        }
        self.clause.star = Some((None, self.at()));
        self.goals.push(Goal::FromClause);
        Ok(())
    }

    pub(super) fn export_star_name(&mut self, store: &Store) -> Step {
        let (name, _) = self.module_name(store)?;
        self.clause.star = Some((Some(name), self.at()));
        self.goals.push(Goal::FromClause);
        self.advance()
    }

    pub(super) fn export_specifier(&mut self, store: &Store) -> Step {
        if self.is(mark("}")) {
            self.goals.push(Goal::ExportAfterSpecifiers);
            return self.advance();
        }
        let at = self.at();
        let (name, is_text) = self.module_name(store)?;
        self.not_a_name = if is_text {
            self.unexpected::<()>(store).err()
        } else {
            self.check_identifier(store, name).err()
        };
        self.goals.push(Goal::ExportAfterName { name, at });
        self.advance()
    }

    pub(super) fn export_after_name(&mut self, name: Name, at: u32) -> Step {
        self.plan(&[Goal::ExportSpecifierNext, Goal::ExportSpecifier]);
        if self.is_word(Name::AS) {
            self.goals.push(Goal::ExportName { name });
            return self.advance();
        }
        self.specify(name, name, at);
        Ok(())
    }

    fn specify(&mut self, local: Name, exported: Name, at: u32) {
        let not_a_name = self.not_a_name.take();
        self.clause.exports.push(Specifier {
            local,
            exported,
            at,
            not_a_name,
        });
    }

    pub(super) fn export_name(&mut self, store: &Store, local: Name) -> Step {
        let (exported, _) = self.module_name(store)?;
        self.specify(local, exported, self.at());
        self.advance()
    }

    pub(super) fn export_after_specifiers(&mut self, store: &Store) -> Step {
        if self.is_word(Name::FROM) {
            self.plan(&[Goal::ModuleText, Goal::Attributes, Goal::ClauseEnds]);
            return self.advance();
        }
        for specifier in std::mem::take(&mut self.clause.exports) {
            if let Some(error) = specifier.not_a_name {
                return Err(error);
            }
            let what = Exported::Local(specifier.local);
            self.export(store, specifier.exported, specifier.at, what)?;
        }
        self.done.push(0);
        self.semicolon(store)
    }

    pub(super) fn export_default(&mut self) -> Step {
        let at = self.at();
        self.clause.is_default = true;
        if self.is_word(Name::FUNCTION) {
            self.export_function(at, false);
            return self.advance();
        }
        if self.is_word(Name::CLASS) {
            let part = Part::Default;
            self.plan(&[Goal::ClassName { from: at, part }, Goal::ExportDeclared]);
            return self.advance();
        }
        if self.is_word(Name::ASYNC) {
            self.goals.push(Goal::ExportDefaultAsync { at });
            return self.advance();
        }
        let no_in = false;
        self.plan(&[
            Goal::Assignment { no_in },
            Goal::ExportValue { at },
            Goal::Semicolon,
        ]);
        Ok(())
    }

    fn export_function(&mut self, from: u32, is_async: bool) {
        let part = Part::Default;
        self.plan(&[
            Goal::FunctionStar {
                from,
                is_async,
                part,
            },
            Goal::ExportDeclared,
        ]);
    }

    pub(super) fn export_default_async(&mut self, at: u32) -> Step {
        if self.is_word(Name::FUNCTION) && !self.lexer.after_line {
            self.export_function(at, true);
            return self.advance();
        }
        let (no_in, place) = (false, None);
        self.plan(&[
            Goal::AfterAsync { at, no_in, place },
            Goal::ExportValue { at },
            Goal::Semicolon,
        ]);
        Ok(())
    }

    pub(super) fn export_value(&mut self, store: &Store, at: u32) -> Step {
        let value = self.pop();
        self.name_value(value, Name::DEFAULT);
        let name = Name::STAR_DEFAULT;
        let target = self.declare(store, name, Declared::Let, at)?;
        let binding = self.names.here(name).expect("just declared");
        self.tree.bindings[binding as usize].ready = self.at();
        self.push(Node::Declare { target, value }, at);
        self.export(store, Name::DEFAULT, at, Exported::Local(name))
    }

    pub(super) fn export_declared(&mut self, store: &Store, work: &mut Work) -> Step {
        let statement = self.top();
        let list = match self.tree.node(statement) {
            Node::Statements(list) => list,
            Node::Nothing | Node::Declare { .. } => {
                let (name, at) = self.declared.take().expect("a function or a class");
                let exported = if self.clause.is_default {
                    Name::DEFAULT
                } else {
                    name
                };
                return self.export(store, exported, at, Exported::Local(name));
            }
            _ => {
                let at = self.tree.places[statement as usize];
                return Self::error_at(at, "Unexpected token in an export declaration");
            }
        };
        let mut names = Vec::new();
        for i in 0..list.count {
            let declaration = self.tree.items(list)[i as usize];
            let Node::Declare { target, .. } = self.tree.node(declaration) else {
                unreachable!("a declaration is a list of its targets");
            };
            self.bound_names(target, &mut names);
        }
        work.charge(names.len() as u64);
        for (name, at) in names {
            self.export(store, name, at, Exported::Local(name))?;
        }
        Ok(())
    }

    /// ECMAScript §16.2.1.1 Static Semantics: Early Errors: what a module exports of its own is declared in it.
    pub(super) fn check_exports(&mut self, store: &Store, work: &mut Work, next: u32) -> Step {
        let exports = &self.tree.module.exports;
        for (i, export) in exports.iter().enumerate().skip(next as usize) {
            if work.is_done() {
                let next = super::number(i);
                self.goals.push(Goal::CheckExports { next });
                return Ok(());
            }
            work.charge(1);
            if let Exported::Local(name) = export.what
                && !self.names.declares(name)
            {
                let at = export.name.and_then(|n| self.exported.get(&n).copied());
                let text = store.text(name);
                return Self::error_at(
                    at.unwrap_or(0),
                    format!("Export '{text}' is not defined in module"),
                );
            }
        }
        Ok(())
    }
}

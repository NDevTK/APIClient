//! BoringSSL pki/nist_pkits_unittest.h and nist_pkits_unittest.cc at b780f192: PkitsTestInfo and the PkitsTest
//! fixture that runs a PKITS case through a delegate. The cases are pki/testdata/nist-pkits/pkits_testcases-inl.h,
//! which BoringSSL inlines as C++ and this port reads at run time with `read_pkits_testcases`, so every
//! expectation comes from that file and none is retyped.

use std::collections::BTreeSet;

use super::certificate_policies::ANY_POLICY_OID;
use super::parse_values::GeneralizedTime;
use super::test_helpers::read_test_file;
use super::verify_certificate_chain::{
    InitialAnyPolicyInhibit, InitialExplicitPolicy, InitialPolicyMappingInhibit,
};

/// 2.16.840.1.101.3.2.1.48.1
const TEST_POLICY_1: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x02, 0x01, 0x30, 0x01];
/// 2.16.840.1.101.3.2.1.48.2
const TEST_POLICY_2: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x02, 0x01, 0x30, 0x02];
/// 2.16.840.1.101.3.2.1.48.3
const TEST_POLICY_3: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x02, 0x01, 0x30, 0x03];
/// 2.16.840.1.101.3.2.1.48.6
const TEST_POLICY_6: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x02, 0x01, 0x30, 0x06];

/// SetPolicySetFromString: comma-separated symbolic names, each trimmed of whitespace. The trim keeps
/// `line.substr(start, end + 1)`'s clamped length, which differs from `start..=end` only on trailing whitespace.
fn set_policy_set_from_string(policy_names: &str) -> BTreeSet<&'static [u8]> {
    const WHITESPACE: &[char] = &[' ', '\n', '\t', '\r', '\x0c', '\x0b'];
    let mut out = BTreeSet::new();
    for line in policy_names.split(',') {
        let Some(start) = line.find(|c| !WHITESPACE.contains(&c)) else {
            continue;
        };
        let end = line
            .rfind(|c| !WHITESPACE.contains(&c))
            .expect("a non-whitespace byte exists");
        let policy_name = &line[start..line.len().min(start + end + 1)];
        out.insert(match policy_name {
            "anyPolicy" => ANY_POLICY_OID,
            "NIST-test-policy-1" => TEST_POLICY_1,
            "NIST-test-policy-2" => TEST_POLICY_2,
            "NIST-test-policy-3" => TEST_POLICY_3,
            "NIST-test-policy-6" => TEST_POLICY_6,
            _ => panic!("Unknown policy name: {policy_name}"),
        });
    }
    out
}

/// PkitsTestInfo: a case's inputs and expected outputs other than its certificates.
#[derive(Clone)]
pub struct PkitsTestInfo {
    /// The PKITS test number, such as "4.1.1".
    pub test_number: String,
    pub initial_policy_set: BTreeSet<&'static [u8]>,
    pub initial_explicit_policy: InitialExplicitPolicy,
    pub initial_policy_mapping_inhibit: InitialPolicyMappingInhibit,
    pub initial_inhibit_any_policy: InitialAnyPolicyInhibit,
    /// When PKITS was published.
    pub time: GeneralizedTime,
    pub should_validate: bool,
    pub user_constrained_policy_set: BTreeSet<&'static [u8]>,
}

impl Default for PkitsTestInfo {
    /// The default settings: initial-policy-set {anyPolicy}, an expected user-constrained set of
    /// {NIST-test-policy-1}, every initial flag false.
    fn default() -> Self {
        Self {
            test_number: String::new(),
            initial_policy_set: set_policy_set_from_string("anyPolicy"),
            initial_explicit_policy: InitialExplicitPolicy::False,
            initial_policy_mapping_inhibit: InitialPolicyMappingInhibit::False,
            initial_inhibit_any_policy: InitialAnyPolicyInhibit::False,
            time: GeneralizedTime {
                year: 2011,
                month: 4,
                day: 15,
                hours: 0,
                minutes: 0,
                seconds: 0,
            },
            should_validate: false,
            user_constrained_policy_set: set_policy_set_from_string("NIST-test-policy-1"),
        }
    }
}

/// One TYPED_TEST_P of pkits_testcases-inl.h.
pub struct PkitsTestCase {
    pub name: String,
    pub certs: Vec<String>,
    pub crls: Vec<String>,
    pub info: PkitsTestInfo,
}

/// One TYPED_TEST_SUITE_P of pkits_testcases-inl.h, its cases in the order REGISTER_TYPED_TEST_SUITE_P lists.
pub struct PkitsTestSuite {
    pub name: String,
    pub tests: Vec<PkitsTestCase>,
}

#[derive(Debug, PartialEq)]
enum Token {
    Ident(String),
    Str(String),
    Punct(char),
}

/// The C++ tokens of the generated header: comments and preprocessor lines (with their continuations) dropped,
/// adjacent string literals kept apart, since the generator writes none.
fn tokenize(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut continued_directive = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if continued_directive || trimmed.starts_with('#') {
            continued_directive = line.ends_with('\\');
            continue;
        }
        let code = trimmed
            .split("//")
            .next()
            .expect("split yields a first piece");
        let mut chars = code.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                c if c.is_whitespace() => {}
                '"' => {
                    let mut s = String::new();
                    loop {
                        match chars.next().expect("a string literal ends on its line") {
                            '"' => break,
                            '\\' => panic!("the generated header has no escapes"),
                            c => s.push(c),
                        }
                    }
                    tokens.push(Token::Str(s));
                }
                c if c.is_ascii_alphabetic() || c == '_' => {
                    let mut s = String::from(c);
                    while let Some(&n) = chars
                        .peek()
                        .filter(|n| n.is_ascii_alphanumeric() || **n == '_')
                    {
                        s.push(n);
                        chars.next();
                    }
                    tokens.push(Token::Ident(s));
                }
                c if "(){}[];,=<>*:.-".contains(c) => tokens.push(Token::Punct(c)),
                c => panic!("unexpected character {c:?} in pkits_testcases-inl.h"),
            }
        }
    }
    tokens
}

struct Reader {
    tokens: Vec<Token>,
    pos: usize,
}

impl Reader {
    fn next(&mut self) -> &Token {
        let t = self
            .tokens
            .get(self.pos)
            .expect("pkits_testcases-inl.h ends mid-construct");
        self.pos += 1;
        t
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn ident(&mut self) -> String {
        let pos = self.pos;
        match self.next() {
            Token::Ident(s) => s.clone(),
            t => panic!("expected an identifier at token {pos}, found {t:?}"),
        }
    }

    fn string(&mut self) -> String {
        let pos = self.pos;
        match self.next() {
            Token::Str(s) => s.clone(),
            t => panic!("expected a string literal at token {pos}, found {t:?}"),
        }
    }

    fn bool(&mut self) -> bool {
        match self.ident().as_str() {
            "true" => true,
            "false" => false,
            s => panic!("expected a bool, found {s}"),
        }
    }

    /// Consumes `expected`, a space-separated run of identifiers and single punctuation characters.
    fn expect(&mut self, expected: &str) {
        for word in expected.split(' ') {
            let pos = self.pos;
            let t = self.next();
            let ok = match t {
                Token::Ident(s) => s == word,
                Token::Punct(c) => word.len() == 1 && word.starts_with(*c),
                Token::Str(_) => false,
            };
            assert!(ok, "expected `{word}` at token {pos}, found {t:?}");
        }
    }

    /// `{ "a", "b" }`, after `const char* const NAME[] =`.
    fn string_array(&mut self, name: &str) -> Vec<String> {
        self.expect(&format!("const char * const {name} [ ] = {{"));
        let mut out = vec![self.string()];
        while self.peek() == Some(&Token::Punct(',')) {
            self.next();
            out.push(self.string());
        }
        self.expect("} ;");
        out
    }

    /// One TYPED_TEST_P body, through its closing brace.
    fn test_body(&mut self, name: String) -> PkitsTestCase {
        let certs = self.string_array("certs");
        let crls = self.string_array("crls");
        self.expect("PkitsTestInfo info ;");
        let mut info = PkitsTestInfo::default();
        let mut has_test_number = false;
        let mut has_should_validate = false;
        loop {
            match self.ident().as_str() {
                "this" => break,
                "info" => {}
                s => panic!("{name}: unexpected statement starting {s}"),
            }
            self.expect(".");
            let member = self.ident();
            match member.as_str() {
                "test_number" => {
                    self.expect("=");
                    info.test_number = self.string();
                    has_test_number = true;
                }
                "should_validate" => {
                    self.expect("=");
                    info.should_validate = self.bool();
                    has_should_validate = true;
                }
                "SetInitialPolicySet" | "SetUserConstrainedPolicySet" => {
                    self.expect("(");
                    let set = set_policy_set_from_string(&self.string());
                    if member == "SetInitialPolicySet" {
                        info.initial_policy_set = set;
                    } else {
                        info.user_constrained_policy_set = set;
                    }
                    self.expect(")");
                }
                "SetInitialExplicitPolicy" => {
                    self.expect("(");
                    info.initial_explicit_policy = if self.bool() {
                        InitialExplicitPolicy::True
                    } else {
                        InitialExplicitPolicy::False
                    };
                    self.expect(")");
                }
                "SetInitialPolicyMappingInhibit" => {
                    self.expect("(");
                    info.initial_policy_mapping_inhibit = if self.bool() {
                        InitialPolicyMappingInhibit::True
                    } else {
                        InitialPolicyMappingInhibit::False
                    };
                    self.expect(")");
                }
                "SetInitialInhibitAnyPolicy" => {
                    self.expect("(");
                    info.initial_inhibit_any_policy = if self.bool() {
                        InitialAnyPolicyInhibit::True
                    } else {
                        InitialAnyPolicyInhibit::False
                    };
                    self.expect(")");
                }
                m => panic!("{name}: unexpected member info.{m}"),
            }
            self.expect(";");
        }
        self.expect("- > RunTest ( certs , crls , info ) ; }");
        assert!(
            has_test_number && has_should_validate,
            "{name} states its number and verdict"
        );
        PkitsTestCase {
            name,
            certs,
            crls,
            info,
        }
    }
}

/// Reads pkits_testcases-inl.h: each suite's cases, checked against the suite's registration list.
pub fn read_pkits_testcases() -> Vec<PkitsTestSuite> {
    let bytes = read_test_file("testdata/nist-pkits/pkits_testcases-inl.h");
    let text = String::from_utf8(bytes).expect("the header is UTF-8");
    let mut r = Reader {
        tokens: tokenize(&text),
        pos: 0,
    };
    let mut suites: Vec<PkitsTestSuite> = Vec::new();
    while r.peek().is_some() {
        match r.ident().as_str() {
            "template" => {
                r.expect("< typename PkitsTestDelegate > class");
                let name = r.ident();
                r.expect(": public PkitsTest < PkitsTestDelegate > { } ; TYPED_TEST_SUITE_P (");
                r.expect(&format!("{name} ) ;"));
                suites.push(PkitsTestSuite {
                    name,
                    tests: Vec::new(),
                });
            }
            "WRAPPED_TYPED_TEST_P" => {
                r.expect("(");
                let suite = r.ident();
                r.expect(",");
                let name = r.ident();
                r.expect(") {");
                let current = suites.last_mut().expect("a test follows its suite");
                assert_eq!(
                    current.name, suite,
                    "{name} is defined inside its own suite"
                );
                let case = r.test_body(name);
                current.tests.push(case);
            }
            "WRAPPED_REGISTER_TYPED_TEST_SUITE_P" => {
                r.expect("(");
                let suite = r.ident();
                let mut registered = Vec::new();
                while r.peek() == Some(&Token::Punct(',')) {
                    r.next();
                    registered.push(r.ident());
                }
                r.expect(") ;");
                let current = suites.last().expect("a registration follows its suite");
                assert_eq!(current.name, suite);
                let defined: Vec<&str> = current.tests.iter().map(|t| t.name.as_str()).collect();
                assert_eq!(
                    defined, registered,
                    "{suite} registers each case it defines, in order"
                );
            }
            s => panic!("unexpected top-level token {s} in pkits_testcases-inl.h"),
        }
    }
    suites
}

/// A PkitsTestDelegate's RunTest: the case's DER certificates (trust anchor first) and CRLs.
pub type PkitsTestDelegate = fn(&[Vec<u8>], &[Vec<u8>], &PkitsTestInfo);

/// PkitsTest::RunTest: reads the case's files and runs the delegate, with the expectations BoringSSL changes
/// from PKITS.pdf: an empty user-constrained set where an invalid signature short-circuits (4.1.2, 4.1.3,
/// 4.1.6), failure for DSA, which is unsupported (4.1.4, 4.1.5), and failure for uniformResourceIdentifier name
/// constraints, which are unsupported (4.13.34, 4.13.36).
pub fn run_test(case: &PkitsTestCase, delegate: PkitsTestDelegate) {
    let cert_ders: Vec<Vec<u8>> = case
        .certs
        .iter()
        .map(|s| read_test_file(&format!("testdata/nist-pkits/certs/{s}.crt")))
        .collect();
    let crl_ders: Vec<Vec<u8>> = case
        .crls
        .iter()
        .map(|s| read_test_file(&format!("testdata/nist-pkits/crls/{s}.crl")))
        .collect();
    let info = &case.info;
    let mut modified_info = info.clone();
    match info.test_number.as_str() {
        "4.1.2" | "4.1.3" | "4.1.6" => modified_info.user_constrained_policy_set.clear(),
        "4.1.4" | "4.1.5" => {
            modified_info.user_constrained_policy_set.clear();
            modified_info.should_validate = false;
        }
        "4.13.34" | "4.13.36" => modified_info.should_validate = false,
        _ => {}
    }
    delegate(&cert_ders, &crl_ders, &modified_info);
}

/// INSTANTIATE_TYPED_TEST_SUITE_P for one suite: runs each case but those named in `disabled` (gtest's DISABLED_
/// prefix), and fails with every failing case's name, as gtest reports each EXPECT. Returns the number run.
pub fn run_typed_test_suite(suite: &str, disabled: &[&str], delegate: PkitsTestDelegate) -> usize {
    let suites = read_pkits_testcases();
    let suite = suites
        .iter()
        .find(|s| s.name == suite)
        .unwrap_or_else(|| panic!("no suite {suite} in pkits_testcases-inl.h"));
    for name in disabled {
        assert!(
            suite.tests.iter().any(|t| t.name == *name),
            "disabled case {name} is in {}",
            suite.name
        );
    }
    let mut failures = Vec::new();
    let mut ran = 0;
    for case in suite
        .tests
        .iter()
        .filter(|t| !disabled.contains(&t.name.as_str()))
    {
        ran += 1;
        let result = std::panic::catch_unwind(|| run_test(case, delegate));
        if result.is_err() {
            failures.push(format!("{} ({})", case.name, case.info.test_number));
        }
    }
    assert!(failures.is_empty(), "{}: failed {failures:?}", suite.name);
    ran
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reader's census of the header, which also checks each suite against its registration list: 16
    /// suites and 249 cases, as `grep -c 'info.test_number =' pkits_testcases-inl.h` counts them.
    #[test]
    fn reads_every_case() {
        let suites = read_pkits_testcases();
        assert_eq!(suites.len(), 16);
        assert_eq!(suites.iter().map(|s| s.tests.len()).sum::<usize>(), 249);
    }

    #[test]
    fn policy_set_from_string() {
        assert!(set_policy_set_from_string("").is_empty());
        assert_eq!(
            set_policy_set_from_string("NIST-test-policy-1,NIST-test-policy-2"),
            BTreeSet::from([TEST_POLICY_1, TEST_POLICY_2])
        );
        assert_eq!(
            set_policy_set_from_string("anyPolicy, NIST-test-policy-6"),
            BTreeSet::from([ANY_POLICY_OID, TEST_POLICY_6])
        );
    }
}

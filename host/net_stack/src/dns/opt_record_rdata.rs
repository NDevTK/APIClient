//! net/dns/opt_record_rdata.cc at 159.0.8154.112: the OPT pseudo-record's RDATA (RFC 6891 §6.1.2 Wire Format),
//! a sequence of options, each a code, a length and that many octets. Padding (RFC 7830) and Extended DNS
//! Errors (RFC 8914) have their own classes; any other code is an UnknownOpt.

use std::any::Any;
use std::fmt::Debug;

use super::public::dns_protocol;
use super::record_rdata::RecordRdata;
use crate::base::features;
use crate::base::json::json_reader::{ABSOLUTE_MAX_DEPTH, JSON_PARSE_RFC, read};
use crate::base::string_util::is_string_utf8;
use crate::base::values::DictValue;

/// Opt: one option of the RDATA. Two options are equal when their codes and data are, whatever their classes.
pub trait Opt: Any + Debug {
    fn get_code(&self) -> u16;
    fn data(&self) -> &[u8];
}

impl PartialEq for dyn Opt {
    fn eq(&self, other: &dyn Opt) -> bool {
        self.get_code() == other.get_code() && self.data() == other.data()
    }
}

/// Opt::kHeaderSize: the option's code and length.
pub const OPT_HEADER_SIZE: usize = 4;

/// FilteringDetails: one `fdbs` entry of a Structured DNS Error's extra text
/// (draft-nottingham-public-resolver-errors-02): the filtering database operator (`db`) and incident (`id`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FilteringDetails {
    pub database_operator_id: String,
    pub incident_id: String,
}

/// EdeInfoCode: the IANA Extended DNS Error codes (RFC 8914 §5.2 New Registry for Extended DNS Error Codes), and
/// UnrecognizedErrorCode for any other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdeInfoCode {
    OtherError,
    UnsupportedDnskeyAlgorithm,
    UnsupportedDsDigestType,
    StaleAnswer,
    ForgedAnswer,
    DnssecIndeterminate,
    DnssecBogus,
    SignatureExpired,
    SignatureNotYetValid,
    DnskeyMissing,
    RrsigsMissing,
    NoZoneKeyBitSet,
    NsecMissing,
    CachedError,
    NotReady,
    Blocked,
    Censored,
    Filtered,
    Prohibited,
    StaleNxdomainAnswer,
    NotAuthoritative,
    NotSupported,
    NoReachableAuthority,
    NetworkError,
    InvalidData,
    SignatureExpiredBeforeValid,
    TooEarly,
    UnsupportedNsec3IterationsValue,
    UnrecognizedErrorCode,
}

/// EdeOpt: an Extended DNS Error option (RFC 8914 §2 Extended DNS Error EDNS0 Option Format), an info code and
/// UTF-8 extra text.
#[derive(Debug)]
pub struct EdeOpt {
    data: Vec<u8>,
    info_code: u16,
    extra_text: String,
    filtering_details: Vec<FilteringDetails>,
}

/// SerializeEdeOpt: the info code, then the extra text.
fn serialize_ede_opt(info_code: u16, extra_text: &str) -> Vec<u8> {
    let mut buf = Vec::with_capacity(2 + extra_text.len());
    buf.extend_from_slice(&info_code.to_be_bytes());
    buf.extend_from_slice(extra_text.as_bytes());
    buf
}

/// GetFilteringDetailsString: `dict[key]` when it is a string IsStringUTF8 accepts.
fn get_filtering_details_string(dict: &DictValue, key: &str) -> Option<String> {
    let val = dict.find_string(key)?;
    if !is_string_utf8(val.as_bytes()) {
        return None;
    }
    Some(val.to_owned())
}

/// ParseFilteringDetails: each `fdbs` entry of the JSON object `json` that has both a `db` and an `id`; none when
/// `json` is not such an object.
fn parse_filtering_details(json: &str) -> Vec<FilteringDetails> {
    let Some(value) = read(json.as_bytes(), JSON_PARSE_RFC, ABSOLUTE_MAX_DEPTH) else {
        return Vec::new();
    };
    let Some(dict) = value.get_if_dict() else {
        return Vec::new();
    };
    let Some(dbs) = dict.find_list("fdbs") else {
        return Vec::new();
    };
    let mut filtering_details = Vec::new();
    for entry in dbs.iter().filter_map(|fdb| fdb.get_if_dict()) {
        if let (Some(db), Some(id)) = (
            get_filtering_details_string(entry, "db"),
            get_filtering_details_string(entry, "id"),
        ) {
            filtering_details.push(FilteringDetails {
                database_operator_id: db,
                incident_id: id,
            });
        }
    }
    filtering_details
}

impl EdeOpt {
    pub const OPT_CODE: u16 = dns_protocol::EDNS_EXTENDED_DNS_ERROR;

    /// The option for `info_code` and `extra_text`, which must pass IsStringUTF8.
    pub fn new(info_code: u16, extra_text: String) -> Self {
        let data = serialize_ede_opt(info_code, &extra_text);
        assert!(
            is_string_utf8(extra_text.as_bytes()),
            "an EDE option's extra text holds a non-character: {extra_text:?}"
        );
        Self {
            data,
            info_code,
            extra_text,
            filtering_details: Vec::new(),
        }
    }

    /// Create: the option `data` holds, or None when it is shorter than an info code or its extra text fails
    /// IsStringUTF8. Under kUseStructuredDnsErrors the extra text's filtering details are read.
    pub fn create(data: &[u8]) -> Option<Self> {
        let (info_code, extra_text) = data.split_first_chunk::<2>()?;
        if !is_string_utf8(extra_text) {
            return None;
        }
        let extra_text =
            String::from_utf8(extra_text.to_vec()).expect("IsStringUTF8 accepts only UTF-8");
        let mut ede = Self::new(u16::from_be_bytes(*info_code), extra_text);
        if features::use_structured_dns_errors() {
            ede.filtering_details = parse_filtering_details(&ede.extra_text);
        }
        Some(ede)
    }

    /// CreateStructuredErrorsRequest: the option a query carries to say it reads Structured DNS Errors, Other
    /// Error with no extra text.
    pub fn create_structured_errors_request() -> Self {
        Self::new(0, String::new())
    }

    pub fn info_code(&self) -> u16 {
        self.info_code
    }

    pub fn extra_text(&self) -> &str {
        &self.extra_text
    }

    pub fn filtering_details(&self) -> &[FilteringDetails] {
        &self.filtering_details
    }

    /// GetEnumFromInfoCode for this option's info code.
    pub fn get_enum_from_info_code(&self) -> EdeInfoCode {
        Self::enum_from_info_code(self.info_code)
    }

    /// GetEnumFromInfoCode: the registry's name for `info_code`.
    pub fn enum_from_info_code(info_code: u16) -> EdeInfoCode {
        use EdeInfoCode::*;
        const CODES: [EdeInfoCode; 28] = [
            OtherError,
            UnsupportedDnskeyAlgorithm,
            UnsupportedDsDigestType,
            StaleAnswer,
            ForgedAnswer,
            DnssecIndeterminate,
            DnssecBogus,
            SignatureExpired,
            SignatureNotYetValid,
            DnskeyMissing,
            RrsigsMissing,
            NoZoneKeyBitSet,
            NsecMissing,
            CachedError,
            NotReady,
            Blocked,
            Censored,
            Filtered,
            Prohibited,
            StaleNxdomainAnswer,
            NotAuthoritative,
            NotSupported,
            NoReachableAuthority,
            NetworkError,
            InvalidData,
            SignatureExpiredBeforeValid,
            TooEarly,
            UnsupportedNsec3IterationsValue,
        ];
        CODES
            .get(usize::from(info_code))
            .copied()
            .unwrap_or(UnrecognizedErrorCode)
    }
}

impl Opt for EdeOpt {
    fn get_code(&self) -> u16 {
        Self::OPT_CODE
    }
    fn data(&self) -> &[u8] {
        &self.data
    }
}

/// PaddingOpt: a Padding option (RFC 7830 §3 The "Padding" Option).
#[derive(Debug)]
pub struct PaddingOpt {
    data: Vec<u8>,
}

impl PaddingOpt {
    pub const OPT_CODE: u16 = dns_protocol::EDNS_PADDING;

    /// The option whose data is `padding`.
    pub fn new(padding: &[u8]) -> Self {
        Self {
            data: padding.to_vec(),
        }
    }

    /// `padding_len` zero octets of data; the option's header is not counted.
    pub fn with_len(padding_len: u16) -> Self {
        Self {
            data: vec![0; usize::from(padding_len)],
        }
    }
}

impl Opt for PaddingOpt {
    fn get_code(&self) -> u16 {
        Self::OPT_CODE
    }
    fn data(&self) -> &[u8] {
        &self.data
    }
}

/// UnknownOpt: an option whose code has no class of its own. Only the parser makes one, so an option with a
/// class is never held as unknown.
#[derive(Debug)]
pub struct UnknownOpt {
    code: u16,
    data: Vec<u8>,
}

impl UnknownOpt {
    fn new(code: u16, data: &[u8]) -> Self {
        assert!(
            !OptRecordRdata::OPTS_WITH_DEDICATED_CLASSES.contains(&code),
            "option code {code} has its own class"
        );
        Self {
            code,
            data: data.to_vec(),
        }
    }

    /// CreateForTesting.
    #[cfg(test)]
    pub(crate) fn create_for_testing(code: u16, data: &[u8]) -> Box<Self> {
        Box::new(Self::new(code, data))
    }
}

impl Opt for UnknownOpt {
    fn get_code(&self) -> u16 {
        self.code
    }
    fn data(&self) -> &[u8] {
        &self.data
    }
}

/// OptRecordRdata: the options in insertion order beside the RDATA's wire form.
#[derive(Debug, Default)]
pub struct OptRecordRdata {
    opts: Vec<Box<dyn Opt>>,
    buf: Vec<u8>,
}

impl OptRecordRdata {
    pub const TYPE: u16 = dns_protocol::TYPE_OPT;
    pub const OPTS_WITH_DEDICATED_CLASSES: [u16; 2] = [
        dns_protocol::EDNS_PADDING,
        dns_protocol::EDNS_EXTENDED_DNS_ERROR,
    ];

    pub fn new() -> Self {
        Self::default()
    }

    /// Create: the options `data` holds; None when an option overruns `data` or an EDE option does not parse.
    pub fn create(data: &[u8]) -> Option<Self> {
        let mut rdata = Self {
            opts: Vec::new(),
            buf: data.to_vec(),
        };
        let mut reader = data;
        while !reader.is_empty() {
            let (code, rest) = reader.split_first_chunk::<2>()?;
            let (size, rest) = rest.split_first_chunk::<2>()?;
            let size = usize::from(u16::from_be_bytes(*size));
            let opt_data = rest.get(..size)?;
            reader = &rest[size..];
            let opt: Box<dyn Opt> = match u16::from_be_bytes(*code) {
                dns_protocol::EDNS_PADDING => Box::new(PaddingOpt::new(opt_data)),
                dns_protocol::EDNS_EXTENDED_DNS_ERROR => Box::new(EdeOpt::create(opt_data)?),
                code => Box::new(UnknownOpt::new(code, opt_data)),
            };
            rdata.opts.push(opt);
        }
        Some(rdata)
    }

    /// The RDATA's wire form.
    pub fn buf(&self) -> &[u8] {
        &self.buf
    }

    /// AddOpt: `opt` appended to the options and to the wire form.
    pub fn add_opt(&mut self, opt: Box<dyn Opt>) {
        let data = opt.data();
        let len = u16::try_from(data.len()).expect("an option's data fits its 16-bit length");
        self.buf.extend_from_slice(&opt.get_code().to_be_bytes());
        self.buf.extend_from_slice(&len.to_be_bytes());
        self.buf.extend_from_slice(data);
        self.opts.push(opt);
    }

    /// ContainsOptCode.
    pub fn contains_opt_code(&self, opt_code: u16) -> bool {
        self.opts.iter().any(|opt| opt.get_code() == opt_code)
    }

    pub fn opt_count(&self) -> usize {
        self.opts.len()
    }

    /// GetOpts: the options by code, insertion order breaking ties.
    pub fn get_opts(&self) -> Vec<&dyn Opt> {
        let mut opts: Vec<&dyn Opt> = self.opts.iter().map(|opt| &**opt).collect();
        opts.sort_by_key(|opt| opt.get_code());
        opts
    }

    /// GetEdeOpts: the EDE options in insertion order.
    pub fn get_ede_opts(&self) -> Vec<&EdeOpt> {
        self.opts_of::<EdeOpt>()
    }

    /// GetPaddingOpts: the Padding options in insertion order.
    pub fn get_padding_opts(&self) -> Vec<&PaddingOpt> {
        self.opts_of::<PaddingOpt>()
    }

    fn opts_of<T: Opt>(&self) -> Vec<&T> {
        self.opts
            .iter()
            .filter_map(|opt| (&**opt as &dyn Any).downcast_ref::<T>())
            .collect()
    }
}

impl RecordRdata for OptRecordRdata {
    /// IsEqual: the same options in the same order, as the wire forms compare.
    fn is_equal(&self, other: &dyn RecordRdata) -> bool {
        (other as &dyn Any)
            .downcast_ref::<Self>()
            .is_some_and(|other| other.buf == self.buf)
    }
    fn type_(&self) -> u16 {
        Self::TYPE
    }
}

impl PartialEq for OptRecordRdata {
    fn eq(&self, other: &Self) -> bool {
        self.is_equal(other)
    }
}

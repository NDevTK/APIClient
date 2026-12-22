//! net/dns/https_record_rdata.cc at 159.0.8154.112: the HTTPS record's RDATA (RFC 9460 §2.2 RDATA Wire Format),
//! in AliasMode (priority 0) or ServiceMode with its SvcParams. The service params feed connection setup: ALPN
//! and no-default-alpn the h3 upgrade, ech the ECH config list, the hints and the port the endpoint.

use std::any::Any;
use std::collections::BTreeSet;

use super::dns_names_util::{
    network_to_dotted_name_from, read_u8_length_prefixed, read_u16_length_prefixed,
};
use super::public::dns_protocol;
use super::record_rdata::{RecordRdata, has_valid_size};
use crate::base::ip_address::IpAddress;

/// HttpsRecordPriority: SvcPriority.
pub type HttpsRecordPriority = u16;

/// kSupportedKeys: the SvcParamKeys ServiceFormHttpsRecordRdata reads.
const SUPPORTED_KEYS: [u16; 8] = [
    dns_protocol::HTTPS_SERVICE_PARAM_KEY_MANDATORY,
    dns_protocol::HTTPS_SERVICE_PARAM_KEY_ALPN,
    dns_protocol::HTTPS_SERVICE_PARAM_KEY_NO_DEFAULT_ALPN,
    dns_protocol::HTTPS_SERVICE_PARAM_KEY_PORT,
    dns_protocol::HTTPS_SERVICE_PARAM_KEY_IPV4_HINT,
    dns_protocol::HTTPS_SERVICE_PARAM_KEY_ECH_CONFIG,
    dns_protocol::HTTPS_SERVICE_PARAM_KEY_IPV6_HINT,
    dns_protocol::HTTPS_SERVICE_PARAM_KEY_TRUST_ANCHOR_IDS,
];

fn read_u16(reader: &mut &[u8]) -> Option<u16> {
    let (value, rest) = reader.split_first_chunk::<2>()?;
    *reader = rest;
    Some(u16::from_be_bytes(*value))
}

/// ReadNextServiceParam: the next SvcParam's key and value, its key above `last_key` (RFC 9460 §2.2 RDATA Wire
/// Format: keys in strictly increasing order).
fn read_next_service_param<'a>(
    last_key: Option<u16>,
    reader: &mut &'a [u8],
) -> Option<(u16, &'a [u8])> {
    let key = read_u16(reader)?;
    if last_key.is_some_and(|last_key| last_key >= key) {
        return None;
    }
    let value = read_u16_length_prefixed(reader)?;
    Some((key, value))
}

/// ParseMandatoryKeys: one or more keys in increasing order, mandatory itself not among them.
fn parse_mandatory_keys(param_value: &[u8]) -> Option<BTreeSet<u16>> {
    let mut reader = param_value;
    let mut mandatory_keys: Vec<u16> = Vec::new();
    loop {
        let key = read_u16(&mut reader)?;
        if key == dns_protocol::HTTPS_SERVICE_PARAM_KEY_MANDATORY {
            return None;
        }
        if mandatory_keys.last().is_some_and(|&last| key <= last) {
            return None;
        }
        mandatory_keys.push(key);
        if reader.is_empty() {
            break;
        }
    }
    Some(mandatory_keys.into_iter().collect())
}

/// ParseAlpnIds, and ParseTrustAnchorIDs: one or more non-empty length-prefixed octet strings.
fn parse_u8_prefixed_ids(param_value: &[u8]) -> Option<Vec<Vec<u8>>> {
    let mut reader = param_value;
    let mut ids = Vec::new();
    loop {
        let id = read_u8_length_prefixed(&mut reader)?;
        if id.is_empty() {
            return None;
        }
        ids.push(id.to_vec());
        if reader.is_empty() {
            break;
        }
    }
    Some(ids)
}

/// ParseIpAddresses: one or more addresses of `address_size` octets filling the value.
fn parse_ip_addresses(param_value: &[u8], address_size: usize) -> Option<Vec<IpAddress>> {
    let mut reader = param_value;
    let mut addresses = Vec::new();
    loop {
        let bytes = reader.get(..address_size)?;
        reader = &reader[address_size..];
        addresses.push(IpAddress::from_bytes(bytes));
        if reader.is_empty() {
            break;
        }
    }
    Some(addresses)
}

/// After a supported key's value is read, the next param, if any, takes its place.
fn advance<'a>(
    param_key: &mut u16,
    param_value: &mut &'a [u8],
    reader: &mut &'a [u8],
) -> Option<()> {
    if !reader.is_empty() {
        (*param_key, *param_value) = read_next_service_param(Some(*param_key), reader)?;
    }
    Some(())
}

/// HttpsRecordRdata: an HTTPS record's RDATA in either form.
#[derive(Debug, PartialEq, Eq)]
pub enum HttpsRecordRdata {
    Alias(AliasFormHttpsRecordRdata),
    Service(ServiceFormHttpsRecordRdata),
}

impl HttpsRecordRdata {
    pub const TYPE: u16 = dns_protocol::TYPE_HTTPS;

    /// Parse: `data` as AliasMode when its priority is 0, ServiceMode otherwise; None when malformed.
    pub fn parse(data: &[u8]) -> Option<Self> {
        if !has_valid_size(data, Self::TYPE) {
            return None;
        }
        if u16::from_be_bytes([data[0], data[1]]) == 0 {
            return AliasFormHttpsRecordRdata::parse(data).map(Self::Alias);
        }
        ServiceFormHttpsRecordRdata::parse(data).map(Self::Service)
    }

    pub fn is_alias(&self) -> bool {
        matches!(self, Self::Alias(_))
    }

    /// AsAliasForm, on an alias.
    pub fn as_alias_form(&self) -> &AliasFormHttpsRecordRdata {
        match self {
            Self::Alias(alias) => alias,
            Self::Service(_) => panic!("AsAliasForm on a ServiceMode record"),
        }
    }

    /// AsServiceForm, on a service.
    pub fn as_service_form(&self) -> &ServiceFormHttpsRecordRdata {
        match self {
            Self::Service(service) => service,
            Self::Alias(_) => panic!("AsServiceForm on an AliasMode record"),
        }
    }
}

impl RecordRdata for HttpsRecordRdata {
    /// IsEqual: an HTTPS RDATA of the same form with equal fields.
    fn is_equal(&self, other: &dyn RecordRdata) -> bool {
        (other as &dyn Any)
            .downcast_ref::<Self>()
            .is_some_and(|other| other == self)
    }
    fn type_(&self) -> u16 {
        Self::TYPE
    }
}

/// AliasFormHttpsRecordRdata: the alias target. Any SvcParams are read for well-formedness and dropped
/// (RFC 9460 §2.4.2 AliasMode).
#[derive(Debug, PartialEq, Eq)]
pub struct AliasFormHttpsRecordRdata {
    alias_name: Vec<u8>,
}

impl AliasFormHttpsRecordRdata {
    pub fn new(alias_name: Vec<u8>) -> Self {
        Self { alias_name }
    }

    /// Parse: priority 0, a complete uncompressed name, then well-formed params.
    pub fn parse(data: &[u8]) -> Option<Self> {
        let mut reader = data;
        if read_u16(&mut reader)? != 0 {
            return None;
        }
        let alias_name = network_to_dotted_name_from(&mut reader, true)?;
        let mut last_param_key = None;
        while !reader.is_empty() {
            let (param_key, _) = read_next_service_param(last_param_key, &mut reader)?;
            last_param_key = Some(param_key);
        }
        Some(Self { alias_name })
    }

    pub fn alias_name(&self) -> &[u8] {
        &self.alias_name
    }
}

/// ServiceFormHttpsRecordRdata: the service target and the SvcParams Chrome reads.
#[derive(Debug, PartialEq, Eq)]
pub struct ServiceFormHttpsRecordRdata {
    priority: HttpsRecordPriority,
    service_name: Vec<u8>,
    mandatory_keys: BTreeSet<u16>,
    alpn_ids: Vec<Vec<u8>>,
    default_alpn: bool,
    port: Option<u16>,
    ipv4_hint: Vec<IpAddress>,
    ech_config: Vec<u8>,
    ipv6_hint: Vec<IpAddress>,
    trust_anchor_ids: Vec<Vec<u8>>,
}

impl ServiceFormHttpsRecordRdata {
    /// A ServiceMode RDATA: priority above 0, mandatory not among the mandatory keys, and each hint of its
    /// family.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        priority: HttpsRecordPriority,
        service_name: Vec<u8>,
        mandatory_keys: BTreeSet<u16>,
        alpn_ids: Vec<Vec<u8>>,
        default_alpn: bool,
        port: Option<u16>,
        ipv4_hint: Vec<IpAddress>,
        ech_config: Vec<u8>,
        ipv6_hint: Vec<IpAddress>,
        trust_anchor_ids: Vec<Vec<u8>>,
    ) -> Self {
        debug_assert_ne!(priority, 0, "a ServiceMode record of priority 0");
        debug_assert!(!mandatory_keys.contains(&dns_protocol::HTTPS_SERVICE_PARAM_KEY_MANDATORY));
        debug_assert!(ipv4_hint.iter().all(IpAddress::is_ipv4));
        debug_assert!(ipv6_hint.iter().all(IpAddress::is_ipv6));
        Self {
            priority,
            service_name,
            mandatory_keys,
            alpn_ids,
            default_alpn,
            port,
            ipv4_hint,
            ech_config,
            ipv6_hint,
            trust_anchor_ids,
        }
    }

    /// Parse: a priority above 0, a complete uncompressed name, then SvcParams in increasing key order. Each
    /// supported key's value is read in that order; the keys between ipv6hint and trust anchors, and those
    /// after, are read for well-formedness only.
    pub fn parse(data: &[u8]) -> Option<Self> {
        use dns_protocol::{
            HTTPS_SERVICE_PARAM_KEY_ALPN as ALPN, HTTPS_SERVICE_PARAM_KEY_ECH_CONFIG as ECH_CONFIG,
            HTTPS_SERVICE_PARAM_KEY_IPV4_HINT as IPV4_HINT,
            HTTPS_SERVICE_PARAM_KEY_IPV6_HINT as IPV6_HINT,
            HTTPS_SERVICE_PARAM_KEY_MANDATORY as MANDATORY,
            HTTPS_SERVICE_PARAM_KEY_NO_DEFAULT_ALPN as NO_DEFAULT_ALPN,
            HTTPS_SERVICE_PARAM_KEY_PORT as PORT,
            HTTPS_SERVICE_PARAM_KEY_TRUST_ANCHOR_IDS as TRUST_ANCHOR_IDS,
        };
        let mut reader = data;
        let priority = read_u16(&mut reader)?;
        if priority == 0 {
            return None;
        }
        let service_name = network_to_dotted_name_from(&mut reader, true)?;
        if reader.is_empty() {
            return Some(Self::new(
                priority,
                service_name,
                BTreeSet::new(),
                Vec::new(),
                true,
                None,
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            ));
        }

        let (mut param_key, mut param_value) = read_next_service_param(None, &mut reader)?;
        let mut mandatory_keys = BTreeSet::new();
        if param_key == MANDATORY {
            mandatory_keys = parse_mandatory_keys(param_value)?;
            advance(&mut param_key, &mut param_value, &mut reader)?;
        }
        let mut alpn_ids = Vec::new();
        if param_key == ALPN {
            alpn_ids = parse_u8_prefixed_ids(param_value)?;
            advance(&mut param_key, &mut param_value, &mut reader)?;
        }
        let mut default_alpn = true;
        if param_key == NO_DEFAULT_ALPN {
            if !param_value.is_empty() {
                return None;
            }
            default_alpn = false;
            advance(&mut param_key, &mut param_value, &mut reader)?;
        }
        let mut port = None;
        if param_key == PORT {
            let value: [u8; 2] = param_value.try_into().ok()?;
            port = Some(u16::from_be_bytes(value));
            advance(&mut param_key, &mut param_value, &mut reader)?;
        }
        let mut ipv4_hint = Vec::new();
        if param_key == IPV4_HINT {
            ipv4_hint = parse_ip_addresses(param_value, IpAddress::IPV4_ADDRESS_SIZE)?;
            advance(&mut param_key, &mut param_value, &mut reader)?;
        }
        let mut ech_config = Vec::new();
        if param_key == ECH_CONFIG {
            ech_config = param_value.to_vec();
            advance(&mut param_key, &mut param_value, &mut reader)?;
        }
        let mut ipv6_hint = Vec::new();
        if param_key == IPV6_HINT {
            ipv6_hint = parse_ip_addresses(param_value, IpAddress::IPV6_ADDRESS_SIZE)?;
            advance(&mut param_key, &mut param_value, &mut reader)?;
        }

        // Past ipv6hint the supported keys are not contiguous: unsupported keys below trust anchors are read
        // for well-formedness.
        while !reader.is_empty() && param_key < TRUST_ANCHOR_IDS {
            debug_assert!(!is_supported_key(param_key), "key {param_key} skipped");
            (param_key, param_value) = read_next_service_param(Some(param_key), &mut reader)?;
        }
        let mut trust_anchor_ids = Vec::new();
        if param_key == TRUST_ANCHOR_IDS {
            trust_anchor_ids = parse_u8_prefixed_ids(param_value)?;
        }
        while !reader.is_empty() {
            (param_key, _) = read_next_service_param(Some(param_key), &mut reader)?;
            debug_assert!(!is_supported_key(param_key), "key {param_key} skipped");
        }

        Some(Self::new(
            priority,
            service_name,
            mandatory_keys,
            alpn_ids,
            default_alpn,
            port,
            ipv4_hint,
            ech_config,
            ipv6_hint,
            trust_anchor_ids,
        ))
    }

    pub fn priority(&self) -> HttpsRecordPriority {
        self.priority
    }

    pub fn service_name(&self) -> &[u8] {
        &self.service_name
    }

    pub fn mandatory_keys(&self) -> &BTreeSet<u16> {
        &self.mandatory_keys
    }

    pub fn alpn_ids(&self) -> &[Vec<u8>] {
        &self.alpn_ids
    }

    pub fn default_alpn(&self) -> bool {
        self.default_alpn
    }

    pub fn port(&self) -> Option<u16> {
        self.port
    }

    pub fn ipv4_hint(&self) -> &[IpAddress] {
        &self.ipv4_hint
    }

    pub fn ech_config(&self) -> &[u8] {
        &self.ech_config
    }

    pub fn ipv6_hint(&self) -> &[IpAddress] {
        &self.ipv6_hint
    }

    pub fn trust_anchor_ids(&self) -> &[Vec<u8>] {
        &self.trust_anchor_ids
    }

    /// IsCompatible: every mandatory key is one Chrome reads (RFC 9460 §8 ServiceMode RR Compatibility
    /// and Mandatory Keys).
    pub fn is_compatible(&self) -> bool {
        self.mandatory_keys.iter().all(|&key| {
            debug_assert_ne!(key, dns_protocol::HTTPS_SERVICE_PARAM_KEY_MANDATORY);
            SUPPORTED_KEYS.contains(&key)
        })
    }
}

/// IsSupportedKey, for the parser's assertions.
fn is_supported_key(key: u16) -> bool {
    SUPPORTED_KEYS.contains(&key)
}

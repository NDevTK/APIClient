//! Chromium net/cert/x509_cert_types.cc at 159.0.8154.112: CertPrincipal, the parts of a Name //net reads.

use crate::pki::parse_name::{
    PrintableStringHandling, TYPE_COMMON_NAME_OID, TYPE_COUNTRY_NAME_OID, TYPE_LOCALITY_NAME_OID,
    TYPE_ORGANIZATION_NAME_OID, TYPE_ORGANIZATION_UNIT_NAME_OID, TYPE_STATE_OR_PROVINCE_NAME_OID,
    parse_name,
};

/// CertPrincipal: strings as the attributes' values convert to UTF-8, kept as bytes as Chrome keeps them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CertPrincipal {
    pub common_name: Vec<u8>,
    pub locality_name: Vec<u8>,
    pub state_or_province_name: Vec<u8>,
    pub country_name: Vec<u8>,
    pub organization_names: Vec<Vec<u8>>,
    pub organization_unit_names: Vec<Vec<u8>>,
}

impl CertPrincipal {
    /// ParseDistinguishedName: `ber_name_data` is a Name TLV. The first non-empty value of each single-valued
    /// attribute is kept and every organization and unit; false when the Name or a value it reads does not
    /// convert.
    pub fn parse_distinguished_name(
        &mut self,
        ber_name_data: &[u8],
        printable_string_handling: PrintableStringHandling,
    ) -> bool {
        let Some(rdns) = parse_name(ber_name_data) else {
            return false;
        };
        for name_attribute in rdns.iter().flatten() {
            let value =
                || name_attribute.value_as_string_with_unsafe_options(printable_string_handling);
            let single = match name_attribute.attribute_type {
                t if t == TYPE_COMMON_NAME_OID => Some(&mut self.common_name),
                t if t == TYPE_LOCALITY_NAME_OID => Some(&mut self.locality_name),
                t if t == TYPE_STATE_OR_PROVINCE_NAME_OID => Some(&mut self.state_or_province_name),
                t if t == TYPE_COUNTRY_NAME_OID => Some(&mut self.country_name),
                _ => None,
            };
            if let Some(field) = single {
                if field.is_empty() {
                    let Some(v) = value() else { return false };
                    *field = v;
                }
                continue;
            }
            let list = match name_attribute.attribute_type {
                t if t == TYPE_ORGANIZATION_NAME_OID => &mut self.organization_names,
                t if t == TYPE_ORGANIZATION_UNIT_NAME_OID => &mut self.organization_unit_names,
                _ => continue,
            };
            let Some(v) = value() else { return false };
            list.push(v);
        }
        true
    }
}

//! CertErrorParams (BoringSSL pki/cert_error_params.cc): the extra values an error carries, each named, for its
//! debug string. BoringSSL's three subclasses are the three variants; the DER blobs are copied, so a parameter
//! outlives the input it describes.

use super::string_util::hex_encode;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CertErrorParams {
    /// CertErrorParams2Der: one or two DER blobs, printed as uppercase hex.
    Der {
        name1: &'static str,
        der1: Vec<u8>,
        second: Option<(&'static str, Vec<u8>)>,
    },
    /// CertErrorParams1SizeT.
    SizeT1 { name: &'static str, value: usize },
    /// CertErrorParams2SizeT.
    SizeT2 {
        name1: &'static str,
        value1: usize,
        name2: &'static str,
        value2: usize,
    },
}

impl CertErrorParams {
    /// ToDebugString: one `name: value` line per value.
    pub fn to_debug_string(&self) -> String {
        match self {
            Self::Der {
                name1,
                der1,
                second,
            } => {
                let mut result = format!("{name1}: {}", hex_encode(der1));
                if let Some((name2, der2)) = second {
                    result += &format!("\n{name2}: {}", hex_encode(der2));
                }
                result
            }
            Self::SizeT1 { name, value } => format!("{name}: {value}"),
            Self::SizeT2 {
                name1,
                value1,
                name2,
                value2,
            } => format!("{name1}: {value1}\n{name2}: {value2}"),
        }
    }
}

/// CreateCertErrorParams1Der.
pub fn create_cert_error_params_1_der(name: &'static str, der: &[u8]) -> CertErrorParams {
    CertErrorParams::Der {
        name1: name,
        der1: der.to_vec(),
        second: None,
    }
}

/// CreateCertErrorParams2Der.
pub fn create_cert_error_params_2_der(
    name1: &'static str,
    der1: &[u8],
    name2: &'static str,
    der2: &[u8],
) -> CertErrorParams {
    CertErrorParams::Der {
        name1,
        der1: der1.to_vec(),
        second: Some((name2, der2.to_vec())),
    }
}

/// CreateCertErrorParams1SizeT.
pub fn create_cert_error_params_1_size_t(name: &'static str, value: usize) -> CertErrorParams {
    CertErrorParams::SizeT1 { name, value }
}

/// CreateCertErrorParams2SizeT.
pub fn create_cert_error_params_2_size_t(
    name1: &'static str,
    value1: usize,
    name2: &'static str,
    value2: usize,
) -> CertErrorParams {
    CertErrorParams::SizeT2 {
        name1,
        value1,
        name2,
        value2,
    }
}

//! quiche/quic/core/quic_error_codes_test.cc at ac027f30, case for case.

use super::quic_error_codes::*;
use crate::ssl::tls_record::SSL_AD_MISSING_EXTENSION;

#[test]
fn quic_error_code_to_string_names_the_code() {
    assert_eq!(
        "QUIC_NO_ERROR",
        quic_error_code_to_string(QuicErrorCode::QUIC_NO_ERROR)
    );
}

#[test]
fn quic_ietf_transport_error_code_string_names_each_code() {
    type C = QuicIetfTransportErrorCodes;
    let s = quic_ietf_transport_error_code_string;
    assert_eq!(
        "CRYPTO_ERROR(missing extension)",
        s(QuicIetfTransportErrorCodes(
            C::CRYPTO_ERROR_FIRST.0 + u64::from(SSL_AD_MISSING_EXTENSION)
        ))
    );

    assert_eq!("NO_IETF_QUIC_ERROR", s(C::NO_IETF_QUIC_ERROR));
    assert_eq!("INTERNAL_ERROR", s(C::INTERNAL_ERROR));
    assert_eq!("SERVER_BUSY_ERROR", s(C::SERVER_BUSY_ERROR));
    assert_eq!("FLOW_CONTROL_ERROR", s(C::FLOW_CONTROL_ERROR));
    assert_eq!("STREAM_LIMIT_ERROR", s(C::STREAM_LIMIT_ERROR));
    assert_eq!("STREAM_STATE_ERROR", s(C::STREAM_STATE_ERROR));
    assert_eq!("FINAL_SIZE_ERROR", s(C::FINAL_SIZE_ERROR));
    assert_eq!("FRAME_ENCODING_ERROR", s(C::FRAME_ENCODING_ERROR));
    assert_eq!("TRANSPORT_PARAMETER_ERROR", s(C::TRANSPORT_PARAMETER_ERROR));
    assert_eq!("CONNECTION_ID_LIMIT_ERROR", s(C::CONNECTION_ID_LIMIT_ERROR));
    assert_eq!("PROTOCOL_VIOLATION", s(C::PROTOCOL_VIOLATION));
    assert_eq!("INVALID_TOKEN", s(C::INVALID_TOKEN));
    assert_eq!("CRYPTO_BUFFER_EXCEEDED", s(C::CRYPTO_BUFFER_EXCEEDED));
    assert_eq!("KEY_UPDATE_ERROR", s(C::KEY_UPDATE_ERROR));
    assert_eq!("AEAD_LIMIT_REACHED", s(C::AEAD_LIMIT_REACHED));

    assert_eq!("Unknown(1024)", s(QuicIetfTransportErrorCodes(0x400)));
}

#[test]
fn quic_error_code_to_transport_error_code_maps_each_code() {
    for internal_error_code in 0..QuicErrorCode::QUIC_LAST_ERROR.0 {
        let code = QuicErrorCode(internal_error_code);
        let internal_error_code_string = quic_error_code_to_string(code);
        if internal_error_code_string == "INVALID_ERROR_CODE" {
            // Not a valid QuicErrorCode.
            continue;
        }
        let ietf_error_code = quic_error_code_to_transport_error_code(code);
        if ietf_error_code.is_transport_close {
            let transport_error_code = ietf_error_code.error_code;
            let is_transport_crypto_error_code = (0x100..=0x1ff).contains(&transport_error_code);
            if is_transport_crypto_error_code {
                // Every QuicErrorCode that maps to a CRYPTO_ERROR code has the reverse mapping in
                // tls_alert_to_quic_error_code.
                let alert = (transport_error_code
                    - QuicIetfTransportErrorCodes::CRYPTO_ERROR_FIRST.0)
                    as u8;
                assert_eq!(Some(code), tls_alert_to_quic_error_code(alert));
            }
            let is_valid_transport_error_code =
                transport_error_code <= 0x0f || is_transport_crypto_error_code;
            assert!(
                is_valid_transport_error_code,
                "{internal_error_code_string}"
            );
        } else {
            // Non-transport errors are application errors, either HTTP/3 or QPACK.
            let application_error_code = ietf_error_code.error_code;
            let is_valid_http3_error_code = (0x100..=0x110).contains(&application_error_code);
            let is_valid_qpack_error_code = (0x200..=0x202).contains(&application_error_code);
            assert!(
                is_valid_http3_error_code || is_valid_qpack_error_code,
                "{internal_error_code_string}"
            );
        }
    }
}

#[test]
fn quic_rst_stream_error_code_to_string_names_the_code() {
    assert_eq!(
        "QUIC_BAD_APPLICATION_PAYLOAD",
        quic_rst_stream_error_code_to_string(QuicRstStreamErrorCode::QUIC_BAD_APPLICATION_PAYLOAD)
    );
}

/// An IETF application error code (sent in RESET_STREAM and STOP_SENDING frames) translated into a
/// QuicRstStreamErrorCode and back yields the original value.
#[test]
fn ietf_reset_stream_error_code_to_rst_stream_error_code_and_back() {
    use QuicHttp3ErrorCode as H;
    use QuicHttpQpackErrorCode as Q;
    for wire_code in [
        H::HTTP3_NO_ERROR as u64,
        H::GENERAL_PROTOCOL_ERROR as u64,
        H::INTERNAL_ERROR as u64,
        H::STREAM_CREATION_ERROR as u64,
        H::CLOSED_CRITICAL_STREAM as u64,
        H::FRAME_UNEXPECTED as u64,
        H::FRAME_ERROR as u64,
        H::EXCESSIVE_LOAD as u64,
        H::ID_ERROR as u64,
        H::SETTINGS_ERROR as u64,
        H::MISSING_SETTINGS as u64,
        H::REQUEST_REJECTED as u64,
        H::REQUEST_CANCELLED as u64,
        H::REQUEST_INCOMPLETE as u64,
        H::CONNECT_ERROR as u64,
        H::VERSION_FALLBACK as u64,
        Q::DECOMPRESSION_FAILED as u64,
        Q::ENCODER_STREAM_ERROR as u64,
        Q::DECODER_STREAM_ERROR as u64,
    ] {
        let rst_stream_error_code =
            ietf_reset_stream_error_code_to_rst_stream_error_code(wire_code);
        assert_eq!(
            wire_code,
            rst_stream_error_code_to_ietf_reset_stream_error_code(rst_stream_error_code)
        );
    }
}

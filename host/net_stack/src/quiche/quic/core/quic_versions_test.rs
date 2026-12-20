//! quiche/quic/core/quic_versions_test.cc at 0b2bc13f. Not ported: QuicVersionEnabling and the
//! FilterSupportedVersions cases, which turn version flags on and off where the port fixes them at their external
//! values (FilterSupportedVersionsExternalFlags checks those instead); CreateQuicVersionLabel's half that turns
//! off the GREASE label's randomness; and the ParseSerializeParseIdentityProperty fuzz test, whose regression case
//! is ported.

use super::quic_versions::*;

#[test]
#[should_panic(expected = "Unsupported version QUIC_VERSION_UNSUPPORTED")]
fn create_quic_version_label_unsupported() {
    create_quic_version_label(unsupported_quic_version());
}

#[test]
fn known_and_valid() {
    for version in all_supported_versions() {
        assert!(version.is_known());
        assert!(transport_version_is_valid(version.transport_version));
    }
    let unsupported = unsupported_quic_version();
    assert!(!unsupported.is_known());
    assert!(transport_version_is_valid(unsupported.transport_version));
    let reserved = quic_version_reserved_for_negotiation();
    assert!(reserved.is_known());
    assert!(transport_version_is_valid(reserved.transport_version));
    // Deprecated versions are not valid.
    assert!(!transport_version_is_valid(QuicTransportVersion(33)));
    assert!(!transport_version_is_valid(QuicTransportVersion(43)));
    assert!(!transport_version_is_valid(QuicTransportVersion(99)));
}

#[test]
fn features() {
    let parsed_version_q046 = ParsedQuicVersion::q046();
    let parsed_version_draft_29 = ParsedQuicVersion::draft29();
    assert!(parsed_version_q046.is_known());
    assert!(!parsed_version_q046.is_ietf_quic());
    assert!(parsed_version_draft_29.is_known());
    assert!(parsed_version_draft_29.is_ietf_quic());
}

#[test]
fn parse_quic_version_label_test() {
    assert_eq!(
        supported_versions().len(),
        4,
        "Supported versions out of sync"
    );
    assert_eq!(
        ParsedQuicVersion::q046(),
        parse_quic_version_label(make_version_label(b'Q', b'0', b'4', b'6'))
    );
    assert_eq!(
        ParsedQuicVersion::draft29(),
        parse_quic_version_label(make_version_label(0xff, 0x00, 0x00, 0x1d))
    );
    assert_eq!(
        ParsedQuicVersion::rfc_v1(),
        parse_quic_version_label(make_version_label(0x00, 0x00, 0x00, 0x01))
    );
    assert_eq!(
        ParsedQuicVersion::rfc_v2(),
        parse_quic_version_label(make_version_label(0x6b, 0x33, 0x43, 0xcf))
    );
    assert_eq!(
        vec![
            ParsedQuicVersion::rfc_v2(),
            ParsedQuicVersion::rfc_v1(),
            ParsedQuicVersion::draft29()
        ],
        parse_quic_version_label_vector(&[
            make_version_label(0x6b, 0x33, 0x43, 0xcf),
            make_version_label(0x00, 0x00, 0x00, 0x01),
            make_version_label(0xaa, 0xaa, 0xaa, 0xaa),
            make_version_label(0xff, 0x00, 0x00, 0x1d),
        ])
    );
    for version in all_supported_versions() {
        assert_eq!(
            version,
            parse_quic_version_label(create_quic_version_label(version))
        );
    }
}

#[test]
fn parse_quic_version_string_test() {
    assert_eq!(
        ParsedQuicVersion::q046(),
        parse_quic_version_string("QUIC_VERSION_46")
    );
    assert_eq!(ParsedQuicVersion::q046(), parse_quic_version_string("46"));
    assert_eq!(ParsedQuicVersion::q046(), parse_quic_version_string("Q046"));

    assert_eq!(unsupported_quic_version(), parse_quic_version_string(""));
    assert_eq!(
        unsupported_quic_version(),
        parse_quic_version_string("Q 46")
    );
    assert_eq!(
        unsupported_quic_version(),
        parse_quic_version_string("Q046 ")
    );
    assert_eq!(unsupported_quic_version(), parse_quic_version_string("99"));
    assert_eq!(unsupported_quic_version(), parse_quic_version_string("70"));

    assert_eq!(
        ParsedQuicVersion::draft29(),
        parse_quic_version_string("ff00001d")
    );
    assert_eq!(
        ParsedQuicVersion::draft29(),
        parse_quic_version_string("draft29")
    );
    assert_eq!(
        ParsedQuicVersion::draft29(),
        parse_quic_version_string("h3-29")
    );

    assert_eq!(
        ParsedQuicVersion::rfc_v1(),
        parse_quic_version_string("00000001")
    );
    // RFCv2 is never the version "h3" names.
    assert_eq!(ParsedQuicVersion::rfc_v1(), parse_quic_version_string("h3"));

    for version in all_supported_versions() {
        assert_eq!(
            version,
            parse_quic_version_string(&parsed_quic_version_to_string(version))
        );
        assert_eq!(
            version,
            parse_quic_version_string(&quic_version_label_to_string(create_quic_version_label(
                version
            )))
        );
        if !version.alpn_defer_to_rfc_v1() {
            assert_eq!(
                version,
                parse_quic_version_string(&alpn_for_version(version))
            );
        }
    }
}

#[test]
fn parse_quic_version_vector_string_test() {
    let q046 = ParsedQuicVersion::q046();
    let draft_29 = ParsedQuicVersion::draft29();
    assert!(parse_quic_version_vector_string("").is_empty());
    for (input, expected) in [
        ("QUIC_VERSION_46", vec![q046]),
        ("h3-Q046", vec![q046]),
        ("h3-Q046, h3-29", vec![q046, draft_29]),
        ("h3-29,h3-Q046,h3-29", vec![draft_29, q046]),
        ("h3-29, h3-Q046", vec![draft_29, q046]),
        ("QUIC_VERSION_46,h3-29", vec![q046, draft_29]),
        ("h3-29,QUIC_VERSION_46", vec![draft_29, q046]),
        ("QUIC_VERSION_46, h3-29", vec![q046, draft_29]),
        ("h3-29, QUIC_VERSION_46", vec![draft_29, q046]),
        // Regression test for https://crbug.com/1044952.
        ("QUIC_VERSION_46, QUIC_VERSION_46", vec![q046]),
        ("h3-Q046, h3-Q046", vec![q046]),
        ("h3-Q046, QUIC_VERSION_46", vec![q046]),
        (
            "QUIC_VERSION_46, h3-Q046, QUIC_VERSION_46, h3-Q046",
            vec![q046],
        ),
        ("QUIC_VERSION_46, h3-29, h3-Q046", vec![q046, draft_29]),
        ("99", vec![]),
        ("70", vec![]),
        ("h3-01", vec![]),
        ("h3-01,h3-29", vec![draft_29]),
    ] {
        assert_eq!(expected, parse_quic_version_vector_string(input), "{input}");
    }
}

/// The expectations are spelled out rather than made with make_version_label, which create_quic_version_label
/// itself uses.
#[test]
fn create_quic_version_label_test() {
    assert_eq!(
        0x51303436,
        create_quic_version_label(ParsedQuicVersion::q046())
    );
    assert_eq!(
        0xff00001d,
        create_quic_version_label(ParsedQuicVersion::draft29())
    );
    assert_eq!(
        0x00000001,
        create_quic_version_label(ParsedQuicVersion::rfc_v1())
    );
    assert_eq!(
        0x6b3343cf,
        create_quic_version_label(ParsedQuicVersion::rfc_v2())
    );
    // The negotiation's reserved version is in the IETF's reserved space.
    assert_eq!(
        0xda5a3a3a & 0x0f0f0f0f,
        create_quic_version_label(ParsedQuicVersion::reserved_for_negotiation()) & 0x0f0f0f0f
    );
}

#[test]
fn quic_version_label_to_string_test() {
    assert_eq!(
        "Q046",
        quic_version_label_to_string(create_quic_version_label(ParsedQuicVersion::q046()))
    );
    assert_eq!(
        "ff00001d",
        quic_version_label_to_string(create_quic_version_label(ParsedQuicVersion::draft29()))
    );
    assert_eq!(
        "00000001",
        quic_version_label_to_string(create_quic_version_label(ParsedQuicVersion::rfc_v1()))
    );
    assert_eq!(
        "6b3343cf",
        quic_version_label_to_string(create_quic_version_label(ParsedQuicVersion::rfc_v2()))
    );

    let version_labels = [
        make_version_label(b'Q', b'0', b'3', b'5'),
        make_version_label(b'T', b'0', b'3', b'8'),
        make_version_label(0xff, 0, 0, 7),
    ];
    assert_eq!("Q035", quic_version_label_to_string(version_labels[0]));
    assert_eq!("T038", quic_version_label_to_string(version_labels[1]));
    assert_eq!("ff000007", quic_version_label_to_string(version_labels[2]));

    assert_eq!(
        "Q035,T038,ff000007",
        quic_version_label_vector_to_string(&version_labels)
    );
    assert_eq!(
        "Q035:T038:ff000007",
        quic_version_label_vector_to_string_with(&version_labels, ":", 2)
    );
    assert_eq!(
        "Q035|T038|...",
        quic_version_label_vector_to_string_with(&version_labels, "|", 1)
    );
}

#[test]
fn parse_quic_version_label_string_test() {
    // Known labels.
    assert_eq!(
        ParsedQuicVersion::q046(),
        parse_quic_version_label_string("Q046")
    );
    assert_eq!(
        ParsedQuicVersion::draft29(),
        parse_quic_version_label_string("ff00001d")
    );
    assert_eq!(
        ParsedQuicVersion::rfc_v1(),
        parse_quic_version_label_string("00000001")
    );
    assert_eq!(
        ParsedQuicVersion::rfc_v2(),
        parse_quic_version_label_string("6b3343cf")
    );
    // Other serializations are ignored.
    for other in ["1", "46", "QUIC_VERSION_46", "h3", "h3-29"] {
        assert_eq!(
            unsupported_quic_version(),
            parse_quic_version_label_string(other)
        );
    }
    // Round trips through the label's string.
    for version in all_supported_versions() {
        assert_eq!(
            version,
            parse_quic_version_label_string(&quic_version_label_to_string(
                create_quic_version_label(version)
            ))
        );
    }
}

#[test]
fn quic_version_to_string_test() {
    type T = QuicTransportVersion;
    assert_eq!(
        "QUIC_VERSION_UNSUPPORTED",
        quic_version_to_string(T::QUIC_VERSION_UNSUPPORTED)
    );
    assert_eq!(
        "QUIC_VERSION_46",
        quic_transport_version_vector_to_string(&[T::QUIC_VERSION_46])
    );
    assert_eq!(
        "QUIC_VERSION_UNSUPPORTED,QUIC_VERSION_46",
        quic_transport_version_vector_to_string(&[T::QUIC_VERSION_UNSUPPORTED, T::QUIC_VERSION_46])
    );
    // Every supported version has its name.
    for version in all_supported_versions() {
        assert_ne!(
            "QUIC_VERSION_UNSUPPORTED",
            quic_version_to_string(version.transport_version)
        );
    }
}

#[test]
fn parsed_quic_version_to_string_test() {
    assert_eq!(
        "0",
        parsed_quic_version_to_string(ParsedQuicVersion::unsupported())
    );
    assert_eq!(
        "Q046",
        parsed_quic_version_to_string(ParsedQuicVersion::q046())
    );
    assert_eq!(
        "draft29",
        parsed_quic_version_to_string(ParsedQuicVersion::draft29())
    );
    assert_eq!(
        "RFCv1",
        parsed_quic_version_to_string(ParsedQuicVersion::rfc_v1())
    );
    assert_eq!(
        "RFCv2",
        parsed_quic_version_to_string(ParsedQuicVersion::rfc_v2())
    );

    assert_eq!(
        "Q046",
        parsed_quic_version_vector_to_string(&[ParsedQuicVersion::q046()])
    );
    let versions_vector = [ParsedQuicVersion::unsupported(), ParsedQuicVersion::q046()];
    assert_eq!(
        "0,Q046",
        parsed_quic_version_vector_to_string(&versions_vector)
    );
    assert_eq!(
        "0:Q046",
        parsed_quic_version_vector_to_string_with(&versions_vector, ":", versions_vector.len())
    );
    assert_eq!(
        "0|...",
        parsed_quic_version_vector_to_string_with(&versions_vector, "|", 0)
    );
    // Every supported version has its string.
    for version in all_supported_versions() {
        assert_ne!("0", parsed_quic_version_to_string(version));
    }
}

/// A number past every version is no version, and makes no QuicTransportVersion of its own.
#[test]
fn parse_serialize_parse_identity_property_regression() {
    const INVALID_VERSION: i32 = 99999;
    const _: () = assert!(INVALID_VERSION > QuicTransportVersion::QUIC_VERSION_MAX_VALUE.0);
    assert_eq!(
        unsupported_quic_version(),
        parse_quic_version_string(&INVALID_VERSION.to_string())
    );
}

/// Not a quiche case: under the flags' external values RFCv1 and draft 29 are on and RFCv2 and Q046 off.
#[test]
fn filter_supported_versions_external_flags() {
    assert_eq!(
        vec![ParsedQuicVersion::rfc_v1(), ParsedQuicVersion::draft29()],
        filter_supported_versions(all_supported_versions())
    );
    assert_eq!(
        current_supported_versions(),
        filter_supported_versions(all_supported_versions())
    );
    for version in all_supported_versions() {
        assert_eq!(
            current_supported_versions().contains(&version),
            quic_version_is_enabled(version)
        );
    }
}

#[test]
fn look_up_parsed_version_by_index() {
    let all_versions = all_supported_versions();
    let version_count = all_versions.len() as i32;
    for i in -5..=version_count + 1 {
        let index = parsed_version_of_index(&all_versions, i);
        if i >= 0 && i < version_count {
            assert_eq!(all_versions[i as usize], index[0]);
        } else {
            assert_eq!(unsupported_quic_version(), index[0]);
        }
    }
}

/// A typo in the numbers was once caught only in a test far from here.
#[test]
fn check_transport_version_numbers_for_typos() {
    type T = QuicTransportVersion;
    assert_eq!(T::QUIC_VERSION_46.0, 46);
    assert_eq!(T::QUIC_VERSION_IETF_DRAFT_29.0, 73);
    assert_eq!(T::QUIC_VERSION_IETF_RFC_V1.0, 80);
    assert_eq!(T::QUIC_VERSION_IETF_RFC_V2.0, 82);
}

#[test]
fn alpn_for_version_test() {
    assert_eq!("h3-Q046", alpn_for_version(ParsedQuicVersion::q046()));
    assert_eq!("h3-29", alpn_for_version(ParsedQuicVersion::draft29()));
    assert_eq!("h3", alpn_for_version(ParsedQuicVersion::rfc_v1()));
    assert_eq!("h3", alpn_for_version(ParsedQuicVersion::rfc_v2()));
}

#[test]
fn reserved_for_negotiation() {
    assert_eq!(
        QuicTransportVersion::QUIC_VERSION_RESERVED_FOR_NEGOTIATION,
        quic_version_reserved_for_negotiation().transport_version
    );
    // The reserved version is never supported.
    for version in all_supported_versions() {
        assert_ne!(
            QuicTransportVersion::QUIC_VERSION_RESERVED_FOR_NEGOTIATION,
            version.transport_version
        );
    }
}

#[test]
fn supported_versions_has_correct_list() {
    let mut index = 0;
    for trans_vers in (1..=255).rev() {
        let transport_version = QuicTransportVersion(trans_vers);
        if transport_version_is_valid(transport_version) {
            assert_eq!(
                supported_versions()[index],
                ParsedQuicVersion::new(transport_version),
                "{index}"
            );
            index += 1;
        }
    }
    assert_eq!(supported_versions().len(), index);
}

#[test]
fn supported_versions_all_distinct() {
    let versions = supported_versions();
    for (index1, &version1) in versions.iter().enumerate() {
        for &version2 in &versions[index1 + 1..] {
            assert_ne!(version1, version2);
            assert_ne!(
                create_quic_version_label(version1),
                create_quic_version_label(version2),
                "{version1} {version2}"
            );
            // The one pair whose ALPNs are the same.
            if version1 != ParsedQuicVersion::rfc_v2() && version2 != ParsedQuicVersion::rfc_v1() {
                assert_ne!(
                    alpn_for_version(version1),
                    alpn_for_version(version2),
                    "{version1} {version2}"
                );
            }
        }
    }
}

#[test]
fn current_supported_http3_versions_test() {
    let h3_versions = current_supported_http3_versions();
    for version in current_supported_versions() {
        assert_eq!(
            h3_versions.contains(&version),
            version.is_ietf_quic(),
            "{version}"
        );
    }
}

#[test]
fn obsolete_supported_versions_test() {
    let obsolete_versions = obsolete_supported_versions();
    assert_eq!(ParsedQuicVersion::q046(), obsolete_versions[0]);
    assert_eq!(ParsedQuicVersion::draft29(), obsolete_versions[1]);
}

#[test]
fn is_obsolete_supported_version_test() {
    for version in all_supported_versions() {
        let is_obsolete = !version.is_ietf_quic()
            || version.transport_version < QuicTransportVersion::QUIC_VERSION_IETF_RFC_V1;
        assert_eq!(is_obsolete, is_obsolete_supported_version(version));
    }
}

#[test]
fn current_supported_versions_for_clients_test() {
    let supported = current_supported_versions();
    let client_versions = current_supported_versions_for_clients();
    // Every supported version not obsolete is a client version.
    for version in &supported {
        assert_eq!(
            !is_obsolete_supported_version(*version),
            client_versions.contains(version)
        );
    }
    // Every client version is supported.
    for version in &client_versions {
        assert!(supported.contains(version));
    }
}

//! BoringSSL pki/verify_certificate_chain_typed_unittest.h at b780f192: VerifyCertificateChainSingleRootTest's
//! typed tests, which verify_certificate_chain's own tests and the path builder's instantiate with their
//! delegates' Verify. Each case reads its .test file under pki/testdata/verify_certificate_chain_unittest.

/// INSTANTIATE_TYPED_TEST_SUITE_P: the 21 typed tests as #[test] functions of the invoking module, each running
/// `$verify(&VerifyCertChainTest, test_file_path)` on its files in order.
macro_rules! verify_certificate_chain_single_root_tests {
    ($verify:path) => {
        /// VerifyCertificateChainTest::RunTest: a test file that does not read fails the test.
        fn run_test(file_name: &str) {
            let path = format!("testdata/verify_certificate_chain_unittest/{file_name}");
            let test = crate::pki::test_helpers::read_verify_cert_chain_test_from_file(&path);
            $verify(&test, &path);
        }

        #[test]
        fn simple() {
            run_test("target-and-intermediate/main.test");
            run_test("target-and-intermediate/ta-with-expiration.test");
            run_test("target-and-intermediate/ta-with-constraints.test");
            run_test("target-and-intermediate/trusted_leaf-and-trust_anchor.test");
        }

        #[test]
        fn basic_constraints_ca() {
            run_test("intermediate-lacks-basic-constraints/main.test");
            run_test("intermediate-basic-constraints-ca-false/main.test");
            run_test("intermediate-basic-constraints-not-critical/main.test");
            run_test("root-lacks-basic-constraints/main.test");
            run_test("root-lacks-basic-constraints/ta-with-constraints.test");
            run_test("root-lacks-basic-constraints/ta-with-require-basic-constraints.test");
            run_test(
                "root-lacks-basic-constraints/ta-with-constraints-require-basic-constraints.test",
            );
            run_test("root-basic-constraints-ca-false/main.test");
            run_test("root-basic-constraints-ca-false/ta-with-constraints.test");
            run_test("target-has-ca-basic-constraints/main.test");
            run_test("target-has-ca-basic-constraints/strict.test");
            run_test("target-has-ca-basic-constraints/target_only-trusted_leaf.test");
            run_test("target-has-ca-basic-constraints/target_only-trusted_leaf-strict.test");
        }

        #[test]
        fn basic_constraints_pathlen() {
            run_test("violates-basic-constraints-pathlen-0/main.test");
            run_test("basic-constraints-pathlen-0-self-issued/main.test");
            run_test("target-has-pathlen-but-not-ca/main.test");
            run_test("violates-pathlen-1-from-root/main.test");
            run_test("violates-pathlen-1-from-root/ta-with-constraints.test");
        }

        #[test]
        fn unknown_extension() {
            run_test("intermediate-unknown-critical-extension/main.test");
            run_test("intermediate-unknown-non-critical-extension/main.test");
            run_test("target-unknown-critical-extension/main.test");
            run_test("target-unknown-critical-extension/target_only-trusted_leaf.test");
        }

        #[test]
        fn ms_application_policies() {
            run_test("target-msapplicationpolicies-no-eku/main.test");
            run_test("target-msapplicationpolicies-and-eku/main.test");
        }

        #[test]
        fn weak_signature() {
            run_test("target-signed-with-sha1/main.test");
            run_test("intermediate-signed-with-sha1/main.test");
        }

        #[test]
        fn wrong_signature() {
            run_test("target-wrong-signature/main.test");
            run_test("intermediate-and-target-wrong-signature/main.test");
            run_test("incorrect-trust-anchor/main.test");
            run_test("target-wrong-signature-no-authority-key-identifier/main.test");
            run_test("intermediate-wrong-signature-no-authority-key-identifier/main.test");
        }

        #[test]
        fn last_certificate_not_trusted() {
            run_test("target-and-intermediate/distrusted-root.test");
            run_test("target-and-intermediate/distrusted-root-expired.test");
            run_test("target-and-intermediate/unspecified-trust-root.test");
            run_test("target-and-intermediate/trusted_leaf-root.test");
        }

        #[test]
        fn weak_public_key() {
            run_test("target-signed-by-512bit-rsa/main.test");
            run_test("target-has-512bit-rsa-key/main.test");
        }

        #[test]
        fn invalid_public_key() {
            run_test("intermediate-invalid-spki/main.test");
        }

        #[test]
        fn target_signed_using_ecdsa() {
            run_test("target-signed-using-ecdsa/main.test");
        }

        #[test]
        fn expired() {
            run_test("expired-target/not-before.test");
            run_test("expired-target/not-after.test");
            run_test("expired-intermediate/not-before.test");
            run_test("expired-intermediate/not-after.test");
            run_test("expired-root/not-before.test");
            run_test("expired-root/not-before-ta-with-expiration.test");
            run_test("expired-root/not-after.test");
            run_test("expired-root/not-after-ta-with-expiration.test");
            run_test("expired-root/not-after-ta-with-constraints.test");
            run_test("expired-root/not-after-ta-with-expiration-and-constraints.test");
        }

        #[test]
        fn target_not_end_entity() {
            run_test("target-not-end-entity/main.test");
            run_test("target-not-end-entity/strict.test");
            run_test("target-not-end-entity/strict-leaf.test");
        }

        #[test]
        fn key_usage() {
            run_test("intermediate-lacks-signing-key-usage/main.test");
            run_test("target-has-keycertsign-but-not-ca/main.test");
            run_test("target-serverauth-various-keyusages/rsa-decipherOnly.test");
            run_test("target-serverauth-various-keyusages/rsa-digitalSignature.test");
            run_test("target-serverauth-various-keyusages/rsa-keyAgreement.test");
            run_test("target-serverauth-various-keyusages/rsa-keyEncipherment.test");
            run_test("target-serverauth-various-keyusages/ec-decipherOnly.test");
            run_test("target-serverauth-various-keyusages/ec-digitalSignature.test");
            run_test("target-serverauth-various-keyusages/ec-keyAgreement.test");
            run_test("target-serverauth-various-keyusages/ec-keyEncipherment.test");
            run_test("root-lacks-keycertsign-key-usage/main.test");
            run_test("root-lacks-keycertsign-key-usage/ta-with-constraints.test");
        }

        #[test]
        fn extended_key_usage() {
            run_test("intermediate-eku-clientauth/any.test");
            run_test("intermediate-eku-clientauth/serverauth.test");
            run_test("intermediate-eku-clientauth/clientauth.test");
            run_test("intermediate-eku-clientauth/serverauth-strict.test");
            run_test("intermediate-eku-clientauth/serverauth-strict-leaf.test");
            run_test("intermediate-eku-clientauth/clientauth-strict.test");
            run_test("intermediate-eku-clientauth/clientauth-strict-leaf.test");
            run_test("intermediate-eku-mlsclientauth/any.test");
            run_test("intermediate-eku-mlsclientauth/serverauth.test");
            run_test("intermediate-eku-mlsclientauth/clientauth.test");
            run_test("intermediate-eku-mlsclientauth/mlsclientauth.test");
            run_test("intermediate-eku-mlsclientauth-extra/any.test");
            run_test("intermediate-eku-mlsclientauth-extra/mlsclientauth.test");
            run_test("intermediate-eku-mlsclientauth-extra/any.test");
            run_test("intermediate-eku-mlsclientauth-extra/mlsclientauth.test");
            run_test("intermediate-eku-c2patimestamping/any.test");
            run_test("intermediate-eku-c2patimestamping/serverauth.test");
            run_test("intermediate-eku-c2patimestamping/clientauth.test");
            run_test("intermediate-eku-c2patimestamping/c2patimestamp.test");
            run_test("intermediate-eku-c2patimestamping/c2pamanifest.test");
            run_test("intermediate-eku-c2pamanifest/any.test");
            run_test("intermediate-eku-c2pamanifest/serverauth.test");
            run_test("intermediate-eku-c2pamanifest/clientauth.test");
            run_test("intermediate-eku-c2pamanifest/c2patimestamp.test");
            run_test("intermediate-eku-c2pamanifest/c2pamanifest.test");
            run_test("intermediate-eku-any-and-clientauth/any.test");
            run_test("intermediate-eku-any-and-clientauth/serverauth.test");
            run_test("intermediate-eku-any-and-clientauth/serverauth-strict.test");
            run_test("intermediate-eku-any-and-clientauth/serverauth-strict-leaf.test");
            run_test("intermediate-eku-any-and-clientauth/clientauth.test");
            run_test("intermediate-eku-any-and-clientauth/clientauth-strict.test");
            run_test("intermediate-eku-any-and-clientauth/clientauth-strict-leaf.test");
            run_test("target-eku-clientauth/any.test");
            run_test("target-eku-clientauth/serverauth.test");
            run_test("target-eku-clientauth/clientauth.test");
            run_test("target-eku-clientauth/serverauth-strict.test");
            run_test("target-eku-clientauth/clientauth-strict.test");
            run_test("target-eku-any/any.test");
            run_test("target-eku-any/serverauth.test");
            run_test("target-eku-any/serverauth-strict-leaf.test");
            run_test("target-eku-any/clientauth.test");
            run_test("target-eku-any/serverauth-strict.test");
            run_test("target-eku-any/clientauth-strict.test");
            run_test("target-eku-any/clientauth-strict-leaf.test");
            run_test("target-eku-any/mlsclientauth.test");
            run_test("target-eku-many/any.test");
            run_test("target-eku-many/serverauth.test");
            run_test("target-eku-many/clientauth.test");
            run_test("target-eku-many/serverauth-strict.test");
            run_test("target-eku-many/serverauth-strict-leaf.test");
            run_test("target-eku-many/clientauth-strict.test");
            run_test("target-eku-many/clientauth-strict-leaf.test");
            run_test("target-eku-many/mlsclientauth.test");
            run_test("target-eku-none/any.test");
            run_test("target-eku-none/serverauth.test");
            run_test("target-eku-none/clientauth.test");
            run_test("target-eku-none/serverauth-strict.test");
            run_test("target-eku-none/clientauth-strict.test");
            run_test("target-eku-none/clientauth-strict-leaf.test");
            run_test("target-eku-none/mlsclientauth.test");
            run_test("root-eku-clientauth/serverauth.test");
            run_test("root-eku-clientauth/serverauth-strict.test");
            run_test("root-eku-clientauth/serverauth-ta-with-constraints.test");
            run_test("root-eku-clientauth/serverauth-ta-with-expiration.test");
            run_test("root-eku-clientauth/serverauth-ta-with-expiration-and-constraints.test");
            run_test("root-eku-clientauth/serverauth-ta-with-constraints-strict.test");
            run_test("intermediate-eku-server-gated-crypto/sha1-eku-any.test");
            run_test("intermediate-eku-server-gated-crypto/sha1-eku-clientAuth.test");
            run_test("intermediate-eku-server-gated-crypto/sha1-eku-clientAuth-strict.test");
            run_test("intermediate-eku-server-gated-crypto/sha1-eku-serverAuth.test");
            run_test("intermediate-eku-server-gated-crypto/sha1-eku-serverAuth-strict.test");
            run_test("intermediate-eku-server-gated-crypto/sha256-eku-any.test");
            run_test("intermediate-eku-server-gated-crypto/sha256-eku-clientAuth-strict.test");
            run_test("intermediate-eku-server-gated-crypto/sha256-eku-serverAuth.test");
            run_test("intermediate-eku-server-gated-crypto/sha256-eku-serverAuth-strict.test");
        }

        #[test]
        fn issuer_and_subject_not_byte_for_byte_equal() {
            run_test("issuer-and-subject-not-byte-for-byte-equal/target.test");
            run_test("issuer-and-subject-not-byte-for-byte-equal/anchor.test");
        }

        #[test]
        fn trust_anchor_not_self_signed() {
            run_test("non-self-signed-root/main.test");
            run_test("non-self-signed-root/ta-with-constraints.test");
        }

        #[test]
        fn key_rollover() {
            run_test("key-rollover/oldchain.test");
            run_test("key-rollover/rolloverchain.test");
            run_test("key-rollover/longrolloverchain.test");
            run_test("key-rollover/newchain.test");
        }

        #[test]
        fn policies() {
            run_test("unknown-critical-policy-qualifier/main.test");
            run_test("unknown-non-critical-policy-qualifier/main.test");
            run_test("policies-ok/main.test");
            run_test("policies-ok/ta-with-constraints.test");
            run_test("policies-on-root-ok/main.test");
            run_test("policies-on-root-ok/ta-with-constraints.test");
            run_test("policies-on-root-wrong/main.test");
            run_test("policies-on-root-wrong/ta-with-constraints.test");
            run_test("policies-required-by-root-ok/main.test");
            run_test("policies-required-by-root-ok/ta-with-constraints.test");
            run_test("policies-required-by-root-fail/main.test");
            run_test("policies-required-by-root-fail/ta-with-constraints.test");
            run_test("policies-inhibit-mapping-by-root-ok/main.test");
            run_test("policies-inhibit-mapping-by-root-ok/ta-with-constraints.test");
            run_test("policies-inhibit-mapping-by-root-fail/main.test");
            run_test("policies-inhibit-mapping-by-root-fail/ta-with-constraints.test");
            run_test("policy-mappings-on-root-ok/main.test");
            run_test("policy-mappings-on-root-ok/ta-with-constraints.test");
            run_test("policy-mappings-on-root-fail/main.test");
            run_test("policy-mappings-on-root-fail/ta-with-constraints.test");
            run_test("policies-inhibit-anypolicy-by-root-ok/main.test");
            run_test("policies-inhibit-anypolicy-by-root-ok/ta-with-constraints.test");
            run_test("policies-inhibit-anypolicy-by-root-fail/main.test");
            run_test("policies-inhibit-anypolicy-by-root-fail/ta-with-constraints.test");
        }

        // ManyNames: BoringSSL compiles its eight many-names cases out (`#if 0`, "TODO(bbe) fix this to run these
        // with correct numbers"): ok-all-types.pem's target has 341 dNSNames where its issuer permits 171, so its
        // empty expectation cannot hold. It runs none, and neither does this port.

        #[test]
        fn target_only() {
            run_test("target-only/trusted_anchor.test");
            run_test("target-only/trusted_leaf-and-trust_anchor.test");
            run_test("target-only/trusted_leaf.test");
            run_test("target-only/trusted_leaf_require_self_signed.test");
            run_test("target-only/trusted_leaf-not_after.test");
            run_test("target-only/trusted_leaf-wrong_eku.test");
            run_test("target-selfissued/trusted_anchor.test");
            run_test("target-selfissued/trusted_leaf-and-trust_anchor.test");
            run_test("target-selfissued/trusted_leaf.test");
            run_test("target-selfissued/trusted_leaf_require_self_signed.test");
        }

        #[test]
        fn target_self_signed() {
            run_test("target-selfsigned/trusted_leaf-and-trust_anchor.test");
            run_test("target-selfsigned/trusted_leaf.test");
            run_test("target-selfsigned/trusted_leaf_require_self_signed.test");
            run_test("target-selfsigned/trusted_leaf-not_after.test");
            run_test("target-selfsigned/trusted_leaf-wrong_eku.test");
        }
    };
}

pub(crate) use verify_certificate_chain_single_root_tests;

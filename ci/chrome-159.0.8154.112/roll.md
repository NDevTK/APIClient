# Chrome 155.0.8059.84 to 159.0.8154.112
runner: Linux X64 (ubuntu26 20261214.36.1)
revision: c9290ae8e59ffd77dd4401384f28d8625b6b783c
run: https://github.com/NDevTK/APIClient/actions/runs/50914921140 attempt 1

## chrome_roll
command: bash -c node engine/chrome_roll.mjs "$1" "$2" --dir "$3" > "$3.txt" - 155.0.8059.84 159.0.8154.112 /home/runner/work/_temp/roll
exit: 0
seconds: 27
```
```

```
Chrome 155.0.8059.84 -> 159.0.8154.112
  quiche 0b2bc13f4fdad122a0ffc163b182a9b0f9cfdfbd -> ac027f3065b8dcdf268386040785a5dc759f79a9
  boringssl b780f192ce515ed8ed358f6c0947bd7acce438b9 -> 7968531b8f882e3ab4c38fac8d8674231f40442e
1097 cited upstream files, 652 the same, 445 not:
  boringssl crypto/bytestring/bytestring_test.cc  <- host/net_stack/src/ssl/bytestring.rs:817, host/net_stack/src/ssl/bytestring.rs:1048, host/net_stack/src/ssl/bytestring.rs:1149
  boringssl crypto/curve25519/curve25519.cc  <- host/net_stack/src/crypto/curve25519/curve25519.rs:1, host/net_stack/src/crypto/curve25519/mod.rs:3
  boringssl crypto/curve25519/curve25519_tables.h  <- host/net_stack/src/crypto/curve25519/curve25519_tables.rs:1
  boringssl crypto/digest/digest_extra.cc  <- host/net_stack/src/pki/signature_algorithm.rs:90, host/net_stack/src/pki/signature_algorithm.rs:102
  boringssl crypto/digest/digest_test.cc  <- host/net_stack/src/crypto/fipsmodule/sha/mod.rs:47
  boringssl crypto/fipsmodule/bn/exponentiation.cc.inc  <- host/net_stack/src/crypto/fipsmodule/bn/exponentiation.rs:1
  boringssl crypto/fipsmodule/digest/digest.cc.inc  <- host/net_stack/src/crypto/fipsmodule/digest.rs:1
  boringssl crypto/fipsmodule/digest/digests.cc.inc  <- host/net_stack/src/crypto/fipsmodule/digest.rs:1, host/net_stack/src/crypto/fipsmodule/digest.rs:3
  boringssl crypto/fipsmodule/keccak/keccak.cc.inc  <- host/net_stack/src/crypto/fipsmodule/keccak.rs:1
  boringssl crypto/fipsmodule/mldsa/mldsa.cc.inc  <- host/net_stack/src/crypto/fipsmodule/mldsa.rs:1
  boringssl crypto/fipsmodule/mlkem/mlkem.cc.inc  <- host/net_stack/src/crypto/fipsmodule/mlkem.rs:1
  boringssl crypto/fipsmodule/rsa/rsa.cc.inc  <- host/net_stack/src/crypto/fipsmodule/rsa/mod.rs:1
  boringssl crypto/hmac/hmac_test.cc  <- host/net_stack/src/vectors.rs:371
  boringssl crypto/internal.h  <- docs/net-stack-design.md:64, host/net_stack/src/crypto/cpu_aarch64.rs:1, host/net_stack/src/crypto/cpu_intel.rs:1, host/net_stack/src/crypto/fipsmodule/mlkem.rs:10, and 1 more
  boringssl crypto/mlkem/mlkem_test.cc  <- host/net_stack/src/vectors.rs:1061
  boringssl crypto/poly1305/poly1305_vec.cc  <- docs/net-stack-design.md:67
  boringssl crypto/rsa/rsa_asn1.cc  <- host/net_stack/src/crypto/rsa/rsa_asn1.rs:1
  boringssl crypto/rsa/rsa_crypt.cc  <- host/net_stack/src/crypto/rsa/rsa_crypt.rs:1
  boringssl crypto/sha/sha1.cc  <- host/net_stack/src/crypto/fipsmodule/sha/sha1.rs:2
  boringssl crypto/sha/sha256.cc  <- host/net_stack/src/crypto/fipsmodule/sha/sha256.rs:2
  boringssl crypto/sha/sha512.cc  <- host/net_stack/src/crypto/fipsmodule/sha/sha512.rs:2
  boringssl include/openssl/bytestring.h  <- host/net_stack/src/ssl/bytestring.rs:1
  boringssl include/openssl/curve25519.h  <- host/net_stack/src/crypto/curve25519/curve25519.rs:20
  boringssl include/openssl/ssl.h  <- host/net_stack/src/ssl/openssl_ssl_util.rs:34, host/net_stack/src/ssl/tls_record.rs:34
  boringssl pki/cert_error_params.cc  <- host/net_stack/src/pki/cert_error_params.rs:1
  boringssl pki/cert_error_params.h  <- host/net_stack/src/pki/cert_error_params.rs:1
  boringssl pki/cert_errors.cc  <- host/net_stack/src/pki/cert_errors.rs:1
  boringssl pki/cert_errors.h  <- host/net_stack/src/pki/cert_errors.rs:1
  boringssl pki/cert_issuer_source_static.cc  <- host/net_stack/src/pki/cert_issuer_source_static.rs:1
  boringssl pki/cert_issuer_source_static.h  <- host/net_stack/src/pki/cert_issuer_source_static.rs:1
  boringssl pki/certificate_policies.cc  <- docs/net-stack-verify-design.md:51, docs/net-stack-verify-design.md:168, host/net_stack/src/pki/certificate_policies.rs:1
  boringssl pki/certificate_policies.h  <- docs/net-stack-verify-design.md:51, docs/net-stack-verify-design.md:168, host/net_stack/src/pki/certificate_policies.rs:1
  boringssl pki/crl.cc  <- docs/net-stack-verify-design.md:164, host/net_stack/src/pki/crl.rs:1
  boringssl pki/crl.h  <- docs/net-stack-verify-design.md:164, host/net_stack/src/pki/crl.rs:1
  boringssl pki/crl_unittest.cc  <- host/net_stack/src/pki/crl_unittest.rs:1
  boringssl pki/general_names.cc  <- host/net_stack/src/pki/general_names.rs:1
  boringssl pki/general_names.h  <- host/net_stack/src/pki/general_names.rs:1
  boringssl pki/mock_signature_verify_cache.cc  <- host/net_stack/src/pki/mock_signature_verify_cache.rs:1
  boringssl pki/mock_signature_verify_cache.h  <- host/net_stack/src/pki/mock_signature_verify_cache.rs:1
  boringssl pki/name_constraints.cc  <- docs/net-stack-verify-design.md:50, docs/net-stack-verify-design.md:163, host/net_stack/src/pki/name_constraints.rs:1
  boringssl pki/name_constraints.h  <- docs/net-stack-verify-design.md:50, docs/net-stack-verify-design.md:163, host/net_stack/src/pki/name_constraints.rs:1
  boringssl pki/nist_pkits_unittest.cc  <- host/net_stack/src/pki/nist_pkits_unittest.rs:1
  boringssl pki/nist_pkits_unittest.h  <- host/net_stack/src/pki/nist_pkits_unittest.rs:1
  boringssl pki/ocsp.cc  <- docs/net-stack-verify-design.md:161, docs/net-stack-verify-design.md:186, host/net_stack/src/pki/ocsp.rs:1
  boringssl pki/ocsp.h  <- docs/net-stack-verify-design.md:161, docs/net-stack-verify-design.md:186, host/net_stack/src/pki/ocsp.rs:1
  boringssl pki/ocsp_unittest.cc  <- host/net_stack/src/pki/ocsp_unittest.rs:1
  boringssl pki/parse_certificate.cc  <- docs/net-stack-verify-design.md:162, host/net_stack/src/pki/parse_certificate.rs:1
  boringssl pki/parse_certificate.h  <- docs/net-stack-verify-design.md:162, host/net_stack/src/pki/parse_certificate.rs:1
  boringssl pki/parse_name.cc  <- host/net_stack/src/pki/parse_name.rs:1
  boringssl pki/parse_name.h  <- host/net_stack/src/pki/parse_name.rs:1
  boringssl pki/parse_name_unittest.cc  <- host/net_stack/src/pki/parse_name.rs:211
  boringssl pki/parsed_certificate.cc  <- host/net_stack/src/pki/parsed_certificate.rs:1
  boringssl pki/parsed_certificate.h  <- host/net_stack/src/pki/parsed_certificate.rs:1
  boringssl pki/parsed_certificate_unittest.cc  <- host/net_stack/src/pki/parsed_certificate.rs:425
  boringssl pki/path_builder.cc  <- docs/net-stack-verify-design.md:29, host/net_stack/src/pki/path_builder.rs:1
  boringssl pki/path_builder.h  <- docs/net-stack-verify-design.md:29, host/net_stack/src/pki/path_builder.rs:1
  boringssl pki/path_builder_unittest.cc  <- host/net_stack/src/pki/path_builder_unittest.rs:1
  boringssl pki/signature_algorithm.cc  <- docs/net-stack-verify-design.md:165, host/net_stack/src/pki/signature_algorithm.rs:1
      its tests, uncited: pki/signature_algorithm_unittest.cc
  boringssl pki/signature_algorithm.h  <- docs/net-stack-verify-design.md:165, host/net_stack/src/pki/signature_algorithm.rs:1
      its tests, uncited: pki/signature_algorithm_unittest.cc
  boringssl pki/simple_path_builder_delegate.cc  <- docs/net-stack-verify-design.md:55, host/net_stack/src/pki/simple_path_builder_delegate.rs:1
  boringssl pki/simple_path_builder_delegate.h  <- docs/net-stack-verify-design.md:55, host/net_stack/src/pki/simple_path_builder_delegate.rs:1
  boringssl pki/test_helpers.cc  <- host/net_stack/src/pki/cert_errors.rs:4, host/net_stack/src/pki/cert_errors.rs:305, host/net_stack/src/pki/test_helpers.rs:1
  boringssl pki/test_helpers.h  <- host/net_stack/src/pki/cert_errors.rs:4, host/net_stack/src/pki/cert_errors.rs:305, host/net_stack/src/pki/test_helpers.rs:1
  boringssl pki/trust_store.cc  <- host/net_stack/src/pki/trust_store.rs:1, host/net_stack/src/pki/trust_store.rs:451
  boringssl pki/trust_store.h  <- host/net_stack/src/pki/trust_store.rs:1, host/net_stack/src/pki/trust_store.rs:451
  boringssl pki/trust_store_collection.cc  <- host/net_stack/src/pki/trust_store_collection.rs:1
  boringssl pki/trust_store_collection.h  <- host/net_stack/src/pki/trust_store_collection.rs:1
  boringssl pki/trust_store_collection_unittest.cc  <- host/net_stack/src/cert/internal/platform_trust_store.rs:118, host/net_stack/src/pki/trust_store_collection.rs:70
  boringssl pki/trust_store_in_memory.cc  <- host/net_stack/src/pki/trust_store_in_memory.rs:1
  boringssl pki/trust_store_in_memory.h  <- host/net_stack/src/pki/trust_store_in_memory.rs:1
  boringssl pki/trust_store_in_memory_unittest.cc  <- host/net_stack/src/pki/trust_store_in_memory.rs:158
  boringssl pki/verify_certificate_chain.cc  <- docs/net-stack-verify-design.md:43, docs/net-stack-verify-design.md:147, docs/net-stack-verify-design.md:160, host/net_stack/src/pki/verify_certificate_chain.rs:1
  boringssl pki/verify_certificate_chain.h  <- docs/net-stack-verify-design.md:43, docs/net-stack-verify-design.md:147, docs/net-stack-verify-design.md:160, host/net_stack/src/pki/verify_certificate_chain.rs:1
  boringssl pki/verify_signed_data.cc  <- host/net_stack/src/pki/verify_signed_data.rs:1
  boringssl pki/verify_signed_data.h  <- host/net_stack/src/pki/verify_signed_data.rs:1
  boringssl ssl/encrypted_client_hello.cc  <- host/net_stack/src/ssl/client_hello.rs:148, host/net_stack/src/ssl/extensions.rs:185
  boringssl ssl/extensions.cc  <- host/net_stack/src/ssl/client_hello.rs:3, host/net_stack/src/ssl/extensions.rs:1, host/net_stack/src/ssl/ssl_config.rs:15
  boringssl ssl/handshake.cc  <- host/net_stack/src/ssl/handshake.rs:1, host/net_stack/src/ssl/handshake_client.rs:1622, host/net_stack/src/ssl/ssl_lib.rs:2, host/net_stack/src/ssl/tls_record.rs:112
  boringssl ssl/ssl_asn1.cc  <- docs/net-stack-design.md:415, host/net_stack/fuzz/fuzz_targets/ssl_session_asn1.rs:1, host/net_stack/src/ssl/ssl_session_asn1.rs:1, host/net_stack/src/ssl/ssl_session_asn1.rs:2
  boringssl ssl/ssl_cert.cc  <- host/net_stack/src/ssl/ssl_cert.rs:2
  boringssl ssl/ssl_cipher.cc  <- host/net_stack/src/ssl/cipher_suites.rs:4, host/net_stack/src/ssl/ssl_cipher_suite_names.rs:3
  boringssl ssl/ssl_lib.cc  <- host/net_stack/src/ssl/ssl_lib.rs:1, host/net_stack/src/ssl/ssl_lib.rs:117
  boringssl ssl/ssl_privkey.cc  <- host/net_stack/src/ssl/ssl_privkey.rs:1
  boringssl ssl/ssl_session.cc  <- host/net_stack/src/ssl/ssl_session.rs:1
  boringssl ssl/ssl_test.cc  <- host/net_stack/src/ssl/ssl_session_asn1_unittest.rs:1
  boringssl ssl/ssl_transcript.cc  <- host/net_stack/src/ssl/ssl_transcript.rs:1
  boringssl ssl/t1_enc.cc  <- host/net_stack/src/ssl/t1_enc.rs:1
  boringssl ssl/test/test_config.cc  <- testing/native/bogo_shim.rs:8
  boringssl ssl/test/test_config.h  <- testing/native/bogo_shim.rs:8
  boringssl ssl/test/test_state.cc  <- testing/native/bogo_shim.rs:31
  boringssl ssl/tls13_client.cc  <- host/net_stack/src/ssl/handshake.rs:66, host/net_stack/src/ssl/tls13_client.rs:1
  boringssl ssl/tls13_enc.cc  <- host/net_stack/src/ssl/tls13_enc.rs:2, host/net_stack/src/ssl/tls13_enc.rs:102
  boringssl ssl/tls_method.cc  <- host/net_stack/src/ssl/tls_record.rs:1
  chromium base/base64.cc  <- host/net_stack/src/base/base64.rs:1
  chromium base/base64.h  <- host/net_stack/src/base/base64.rs:1
  chromium base/base64_unittest.cc  <- host/net_stack/src/base/base64.rs:107
  chromium base/containers/lru_cache_internal.cc (added)  <- host/net_stack/src/base/lru_cache.rs:1
  chromium base/containers/lru_cache_internal.h  <- host/net_stack/src/base/lru_cache.rs:1
  chromium base/files/file_path_watcher_inotify.cc  <- host/net_stack/src/base/files/file_path_watcher_inotify.rs:1
  chromium base/files/file_path_watcher_unittest.cc  <- host/net_stack/src/base/files/file_path_watcher_unittest.rs:1
  chromium base/json/json_common.h  <- host/net_stack/src/base/json/json_reader.rs:26
  chromium base/json/json_reader.cc  <- host/net_stack/src/base/json/json_reader.rs:1, host/net_stack/src/base/json/json_reader.rs:71
  chromium base/json/json_reader.h  <- host/net_stack/src/base/json/json_reader.rs:1, host/net_stack/src/base/json/json_reader.rs:71
  chromium base/json/json_reader_unittest.cc  <- host/net_stack/src/base/json/json_reader_unittest.rs:1
  chromium base/location.cc  <- host/net_stack/src/base/location.rs:1
  chromium base/location.h  <- host/net_stack/src/base/location.rs:1
  chromium base/memory/weak_ptr.cc  <- host/net_stack/src/base/weak_ptr.rs:1
  chromium base/memory/weak_ptr.h  <- host/net_stack/src/base/weak_ptr.rs:1
  chromium base/memory/weak_ptr_unittest.cc  <- host/net_stack/src/base/weak_ptr.rs:123
  chromium base/message_loop/message_pump.h  <- host/net_stack/src/base/message_loop/message_pump.rs:1
      its tests, uncited: base/message_loop/message_pump_unittest.cc
  chromium base/message_loop/message_pump_epoll.cc  <- host/net_stack/src/base/message_loop/message_pump_epoll.rs:1
  chromium base/message_loop/message_pump_epoll.h  <- host/net_stack/src/base/message_loop/message_pump_epoll.rs:1
  chromium base/message_loop/message_pump_epoll_unittest.cc  <- host/net_stack/src/base/message_loop/message_pump_epoll.rs:531
  chromium base/message_loop/message_pump_win.cc  <- host/net_stack/src/base/message_loop/message_pump_win.rs:1
  chromium base/message_loop/message_pump_win.h  <- host/net_stack/src/base/message_loop/message_pump_win.rs:1
  chromium base/metrics/histogram.cc  <- host/net_stack/src/base/metrics/bucket_ranges.rs:1
  chromium base/metrics/histogram.h  <- host/net_stack/src/base/metrics/bucket_ranges.rs:1
  chromium base/rand_util.h  <- host/net_stack/src/base/rand_util.rs:1
  chromium base/rand_util_win.cc  <- host/sandbox/src/windows/platform.rs:21
  chromium base/strings/string_number_conversions.cc  <- host/net_stack/src/base/string_number_conversions.rs:1
  chromium base/strings/string_util.cc  <- host/net_stack/src/base/string_util.rs:1
  chromium base/strings/string_util.h  <- host/net_stack/src/base/string_util.rs:1
  chromium base/task/task_features.cc  <- host/net_stack/src/base/message_loop/message_pump_kqueue.rs:8
  chromium base/task/task_features.h  <- host/net_stack/src/base/message_loop/message_pump_kqueue.rs:8
  chromium base/test/task_environment.cc  <- host/net_stack/src/test/task_environment.rs:1
      its tests, uncited: base/test/task_environment_unittest.cc
  chromium base/test/task_environment.h  <- host/net_stack/src/test/task_environment.rs:1
      its tests, uncited: base/test/task_environment_unittest.cc
  chromium base/time/time.cc  <- host/net_stack/src/base/time.rs:1
      its tests, uncited: base/time/time_unittest.cc
  chromium base/time/time.h  <- host/net_stack/src/base/time.rs:1
      its tests, uncited: base/time/time_unittest.cc
  chromium base/values.cc  <- host/net_stack/src/base/values.rs:1
      its tests, uncited: base/values_unittest.cc
  chromium base/values.h  <- host/net_stack/src/base/values.rs:1
      its tests, uncited: base/values_unittest.cc
  chromium base/version.cc  <- host/net_stack/src/base/version.rs:1
  chromium base/version.h  <- host/net_stack/src/base/version.rs:1
  chromium base/win/sid.cc  <- host/sandbox/src/windows/appcontainer.rs:63
  chromium build/config/compiler/BUILD.gn  <- host/build.rs:36
  chromium chrome/app/chrome_main_delegate.cc  <- host/net_stack/src/base/network_anonymization_key.rs:3
  chromium chrome/app/chrome_main_delegate.h  <- host/net_stack/src/base/network_anonymization_key.rs:3
  chromium chrome/browser/chrome_browser_main_posix.cc  <- host/sandbox/src/platform.rs:49
  chromium chrome/browser/chrome_content_browser_client.cc  <- host/sandbox/src/windows/policy.rs:75
      its tests, uncited: chrome/browser/chrome_content_browser_client_unittest.cc
  chromium chrome/browser/chrome_content_browser_client.h  <- host/sandbox/src/windows/policy.rs:75
      its tests, uncited: chrome/browser/chrome_content_browser_client_unittest.cc
  chromium chrome/browser/component_updater/crl_set_component_installer.cc  <- docs/net-stack-verify-design.md:133
  chromium chrome/browser/component_updater/crl_set_component_installer.h  <- docs/net-stack-verify-design.md:133
  chromium chrome/browser/component_updater/pki_metadata_component_installer.cc  <- docs/net-stack-verify-design.md:203
      its tests, uncited: chrome/browser/component_updater/pki_metadata_component_installer_unittest.cc
  chromium chrome/browser/component_updater/pki_metadata_component_installer.h  <- docs/net-stack-verify-design.md:203
      its tests, uncited: chrome/browser/component_updater/pki_metadata_component_installer_unittest.cc
  chromium chrome/browser/lifetime/browser_close_manager.cc  <- host/src/session.rs:152
  chromium chrome/browser/net/system_network_context_manager.cc  <- host/net_stack/src/services/cert_verifier/cert_verifier_service_factory.rs:4
  chromium chrome/browser/ssl/ssl_config_service_manager.cc  <- docs/net-stack-verify-design.md:64, host/net_stack/src/ssl/ssl_config.rs:180
  chromium chrome/browser/ui/accelerator_table.cc  <- host/src/session.rs:2202
      its tests, uncited: chrome/browser/ui/accelerator_table_unittest.cc
  chromium chrome/browser/ui/accelerator_table.h  <- host/src/session.rs:2202
      its tests, uncited: chrome/browser/ui/accelerator_table_unittest.cc
  chromium chrome/browser/ui/views/toolbar/reload_button.cc  <- host/src/session.rs:2429
      its tests, uncited: chrome/browser/ui/views/toolbar/reload_button_unittest.cc
  chromium chrome/browser/ui/views/toolbar/reload_button.h  <- host/src/session.rs:2429
      its tests, uncited: chrome/browser/ui/views/toolbar/reload_button_unittest.cc
  chromium components/certificate_transparency/chrome_ct_policy_enforcer.cc  <- docs/net-stack-verify-design.md:82, host/net_stack/src/components/certificate_transparency/chrome_ct_policy_enforcer.rs:1
  chromium components/certificate_transparency/ct_known_logs.cc  <- host/net_stack/src/components/certificate_transparency/ct_known_logs.rs:1
  chromium components/certificate_transparency/ct_known_logs_unittest.cc  <- host/net_stack/src/components/certificate_transparency/ct_known_logs_unittest.rs:1
  chromium components/certificate_transparency/data/log_list.json  <- docs/net-stack-verify-design.md:201, engine/ct_known_logs_list.mjs:2, host/net_stack/src/components/certificate_transparency/data/log_list_inc.rs:1
  chromium components/certificate_transparency/tools/make_ct_known_logs_list.py  <- docs/net-stack-verify-design.md:201, engine/ct_known_logs_list.mjs:5, engine/ct_known_logs_list.mjs:91, host/net_stack/src/components/certificate_transparency/data/log_list_inc.rs:1
  chromium content/browser/network_sandbox.cc  <- host/sandbox/src/windows/appcontainer.rs:316
  chromium content/browser/renderer_host/frame_tree.cc  <- engine/host/browser/core/html/focus.c:165
      its tests, uncited: content/browser/renderer_host/frame_tree_unittest.cc
  chromium content/browser/renderer_host/frame_tree.h  <- engine/host/browser/core/html/focus.c:165
      its tests, uncited: content/browser/renderer_host/frame_tree_unittest.cc
  chromium content/browser/renderer_host/render_frame_host_impl.cc  <- engine/host/browser/core/frame/document_lifecycle.h:116, host/src/session.rs:112
      its tests, uncited: content/browser/renderer_host/render_frame_host_impl_unittest.cc
  chromium content/browser/renderer_host/render_frame_host_impl.h  <- engine/host/browser/core/frame/document_lifecycle.h:116, host/src/session.rs:112
      its tests, uncited: content/browser/renderer_host/render_frame_host_impl_unittest.cc
  chromium content/browser/service_host/utility_sandbox_delegate_win.cc  <- host/sandbox/src/windows/appcontainer.rs:11, host/sandbox/src/windows/policy.rs:123
  chromium content/common/skia_utils.cc  <- engine/host/browser/core/image/exif_metadata.h:3
  chromium content/common/skia_utils.h  <- engine/host/browser/core/image/exif_metadata.h:3
  chromium net/base/features.cc  <- docs/net-stack-design.md:530, host/net_stack/src/base/features.rs:1, host/net_stack/src/ssl/ssl_config.rs:73
  chromium net/base/features.h  <- docs/net-stack-design.md:530, host/net_stack/src/base/features.rs:1, host/net_stack/src/ssl/ssl_config.rs:73
  chromium net/base/ip_address.cc  <- host/net_stack/src/base/ip_address.rs:1
  chromium net/base/net_error_list.h  <- host/net_stack/src/base/net_errors.rs:1, host/net_stack/src/base/net_errors.rs:149
  chromium net/base/network_anonymization_key.cc  <- host/net_stack/src/base/network_anonymization_key.rs:1
      its tests, uncited: net/base/network_anonymization_key_unittest.cc
  chromium net/base/network_anonymization_key.h  <- host/net_stack/src/base/network_anonymization_key.rs:1
      its tests, uncited: net/base/network_anonymization_key_unittest.cc
  chromium net/base/proxy_chain.cc  <- host/net_stack/src/base/proxy_chain.rs:1
      its tests, uncited: net/base/proxy_chain_unittest.cc
  chromium net/base/proxy_chain.h  <- host/net_stack/src/base/proxy_chain.rs:1
      its tests, uncited: net/base/proxy_chain_unittest.cc
  chromium net/base/registry_controlled_domains/effective_tld_names.dat  <- engine/host/browser/core/url/public_suffix.h:5, engine/pslgen.mjs:5, engine/pslgen.mjs:29, host/modules/public_suffix/src/lib.rs:7, and 1 more
  chromium net/base/registry_controlled_domains/effective_tld_names.gperf  <- engine/pslgen.mjs:6, engine/pslgen.mjs:30, host/modules/public_suffix/src/lib.rs:7, host/modules/public_suffix/src/table.rs:2
  chromium net/base/registry_controlled_domains/registry_controlled_domain.cc  <- engine/host/browser/core/url/public_suffix.c:87, engine/host/browser/core/url/public_suffix.h:7, engine/pslgen.mjs:159, host/modules/public_suffix/src/lib.rs:3, and 3 more
  chromium net/base/scheme_host_port_matcher_rule.h  <- host/net/src/proxy.rs:3
  chromium net/base/url_util.cc  <- host/net_stack/src/base/url_util.rs:1
  chromium net/cert/cert_verify_proc.cc  <- docs/net-stack-verify-design.md:132, host/net_stack/src/cert/cert_verify_proc.rs:1
  chromium net/cert/cert_verify_proc.h  <- docs/net-stack-verify-design.md:132, host/net_stack/src/cert/cert_verify_proc.rs:1
  chromium net/cert/cert_verify_proc_blocklist.inc  <- docs/net-stack-verify-design.md:132, host/net_stack/src/cert/cert_verify_proc_blocklist_inc.rs:1
  chromium net/cert/cert_verify_proc_builtin.cc  <- docs/net-stack-verify-design.md:21, docs/net-stack-verify-design.md:77, host/net_stack/src/cert/cert_verify_proc_builtin.rs:1
  chromium net/cert/cert_verify_proc_builtin_unittest.cc  <- host/net_stack/src/cert/cert_verify_proc_builtin_unittest.rs:1
  chromium net/cert/cert_verify_proc_unittest.cc  <- docs/net-stack-verify-design.md:237, host/net_stack/src/cert/cert_verify_proc_unittest.rs:1
  chromium net/cert/cert_verify_result.cc  <- host/net_stack/src/cert/cert_verify_result.rs:1
  chromium net/cert/cert_verify_result.h  <- host/net_stack/src/cert/cert_verify_result.rs:1
  chromium net/cert/crl_set.cc  <- docs/net-stack-verify-design.md:132, host/net_stack/src/cert/crl_set.rs:1, host/net_stack/src/cert/crl_set_unittest.rs:180
  chromium net/cert/crl_set.h  <- docs/net-stack-verify-design.md:132, host/net_stack/src/cert/crl_set.rs:1, host/net_stack/src/cert/crl_set_unittest.rs:180
  chromium net/cert/crl_set_unittest.cc  <- host/net_stack/fuzz/fuzz_targets/crl_set.rs:1, host/net_stack/src/cert/crl_set_unittest.rs:1
  chromium net/cert/ct_objects_extractor.cc  <- host/net_stack/src/cert/ct_objects_extractor.rs:1
  chromium net/cert/ct_objects_extractor.h  <- host/net_stack/src/cert/ct_objects_extractor.rs:1
  chromium net/cert/ct_objects_extractor_unittest.cc  <- host/net_stack/src/cert/ct_objects_extractor_unittest.rs:1
  chromium net/cert/ct_verifier.h  <- host/net_stack/src/cert/ct_verifier.rs:1
  chromium net/cert/do_nothing_ct_verifier.cc  <- host/net_stack/src/cert/do_nothing_ct_verifier.rs:1
  chromium net/cert/do_nothing_ct_verifier.h  <- host/net_stack/src/cert/do_nothing_ct_verifier.rs:1
  chromium net/cert/ev_root_ca_metadata.cc  <- host/net_stack/src/cert/ev_root_ca_metadata.rs:1
      its tests, uncited: net/cert/ev_root_ca_metadata_unittest.cc
  chromium net/cert/ev_root_ca_metadata.h  <- host/net_stack/src/cert/ev_root_ca_metadata.rs:1
      its tests, uncited: net/cert/ev_root_ca_metadata_unittest.cc
  chromium net/cert/internal/cert_issuer_source_aia.cc  <- docs/net-stack-verify-design.md:97
  chromium net/cert/internal/revocation_checker.cc  <- host/net_stack/src/cert/internal/revocation_checker.rs:1
  chromium net/cert/internal/revocation_checker.h  <- host/net_stack/src/cert/internal/revocation_checker.rs:1
  chromium net/cert/internal/revocation_checker_unittest.cc  <- host/net_stack/src/cert/internal/revocation_checker.rs:183
  chromium net/cert/internal/system_trust_store.cc  <- docs/net-stack-platform-trust-design.md:10, docs/net-stack-platform-trust-design.md:78, docs/net-stack-platform-trust-design.md:166, host/net_stack/src/cert/internal/system_trust_store.rs:1, and 1 more
  chromium net/cert/internal/system_trust_store_unittest.cc  <- host/net_stack/src/cert/internal/system_trust_store_unittest.rs:1
  chromium net/cert/internal/trust_store_chrome.cc  <- host/net_stack/src/cert/internal/trust_store_chrome.rs:1
  chromium net/cert/internal/trust_store_chrome.h  <- host/net_stack/src/cert/internal/trust_store_chrome.rs:1
  chromium net/cert/internal/trust_store_chrome_unittest.cc  <- host/net_stack/src/cert/internal/trust_store_chrome_unittest.rs:1
  chromium net/cert/internal/trust_store_mac.cc  <- docs/net-stack-platform-trust-design.md:12
      its tests, uncited: net/cert/internal/trust_store_mac_unittest.cc
  chromium net/cert/internal/trust_store_win.cc  <- docs/net-stack-platform-trust-design.md:11
      its tests, uncited: net/cert/internal/trust_store_win_unittest.cc
  chromium net/cert/internal/trust_store_win.h  <- docs/net-stack-platform-trust-design.md:11
      its tests, uncited: net/cert/internal/trust_store_win_unittest.cc
  chromium net/cert/multi_log_ct_verifier.cc  <- host/net_stack/src/cert/multi_log_ct_verifier.rs:1
  chromium net/cert/multi_log_ct_verifier.h  <- host/net_stack/src/cert/multi_log_ct_verifier.rs:1
  chromium net/cert/multi_log_ct_verifier_unittest.cc  <- host/net_stack/src/cert/multi_log_ct_verifier_unittest.rs:1
  chromium net/cert/root_store.proto  <- engine/chrome_root_store.mjs:2
  chromium net/cert/x509_cert_types.cc  <- host/net_stack/src/cert/x509_cert_types.rs:1
  chromium net/cert/x509_cert_types.h  <- host/net_stack/src/cert/x509_cert_types.rs:1
  chromium net/cert/x509_certificate.cc  <- host/net_stack/fuzz/fuzz_targets/verify_hostname.rs:1, host/net_stack/src/cert/x509_certificate.rs:1
  chromium net/cert/x509_certificate.h  <- host/net_stack/fuzz/fuzz_targets/verify_hostname.rs:1, host/net_stack/src/cert/x509_certificate.rs:1
  chromium net/cert/x509_certificate_unittest.cc  <- host/net_stack/src/cert/x509_certificate_unittest.rs:1
  chromium net/cert/x509_util.cc  <- host/net_stack/src/cert/x509_util.rs:1
      its tests, uncited: net/cert/x509_util_unittest.cc
  chromium net/cert/x509_util.h  <- host/net_stack/src/cert/x509_util.rs:1
      its tests, uncited: net/cert/x509_util_unittest.cc
  chromium net/disk_cache/cache_util.cc  <- host/engine/src/spill_store.rs:46
      its tests, uncited: net/disk_cache/cache_util_unittest.cc
  chromium net/disk_cache/cache_util.h  <- host/engine/src/spill_store.rs:46
      its tests, uncited: net/disk_cache/cache_util_unittest.cc
  chromium net/dns/address_info_unittest.cc  <- host/net/src/host_resolver_system_task.rs:43, host/net/src/host_resolver_system_task.rs:414, host/net/src/host_resolver_system_task.rs:449
  chromium net/dns/dns_config_service_linux.cc  <- host/net/src/dns_config_service_linux.rs:1, host/net_stack/src/dns/dns_config_service_linux.rs:1
  chromium net/dns/dns_config_service_linux_unittest.cc  <- host/net/src/dns_config_service_linux.rs:491, host/net_stack/src/dns/dns_config_service_linux_unittest.rs:1
  chromium net/dns/dns_config_service_posix.cc  <- host/net/src/lib.rs:11
  chromium net/dns/dns_config_service_win.cc  <- host/net/src/lib.rs:9
  chromium net/dns/dns_hosts.cc  <- host/net_stack/src/dns/dns_hosts.rs:1
  chromium net/dns/dns_hosts_unittest.cc  <- host/net_stack/src/dns/dns_hosts_unittest.rs:1
  chromium net/filter/brotli_source_stream_unittest.cc  <- host/net_stack/src/filter/brotli_source_stream_unittest.rs:1
  chromium net/filter/filter_source_stream.cc  <- host/net_stack/src/filter/filter_source_stream.rs:1
  chromium net/filter/zstd_source_stream.cc  <- host/net_stack/src/filter/zstd_source_stream.rs:1
  chromium net/filter/zstd_source_stream_unittest.cc  <- host/net_stack/src/filter/zstd_source_stream_unittest.rs:1
  chromium net/http/broken_alternative_services.cc  <- host/net_stack/src/http/broken_alternative_services.rs:1
  chromium net/http/http_auth.cc  <- host/net_stack/src/http/http_auth.rs:1
  chromium net/http/http_auth.h  <- host/net_stack/src/http/http_auth.rs:1
  chromium net/http/http_auth_cache_unittest.cc  <- host/net_stack/src/http/http_auth_cache_unittest.rs:1
  chromium net/http/http_auth_controller.cc  <- host/net_stack/src/http/http_auth_controller.rs:1
  chromium net/http/http_auth_controller.h  <- host/net_stack/src/http/http_auth_controller.rs:1
  chromium net/http/http_auth_controller_unittest.cc  <- host/net_stack/src/http/http_auth_controller_unittest.rs:1
  chromium net/http/http_auth_handler_factory.cc  <- host/net_stack/src/http/http_auth_handler_factory.rs:1
  chromium net/http/http_auth_handler_factory_unittest.cc  <- host/net_stack/src/http/http_auth_handler_factory_unittest.rs:1
  chromium net/http/http_auth_preferences.cc  <- host/net_stack/src/http/http_auth_preferences.rs:1
      its tests, uncited: net/http/http_auth_preferences_unittest.cc
  chromium net/http/http_auth_preferences.h  <- host/net_stack/src/http/http_auth_preferences.rs:1
      its tests, uncited: net/http/http_auth_preferences_unittest.cc
  chromium net/http/http_basic_state.cc  <- host/net_stack/src/http/http_basic_state.rs:1
  chromium net/http/http_basic_state.h  <- host/net_stack/src/http/http_basic_state.rs:1
  chromium net/http/http_basic_stream.cc  <- host/net_stack/src/http/http_basic_stream.rs:1
  chromium net/http/http_basic_stream.h  <- host/net_stack/src/http/http_basic_stream.rs:1
  chromium net/http/http_cache.cc  <- host/modules/http_cache/src/lib.rs:4
      its tests, uncited: net/http/http_cache_unittest.cc
  chromium net/http/http_cache.h  <- host/modules/http_cache/src/lib.rs:4
      its tests, uncited: net/http/http_cache_unittest.cc
  chromium net/http/http_cache_transaction.cc  <- host/modules/http_cache/src/lib.rs:4
  chromium net/http/http_cache_transaction.h  <- host/modules/http_cache/src/lib.rs:4
  chromium net/http/http_cache_util.cc  <- host/modules/http_cache/src/lib.rs:4
      its tests, uncited: net/http/http_cache_util_unittest.cc
  chromium net/http/http_cache_util.h  <- host/modules/http_cache/src/lib.rs:4
      its tests, uncited: net/http/http_cache_util_unittest.cc
  chromium net/http/http_chunked_decoder.cc  <- host/net_stack/fuzz/fuzz_targets/http_chunked_decoder.rs:1, host/net_stack/src/http/http_chunked_decoder.rs:1
  chromium net/http/http_chunked_decoder.h  <- host/net_stack/fuzz/fuzz_targets/http_chunked_decoder.rs:1, host/net_stack/src/http/http_chunked_decoder.rs:1
  chromium net/http/http_chunked_decoder_unittest.cc  <- host/net_stack/src/http/http_chunked_decoder.rs:154
  chromium net/http/http_network_session.cc  <- host/net_stack/src/http/http_network_session.rs:1, host/net_stack/src/http/http_network_session.rs:19, host/net_stack/src/ssl/ssl_config.rs:173
  chromium net/http/http_network_transaction.cc  <- docs/net-stack-design.md:396, host/net_stack/src/http/http_network_transaction.rs:1
  chromium net/http/http_network_transaction.h  <- docs/net-stack-design.md:396, host/net_stack/src/http/http_network_transaction.rs:1
  chromium net/http/http_network_transaction_unittest.cc  <- host/net_stack/src/http/http_network_transaction_unittest.rs:1
  chromium net/http/http_proxy_client_socket.cc  <- host/net_stack/fuzz/fuzz_targets/http_proxy_client_socket.rs:1, host/net_stack/src/http/http_proxy_client_socket.rs:1
  chromium net/http/http_proxy_connect_job.cc  <- host/net_stack/src/socket/transport_client_socket_pool.rs:76
  chromium net/http/http_proxy_connect_job_unittest.cc  <- host/net_stack/src/http/http_proxy_client_socket_unittest.rs:1, host/net_stack/src/socket/transport_client_socket_pool.rs:2453, host/net_stack/src/socket/transport_client_socket_pool.rs:2538, host/net_stack/src/socket/transport_client_socket_pool.rs:2686
  chromium net/http/http_request_headers.h  <- host/net_stack/src/http/http_request_headers.rs:1
  chromium net/http/http_request_info.h  <- host/net_stack/src/http/http_request_info.rs:1
  chromium net/http/http_response_headers.cc  <- host/modules/http_cache/src/fields.rs:2, host/modules/http_cache/src/freshness.rs:1, host/modules/http_cache/src/lib.rs:4, host/net_stack/fuzz/fuzz_targets/http_response_headers.rs:1, and 1 more
  chromium net/http/http_response_headers.h  <- host/modules/http_cache/src/fields.rs:2, host/modules/http_cache/src/freshness.rs:1, host/modules/http_cache/src/lib.rs:4, host/net_stack/fuzz/fuzz_targets/http_response_headers.rs:1, and 1 more
  chromium net/http/http_response_info.cc  <- host/net_stack/src/http/http_response_info.rs:1
      its tests, uncited: net/http/http_response_info_unittest.cc
  chromium net/http/http_response_info.h  <- host/net_stack/src/http/http_response_info.rs:1
      its tests, uncited: net/http/http_response_info_unittest.cc
  chromium net/http/http_server_properties.cc  <- host/net_stack/src/http/http_server_properties.rs:1
  chromium net/http/http_server_properties.h  <- host/net_stack/src/http/http_server_properties.rs:1
  chromium net/http/http_server_properties_unittest.cc  <- host/net_stack/src/http/http_server_properties_unittest.rs:1
  chromium net/http/http_stream.h  <- host/net_stack/src/http/http_stream.rs:1
  chromium net/http/http_util.cc  <- host/modules/http_cache/src/fields.rs:9, host/net_stack/src/http/http_util.rs:1
  chromium net/http/http_util.h  <- host/modules/http_cache/src/fields.rs:9, host/net_stack/src/http/http_util.rs:1
  chromium net/http/http_util_unittest.cc  <- host/net_stack/src/http/http_util.rs:562, host/net_stack/src/http/http_util.rs:1326
  chromium net/log/net_log_event_type_list.h  <- testing/dns_query_capture.mjs:50
  chromium net/proxy_resolution/proxy_host_matching_rules.cc  <- host/net/src/proxy.rs:3
      its tests, uncited: net/proxy_resolution/proxy_host_matching_rules_unittest.cc
  chromium net/proxy_resolution/proxy_host_matching_rules.h  <- host/net/src/proxy.rs:3
      its tests, uncited: net/proxy_resolution/proxy_host_matching_rules_unittest.cc
  chromium net/quic/quic_context.h  <- docs/net-stack-design.md:442, docs/net-stack-design.md:521, host/net_stack/src/quic/quic_context.rs:1, host/net_stack/src/quiche/quic/core/quic_versions.rs:2
  chromium net/socket/socket_test_util.cc  <- host/net_stack/src/socket/socket_test_util.rs:1
  chromium net/socket/ssl_client_socket_impl.cc  <- host/net_stack/src/socket/ssl_client_socket_impl.rs:1, host/net_stack/src/ssl/ssl_config.rs:1, host/net_stack/src/ssl/ssl_config.rs:183, host/net_stack/src/ssl/ssl_session.rs:143
  chromium net/socket/ssl_connect_job.cc  <- host/net_stack/src/socket/transport_client_socket_pool.rs:79, host/net_stack/src/socket/transport_client_socket_pool.rs:952
  chromium net/socket/ssl_connect_job.h  <- host/net_stack/src/socket/transport_client_socket_pool.rs:79, host/net_stack/src/socket/transport_client_socket_pool.rs:952
  chromium net/socket/ssl_connect_job_unittest.cc  <- host/net_stack/src/socket/transport_client_socket_pool.rs:2994
  chromium net/socket/tcp_socket_posix.cc  <- host/net/src/tcp_socket_options.rs:1, host/net_stack/src/socket/tcp_socket_posix.rs:1
  chromium net/socket/tcp_socket_unittest.cc  <- host/net_stack/src/socket/tcp_socket_win.rs:489
  chromium net/socket/transport_client_socket_pool.cc  <- host/net_stack/src/socket/transport_client_socket_pool.rs:1
      its tests, uncited: net/socket/transport_client_socket_pool_unittest.cc
  chromium net/socket/transport_client_socket_pool.h  <- host/net_stack/src/socket/transport_client_socket_pool.rs:1
      its tests, uncited: net/socket/transport_client_socket_pool_unittest.cc
  chromium net/socket/udp_socket_posix.cc  <- host/net_stack/src/socket/udp_socket_posix.rs:1
  chromium net/socket/udp_socket_unittest.cc  <- host/net_stack/src/socket/udp_socket_posix.rs:139
  chromium net/spdy/alps_decoder.cc  <- host/net_stack/src/spdy/alps_decoder.rs:1
  chromium net/spdy/alps_decoder_test.cc  <- host/net_stack/src/spdy/alps_decoder_test.rs:1
  chromium net/spdy/buffered_spdy_framer.cc  <- host/net_stack/src/spdy/buffered_spdy_framer.rs:1
  chromium net/spdy/header_coalescer_test.cc  <- host/net_stack/src/spdy/header_coalescer.rs:9, host/net_stack/src/spdy/header_coalescer_test.rs:1
  chromium net/spdy/spdy_http_stream.cc  <- host/net_stack/src/spdy/spdy_http_stream.rs:1
  chromium net/spdy/spdy_http_stream.h  <- host/net_stack/src/spdy/spdy_http_stream.rs:1
  chromium net/spdy/spdy_http_stream_unittest.cc  <- host/net_stack/src/spdy/spdy_http_stream_unittest.rs:1
  chromium net/spdy/spdy_http_utils.h  <- host/net_stack/src/spdy/spdy_http_utils.rs:1
  chromium net/spdy/spdy_session.cc  <- host/net_stack/src/spdy/spdy_session.rs:1
  chromium net/spdy/spdy_session.h  <- host/net_stack/src/spdy/spdy_session.rs:1
  chromium net/spdy/spdy_session_pool.cc  <- host/net_stack/src/spdy/spdy_session_pool.rs:1
      its tests, uncited: net/spdy/spdy_session_pool_unittest.cc
  chromium net/spdy/spdy_session_pool.h  <- host/net_stack/src/spdy/spdy_session_pool.rs:1
      its tests, uncited: net/spdy/spdy_session_pool_unittest.cc
  chromium net/spdy/spdy_session_unittest.cc  <- host/net_stack/src/spdy/spdy_session_unittest.rs:1
  chromium net/spdy/spdy_stream.cc  <- host/net_stack/src/spdy/spdy_stream.rs:1
  chromium net/spdy/spdy_stream_unittest.cc  <- host/net_stack/src/spdy/spdy_stream_unittest.rs:1
  chromium net/spdy/spdy_test_util_common.cc  <- host/net_stack/src/spdy/buffered_spdy_framer_unittest.rs:24, host/net_stack/src/spdy/header_coalescer_test.rs:11, host/net_stack/src/spdy/spdy_test_util_common.rs:1
  chromium net/spdy/spdy_test_util_common.h  <- host/net_stack/src/spdy/buffered_spdy_framer_unittest.rs:24, host/net_stack/src/spdy/header_coalescer_test.rs:11, host/net_stack/src/spdy/spdy_test_util_common.rs:1
  chromium net/ssl/ssl_client_session_cache.cc  <- docs/net-stack-design.md:336, host/net_stack/src/ssl/ssl_client_session_cache.rs:1
  chromium net/ssl/ssl_client_session_cache.h  <- docs/net-stack-design.md:336, host/net_stack/src/ssl/ssl_client_session_cache.rs:1
  chromium net/ssl/ssl_client_session_cache_unittest.cc  <- host/net_stack/src/ssl/ssl_client_session_cache_unittest.rs:1
  chromium net/ssl/ssl_config.h  <- host/net_stack/src/ssl/ssl_config.rs:3, host/net_stack/src/ssl/ssl_config.rs:72
  chromium net/ssl/ssl_config_service.cc  <- host/net_stack/src/ssl/ssl_config.rs:2, host/net_stack/src/ssl/ssl_config.rs:72
      its tests, uncited: net/ssl/ssl_config_service_unittest.cc
  chromium net/ssl/ssl_config_service.h  <- host/net_stack/src/ssl/ssl_config.rs:2, host/net_stack/src/ssl/ssl_config.rs:72
      its tests, uncited: net/ssl/ssl_config_service_unittest.cc
  chromium net/test/cert_builder.cc  <- host/net_stack/src/test/cert_builder.rs:1
  chromium net/test/cert_builder.h  <- host/net_stack/src/test/cert_builder.rs:1
  chromium net/test/ct_test_util.cc  <- host/net_stack/src/test/ct_test_util.rs:1
  chromium net/test/ct_test_util.h  <- host/net_stack/src/test/ct_test_util.rs:1
  chromium net/url_request/url_request_http_job.cc  <- host/src/fetch.rs:303
      its tests, uncited: net/url_request/url_request_http_job_unittest.cc
  chromium net/url_request/url_request_http_job.h  <- host/src/fetch.rs:303
      its tests, uncited: net/url_request/url_request_http_job_unittest.cc
  chromium sandbox/linux/seccomp-bpf-helpers/baseline_policy.cc  <- host/sandbox/src/linux/policy.rs:84
      its tests, uncited: sandbox/linux/seccomp-bpf-helpers/baseline_policy_unittest.cc
  chromium sandbox/policy/features.cc  <- host/sandbox/src/windows/policy.rs:97, host/sandbox/src/windows/policy.rs:106
  chromium sandbox/policy/features.h  <- host/sandbox/src/windows/policy.rs:97, host/sandbox/src/windows/policy.rs:106
  chromium sandbox/policy/mac/common.sb  <- host/sandbox/src/macos/profiles/common.sb:1
  chromium sandbox/policy/mac/network.sb  <- host/sandbox/src/macos/profiles/network.sb:3
  chromium sandbox/policy/mac/sandbox_mac.mm  <- host/sandbox/src/macos/lockdown.rs:153, host/sandbox/src/macos/seatbelt.rs:5
  chromium sandbox/policy/win/sandbox_win.cc  <- host/sandbox/src/windows/appcontainer.rs:47, host/sandbox/src/windows/appcontainer.rs:94, host/sandbox/src/windows/mitigations.rs:44, host/sandbox/src/windows/policy.rs:1, and 2 more
  chromium sandbox/policy/win/sandbox_win.h  <- host/sandbox/src/windows/appcontainer.rs:47, host/sandbox/src/windows/appcontainer.rs:94, host/sandbox/src/windows/mitigations.rs:44, host/sandbox/src/windows/policy.rs:1, and 2 more
  chromium sandbox/win/src/broker_services.cc  <- host/sandbox/src/windows/spawn.rs:160, host/sandbox/src/windows/spawn.rs:278, host/sandbox/src/windows/spawn.rs:460, host/sandbox/src/windows/spawn.rs:517, and 1 more
  chromium sandbox/win/src/broker_services.h  <- host/sandbox/src/windows/spawn.rs:160, host/sandbox/src/windows/spawn.rs:278, host/sandbox/src/windows/spawn.rs:460, host/sandbox/src/windows/spawn.rs:517, and 1 more
  chromium sandbox/win/src/restricted_token_utils.cc  <- host/sandbox/src/windows/policy.rs:11, host/sandbox/src/windows/token.rs:2, host/sandbox/src/windows/token.rs:119
  chromium services/cert_verifier/cert_verifier_service_factory.cc  <- docs/net-stack-verify-design.md:133, host/net_stack/src/services/cert_verifier/cert_verifier_service_factory.rs:1
      its tests, uncited: services/cert_verifier/cert_verifier_service_factory_unittest.cc
  chromium services/cert_verifier/cert_verifier_service_factory.h  <- docs/net-stack-verify-design.md:133, host/net_stack/src/services/cert_verifier/cert_verifier_service_factory.rs:1
      its tests, uncited: services/cert_verifier/cert_verifier_service_factory_unittest.cc
  chromium services/network/cors/preflight_result.cc  <- host/zone/src/cors_preflight.rs:48
  chromium services/network/cors/preflight_result.h  <- host/zone/src/cors_preflight.rs:48
  chromium services/network/url_loader.cc  <- host/net_process/src/url_loader.rs:1
      its tests, uncited: services/network/url_loader_unittest.cc
  chromium services/network/url_loader.h  <- host/net_process/src/url_loader.rs:1
      its tests, uncited: services/network/url_loader_unittest.cc
  chromium services/network/url_loader_util.cc  <- docs/net-stack-design.md:202, host/net_process/src/url_loader.rs:21
      its tests, uncited: services/network/url_loader_util_unittest.cc
  chromium services/network/url_loader_util.h  <- docs/net-stack-design.md:202, host/net_process/src/url_loader.rs:21
      its tests, uncited: services/network/url_loader_util_unittest.cc
  chromium skia/BUILD.gn  <- engine/skcms.mjs:7
  chromium skia/config/SkUserConfig.h  <- engine/host/browser/core/css/font_metrics.c:334
  chromium skia/ext/color_profile.cc  <- engine/host/browser/core/image/color_profile.h:3
      its tests, uncited: skia/ext/color_profile_unittest.cc
  chromium skia/ext/color_profile.h  <- engine/host/browser/core/image/color_profile.h:3
      its tests, uncited: skia/ext/color_profile_unittest.cc
  chromium testing/variations/fieldtrial_testing_config.json  <- testing/chrome_launch.mjs:5
  chromium third_party/blink/public/common/web_preferences/web_preferences.h  <- engine/host/browser/core/css/font_size_functions.c:25, engine/host/browser/core/css/font_size_functions.c:34
  chromium third_party/blink/renderer/core/css/css_properties.json5  <- THIRD_PARTY_LICENSES.md:16, engine/host/browser/core/animation/css_interpolation.c:15, engine/host/browser/core/css/css_shipped_property.c:8
  chromium third_party/blink/renderer/core/css/parser/at_rule_counter_style_descriptor_parser.cc  <- engine/host/browser/core/css/css_counter_style_descriptors.h:4
  chromium third_party/blink/renderer/core/css/resolver/font_builder.cc  <- engine/host/browser/core/css/css_computed_value.c:1643
      its tests, uncited: third_party/blink/renderer/core/css/resolver/font_builder_test.cc
  chromium third_party/blink/renderer/core/css/resolver/font_builder.h  <- engine/host/browser/core/css/css_computed_value.c:1643
      its tests, uncited: third_party/blink/renderer/core/css/resolver/font_builder_test.cc
  chromium third_party/blink/renderer/core/css/resolver/style_builder_converter.cc  <- engine/host/browser/core/css/css_computed_value.c:1576
      its tests, uncited: third_party/blink/renderer/core/css/resolver/style_builder_converter_test.cc
  chromium third_party/blink/renderer/core/css/resolver/style_builder_converter.h  <- engine/host/browser/core/css/css_computed_value.c:1576
      its tests, uncited: third_party/blink/renderer/core/css/resolver/style_builder_converter_test.cc
  chromium third_party/blink/renderer/core/css/ua_counter_style_map.cc  <- engine/host/browser/core/css/counter_style.c:71
  chromium third_party/blink/renderer/core/dom/document.cc  <- engine/host/browser/core/frame/document_lifecycle.c:654
      its tests, uncited: third_party/blink/renderer/core/dom/document_test.cc
  chromium third_party/blink/renderer/core/dom/document.h  <- engine/host/browser/core/frame/document_lifecycle.c:654
      its tests, uncited: third_party/blink/renderer/core/dom/document_test.cc
  chromium third_party/blink/renderer/core/input/mouse_event_manager.cc  <- engine/host/main.c:1465
      its tests, uncited: third_party/blink/renderer/core/input/mouse_event_manager_test.cc
  chromium third_party/blink/renderer/core/input/mouse_event_manager.h  <- engine/host/main.c:1465
      its tests, uncited: third_party/blink/renderer/core/input/mouse_event_manager_test.cc
  chromium third_party/blink/renderer/core/intersection_observer/intersection_geometry.cc  <- engine/host/browser/core/intersection_observer/intersection_observer.c:470
  chromium third_party/blink/renderer/core/intersection_observer/intersection_geometry.h  <- engine/host/browser/core/intersection_observer/intersection_observer.c:470
  chromium third_party/blink/renderer/core/layout/flex/flex_layout_algorithm.cc  <- engine/host/browser/core/layout/flex_position.c:260
      its tests, uncited: third_party/blink/renderer/core/layout/flex/flex_layout_algorithm_test.cc
  chromium third_party/blink/renderer/core/layout/flex/flex_layout_algorithm.h  <- engine/host/browser/core/layout/flex_position.c:260
      its tests, uncited: third_party/blink/renderer/core/layout/flex/flex_layout_algorithm_test.cc
  chromium third_party/blink/renderer/core/layout/flex/line_flexer.cc  <- engine/host/browser/core/layout/flex_line.c:602
  chromium third_party/blink/renderer/core/layout/forms/layout_text_control.cc  <- engine/host/browser/core/layout/layout_text_control.c:31
  chromium third_party/blink/renderer/core/layout/inline/line_breaker.cc  <- engine/host/browser/core/layout/text_run.c:829
      its tests, uncited: third_party/blink/renderer/core/layout/inline/line_breaker_test.cc
  chromium third_party/blink/renderer/core/layout/inline/line_breaker.h  <- engine/host/browser/core/layout/text_run.c:829
      its tests, uncited: third_party/blink/renderer/core/layout/inline/line_breaker_test.cc
  chromium third_party/blink/renderer/core/layout/table/table_layout_utils.cc  <- engine/host/browser/core/layout/table_height.c:546, engine/host/browser/core/layout/table_height_distribution.h:7
  chromium third_party/blink/renderer/core/script/import_map.h  <- engine/host/browser/core/loader/import_map.h:1
  chromium third_party/blink/renderer/core/script/module_map.cc  <- engine/host/browser/core/loader/module_map.h:2
  chromium third_party/blink/renderer/core/script/module_map.h  <- engine/host/browser/core/loader/module_map.h:2
  chromium third_party/blink/renderer/platform/fonts/font_description.cc  <- engine/host/browser/core/css/css_computed_value.c:1550
      its tests, uncited: third_party/blink/renderer/platform/fonts/font_description_test.cc
  chromium third_party/blink/renderer/platform/fonts/font_description.h  <- engine/host/browser/core/css/css_computed_value.c:1550
      its tests, uncited: third_party/blink/renderer/platform/fonts/font_description_test.cc
  chromium third_party/blink/renderer/platform/fonts/font_metrics.cc  <- engine/host/browser/core/css/font_metrics.c:40
  chromium third_party/blink/renderer/platform/fonts/font_metrics.h  <- engine/host/browser/core/css/font_metrics.c:40
  chromium third_party/blink/renderer/platform/fonts/linux/font_cache_linux.cc  <- engine/host/browser/core/fonts/font_matching.h:36
  chromium third_party/blink/renderer/platform/fonts/shaping/font_features.cc  <- engine/host/browser/core/layout/text_run.c:710, engine/host/browser/core/layout/text_run.c:731
      its tests, uncited: third_party/blink/renderer/platform/fonts/shaping/font_features_test.cc
  chromium third_party/blink/renderer/platform/fonts/shaping/harfbuzz_shaper.cc  <- engine/host/browser/core/fonts/harfbuzz_shaper.h:1
      its tests, uncited: third_party/blink/renderer/platform/fonts/shaping/harfbuzz_shaper_test.cc
  chromium third_party/blink/renderer/platform/fonts/shaping/harfbuzz_shaper.h  <- engine/host/browser/core/fonts/harfbuzz_shaper.h:1
      its tests, uncited: third_party/blink/renderer/platform/fonts/shaping/harfbuzz_shaper_test.cc
  chromium third_party/blink/renderer/platform/fonts/shaping/run_segmenter.cc  <- engine/host/browser/core/fonts/run_segmenter.h:1
      its tests, uncited: third_party/blink/renderer/platform/fonts/shaping/run_segmenter_test.cc
  chromium third_party/blink/renderer/platform/fonts/shaping/run_segmenter.h  <- engine/host/browser/core/fonts/run_segmenter.h:1
      its tests, uncited: third_party/blink/renderer/platform/fonts/shaping/run_segmenter_test.cc
  chromium third_party/blink/renderer/platform/fonts/shaping/shape_result.cc  <- engine/host/browser/core/layout/text_run.c:830
      its tests, uncited: third_party/blink/renderer/platform/fonts/shaping/shape_result_test.cc
  chromium third_party/blink/renderer/platform/fonts/shaping/shape_result.h  <- engine/host/browser/core/layout/text_run.c:830
      its tests, uncited: third_party/blink/renderer/platform/fonts/shaping/shape_result_test.cc
  chromium third_party/blink/renderer/platform/fonts/simple_font_data.cc  <- engine/host/browser/core/css/font_metrics.c:42
  chromium third_party/blink/renderer/platform/fonts/simple_font_data.h  <- engine/host/browser/core/css/font_metrics.c:42
  chromium third_party/blink/renderer/platform/fonts/skia/font_cache_skia.cc  <- engine/host/browser/core/fonts/font_matching.h:34, engine/host/browser/core/fonts/font_matching.h:35
  chromium third_party/blink/renderer/platform/graphics/color.cc  <- engine/host/browser/core/css/css_color.h:135
      its tests, uncited: third_party/blink/renderer/platform/graphics/color_test.cc
  chromium third_party/blink/renderer/platform/graphics/color.h  <- engine/host/browser/core/css/css_color.h:135
      its tests, uncited: third_party/blink/renderer/platform/graphics/color_test.cc
  chromium third_party/blink/renderer/platform/image-decoders/jpeg/jpeg_image_decoder.cc  <- engine/host/browser/core/image/jpeg_image_decoder.h:1
      its tests, uncited: third_party/blink/renderer/platform/image-decoders/jpeg/jpeg_image_decoder_test.cc
  chromium third_party/blink/renderer/platform/image-decoders/jpeg/jpeg_image_decoder.h  <- engine/host/browser/core/image/jpeg_image_decoder.h:1
      its tests, uncited: third_party/blink/renderer/platform/image-decoders/jpeg/jpeg_image_decoder_test.cc
  chromium third_party/blink/renderer/platform/runtime_enabled_features.json5  <- THIRD_PARTY_LICENSES.md:16, engine/host/browser/core/css/css_shipped_property.c:10
  chromium third_party/blink/renderer/platform/text/locale_to_script_mapping.cc  <- engine/host/browser/core/fonts/locale_to_script_mapping.h:2
  chromium third_party/blink/web_tests/external/wpt/interfaces/html.idl  <- engine/wpt.mjs:644, engine/wpt.mjs:1484
  chromium third_party/blink/web_tests/external/wpt/interfaces/pointerevents.idl  <- engine/wpt.mjs:794, engine/wpt.mjs:1563
  chromium third_party/blink/web_tests/external/wpt/url/resources/urltestdata.json  <- host/net_stack/src/url/gurl_unittest.rs:1, host/net_stack/src/url/url_test_utils.rs:79, testing/url_rows.mjs:1, testing/url_rows.mjs:23
  chromium third_party/grpc/source/third_party/xxhash/xxhash.h (removed)  <- host/net_stack/src/third_party/zstd/common/xxhash.rs:140
  chromium third_party/harfbuzz/BUILD.gn  <- engine/harfbuzz.mjs:5, engine/harfbuzz.mjs:33, engine/harfbuzz.mjs:64
  chromium third_party/libwebp/BUILD.gn  <- engine/libwebp.mjs:6, engine/libwebp.mjs:27, engine/libwebp.mjs:56
  chromium third_party/wpt_tools/wpt/tools/serve/serve.py  <- engine/wptserve.py:9, engine/wptserve.py:98, engine/wptserve.py:119, engine/wptserve.py:163, and 1 more
  chromium third_party/wpt_tools/wpt/tools/wptrunner/wptrunner/browsers/chrome.py  <- host/src/session.rs:1659
  chromium third_party/wpt_tools/wpt/tools/wptrunner/wptrunner/environment.py  <- engine/wptserve.py:110
  chromium third_party/wpt_tools/wpt/tools/wptserve/wptserve/server.py  <- engine/wpt.mjs:2724, engine/wptserve.py:44
  chromium third_party/zlib/chromeconf.h  <- engine/zlib.mjs:1, engine/zlib.mjs:25, engine/zlib.mjs:26
  chromium third_party/zlib/contrib/optimizations/inffast_chunk.c  <- host/net_stack/src/third_party/zlib/contrib/optimizations/inffast_chunk.rs:1
  chromium third_party/zlib/contrib/optimizations/inflate.c  <- host/net_stack/src/third_party/zlib/contrib/optimizations/inflate.rs:1, host/net_stack/src/third_party/zlib/mod.rs:4
  chromium third_party/zlib/inflate.h  <- host/net_stack/src/third_party/zlib/contrib/optimizations/inflate.rs:1
  chromium third_party/zlib/inftrees.h  <- host/net_stack/src/third_party/zlib/inftrees.rs:1
  chromium third_party/zlib/zconf.h  <- engine/zlib.mjs:25, engine/zlib.mjs:26
  chromium third_party/zlib/zlib.h  <- host/net_stack/src/third_party/zlib/mod.rs:20
  chromium ui/views/window/dialog_client_view.cc  <- host/src/confirmation.rs:5
  chromium url/gurl.cc  <- host/net_stack/src/url/gurl.rs:1
  chromium url/gurl.h  <- host/net_stack/src/url/gurl.rs:1
  chromium url/scheme_host_port.cc  <- host/net_stack/src/url/scheme_host_port.rs:1
  chromium url/scheme_host_port_unittest.cc  <- host/net_stack/src/url/scheme_host_port_unittest.rs:1
  chromium url/url_canon.h  <- host/net_stack/src/url/url_canon.rs:1
  chromium url/url_canon_etc.cc  <- host/net_stack/src/url/url_canon_etc.rs:1
  chromium url/url_canon_ip.cc  <- host/net_stack/src/url/url_canon_ip.rs:1
  chromium url/url_features.cc  <- host/net_stack/src/url/url_features.rs:1
  quiche quiche/common/quiche_feature_flags_list.h  <- docs/net-stack-design.md:444, host/net_stack/src/quiche/http2/hpack/huffman/hpack_huffman_decoder.rs:10, host/net_stack/src/quiche/http2/hpack/huffman/hpack_huffman_encoder.rs:6, host/net_stack/src/quiche/quic/core/quic_versions.rs:133
  quiche quiche/common/structured_headers.cc  <- host/net_stack/src/quiche/common/structured_headers.rs:1
  quiche quiche/common/structured_headers.h  <- host/net_stack/src/quiche/common/structured_headers.rs:1
  quiche quiche/common/structured_headers_test.cc  <- host/net_stack/src/quiche/common/structured_headers_test.rs:1
  quiche quiche/http2/core/spdy_frame_builder.h  <- host/net_stack/src/quiche/http2/core/spdy_frame_builder.rs:1
  quiche quiche/http2/core/spdy_framer.cc  <- host/net_stack/src/quiche/http2/core/spdy_framer.rs:1
  quiche quiche/http2/core/spdy_framer_test.cc  <- host/net_stack/src/quiche/http2/core/spdy_framer_test.rs:1
  quiche quiche/http2/core/spdy_protocol.h  <- host/net_stack/src/quiche/http2/core/spdy_protocol.rs:1
  quiche quiche/http2/core/spdy_protocol_test.cc  <- host/net_stack/src/quiche/http2/core/spdy_protocol_test.rs:1
  quiche quiche/http2/decoder/http2_structure_decoder_remaining_payload_test.cc (removed)  <- host/net_stack/src/quiche/http2/decoder/http2_structure_decoder_remaining_payload_test.rs:1
  quiche quiche/http2/decoder/http2_structure_decoder_test.cc  <- host/net_stack/src/quiche/http2/decoder/http2_structure_decoder_test.rs:1
  quiche quiche/quic/core/crypto/crypto_handshake.h  <- host/net_stack/src/quiche/quic/core/crypto/crypto_utils.rs:29
  quiche quiche/quic/core/crypto/crypto_protocol.h  <- host/net_stack/src/quiche/quic/core/quic_data_writer_test.rs:129, host/net_stack/src/quiche/quic/core/quic_tag_test.rs:8
  quiche quiche/quic/core/crypto/transport_parameters.cc  <- testing/wire_capture.mjs:149
      its tests, uncited: quiche/quic/core/crypto/transport_parameters_test.cc
  quiche quiche/quic/core/crypto/transport_parameters.h  <- testing/wire_capture.mjs:149
      its tests, uncited: quiche/quic/core/crypto/transport_parameters_test.cc
  quiche quiche/quic/core/frames/quic_ack_frame.cc  <- host/net_stack/src/quiche/quic/core/frames/quic_ack_frame.rs:1
  quiche quiche/quic/core/frames/quic_frames_test.cc  <- host/net_stack/src/quiche/quic/core/frames/quic_frames_test.rs:1
  quiche quiche/quic/core/quic_constants.h  <- host/net_stack/src/quiche/quic/core/quic_constants.rs:1, host/net_stack/src/quiche/quic/core/quic_data_writer_test.rs:14
  quiche quiche/quic/core/quic_data_writer.cc  <- host/net_stack/src/quiche/quic/core/quic_data_writer.rs:1
  quiche quiche/quic/core/quic_data_writer.h  <- host/net_stack/src/quiche/quic/core/quic_data_writer.rs:1
  quiche quiche/quic/core/quic_data_writer_test.cc  <- host/net_stack/src/quiche/quic/core/quic_data_writer_test.rs:1
  quiche quiche/quic/core/quic_framer.cc  <- host/net_stack/src/quiche/quic/core/quic_framer.rs:1
  quiche quiche/quic/core/quic_framer.h  <- host/net_stack/src/quiche/quic/core/quic_framer.rs:1
  quiche quiche/quic/core/quic_framer_test.cc  <- host/net_stack/src/quiche/quic/core/quic_framer_test.rs:1
  quiche quiche/quic/core/quic_stream_priority.cc  <- host/net_stack/src/quiche/quic/core/quic_stream_priority.rs:1
  quiche quiche/quic/core/quic_time_test.cc  <- host/net_stack/src/quiche/quic/core/quic_time_test.rs:1
  quiche quiche/quic/core/quic_types.cc  <- host/net_stack/src/quiche/quic/core/quic_types.rs:1, host/net_stack/src/quiche/quic/core/quic_types.rs:2
  quiche quiche/quic/core/quic_types.h  <- host/net_stack/src/quiche/quic/core/quic_types.rs:1, host/net_stack/src/quiche/quic/core/quic_types.rs:2
  quiche quiche/quic/core/quic_types_test.cc  <- host/net_stack/src/quiche/quic/core/quic_types_test.rs:1
  quiche quiche/quic/test_tools/quic_test_utils.cc  <- host/net_stack/src/quiche/quic/test_tools/quic_test_utils.rs:1
  quiche quiche/quic/test_tools/quic_test_utils.h  <- host/net_stack/src/quiche/quic/test_tools/quic_test_utils.rs:1
10 pins the new version moves:
  DEPS skia_revision 29ed1e87a0a50f3d8347e988842d9d59e7573efa -> 9512aca3e71f1f5b9d8148e3936b43e7213d3c91  <- engine/skcms.mjs
  DEPS boringssl_revision b780f192ce515ed8ed358f6c0947bd7acce438b9 -> 7968531b8f882e3ab4c38fac8d8674231f40442e  <- THIRD_PARTY_LICENSES.md, docs/net-stack-design.md, docs/net-stack-verify-design.md, host/net_stack/src/lib.rs, testing/bogo.sh, testing/net_stack_vectors.sh
  DEPS harfbuzz_revision f5efbbef3841bdcdc6427bde7c2971f62ac8c8f1 -> 316e8022228475d7cf35c2b08f6acd5ebf93da57  <- engine/harfbuzz.mjs
  DEPS quiche_revision 0b2bc13f4fdad122a0ffc163b182a9b0f9cfdfbd -> ac027f3065b8dcdf268386040785a5dc759f79a9  <- THIRD_PARTY_LICENSES.md, docs/net-stack-design.md, host/net_stack/src/lib.rs, host/net_stack/src/quiche/mod.rs
  DEPS wuffs_revision 7411f488fe2e2c205c3d3b3d28638b7356522930 -> 3bbda65fd6e7266f6cd80bc48f0c7ebce4e8f24b  <- engine/wuffs.mjs
  DEPS src/third_party/icu 6ebb40c594776cc2c21ea14df85a2a89a328b364 -> d3c612f4414600bd06a68db89944df130b5bc248  <- engine/icu.mjs
  DEPS src/third_party/libwebp/src b43b2caa710c0c997c066cb32c7fea1391fad70a -> 68dd1c3040d500f56fe7ffb754b1813fb64b5887  <- engine/libwebp.mjs
  directory components/certificate_transparency/data 4d00f1f506b2692d565e19a1951d490069824946 -> 6a561a83e427ac644a42acadd28dff862050c7b9  <- engine/ct_known_logs_list.mjs, host/net_stack/src/components/certificate_transparency/data/log_list_inc.rs
  directory net/data/ssl/chrome_root_store ca645c83af54a404ffce2822c170413993299131 -> c8b6ad995c0f8a499c26fb0b4a191f04340d0148  <- engine/chrome_root_store.mjs, host/net_stack/src/cert/chrome_ev_roots_inc.rs, host/net_stack/src/cert/chrome_root_store_inc.rs, host/net_stack/src/cert/chrome_root_store_test_data_inc.rs
  directory third_party/zlib dfd162a7c62be8b0fa676ed3c64bcccbc04e3350 -> 4308e02c530bd5b1e43b8c23e24a9c3b1bca49a7  <- engine/zlib.mjs
10 names with several upstream files, one of which changed:
  internal.h  <- docs/net-stack-design.md:65  (components/allocation_recorder/internal/internal.h, crypto/asn1/internal.h, crypto/bio/internal.h, and 38 more)
  string.h  <- engine/host/browser/core/agent_state.c:4  (chrome/updater/win/installer/string.h, third_party/grpc/source/src/core/util/string.h, third_party/grpc/source/third_party/upb/upb/io/string.h, and 1 more)
  time.h  <- engine/host/browser/core/idl_args.c:39  (base/allocator/partition_allocator/src/partition_alloc/partition_alloc_base/time/time.h, base/ios/swift_shims/time.h, base/time/time.h, and 16 more)
  zlib.h  <- engine/host/browser/core/image/png_image_decoder.c:10  (third_party/crashpad/crashpad/util/misc/zlib.h, third_party/zlib/zlib.h)
  link.h  <- engine/host/reach_recorder.c:20  (third_party/grpc/source/third_party/upb/upb/mini_descriptor/link.h, third_party/protobuf/upb/mini_descriptor/link.h, ui/views/controls/link.h, and 1 more)
  target.cc  <- engine/icu.mjs:167  (chrome/browser/dictation/target.cc, services/service_manager/tests/service_manager/target.cc)
  memory.h  <- engine/lexbor/source/lexbor/core/base.h:21  (base/process/memory.h, chromeos/ash/components/memory/memory.h, third_party/abseil-cpp/absl/memory/memory.h, and 3 more)
  dictionary.h  <- host/net_stack/src/brotli/decode_test.rs:314  (gin/dictionary.h, third_party/blink/renderer/bindings/core/v8/dictionary.h, third_party/brotli/common/dictionary.h)
  values.h  <- host/net_stack/src/crypto/fipsmodule/mldsa.rs:661  (base/values.h, components/cbor/values.h)
  handshaker.cc  <- testing/native/bogo_shim.rs:321  (third_party/grpc/source/src/core/handshaker/handshaker.cc, ssl/test/handshaker.cc)
```
red steps: 0

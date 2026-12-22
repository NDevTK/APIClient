//! quiche/http2/hpack/hpack_round_trip_test.cc at ac027f30, case for case: header sets encoded with HpackEncoder
//! and decoded with HpackDecoderAdapter, the block given whole, a byte at a time, and a byte at a time each after
//! an empty fragment. Each case runs on a fresh fixture per InputSizeParam. A negative control checks that a block
//! the decoder does not get whole fails the round trip.

use super::decoder::hpack_decoding_error::HpackDecodingError;
use super::hpack_decoder_adapter::HpackDecoderAdapter;
use super::hpack_encoder::HpackEncoder;
use crate::quiche::common::http::http_header_block::HttpHeaderBlock;
use crate::quiche::http2::core::recording_headers_handler::RecordingHeadersHandler;
use crate::quiche::http2::test_tools::http2_random::Http2Random;
use crate::quiche::http2::test_tools::quiche_test::expect_debug_death;

/// How the block is given to the decoder, so the input is split at every byte boundary.
#[derive(Clone, Copy, Debug)]
enum InputSizeParam {
    AllInput,
    OneByte,
    ZeroThenOneByte,
}

const ALL_PARAMS: [InputSizeParam; 3] = [
    InputSizeParam::AllInput,
    InputSizeParam::OneByte,
    InputSizeParam::ZeroThenOneByte,
];

/// `headers[key] = value`.
fn set(headers: &mut HttpHeaderBlock, key: &[u8], value: &[u8]) {
    headers.value_proxy(key).assign(value);
}

struct HpackRoundTripTest {
    random: Http2Random,
    encoder: HpackEncoder,
    decoder: HpackDecoderAdapter,
    handler: RecordingHeadersHandler,
    param: InputSizeParam,
}

impl HpackRoundTripTest {
    /// SetUp: a small table size, to tickle eviction handling.
    fn new(param: InputSizeParam) -> Self {
        let mut t = Self {
            random: Http2Random::new(),
            encoder: HpackEncoder::new(),
            decoder: HpackDecoderAdapter::new(),
            handler: RecordingHeadersHandler::default(),
            param,
        };
        t.encoder.apply_header_table_size_setting(256);
        t.decoder.apply_header_table_size_setting(256);
        t
    }

    fn round_trip(&mut self, header_set: &HttpHeaderBlock) -> bool {
        let encoded = self.encoder.encode_header_block(header_set);
        self.decode(&encoded, header_set)
    }

    /// RoundTrip's decoding half: decodes `encoded` and expects `header_set` back.
    fn decode(&mut self, encoded: &[u8], header_set: &HttpHeaderBlock) -> bool {
        let decoder = &mut self.decoder;
        let handler = &mut self.handler;
        let mut success = true;
        decoder.handle_control_frame_headers_start();
        match self.param {
            // Pass all the input to the decoder at once.
            InputSizeParam::AllInput => {
                success = decoder.handle_control_frame_headers_data(encoded, handler);
            }
            // Pass the input to the decoder a byte at a time.
            InputSizeParam::OneByte => {
                let mut ndx = 0;
                while ndx < encoded.len() && success {
                    success =
                        decoder.handle_control_frame_headers_data(&encoded[ndx..ndx + 1], handler);
                    ndx += 1;
                }
            }
            // Pass the input a byte at a time, each after an empty buffer.
            InputSizeParam::ZeroThenOneByte => {
                let mut ndx = 0;
                while ndx < encoded.len() && success {
                    success = decoder
                        .handle_control_frame_headers_data(&encoded[ndx..ndx], handler)
                        && decoder
                            .handle_control_frame_headers_data(&encoded[ndx..ndx + 1], handler);
                    ndx += 1;
                }
            }
        }

        if success {
            success = decoder.handle_control_frame_headers_complete(handler);
        }

        assert_eq!(*header_set, *handler.decoded_block(), "the decoded set");
        success
    }

    /// A sample of the exponential distribution of `mean`, at most `sanity_bound`.
    fn sample_exponential(&mut self, mean: usize, sanity_bound: usize) -> usize {
        // The float-to-integer conversion saturates, as std::min<size_t> over an infinite sample would not.
        ((-self.random.rand_double().ln() * mean as f64) as usize).min(sanity_bound)
    }

    fn uniform(&mut self, n: usize) -> usize {
        let n = u32::try_from(n).expect("a test's count fits in 32 bits");
        self.random.uniform(n) as usize
    }
}

/// Runs `case` on a fresh fixture under each InputSizeParam, as INSTANTIATE_TEST_SUITE_P(Tests, ...) does.
fn all_params(case: impl Fn(&mut HpackRoundTripTest)) {
    for param in ALL_PARAMS {
        let mut t = HpackRoundTripTest::new(param);
        let key = t.random.key();
        let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| case(&mut t)));
        if let Err(payload) = failure {
            eprintln!("failed under {param:?} with Http2Random key {key}");
            std::panic::resume_unwind(payload);
        }
    }
}

#[test]
fn response_fixtures() {
    all_params(|t| {
        {
            let mut headers = HttpHeaderBlock::new();
            set(&mut headers, b":status", b"302");
            set(&mut headers, b"cache-control", b"private");
            set(&mut headers, b"date", b"Mon, 21 Oct 2013 20:13:21 GMT");
            set(&mut headers, b"location", b"https://www.example.com");
            assert!(t.round_trip(&headers));
        }
        {
            let mut headers = HttpHeaderBlock::new();
            set(&mut headers, b":status", b"200");
            set(&mut headers, b"cache-control", b"private");
            set(&mut headers, b"date", b"Mon, 21 Oct 2013 20:13:21 GMT");
            set(&mut headers, b"location", b"https://www.example.com");
            assert!(t.round_trip(&headers));
        }
        {
            let mut headers = HttpHeaderBlock::new();
            set(&mut headers, b":status", b"200");
            set(&mut headers, b"cache-control", b"private");
            set(&mut headers, b"content-encoding", b"gzip");
            set(&mut headers, b"date", b"Mon, 21 Oct 2013 20:13:22 GMT");
            set(&mut headers, b"location", b"https://www.example.com");
            set(
                &mut headers,
                b"set-cookie",
                b"foo=ASDJKHQKBZXOQWEOPIUAXQWEOIU; max-age=3600; version=1",
            );
            set(&mut headers, b"multivalue", b"foo\0bar");
            assert!(t.round_trip(&headers));
        }
    });
}

#[test]
fn request_fixtures() {
    all_params(|t| {
        {
            let mut headers = HttpHeaderBlock::new();
            set(&mut headers, b":authority", b"www.example.com");
            set(&mut headers, b":method", b"GET");
            set(&mut headers, b":path", b"/");
            set(&mut headers, b":scheme", b"http");
            set(&mut headers, b"cookie", b"baz=bing; foo=bar");
            assert!(t.round_trip(&headers));
        }
        {
            let mut headers = HttpHeaderBlock::new();
            set(&mut headers, b":authority", b"www.example.com");
            set(&mut headers, b":method", b"GET");
            set(&mut headers, b":path", b"/");
            set(&mut headers, b":scheme", b"http");
            set(&mut headers, b"cache-control", b"no-cache");
            set(&mut headers, b"cookie", b"foo=bar; spam=eggs");
            assert!(t.round_trip(&headers));
        }
        {
            let mut headers = HttpHeaderBlock::new();
            set(&mut headers, b":authority", b"www.example.com");
            set(&mut headers, b":method", b"GET");
            set(&mut headers, b":path", b"/index.html");
            set(&mut headers, b":scheme", b"https");
            set(&mut headers, b"custom-key", b"custom-value");
            set(&mut headers, b"cookie", b"baz=bing; fizzle=fazzle; garbage");
            set(&mut headers, b"multivalue", b"foo\0bar");
            assert!(t.round_trip(&headers));
        }
    });
}

#[test]
fn randomized_examples() {
    all_params(|t| {
        // Names and values, seeded with fixtures and grown with generated ones, sampled from the exponential
        // distribution.
        let pseudo_header_names: Vec<&[u8]> = vec![b":authority", b":path", b":status"];
        let mut random_header_names: Vec<Vec<u8>> = vec![];

        // "cookie" is not a name fixture: its crumbs may come back in another order, which this simple check
        // would not accept.

        let mut values: Vec<Vec<u8>> = [
            "/",
            "/index.html",
            "200",
            "404",
            "",
            "baz=bing; foo=bar; garbage",
            "baz=bing; fizzle=fazzle; garbage",
        ]
        .iter()
        .map(|v| v.as_bytes().to_vec())
        .collect();

        for _ in 0..2000 {
            let mut headers = HttpHeaderBlock::new();

            // A random number of headers, of which a random subset are HTTP/2 pseudo-headers.
            let header_count = 1 + t.sample_exponential(7, 50);
            let pseudo_header_count = header_count.min(1 + t.sample_exponential(7, 50));
            assert!(pseudo_header_count <= header_count);
            for j in 0..header_count {
                let name: Vec<u8>;
                // Pseudo-headers are added before regular headers.
                if j < pseudo_header_count {
                    // One of the defined pseudo-headers, at random.
                    let name_index = t.uniform(pseudo_header_names.len());
                    name = pseudo_header_names[name_index].to_vec();
                } else {
                    // Reuse an existing header name at random, or generate a new one.
                    let name_index = t.sample_exponential(20, 200);
                    if name_index >= random_header_names.len() {
                        let len = 1 + t.sample_exponential(5, 30);
                        let mut new_name = t.random.rand_string(len);
                        // A regular header cannot begin with the pseudo-header prefix ":".
                        if new_name[0] == b':' {
                            new_name[0] = b'x';
                        }
                        random_header_names.push(new_name.clone());
                        name = new_name;
                    } else {
                        name = random_header_names[name_index].clone();
                    }
                }

                // Reuse an existing value at random, or generate a new one.
                let value_index = t.sample_exponential(20, 200);
                let value = if value_index >= values.len() {
                    let len = 1 + t.sample_exponential(15, 75);
                    let mut newvalue = t.random.rand_string(len);
                    // The encoder does not keep the order of a value decomposed at its NULs when only some of
                    // the parts are in the header table, so values hold no NUL.
                    for c in &mut newvalue {
                        if *c == 0 {
                            *c = 1;
                        }
                    }
                    values.push(newvalue.clone());
                    newvalue
                } else {
                    values[value_index].clone()
                };
                set(&mut headers, &name, &value);
            }
            assert!(t.round_trip(&headers));
        }
    });
}

/// Negative control: a block that reaches the decoder without its last byte fails the round trip's check of the
/// decoded set, and the decoder refuses it.
#[test]
fn a_truncated_block_fails_the_round_trip() {
    for param in ALL_PARAMS {
        let mut t = HpackRoundTripTest::new(param);
        let mut headers = HttpHeaderBlock::new();
        set(&mut headers, b":status", b"200");
        set(&mut headers, b"location", b"https://www.example.com");
        let mut encoded = t.encoder.encode_header_block(&headers);
        encoded.pop();
        expect_debug_death(
            std::panic::AssertUnwindSafe(|| t.decode(&encoded, &headers)),
            "the decoded set",
        );
        assert_eq!(
            t.decoder.error(),
            HpackDecodingError::TruncatedBlock,
            "{param:?}"
        );
    }
}

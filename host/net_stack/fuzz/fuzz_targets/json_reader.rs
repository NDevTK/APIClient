//! base/json/json_reader_fuzzer.cc's input over JSONReader::ReadAndReturnValueWithError, the parser of a
//! component's JSON (the CRLSet header): the last byte is the JSONParserOptions, the rest the JSON.
//!
//! Nothing panics; a leading UTF-8 BOM changes neither the value nor the error; Read agrees with
//! ReadAndReturnValueWithError; and an error's line and column are within the input.

#![no_main]

use apiclient_net_stack::base::json::json_reader::{
    ABSOLUTE_MAX_DEPTH, read, read_and_return_value_with_error,
};

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((&options, json)) = data.split_last() else {
        return;
    };
    let options = u32::from(options);
    let result = read_and_return_value_with_error(json, options);

    let mut with_bom = vec![0xEF, 0xBB, 0xBF];
    with_bom.extend_from_slice(json);
    if !json.starts_with(&[0xEF, 0xBB, 0xBF]) {
        assert_eq!(read_and_return_value_with_error(&with_bom, options), result);
    }
    assert_eq!(read(json, options, ABSOLUTE_MAX_DEPTH), result.clone().ok());

    if let Err(error) = result {
        let lines = 1 + json.iter().filter(|&&b| b == b'\n').count();
        assert!(error.line >= 1 && error.line as usize <= lines, "{error:?}");
        assert!(
            error.column >= 0 && error.column as usize <= json.len(),
            "{error:?}"
        );
    }
});

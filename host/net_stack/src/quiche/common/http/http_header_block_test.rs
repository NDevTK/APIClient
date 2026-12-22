//! quiche/common/http/http_header_block_test.cc at ac027f30, case for case. KeyMemoryReclaimedOnLookup checks
//! the arena's reuse of an unassigned key's memory; with no arena, its port checks that an unassigned lookup
//! adds no header and leaves the block usable. Moves are std::mem::take, which leaves an empty block as a C++
//! move does. Negative controls check that a wrong expected value fails and that names differing in case are
//! not equal blocks.

use super::http_header_block::{HttpHeaderBlock, InsertResult};

type HeaderField = (Vec<u8>, Vec<u8>);

fn pair(k: &[u8], v: &[u8]) -> HeaderField {
    (k.to_vec(), v.to_vec())
}

/// The fields for_each visits.
fn gather(block: &HttpHeaderBlock) -> Vec<HeaderField> {
    let mut fields = Vec::new();
    block.for_each(|name, value| fields.push(pair(name, value)));
    fields
}

/// The block's iteration, each name with its joined value.
fn elements(block: &HttpHeaderBlock) -> Vec<HeaderField> {
    block.iter().map(|(k, v)| pair(k, v)).collect()
}

#[test]
fn empty_block() {
    let mut block = HttpHeaderBlock::new();
    assert!(block.is_empty());
    assert_eq!(0, block.len());
    assert_eq!(None, block.find(b"foo"));
    assert!(!block.contains(b"foo"));
    assert_eq!(0, block.iter().count());

    // Has no effect.
    block.erase(b"bar");

    assert!(gather(&block).is_empty());
    assert!(elements(&block).is_empty());
}

#[test]
fn key_memory_reclaimed_on_lookup() {
    let mut block = HttpHeaderBlock::new();
    {
        let proxy1 = block.value_proxy(b"some key name");
        assert!(proxy1.as_string().is_empty());
    }
    {
        let proxy2 = block.value_proxy(b"some other key name");
        assert!(proxy2.as_string().is_empty());
    }
    // A proxy that is never assigned adds no header.
    assert!(block.is_empty());

    {
        let _proxy1 = block.value_proxy(b"some key name");
    }
    block
        .value_proxy(b"some other key name")
        .assign(b"some value");
    block.value_proxy(b"key").assign(b"value");
    assert_eq!(block.value_proxy(b"key"), *b"value");
    assert_eq!(block.value_proxy(b"some other key name"), *b"some value");
    assert_eq!(None, block.find(b"some key name"));
}

/// Headers are set each way.
#[test]
fn add_headers() {
    let mut block = HttpHeaderBlock::new();
    let foo_value = vec![b'x'; 300];
    block.value_proxy(b"foo").assign(&foo_value);
    block.value_proxy(b"bar").assign(b"baz");
    block.value_proxy(b"qux").assign(b"qux1");
    block.value_proxy(b"qux").assign(b"qux2");
    block.insert((b"key", b"value"));

    assert_eq!(
        vec![
            pair(b"foo", &foo_value),
            pair(b"bar", b"baz"),
            pair(b"qux", b"qux2"),
            pair(b"key", b"value"),
        ],
        gather(&block)
    );

    assert_eq!(Some((&b"foo"[..], &foo_value[..])), block.find(b"foo"));
    assert_eq!(block.value_proxy(b"bar"), *b"baz");
    let qux = b"qux".to_vec();
    assert_eq!(block.value_proxy(&qux), *b"qux2");
    assert!(block.find(b"key").is_some());
    assert!(block.contains(b"key"));
    assert_eq!(Some((&b"key"[..], &b"value"[..])), block.find(b"key"));

    block.erase(b"key");
    assert_eq!(None, block.find(b"key"));

    let fields = gather(&block);
    assert_eq!(fields.len(), 3);
    assert_eq!(
        vec![
            pair(b"foo", &foo_value),
            pair(b"bar", b"baz"),
            pair(b"qux", b"qux2"),
        ],
        fields
    );
}

/// A block is copied with clone.
#[test]
fn copy_blocks() {
    let mut block1 = HttpHeaderBlock::new();
    block1.value_proxy(b"foo").assign(&[b'x'; 300]);
    block1.value_proxy(b"bar").assign(b"baz");
    block1.insert((b"qux", b"qux1"));

    let block2 = block1.clone();
    let block3 = block1.clone();

    assert_eq!(block1, block2);
    assert_eq!(block1, block3);
}

#[test]
fn equality() {
    let mut block1 = HttpHeaderBlock::new();
    block1.value_proxy(b"foo").assign(b"bar");

    let mut block2 = HttpHeaderBlock::new();
    block2.value_proxy(b"foo").assign(b"bar");

    let mut block3 = HttpHeaderBlock::new();
    block3.value_proxy(b"baz").assign(b"qux");

    assert_eq!(block1, block2);
    assert_ne!(block1, block3);

    block2.value_proxy(b"baz").assign(b"qux");
    assert_ne!(block1, block2);
}

fn return_test_header_block() -> HttpHeaderBlock {
    let mut block = HttpHeaderBlock::new();
    block.value_proxy(b"foo").assign(b"bar");
    block.insert((b"foo2", b"baz"));
    block
}

/// A moved-from block stays usable.
#[test]
fn moved_from_is_valid() {
    let mut block1 = HttpHeaderBlock::new();
    block1.value_proxy(b"foo").assign(b"bar");

    let block2 = std::mem::take(&mut block1);
    assert_eq!(vec![pair(b"foo", b"bar")], elements(&block2));

    block1.value_proxy(b"baz").assign(b"qux");

    let _block3 = std::mem::take(&mut block1);

    block1.value_proxy(b"foo").assign(b"bar");

    let _block4 = std::mem::take(&mut block1);

    block1.clear();
    assert!(block1.is_empty());

    block1.value_proxy(b"foo").assign(b"bar");
    assert_eq!(vec![pair(b"foo", b"bar")], elements(&block1));

    let mut block5 = return_test_header_block();
    block5.append_value_or_add_header(b"foo", b"bar2");
    assert_eq!(
        vec![pair(b"foo", b"bar\0bar2"), pair(b"foo2", b"baz")],
        elements(&block5)
    );
}

/// Values are appended to however the header was added.
#[test]
fn append_headers() {
    let mut block = HttpHeaderBlock::new();
    block.value_proxy(b"foo").assign(b"foo");
    block.append_value_or_add_header(b"foo", b"bar");
    assert_eq!(Some((&b"foo"[..], &b"foo\0bar"[..])), block.find(b"foo"));

    block.insert((b"foo", b"baz"));
    assert_eq!(block.value_proxy(b"foo"), *b"baz");
    assert_eq!(Some((&b"foo"[..], &b"baz"[..])), block.find(b"foo"));

    // All four ways of adding a header.
    block.value_proxy(b"cookie").assign(b"key1=value1");
    block.append_value_or_add_header(b"h1", b"h1v1");
    block.insert((b"h2", b"h2v1"));

    block.append_value_or_add_header(b"h3", b"h3v2");
    block.append_value_or_add_header(b"h2", b"h2v2");
    block.append_value_or_add_header(b"h1", b"h1v2");
    block.append_value_or_add_header(b"cookie", b"key2=value2");

    block.append_value_or_add_header(b"cookie", b"key3=value3");
    block.append_value_or_add_header(b"h1", b"h1v3");
    block.append_value_or_add_header(b"h2", b"h2v3");
    block.append_value_or_add_header(b"h3", b"h3v3");
    block.append_value_or_add_header(b"h4", b"singleton");

    // Set-Cookie folds with NUL.
    block.append_value_or_add_header(b"set-cookie", b"yummy");
    block.append_value_or_add_header(b"set-cookie", b"scrumptious");

    assert_eq!(
        block.value_proxy(b"cookie"),
        *b"key1=value1; key2=value2; key3=value3"
    );
    assert_eq!(block.value_proxy(b"foo"), *b"baz");
    assert_eq!(block.value_proxy(b"h1"), *b"h1v1\0h1v2\0h1v3");
    assert_eq!(block.value_proxy(b"h2"), *b"h2v1\0h2v2\0h2v3");
    assert_eq!(block.value_proxy(b"h3"), *b"h3v2\0h3v3");
    assert_eq!(block.value_proxy(b"h4"), *b"singleton");
    assert_eq!(block.value_proxy(b"set-cookie"), *b"yummy\0scrumptious");

    // Iteration yields each name with its joined value.
    assert_eq!(
        vec![
            pair(b"foo", b"baz"),
            pair(b"cookie", b"key1=value1; key2=value2; key3=value3"),
            pair(b"h1", b"h1v1\0h1v2\0h1v3"),
            pair(b"h2", b"h2v1\0h2v2\0h2v3"),
            pair(b"h3", b"h3v2\0h3v3"),
            pair(b"h4", b"singleton"),
            pair(b"set-cookie", b"yummy\0scrumptious"),
        ],
        elements(&block)
    );

    // for_each yields each fragment.
    assert_eq!(
        vec![
            pair(b"foo", b"baz"),
            pair(b"cookie", b"key1=value1"),
            pair(b"cookie", b"key2=value2"),
            pair(b"cookie", b"key3=value3"),
            pair(b"h1", b"h1v1"),
            pair(b"h1", b"h1v2"),
            pair(b"h1", b"h1v3"),
            pair(b"h2", b"h2v1"),
            pair(b"h2", b"h2v2"),
            pair(b"h2", b"h2v3"),
            pair(b"h3", b"h3v2"),
            pair(b"h3", b"h3v3"),
            pair(b"h4", b"singleton"),
            pair(b"set-cookie", b"yummy"),
            pair(b"set-cookie", b"scrumptious"),
        ],
        gather(&block)
    );
}

#[test]
fn compare_value_to_string_piece() {
    let mut block = HttpHeaderBlock::new();
    block.value_proxy(b"foo").assign(b"foo");
    block.append_value_or_add_header(b"foo", b"bar");
    let expected = b"foo\0bar";
    {
        let val = block.value_proxy(b"foo");
        assert!(val == expected[..]);
        assert!(val != expected[..3]);
        let not_expected = b"foo\0barextra";
        assert!(val != not_expected[..]);
    }

    let val2 = block.value_proxy(b"foo2");
    assert!(val2 != expected[..]);
    assert!(val2 != b""[..]);
}

/// Names may hold any characters; lookups ignore case and keep the name first written.
#[test]
fn upper_case_names() {
    let mut block = HttpHeaderBlock::new();
    block.value_proxy(b"Foo").assign(b"foo");
    block.append_value_or_add_header(b"Foo", b"bar");
    assert!(block.find(b"foo").is_some());
    assert_eq!(Some((&b"Foo"[..], &b"foo\0bar"[..])), block.find(b"Foo"));

    // Appending to "foo" appends to "Foo".
    block.append_value_or_add_header(b"foo", b"baz");
    assert_eq!(vec![pair(b"Foo", b"foo\0bar\0baz")], elements(&block));
}

fn http_header_block_size(block: &HttpHeaderBlock) -> usize {
    block.iter().map(|(k, v)| k.len() + v.len()).sum()
}

#[test]
fn total_bytes_used() {
    let mut block = HttpHeaderBlock::new();
    let value = vec![b'x'; 300];
    block.value_proxy(b"foo").assign(&value);
    assert_eq!(block.total_bytes_used(), http_header_block_size(&block));
    block.insert((b"key", &value));
    assert_eq!(block.total_bytes_used(), http_header_block_size(&block));
    block.append_value_or_add_header(b"abc", &value);
    assert_eq!(block.total_bytes_used(), http_header_block_size(&block));

    // A value replaced.
    block.value_proxy(b"foo").assign(&value);
    assert_eq!(block.total_bytes_used(), http_header_block_size(&block));
    block.insert((b"key", &value));
    assert_eq!(block.total_bytes_used(), http_header_block_size(&block));
    // A value appended.
    block.append_value_or_add_header(b"abc", &value);
    assert_eq!(block.total_bytes_used(), http_header_block_size(&block));

    // A moved block.
    let block_size = block.total_bytes_used();
    let mut block_copy = std::mem::take(&mut block);
    assert_eq!(block_size, block_copy.total_bytes_used());

    // Erased names.
    block_copy.erase(b"foo");
    assert_eq!(
        block_copy.total_bytes_used(),
        http_header_block_size(&block_copy)
    );
    block_copy.erase(b"key");
    assert_eq!(
        block_copy.total_bytes_used(),
        http_header_block_size(&block_copy)
    );
    block_copy.erase(b"abc");
    assert_eq!(
        block_copy.total_bytes_used(),
        http_header_block_size(&block_copy)
    );
}

/// Order is kept; putting pseudo-headers first is the caller's job.
#[test]
fn order_preserved() {
    let mut block = HttpHeaderBlock::new();
    block.value_proxy(b":method").assign(b"GET");
    block.value_proxy(b"foo").assign(b"bar");
    block.value_proxy(b":path").assign(b"/");

    assert_eq!(
        vec![
            pair(b":method", b"GET"),
            pair(b"foo", b"bar"),
            pair(b":path", b"/"),
        ],
        elements(&block)
    );
}

#[test]
fn insert_return_value() {
    let mut block = HttpHeaderBlock::new();
    assert_eq!(InsertResult::Inserted, block.insert((b"foo", b"bar")));
    assert_eq!(InsertResult::Replaced, block.insert((b"foo", b"baz")));
}

#[test]
#[should_panic(expected = "assertion `left == right` failed")]
fn negative_control_wrong_expected_value() {
    let mut block = HttpHeaderBlock::new();
    block.value_proxy(b"cookie").assign(b"a=1");
    block.append_value_or_add_header(b"cookie", b"b=2");
    assert_eq!(block.value_proxy(b"cookie"), *b"a=1\0b=2");
}

#[test]
fn negative_control_name_case_differs() {
    let mut block1 = HttpHeaderBlock::new();
    block1.value_proxy(b"Foo").assign(b"bar");
    let mut block2 = HttpHeaderBlock::new();
    block2.value_proxy(b"foo").assign(b"bar");
    assert_ne!(block1, block2);
    assert!(block1.contains(b"foo") && block2.contains(b"Foo"));
}

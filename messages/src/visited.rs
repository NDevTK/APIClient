//! What the person's visit of a page asked for, heard and kept, for the renderer that solves the page: it is a source of values there, and nothing that is done
//! again (docs/spec/tool-output.md).

use crate::field::{choice, record, whole};
use crate::visit::{Area, LONGEST};
use crate::{List, Str};

type Text = Str<LONGEST>;

record! {
    pub struct Header {
        pub name: Str<1024>,
        pub value: Text,
    }
}

record! {
    pub struct Visited {
        pub method: Str<256>,
        pub address: Text,
        /// Those that the page gave it, and none that the browser did.
        pub headers: List<Header, 256>,
        /// Where it is a text.
        pub body: Option<Text>,
        /// JSON that a script of the page can read.
        pub reply: Option<Text>,
    }
}

choice! {
    pub enum Seen {
        Asked { visited: Visited, } = 1,
        /// A script gave `document.cookie` this set-cookie-string.
        Cookie { cookie: Text, } = 2,
        Stored { area: Area, key: Text, value: Text, } = 3,
    }
}

whole!(Seen);

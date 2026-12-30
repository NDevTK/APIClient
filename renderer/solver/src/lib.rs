//! The solver drives a page's worlds. A path goes the way its examples answer. For the other answer of a question a text is
//! sought that has it, together with every answer the path took before, and the page runs again from where it read the source,
//! with that text in it: its own operations then decide, and nothing on the path was computed from another text.
#![forbid(unsafe_code)]

mod act;
mod alike;
mod attack;
mod attacked;
mod borrowed;
mod breakout;
mod callers;
mod compose;
mod explorer;
mod fact;
mod filled;
mod gone;
mod graphql;
mod groups;
mod in_place;
mod inside;
mod kept;
mod network;
mod nowhere;
mod opened;
mod person;
mod pictures;
mod plan;
mod program;
mod protobuf;
mod queue;
mod readers;
pub mod record;
mod recorder;
mod rounds;
mod shared;
mod shorter;
mod sources;
mod stand;
mod stands;
mod station;
mod step;
mod structure;
mod table;
mod talk;
mod tally;
mod told;
mod trail;
mod uncalled;
mod units;
mod visited;
mod warm;
mod way;

pub use attack::{Finding, Sink};
pub use attacked::Attacked;
pub use breakout::breakouts;
pub use compose::{Composed, Input as ComposeInput, Present, Renewed};
pub use explorer::{Counts, Did, End, Explorer, NO_ROOM, Waits};
pub use network::{Ask, Came, Left, Marks};
pub use person::{Finds, Input, Posted, Sender, Typed};
pub use pictures::Shown;
pub use renderer_heap::{Counting, rests, taken};
pub use renderer_page::Event;
pub use renderer_page::own_lines::Line as OwnLine;
pub use renderer_page::picture::{Further, OwnBars, Picture, ScrollArea, Sticks, Thumb};
pub use renderer_page::service_workers;
pub use renderer_page::shared_worker;
pub use renderer_page::{
    Act, Aim, Answer, Area, Around, Asks, Became, Bounds, Browser, Choice, Client, Clip, Comes,
    Copied, Destination, Disposition, Edit, Ends, Entry, File, FilmBreak, FilmDoes, Filter, Flags,
    Framing, Goes, Happened, Heard, Hints, How, Images, Inherited, Keys, Load, Navigated,
    NavigationType, Noted, Own, Permits, Permitted, Pointer, Post, Reply, Routed, Says, Sent, Shot,
    Sizes, Steps, TextPiece, Timing, Visit, Wants, Weighs, Window, fragment_of, others, picker,
};
pub use renderer_page::{caches, databases, locks};
pub use step::{Key, Step};
pub use talk::Proposal;
pub use visited::{Seen, Visited};

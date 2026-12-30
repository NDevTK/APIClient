//! An attack as the solver proved it: what the attacker's server and page do, and what the person does whom it befalls, in their order.
//! The panel's sentences, the page that a person hosts to repeat it and the address that is all of it are made of these.

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Step {
    /// The attacker's server answers a request for the address with this.
    Serve {
        method: String,
        address: String,
        body: String,
    },
    /// The attacker's page opens the address.
    Open {
        address: String,
        place: Place,
        /// The address of the attacker's page, where the target reads it as its referrer.
        from: Option<String>,
    },
    /// The attacker's page posts a message to what it opened.
    Post {
        data: Data,
        /// The frame of the page that takes it, where the page itself does not.
        to: Option<Frame>,
        /// Whose message it is, where the target reads that and the attacker's own site is not enough.
        from: Option<Sender>,
    },
    /// The person does something in the page that was opened.
    Act(Act),
}

/// Where an address is opened.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Place {
    /// A new window, of this name where the target reads it.
    Window(Option<String>),
    /// The same, where the target asks whether it has an opener.
    Opened,
    /// A frame of the attacker's page.
    Frame,
    /// The window that was opened before.
    Same,
}

/// A frame of the page, by the way to it from the page down.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Frame {
    /// The place of each window among those of the one before it.
    pub windows: Vec<u32>,
    /// The element of each, as a person finds it.
    pub elements: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Sender {
    pub origin: String,
    /// Whether the attacker has to register its domain for that.
    pub is_registered: bool,
}

/// A number by its bits, so that what holds one is equal to itself.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Real(u64);

impl Real {
    pub fn of(number: f64) -> Real {
        Real(number.to_bits())
    }

    pub fn get(self) -> f64 {
        f64::from_bits(self.0)
    }
}

/// What a message holds: HTML §2.7.1 Serializable objects.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Data {
    Undefined,
    Null,
    Bool(bool),
    Number(Real),
    /// In decimal digits.
    BigInt(String),
    /// In milliseconds since 1970.
    Date(Real),
    Text(String),
    /// Of a view with this name, or of an `ArrayBuffer`.
    Bytes(String, Vec<u8>),
    List(Vec<Data>),
    /// In the order of its keys.
    Object(Vec<(String, Data)>),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Act {
    pub gesture: Gesture,
    /// The element that it is done to, or none for the page itself.
    pub on: Option<String>,
    /// The elements of the frames around that, the outermost first.
    pub frames: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Enter,
    Space,
}

impl Key {
    pub fn name(self) -> &'static str {
        match self {
            Key::Enter => "Enter",
            Key::Space => "Space",
        }
    }
}

/// What a person does, by the events that it causes (UI Events, and HTML where it defines one).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Gesture {
    Click,
    /// Goes to it with the key Tab, where no pointer comes to it, and presses the key that clicks it.
    KeyClick(Key),
    DoubleClick,
    MiddleClick,
    RightClick,
    Press,
    Release,
    PointOnto,
    PointOff,
    Focus,
    /// Focuses it and then something else.
    Blur,
    /// Types something, or this.
    Type(Option<String>),
    /// Chooses the option of this value.
    Choose(String),
    /// Types something and moves the focus on.
    Enter,
    Key,
    /// Presses a key and lets go of it.
    KeyUp,
    Submit,
    /// Drops a file, whose content is this where it matters.
    Drop(Option<String>),
    Scroll,
    Wheel,
    /// Asks a dialog to close.
    Escape,
    Back,
    Forward,
    /// Goes to this fragment of the page from the address field.
    Fragment(String),
    /// Uses a command of the browser on what is selected.
    Command(String),
    Resize,
    Leave,
    /// Answers the page's question whether to leave.
    Answer {
        leaves: bool,
    },
}

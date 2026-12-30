//! crate::os_crypt by the Secret Service API of freedesktop.org (version 0.2), which gnome-keyring and KDE's wallet have, over the person's own bus.
//! The secret goes over that bus as it is ("plain" of §8.2 Algorithms): who reads another's messages there may ask the service as well.

use std::path::Path;
use std::time::Duration;

use apiclient_dbus::{Bus, Failed, Value};

use crate::os_crypt::{Key, Keys, LABEL, NoKey, beside_file, drawn};

const SERVICE: &str = "org.freedesktop.secrets";
const AT: &str = "/org/freedesktop/secrets";
/// What the item of ours is found by.
const ATTRIBUTES: [(&str, &str); 1] = [("application", "apiclient")];
const NO_KEY: &str = "what it has of ours is no key";
/// How long the person has to give the password of a keyring that is locked.
const PERSON: Duration = Duration::from_secs(60);

/// The key, and whether it was made now. None where the person's bus has no such service. `is_new`: in place of the one that it has.
fn of_system(asks: bool, is_new: bool) -> Result<Option<(Key, bool)>, NoKey> {
    let Some(bus) = Bus::of_person() else {
        return Ok(None);
    };
    let mut service = Service { bus, asks };
    match service.key(is_new) {
        Ok(key) => Ok(Some(key)),
        Err(Failed::Absent) => Ok(None),
        Err(Failed::Said(why)) => Err(NoKey {
            is_lost: why == NO_KEY,
            why: format!("the system's keyring does not give the key: {why}"),
        }),
    }
}

pub(crate) fn keys(file: &Path, asks: bool) -> Result<Keys, NoKey> {
    beside_file(of_system(asks, false)?, file)
}

pub(crate) fn renewed(file: &Path) -> Result<Keys, NoKey> {
    beside_file(of_system(false, true)?, file)
}

struct Service {
    bus: Bus,
    asks: bool,
}

fn odd() -> Failed {
    Failed::Said("it answered in another form".to_owned())
}

/// The path where there is an object: "/" is none.
fn object(of: &Value) -> Result<Option<String>, Failed> {
    let path = of.text().ok_or_else(odd)?;
    Ok(Some(path.to_owned()).filter(|path| path != "/"))
}

impl Service {
    fn calls(&mut self, path: &str, call: &str, with: &[Value]) -> Result<Vec<Value>, Failed> {
        self.bus.call(SERVICE, path, call, with)
    }

    /// §6 Prompts: the person is asked by their system, and what comes of it is the object that they were asked for.
    fn prompted(&mut self, prompt: &Value) -> Result<Option<Value>, Failed> {
        let Some(prompt) = object(prompt)? else {
            return Ok(None);
        };
        if !self.asks {
            return Err(Failed::Said("it is locked".to_owned()));
        }
        self.bus.listens("org.freedesktop.Secret.Prompt")?;
        let call = "org.freedesktop.Secret.Prompt.Prompt";
        self.calls(&prompt, call, &[Value::Text(String::new())])?;
        let said = self.bus.signal(&prompt, "Completed", PERSON)?;
        match &said[..] {
            [Value::Bool(false), Value::Variant(what)] => Ok(Some((**what).clone())),
            [Value::Bool(true), _] => Err(Failed::Said("it was not unlocked".to_owned())),
            _ => Err(odd()),
        }
    }

    /// §5 Locking.
    fn unlocks(&mut self, object: &str) -> Result<(), Failed> {
        let these = Value::paths([object]);
        let said = self.calls(AT, "org.freedesktop.Secret.Service.Unlock", &[these])?;
        self.prompted(said.get(1).ok_or_else(odd)?).map(|_| ())
    }

    /// The collection that new items are to be in, which is made where there is none.
    fn collection(&mut self) -> Result<String, Failed> {
        let default = Value::Text("default".to_owned());
        let call = "org.freedesktop.Secret.Service.ReadAlias";
        let said = self.calls(AT, call, std::slice::from_ref(&default))?;
        if let Some(path) = object(said.first().ok_or_else(odd)?)? {
            self.unlocks(&path)?;
            return Ok(path);
        }
        let label = Value::Text("Default".to_owned());
        let properties = Value::properties([("org.freedesktop.Secret.Collection.Label", label)]);
        let call = "org.freedesktop.Secret.Service.CreateCollection";
        let said = self.calls(AT, call, &[properties, default])?;
        let [made, prompt] = &said[..] else {
            return Err(odd());
        };
        let made = self.prompted(prompt)?.unwrap_or_else(|| made.clone());
        object(&made)?.ok_or_else(odd)
    }

    fn key(&mut self, is_new: bool) -> Result<(Key, bool), Failed> {
        let plain = Value::Text("plain".to_owned());
        let nothing = Value::Variant(Box::new(Value::Text(String::new())));
        let call = "org.freedesktop.Secret.Service.OpenSession";
        let said = self.calls(AT, call, &[plain, nothing])?;
        let session = object(said.get(1).ok_or_else(odd)?)?.ok_or_else(odd)?;
        let attributes = Value::texts(ATTRIBUTES);
        let call = "org.freedesktop.Secret.Service.SearchItems";
        let said = self.calls(AT, call, std::slice::from_ref(&attributes))?;
        let [Value::Array(_, open), Value::Array(_, locked)] = &said[..] else {
            return Err(odd());
        };
        let item = match (open.first(), locked.first()) {
            (Some(item), _) => object(item)?,
            (None, Some(item)) => {
                let item = object(item)?.ok_or_else(odd)?;
                self.unlocks(&item)?;
                Some(item)
            }
            (None, None) => None,
        };
        let session = Value::Path(session);
        if let Some(item) = item.filter(|_| !is_new) {
            let call = "org.freedesktop.Secret.Item.GetSecret";
            let said = self.calls(&item, call, &[session])?;
            let Some([_, _, secret, _]) = said.first().and_then(Value::parts) else {
                return Err(odd());
            };
            let secret = secret.bytes().ok_or_else(odd)?;
            let key = of_text(&secret).ok_or_else(|| Failed::Said(NO_KEY.to_owned()))?;
            return Ok((key, false));
        }
        let collection = self.collection()?;
        let key = drawn();
        let kind = Value::Text("text/plain; charset=utf8".to_owned());
        let secret = Value::of_bytes(as_text(&key).as_bytes());
        let secret = Value::Struct(vec![session, Value::of_bytes(b""), secret, kind]);
        let properties = Value::properties([
            (
                "org.freedesktop.Secret.Item.Label",
                Value::Text(LABEL.to_owned()),
            ),
            ("org.freedesktop.Secret.Item.Attributes", attributes),
        ]);
        let call = "org.freedesktop.Secret.Collection.CreateItem";
        // The last word has it take the place of one with the same attributes.
        let said = self.calls(&collection, call, &[properties, secret, Value::Bool(true)])?;
        self.prompted(said.get(1).ok_or_else(odd)?)?;
        Ok((key, true))
    }
}

/// The wallets show and copy secrets as text, so ours is one.
fn as_text(key: &Key) -> String {
    key.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn of_text(text: &[u8]) -> Option<Key> {
    let digit = |of: u8| char::from(of).to_digit(16);
    let bytes = text.chunks(2).map(|of| match of {
        [high, low] => u8::try_from(digit(*high)? << 4 | digit(*low)?).ok(),
        _ => None,
    });
    bytes.collect::<Option<Vec<u8>>>()?.try_into().ok()
}

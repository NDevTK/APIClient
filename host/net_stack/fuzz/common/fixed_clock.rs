//! The fuzz targets' clock: every read the stack makes is answered with one fixed second, so a run replays.

use apiclient_net_stack::ssl::ssl_lib::CurrentTimeCb;

/// BoGo's shim starts its clock at 1234 seconds, since some code treats zero specially.
pub fn fixed_clock() -> CurrentTimeCb {
    Box::new(|| 1234)
}

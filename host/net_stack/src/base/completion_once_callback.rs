//! Chromium net/base/completion_once_callback.h at 159.0.8154.112: how an operation that answered ERR_IO_PENDING
//! hands its result back, run once, where Chrome runs it.

use super::net_errors::NetError;

/// CompletionOnceCallback: base::OnceCallback<void(int)>.
pub type CompletionOnceCallback = Box<dyn FnOnce(NetError)>;

//! The zone's side of one engine process: it spawns the process in host/sandbox's engine role, hands it the
//! compiled module, and calls the production ABI over the protocol (protocol.rs), one call at a time. Every
//! frame from the process is input: one that is malformed, of the wrong type for the call, or out of turn
//! ends the process and answers `EngineFailure`, and so does the process ending, so nothing an engine sends
//! panics the zone. The process's `Output` is written to this process's stdout or stderr as it arrives.

use std::ffi::OsStr;
use std::io::Write;

use apiclient_sandbox::{Channel, Exit, Role, Sandboxed, Spec};

use super::abi::{InitFacts, RequestIdentity};
use super::engine_process::SWITCH;
use super::protocol::{Call, Event, IDENTITY, MAX_FROM_ENGINE, read_frame};

/// Why an engine process can answer nothing more: it broke the protocol or ended. The process is gone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineFailure(pub String);

pub struct EngineProcess {
    child: Option<Sandboxed>,
    chan: Option<Channel>,
    broken: Option<EngineFailure>,
}

impl EngineProcess {
    /// Starts an engine process of this binary and hands it `compiled` (module_cache::compiled's answer),
    /// answering once its instance exists and it is sealed.
    pub fn spawn(compiled: &[u8]) -> Result<EngineProcess, EngineFailure> {
        let (chan, child_end) = apiclient_sandbox::channel();
        let me = std::env::current_exe().unwrap_or_else(|e| {
            panic!("this binary's path, which an engine process runs, is unknown: {e}")
        });
        let child = Sandboxed::spawn(Spec {
            role: Role::Engine,
            program: &me,
            args: &[OsStr::new("apiclient-engine"), OsStr::new(SWITCH)],
            env: &[],
            channel: child_end,
        });
        let mut p = EngineProcess {
            child: Some(child),
            chan: Some(chan),
            broken: None,
        };
        p.call(Call::Module(compiled.to_vec()))?;
        Ok(p)
    }

    /// Ends the process and records `why`; every later call answers it. A process that closed its channel is
    /// ending and is waited for, so its own status is reported; one that broke the protocol is killed first.
    fn fail(&mut self, why: String, ended: bool) -> EngineFailure {
        drop(self.chan.take());
        let exit = self.child.take().map(|c| {
            if !ended {
                c.kill();
            }
            c.wait()
        });
        let f = EngineFailure(match exit {
            Some(e) => format!("{why} (the engine process ended: {e:?})"),
            None => why,
        });
        self.broken = Some(f.clone());
        f
    }

    /// One call: its frame out, then every event up to the call's answer, which is checked as input.
    fn call(&mut self, call: Call) -> Result<Event, EngineFailure> {
        if let Some(f) = &self.broken {
            return Err(f.clone());
        }
        let want = call.answer_type();
        let mut chan = self
            .chan
            .as_ref()
            .expect("the channel is open until the process fails");
        if let Err(e) = chan.write_all(&call.encode()) {
            return Err(self.fail(
                format!("the channel to the engine process failed: {e}"),
                false,
            ));
        }
        loop {
            let event = match read_frame(&mut chan, MAX_FROM_ENGINE) {
                Err(e) => Err(format!("the channel to the engine process failed: {e}")),
                Ok(None) => {
                    return Err(self.fail("the engine process closed its channel".to_owned(), true));
                }
                Ok(Some(Err(m))) => Err(format!(
                    "the engine process sent a malformed frame: {}",
                    m.0
                )),
                Ok(Some(Ok(p))) => Event::decode(&p)
                    .map_err(|m| format!("the engine process sent a malformed message: {}", m.0)),
            };
            let event = match event {
                Ok(e) => e,
                Err(why) => return Err(self.fail(why, false)),
            };
            match event {
                Event::Output { stream, bytes } => relay(stream, &bytes),
                e if e.answer_type() == Some(want) => return Ok(e),
                e => {
                    return Err(self.fail(
                        format!("the engine process answered {e:?} to a call answered by {want:?}"),
                        false,
                    ));
                }
            }
        }
    }

    fn i32_call(&mut self, call: Call) -> Result<i32, EngineFailure> {
        match self.call(call)? {
            Event::I32(v) => Ok(v),
            e => unreachable!("call checked the answer's type, and {e:?} is not I32"),
        }
    }

    fn bytes_call(&mut self, call: Call) -> Result<Vec<u8>, EngineFailure> {
        match self.call(call)? {
            Event::Bytes(b) => Ok(b),
            e => unreachable!("call checked the answer's type, and {e:?} is not Bytes"),
        }
    }

    fn unit_call(&mut self, call: Call) -> Result<(), EngineFailure> {
        self.call(call).map(|_| ())
    }

    pub fn qjs_init(&mut self, html: &[u8], f: &InitFacts<'_>) -> Result<i32, EngineFailure> {
        let facts = [
            f.url,
            f.doc_id,
            f.headers,
            f.top_level_url,
            f.inherited_csp,
            f.inherited_csp_report_only,
            f.inherited_csp_self_origin,
            f.inherited_coep,
            f.inherited_coep_endpoint,
            f.inherited_coep_report_only,
            f.inherited_coep_report_only_endpoint,
            f.inherited_referrer_policy,
            f.parent_navigable,
            f.opener_navigable,
            f.container_policy,
            f.ancestor_origins,
            f.frame_owner,
            f.creation_sandbox_flags,
        ];
        self.i32_call(Call::Init {
            html: html.to_vec(),
            facts: facts.iter().map(|b| b.to_vec()).collect(),
        })
    }

    pub fn qjs_load(&mut self) -> Result<i32, EngineFailure> {
        self.i32_call(Call::Load)
    }

    pub fn qjs_set_referenced(&mut self, referenced: bool) -> Result<(), EngineFailure> {
        self.unit_call(Call::SetReferenced(referenced))
    }

    pub fn qjs_set_arrival(&mut self, arrival: &[u8]) -> Result<(), EngineFailure> {
        self.unit_call(Call::SetArrival(arrival.to_vec()))
    }

    pub fn qjs_begin(&mut self, recipes: &[u8], writer: &[u8]) -> Result<(), EngineFailure> {
        self.unit_call(Call::Begin {
            recipes: recipes.to_vec(),
            writer: writer.to_vec(),
        })
    }

    pub fn qjs_step(&mut self) -> Result<i32, EngineFailure> {
        self.i32_call(Call::Step)
    }

    pub fn qjs_pending(&mut self) -> Result<Vec<u8>, EngineFailure> {
        self.bytes_call(Call::Pending)
    }

    pub fn qjs_host_requests(&mut self) -> Result<Vec<u8>, EngineFailure> {
        self.bytes_call(Call::HostRequests)
    }

    pub fn qjs_host_notices(&mut self) -> Result<Vec<u8>, EngineFailure> {
        self.bytes_call(Call::HostNotices)
    }

    pub fn qjs_set_attacker_site(&mut self, site: &[u8]) -> Result<(), EngineFailure> {
        self.unit_call(Call::SetAttackerSite(site.to_vec()))
    }

    pub fn qjs_set_binary_digest(&mut self, digest: &[u8]) -> Result<(), EngineFailure> {
        self.unit_call(Call::SetBinaryDigest(digest.to_vec()))
    }

    pub fn qjs_receive_cookies(&mut self, pairs_json: &[u8]) -> Result<(), EngineFailure> {
        self.unit_call(Call::ReceiveCookies(pairs_json.to_vec()))
    }

    pub fn qjs_request(&mut self, id: &RequestIdentity<'_>) -> Result<Vec<u8>, EngineFailure> {
        self.bytes_call(Call::Request(owned(id)))
    }

    pub fn qjs_provide(
        &mut self,
        id: &RequestIdentity<'_>,
        how: &[u8],
        reach: &[u8],
        reply: &[u8],
        body: Option<&[u8]>,
    ) -> Result<(), EngineFailure> {
        self.unit_call(Call::Provide {
            identity: owned(id),
            how: how.to_vec(),
            reach: reach.to_vec(),
            reply: reply.to_vec(),
            body: body.map(<[u8]>::to_vec),
        })
    }

    pub fn qjs_decline(&mut self, line: &[u8], reason: &[u8]) -> Result<(), EngineFailure> {
        self.unit_call(Call::Decline {
            line: line.to_vec(),
            reason: reason.to_vec(),
        })
    }

    pub fn qjs_emit_partial(&mut self, whole: bool) -> Result<(), EngineFailure> {
        self.unit_call(Call::EmitPartial(whole))
    }

    pub fn qjs_result(&mut self) -> Result<Vec<u8>, EngineFailure> {
        self.bytes_call(Call::Result)
    }

    pub fn qjs_result_next(&mut self) -> Result<Vec<u8>, EngineFailure> {
        self.bytes_call(Call::ResultNext)
    }

    /// qjs_teardown, then the process's own end, which must be a clean exit.
    pub fn qjs_teardown(mut self) -> Result<(), EngineFailure> {
        self.unit_call(Call::Teardown)?;
        drop(self.chan.take());
        match self
            .child
            .take()
            .expect("a live process has its child")
            .wait()
        {
            Exit::Code(0) => Ok(()),
            e => Err(EngineFailure(format!(
                "the engine process ended with {e:?} after its teardown"
            ))),
        }
    }
}

impl Drop for EngineProcess {
    fn drop(&mut self) {
        drop(self.chan.take());
        if let Some(c) = self.child.take() {
            c.kill();
            c.wait();
        }
    }
}

/// The engine's output, on this process's stream of the same number.
fn relay(stream: u8, bytes: &[u8]) {
    let r = if stream == 1 {
        let mut o = std::io::stdout().lock();
        o.write_all(bytes).and_then(|()| o.flush())
    } else {
        let mut o = std::io::stderr().lock();
        o.write_all(bytes).and_then(|()| o.flush())
    };
    r.unwrap_or_else(|e| panic!("the zone could not write an engine process's output: {e}"));
}

fn owned(id: &RequestIdentity<'_>) -> [Vec<u8>; IDENTITY] {
    [
        id.method.to_vec(),
        id.mode.to_vec(),
        id.referrer_policy.to_vec(),
        id.referrer.to_vec(),
        id.headers.to_vec(),
        id.body.to_vec(),
        id.url.to_vec(),
    ]
}

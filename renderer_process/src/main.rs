//! The renderer as a program.
#![forbid(unsafe_code)]

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        let revision = option_env!("APICLIENT_REVISION").unwrap_or("unknown");
        println!("apiclient-renderer-process {revision}");
        return;
    }
    apiclient_renderer_process::run(apiclient_renderer_process::says, None)
}

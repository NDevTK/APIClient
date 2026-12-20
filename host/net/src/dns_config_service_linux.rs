//! The zone's reads for net/dns/dns_config_service_linux.cc at 155.0.8059.84: resolv.conf, nsswitch.conf and the
//! hosts file with Chrome's own size limits, and what glibc's res_ninit reads besides the file (the environment,
//! the host name and the interface table), taken from the kernel rather than through glibc.

use std::ffi::OsStr;
use std::fs::File;
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use apiclient_net_stack::dns::dns_config_service_linux::{ConfigRead, read_dns_config};
use apiclient_net_stack::dns::dns_hosts::{DnsHosts, parse_hosts};
use apiclient_net_stack::dns::nsswitch_reader::{self, ServiceSpecification};
use apiclient_net_stack::dns::public::res_state::{ResInitInput, ResNinit, ResolvConf, res_ninit};
use apiclient_net_stack::dns::public::resolv_reader::ResolvReader;

/// _PATH_RESCONF.
pub const FILE_PATH_RESOLV: &str = "/etc/resolv.conf";
/// _PATH_NSSWITCH_CONF.
pub const FILE_PATH_NSSWITCH: &str = "/etc/nsswitch.conf";
/// kFilePathHosts.
pub const FILE_PATH_HOSTS: &str = "/etc/hosts";
/// DnsHostsFileParser's kMaxHostsSize: a larger hosts file fails the read.
const MAX_HOSTS_SIZE: u64 = 1 << 25;

/// base::ReadFileToStringWithMaxSize: the file's bytes, or None where it cannot be opened or read or holds more
/// than `max_size` bytes.
fn read_file_to_string_with_max_size(path: &Path, max_size: usize) -> Option<Vec<u8>> {
    let file = File::open(path).ok()?;
    let mut contents = Vec::new();
    file.take(max_size as u64 + 1)
        .read_to_end(&mut contents)
        .ok()?;
    (contents.len() <= max_size).then_some(contents)
}

/// ReadNsswitch: nsswitch.conf's bytes, empty where it cannot be read or exceeds kMaxFileSize.
pub fn read_nsswitch(path: &Path) -> Vec<u8> {
    read_file_to_string_with_max_size(path, nsswitch_reader::MAX_FILE_SIZE).unwrap_or_default()
}

/// NsswitchReader::ReadAndParseHosts over the machine's nsswitch.conf.
pub fn read_and_parse_hosts() -> Vec<ServiceSpecification> {
    nsswitch_reader::parse_hosts(&read_nsswitch(Path::new(FILE_PATH_NSSWITCH)))
}

/// DnsHostsFileParser::ParseHosts: a missing file is empty hosts; one whose size cannot be read, that exceeds
/// kMaxHostsSize, or that cannot be read is None.
pub fn parse_hosts_file(path: &Path) -> Option<DnsHosts> {
    let mut dns_hosts = DnsHosts::new();
    let Ok(metadata) = std::fs::metadata(path) else {
        return Some(dns_hosts);
    };
    if metadata.len() > MAX_HOSTS_SIZE {
        return None;
    }
    let contents = std::fs::read(path).ok()?;
    parse_hosts(&contents, &mut dns_hosts);
    Some(dns_hosts)
}

/// The value of `name` in this process's environ, its first entry as getenv finds it.
fn environ_value(name: &str) -> Option<Vec<u8>> {
    std::env::vars_os()
        .find(|(key, _)| key == OsStr::new(name))
        .map(|(_, value)| value.as_bytes().to_vec())
}

/// The host name gethostname answers: uname(2)'s nodename, up to its NUL.
fn hostname() -> Vec<u8> {
    // SAFETY: utsname is plain arrays of c_char, for which all zeroes is a valid value.
    let mut name: libc::utsname = unsafe { std::mem::zeroed() };
    // SAFETY: `name` is a writable utsname, which uname fills.
    if unsafe { libc::uname(&mut name) } != 0 {
        return Vec::new();
    }
    name.nodename
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect()
}

/// The interface index if_nametoindex answers, from the SIOCGIFINDEX ioctl: 0 where no interface has the name,
/// including a name too long for ifr_name with its NUL.
fn if_nametoindex(name: &[u8]) -> u32 {
    if name.len() >= libc::IFNAMSIZ || name.contains(&0) {
        return 0;
    }
    // SAFETY: socket takes no pointer; a non-negative result is a descriptor this function then owns.
    let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
    if fd < 0 {
        return 0;
    }
    // SAFETY: `fd` was just opened and nothing else owns it.
    let socket = unsafe { OwnedFd::from_raw_fd(fd) };
    // SAFETY: ifreq is a name array and a union of plain integers, for which all zeroes is a valid value.
    let mut request: libc::ifreq = unsafe { std::mem::zeroed() };
    for (dst, &src) in request.ifr_name.iter_mut().zip(name) {
        *dst = src as libc::c_char;
    }
    // SAFETY: SIOCGIFINDEX reads the NUL-terminated ifr_name and writes ifr_ifindex of the ifreq it is handed.
    if unsafe { libc::ioctl(socket.as_raw_fd(), libc::SIOCGIFINDEX, &mut request) } < 0 {
        return 0;
    }
    // SAFETY: a successful SIOCGIFINDEX set the union's ifindex member.
    let index = unsafe { request.ifr_ifru.ifru_ifindex };
    u32::try_from(index).unwrap_or(0)
}

/// ResolvReader over the machine: /etc/resolv.conf through this stack's res_ninit, with this process's
/// LOCALDOMAIN and RES_OPTIONS, the kernel's host name and its interface table.
pub struct SystemResolvReader;

impl ResolvReader for SystemResolvReader {
    fn get_res_state(&mut self) -> ResNinit {
        let contents;
        let resolv_conf = match File::open(FILE_PATH_RESOLV) {
            Err(_) => ResolvConf::OpenFailed,
            Ok(mut file) => {
                let mut bytes = Vec::new();
                match file.read_to_end(&mut bytes) {
                    Err(_) => ResolvConf::ReadFailed,
                    Ok(_) => {
                        contents = bytes;
                        ResolvConf::Contents(&contents)
                    }
                }
            }
        };
        let localdomain = environ_value("LOCALDOMAIN");
        let res_options = environ_value("RES_OPTIONS");
        let hostname = hostname();
        res_ninit(&ResInitInput {
            resolv_conf,
            localdomain: localdomain.as_deref(),
            res_options: res_options.as_deref(),
            hostname: &hostname,
            if_nametoindex: &if_nametoindex,
        })
    }
}

/// ConfigReader's work over the machine's files.
pub fn read_config() -> ConfigRead {
    read_dns_config(&mut SystemResolvReader, &mut read_and_parse_hosts)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// nsswitch_reader_unittest.cc's ActualReadAndParseHosts: the machine's file reads, with at most 1000
    /// services of at most 10 actions each.
    #[test]
    fn actual_read_and_parse_hosts() {
        let services = read_and_parse_hosts();
        assert!(services.len() <= 1000);
        for service in &services {
            assert!(service.actions.len() <= 10);
        }
    }

    /// This port's own: the loopback interface has an index; a name no interface has, or one too long for
    /// ifr_name, has none.
    #[test]
    fn interface_index_comes_from_the_kernel() {
        assert_ne!(if_nametoindex(b"lo"), 0);
        assert_eq!(if_nametoindex(b"apiclient-none"), 0);
        assert_eq!(if_nametoindex(&[b'l'; libc::IFNAMSIZ]), 0);
    }

    /// This port's own: the host name is the kernel's, as /proc reports it for this namespace.
    #[test]
    fn hostname_is_the_kernel_nodename() {
        let proc = std::fs::read("/proc/sys/kernel/hostname").expect("procfs");
        assert_eq!(hostname(), proc.strip_suffix(b"\n").unwrap_or(&proc));
    }

    /// This port's own: Chrome's limits. A file of exactly the limit reads; one byte more does not, nor does a
    /// file that is not there.
    #[test]
    fn reads_stop_at_chrome_limits() {
        let dir = std::env::temp_dir().join(format!("apiclient-dns-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a scratch directory");
        let path = dir.join("nsswitch.conf");
        std::fs::write(&path, vec![b'#'; nsswitch_reader::MAX_FILE_SIZE]).expect("written");
        assert_eq!(read_nsswitch(&path).len(), nsswitch_reader::MAX_FILE_SIZE);
        std::fs::write(&path, vec![b'#'; nsswitch_reader::MAX_FILE_SIZE + 1]).expect("written");
        assert!(read_nsswitch(&path).is_empty());
        assert!(read_nsswitch(&dir.join("absent")).is_empty());

        let hosts = dir.join("hosts");
        assert_eq!(parse_hosts_file(&hosts), Some(DnsHosts::new()));
        std::fs::write(&hosts, b"127.0.0.1 localhost\n").expect("written");
        assert_eq!(parse_hosts_file(&hosts).map(|hosts| hosts.len()), Some(1));
        std::fs::remove_dir_all(&dir).expect("removed");
    }

    /// This port's own: the machine's resolv.conf reads.
    #[test]
    fn actual_res_state() {
        assert!(matches!(
            SystemResolvReader.get_res_state(),
            ResNinit::Initialized(_)
        ));
    }
}

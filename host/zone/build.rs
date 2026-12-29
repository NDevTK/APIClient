//! Packs src/strict_transport/hosts.txt (tools/strict_hosts.mjs) for `strict_transport::listed`, which says how it reads them: the day of the list as a
//! number since 1970, how many blocks there are, where each begins, and the blocks, all numbers in 4 bytes, the least first. A block has 16 hosts in the
//! order of their letters from the last on, each as how many letters it has of the one before it, twice how many follow with 1 where those below it are
//! meant too, and these.

use std::path::Path;

const HOSTS: &str = "src/strict_transport/hosts.txt";
const BLOCK: usize = 16;

/// The days from 1970-01-01 to that one of the Gregorian calendar.
fn day(text: &str) -> u32 {
    let parts: Vec<u32> = text
        .split('-')
        .map(|of| of.parse().expect("a number"))
        .collect();
    let [year, month, day] = parts[..] else {
        panic!("{text} is no day");
    };
    // A year that begins with March ends with the day that not each has.
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    year * 365 + year / 4 - year / 100 + year / 400 + (month * 153 + 2) / 5 + day - 1 - 719_468
}

fn main() {
    println!("cargo::rerun-if-changed={HOSTS}");
    println!("cargo::rerun-if-changed=build.rs");
    let text = std::fs::read_to_string(HOSTS).expect("the list is there");
    let mut lines = text.lines();
    let stated = lines.next().and_then(|line| line.rsplit(' ').next());
    let stated = day(stated.expect("the first line has the day"));
    let host = |line: &str| {
        let name = line.strip_suffix(" +");
        let backwards: Vec<u8> = name.unwrap_or(line).bytes().rev().collect();
        (backwards, name.is_some())
    };
    let mut hosts: Vec<(Vec<u8>, bool)> = lines.map(host).collect();
    hosts.sort();
    let (mut places, mut blocks) = (Vec::new(), Vec::new());
    for block in hosts.chunks(BLOCK) {
        places.push(blocks.len());
        let mut before: &[u8] = &[];
        for (name, has_subdomains) in block {
            let same = name.iter().zip(before).take_while(|(a, b)| a == b).count();
            let rest = &name[same..];
            assert!(rest.len() < 128, "a host of so many letters");
            blocks.push(same as u8);
            blocks.push((rest.len() * 2) as u8 + u8::from(*has_subdomains));
            blocks.extend(rest);
            before = name;
        }
    }
    let number = |of: usize| u32::try_from(of).expect("it is small").to_le_bytes();
    let head = [stated.to_le_bytes(), number(places.len())];
    let head = head
        .into_iter()
        .chain(places.iter().map(|place| number(*place)));
    let whole = [head.flatten().collect(), blocks].concat();
    let to = std::env::var("OUT_DIR").expect("cargo states it");
    std::fs::write(Path::new(&to).join("strict_hosts"), whole).expect("it is written");
}

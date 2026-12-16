// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The frame: what is sent arrives whole with its descriptors, and nothing that is not a frame is taken for one.
//! SYNC: src/frame.rs
use crate::frame::{receive, send, FIELDS, HANDED, MOST};
use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;

fn raw(bytes: &[u8]) -> std::io::Result<Option<crate::frame::Frame>> {
    let (mut one, other) = crate::sys::pair().unwrap();
    one.write_all(bytes).unwrap();
    drop(one);
    receive(&other)
}

#[test]
fn frames_arrive_whole_in_order_with_their_descriptors() {
    let (one, other) = crate::sys::pair().unwrap();
    let pipes: Vec<_> = (0..HANDED).map(|_| std::io::pipe().unwrap()).collect();
    let ends: Vec<_> = pipes.iter().map(|(_, to)| to.as_fd()).collect();
    send(&one, 1, 7, &[b"page", b"", &[0, 255]], &ends).unwrap();
    send(&one, 2, 8, &[], &[]).unwrap();
    send(&one, 3, u32::MAX, &[b"x"], &ends[..1]).unwrap();
    let first = receive(&other).unwrap().unwrap();
    assert_eq!((first.kind, first.number, first.handed.len()), (1, 7, HANDED));
    assert_eq!(first.fields, [&b"page"[..], b"", &[0, 255]]);
    let second = receive(&other).unwrap().unwrap();
    assert_eq!((second.kind, second.number, second.fields.len(), second.handed.len()), (2, 8, 0, 0));
    let third = receive(&other).unwrap().unwrap();
    assert_eq!((third.kind, third.number, third.handed.len()), (3, u32::MAX, 1));
    drop(one);
    assert!(receive(&other).unwrap().is_none(), "an end between two frames is an end");
    let mut readers: Vec<_> = pipes.into_iter().map(|(from, to)| { drop(to); from }).collect();
    for (at, one) in first.handed.into_iter().enumerate() {
        // SAFETY: F_GETFD (1) reads the mark of a descriptor that is ours.
        assert_eq!(unsafe { crate::sys::fcntl(std::os::fd::AsRawFd::as_raw_fd(&one), 1) } & 1, 1, "not marked close-on-exec");
        std::fs::File::from(one).write_all(&[at as u8 + 65]).unwrap();
    }
    drop(third);
    for (at, from) in readers.iter_mut().enumerate() {
        let mut said = Vec::new();
        from.read_to_end(&mut said).unwrap();
        assert_eq!(said, [at as u8 + 65], "the descriptor handed over is another one");
    }
}

#[test]
fn a_frame_as_large_as_one_may_be_arrives_and_a_larger_one_is_not_sent() {
    let (one, other) = crate::sys::pair().unwrap();
    let most = vec![9u8; MOST - 5 - 2];
    let text = most.clone();
    let sending = std::thread::spawn(move || send(&one, 5, 1, &[&text], &[]));
    assert_eq!(receive(&other).unwrap().unwrap().fields, [most.clone()]);
    sending.join().unwrap().unwrap();
    let (one, _other) = crate::sys::pair().unwrap();
    assert!(send(&one, 5, 1, &[&most, b""], &[]).is_err());
    assert!(send(&one, 5, 1, &vec![&b""[..]; FIELDS + 1], &[]).is_err());
    let (from, _to) = std::io::pipe().unwrap();
    assert!(send(&one, 5, 1, &[], &vec![from.as_fd(); HANDED + 1]).is_err());
}

#[test]
fn what_is_no_frame_is_refused() {
    let head = |length: u32| [&length.to_le_bytes()[..], &[1, 0, 0, 0, 0]].concat();
    assert!(raw(&[]).unwrap().is_none());
    assert!(raw(&head(5)).unwrap().is_some());
    for (name, bytes) in [
        ("cut in its head", head(5)[..8].to_vec()),
        ("a length under the head's", head(4)),
        ("a length of nothing", head(0)),
        ("a length over the most", head(MOST as u32 + 1)),
        ("the longest length", head(u32::MAX)),
        ("bytes missing", [head(9), vec![2, 0]].concat()),
        ("a field's length cut", [head(6), vec![1]].concat()),
        ("a field longer than the frame", [head(8), vec![2, 0, 65]].concat()),
        ("one field too many", [head(5 + 2 * (FIELDS as u32 + 1)), vec![0; 2 * (FIELDS + 1)]].concat()),
    ] {
        assert!(raw(&bytes).is_err(), "{name}");
    }
}

/// Random bytes never hang, panic or make a frame longer than they are.
#[test]
fn random_bytes_make_no_more_than_they_hold() {
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    for _ in 0..4000 {
        let mut bytes = Vec::new();
        for _ in 0..(seed >> 58) {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            bytes.push(seed as u8);
        }
        if bytes.len() > 4 && seed & 3 != 0 {
            let length = (bytes.len() - 4) as u32;
            bytes[..4].copy_from_slice(&length.to_le_bytes());
        }
        seed = seed.wrapping_mul(0x2545_f491_4f6c_dd1d) | 1;
        if let Ok(Some(frame)) = raw(&bytes) {
            assert!(frame.fields.iter().map(Vec::len).sum::<usize>() <= bytes.len() && frame.handed.is_empty());
        }
    }
    let _: fn(&UnixStream) -> _ = receive;
}

/// A link that waits for its next frame keeps no one from starting a program, nor from making a socket after that.
#[test]
fn a_wait_for_a_frame_holds_no_lock() {
    let (one, other) = crate::sys::pair().unwrap();
    let waits = std::thread::spawn(move || receive(&other).unwrap().unwrap().number);
    std::thread::sleep(std::time::Duration::from_millis(200));    // it waits by now
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        drop(crate::sys::spawning());
        drop(crate::sys::pair().unwrap());
        let _ = tell.send(());
    });
    let free = told.recv_timeout(std::time::Duration::from_secs(5)).is_ok();
    send(&one, 1, 7, &[], &[]).unwrap();
    assert_eq!(waits.join().unwrap(), 7);
    assert!(free);
}

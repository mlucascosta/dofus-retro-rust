use retro_protocol::frame::{client_frame, server_frame, Flow, FrameReader};
use retro_protocol::ProtocolError;

#[test]
fn server_one_packet_per_zero() {
    let mut l = FrameReader::new(Flow::FromServer);
    let mut bytes = server_frame("HCabc");
    bytes.extend(server_frame("AlK0"));
    l.feed(&bytes).unwrap();
    assert_eq!(l.next_message().as_deref(), Some("HCabc"));
    assert_eq!(l.next_message().as_deref(), Some("AlK0"));
    assert_eq!(l.next_message(), None);
}

#[test]
fn packet_split_anywhere() {
    let mut everything = server_frame("GDM|10354|0706131721|6a3f");
    everything.extend(server_frame("GDK"));
    for cut in 0..everything.len() {
        let mut l = FrameReader::new(Flow::FromServer);
        l.feed(&everything[..cut]).unwrap();
        l.feed(&everything[cut..]).unwrap();
        assert_eq!(l.next_message().as_deref(), Some("GDM|10354|0706131721|6a3f"), "cut at {cut}");
        assert_eq!(l.next_message().as_deref(), Some("GDK"));
    }
}

#[test]
fn byte_by_byte_with_split_accent() {
    // "é" and "ù" take two bytes in UTF-8; they arrive split
    let everything = server_frame("Imécole ùnica");
    let mut l = FrameReader::new(Flow::FromServer);
    for b in &everything {
        l.feed(std::slice::from_ref(b)).unwrap();
    }
    assert_eq!(l.next_message().as_deref(), Some("Imécole ùnica"));
}

#[test]
fn invalid_utf8_does_not_crash() {
    let mut l = FrameReader::new(Flow::FromServer);
    l.feed(b"Im\xff\xfe\0").unwrap();
    assert_eq!(l.next_message().as_deref(), Some("Im\u{fffd}\u{fffd}"));
}

#[test]
fn client_many_lines_in_one_packet() {
    let mut l = FrameReader::new(Flow::FromClient);
    l.feed(&client_frame(&["tester", "#1abcd"])).unwrap();
    l.feed(&client_frame(&["Af"])).unwrap();
    assert_eq!(l.next_message().as_deref(), Some("tester"));
    assert_eq!(l.next_message().as_deref(), Some("#1abcd"));
    assert_eq!(l.next_message().as_deref(), Some("Af"));
    assert_eq!(l.next_message(), None);
}

#[test]
fn client_frame_has_newline_and_zero() {
    assert_eq!(client_frame(&["1.39.8"]), b"1.39.8\n\0");
}

#[test]
fn size_limit() {
    let mut l = FrameReader::with_limit(Flow::FromServer, 8);
    assert!(matches!(l.feed(b"0123456789"), Err(ProtocolError::FrameTooLarge { limit: 8 })));
    l.feed(b"ok\0").unwrap();
    assert_eq!(l.next_message().as_deref(), Some("ok"));
}

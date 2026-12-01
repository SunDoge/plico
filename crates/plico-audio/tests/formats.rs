use plico_audio::{
    Error, Sound, Stream, WavDecoder, open_decoder, open_decoder_with_format, register_format,
};
use std::io::{Cursor, Read, Seek};

#[test]
fn registered_format_decodes_memory_and_streams_from_the_current_offset() {
    // A four-byte application signature followed by standard PCM.
    register_format("wrapped-pcm", b"P?CM", |mut reader| {
        let mut magic = [0; 4];
        reader.read_exact(&mut magic)?;
        assert_eq!(&magic, b"P\xffCM");
        Ok(Box::new(WavDecoder::new(reader)?))
    });
    let mut data = b"P\xffCM".to_vec();
    Sound::new(48000, 1, vec![0.5, -0.25])
        .unwrap()
        .write_wav(&mut data)
        .unwrap();
    let decoded = Sound::decode(data.as_slice()).unwrap();
    assert_eq!(decoded.samples(), [0.5, -0.25]);
    let mut prefixed = b"prefix".to_vec();
    prefixed.extend_from_slice(&data);
    let mut reader = Cursor::new(prefixed);
    reader.set_position(6);
    assert_eq!(
        open_decoder_with_format(reader.clone()).unwrap().1,
        "wrapped-pcm"
    );
    let stream = Stream::open(reader).unwrap();
    assert_eq!(stream.frame_count(), Some(2));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    let mut pcm = [0.; 2];
    while stream.read(&mut pcm).0 == 0 {
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    assert_eq!(pcm, [0.5, -0.25]);
}

#[test]
fn id3_prioritizes_the_payload_and_rewinds_before_calling_the_first_match() {
    // Size uses synchsafe base-128 digits. The registration matches fewer
    // than 16 bytes at EOF, and the decoder still sees the initial tag.
    let mut data = b"abcID3\x04\0\0\0\0\x01\x01".to_vec();
    data.extend_from_slice(&[0; 129]);
    data.extend_from_slice(b"TAGaudio");
    register_format("tag-audio", b"TAG?????", |mut reader| {
        assert_eq!(reader.stream_position()?, 3);
        let mut id = [0; 3];
        reader.read_exact(&mut id)?;
        assert_eq!(&id, b"ID3");
        // Application callbacks may register additional formats.
        register_format("nested", b"NEST", |_| {
            Err(Error::Invalid {
                reason: "nested opened",
            })
        });
        Err(Error::Invalid {
            reason: "bad audio payload",
        })
    });
    register_format("loses", b"TAGaudio", |_| panic!("second match opened"));
    let mut reader = Cursor::new(data);
    reader.set_position(3);
    assert!(
        matches!(open_decoder(reader), Err(Error::Format {name: "tag-audio", source})
        if matches!(*source, Error::Invalid {reason: "bad audio payload"}))
    );
    assert!(matches!(
        open_decoder(Cursor::new(b"NEST")),
        Err(Error::Format { name: "nested", .. })
    ));
}

#[test]
fn short_and_unrecognized_inputs_fail_without_selecting_partial_magic() {
    assert!(matches!(
        open_decoder(Cursor::new(b"####################")),
        Err(Error::UnknownFormat)
    ));
    register_format("short", b"SH?RT", |_| panic!("truncated signature matched"));
    assert!(open_decoder(Cursor::new(b"SHOR")).is_err());
    assert!(
        matches!(open_decoder(Cursor::new(b"")), Err(Error::Io {source}) if source.kind() == std::io::ErrorKind::UnexpectedEof)
    );
    register_format("bogus-wave", b"RIFF????WAVE", |_| {
        panic!("overrode a built-in")
    });
    assert!(matches!(
        open_decoder(Cursor::new(b"RIFFabcdWAVE")),
        Err(Error::Format { name: "wav", .. })
    ));
}

#[cfg(feature = "codecs")]
#[test]
fn id3_follows_the_embedded_format_instead_of_assuming_mp3() {
    let mut data = b"ID3\x04\0\0\0\0\0\0".to_vec();
    data.extend_from_slice(include_bytes!("codecs-fixtures/tone.flac"));
    let (mut decoder, name) = open_decoder_with_format(Cursor::new(data)).unwrap();
    assert_eq!(name, "flac");
    assert!(decoder.read_samples(&mut [0.; 16]).unwrap() > 0);
}

#[cfg(not(feature = "codecs"))]
#[test]
fn original_header_is_considered_if_no_payload_format_matches() {
    register_format("tag-fallback", b"ID3", |_| {
        Err(Error::Invalid { reason: "tag only" })
    });
    let data = b"ID3\x04\0\0\0\0\0\0unknown";
    assert!(matches!(
        open_decoder(Cursor::new(data)),
        Err(Error::Format {
            name: "tag-fallback",
            ..
        })
    ));
}

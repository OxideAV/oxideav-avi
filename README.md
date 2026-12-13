# oxideav-avi

[![CI](https://github.com/OxideAV/oxideav-avi/actions/workflows/ci.yml/badge.svg)](https://github.com/OxideAV/oxideav-avi/actions/workflows/ci.yml) [![crates.io](https://img.shields.io/crates/v/oxideav-avi.svg)](https://crates.io/crates/oxideav-avi) [![docs.rs](https://docs.rs/oxideav-avi/badge.svg)](https://docs.rs/oxideav-avi) [![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Pure-Rust **AVI (RIFF)** container — demuxer + muxer for the legacy
Microsoft AVI 1.0 format with a wide FourCC / WAVEFORMATEX mapping table
into stable oxideav codec ids. Zero C dependencies.

Part of the [oxideav](https://github.com/OxideAV/oxideav-workspace)
framework but usable standalone.

[Engineering notes](ENGINEERING.md) cover the complete feature matrix, interoperability, codec tags and performance.

The default AVI 1.0 writer stops near 2 GiB. For larger files, opt into OpenDML with `muxer::open_with_kind` and `AviKind::OpenDml`. The demuxer can seek using OpenDML standard indexes when the legacy `idx1` is absent.

## Installation

```toml
[dependencies]
oxideav-core = "0.1"
oxideav-avi = "0.0.11"
```

## Quick use

### Demux

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use oxideav_core::{ReadSeek, RuntimeContext};

    let mut ctx = RuntimeContext::new();
    oxideav_avi::register(&mut ctx);
    // ... plus the codec crates whose FourCCs / wFormatTags you want resolved

    let input: Box<dyn ReadSeek> =
        Box::new(std::io::Cursor::new(std::fs::read("capture.avi")?));
    let mut dmx = ctx.containers.open_demuxer("avi", input, &ctx.codecs)?;

    for s in dmx.streams() {
        eprintln!("stream {}: {} ({:?})", s.index, s.params.codec_id, s.params.media_type);
    }

    loop {
        match dmx.next_packet() {
            Ok(pkt) => {
                // feed into the matching decoder
                let _ = pkt;
            }
            Err(oxideav_core::Error::Eof) => break,
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
```

`seek_to(stream, pts)` lands on the nearest keyframe at or before the
target, using the `idx1` index. Files without `idx1` (streamed AVI,
half-written recordings) return `Error::Unsupported` for seek; linear
decode still works. Each packet carries `pts` = `dts` (the chunk's
position on the stream clock, offset by `dwStart`) and `duration` (the
ticks the chunk spans); the last chunk of a file cut short is returned
with what there is of it and `flags.corrupt` set. A stream length or
frame count the file has no room for — the placeholder of a writer that
could not seek back — is reported as unknown.

### Mux

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use oxideav_core::{CodecId, CodecParameters, Rational, RuntimeContext,
                       SampleFormat, StreamInfo, TimeBase, WriteSeek};

    let mut ctx = RuntimeContext::new();
    oxideav_avi::register(&mut ctx);

    // One video + one audio stream.
    let mut v = CodecParameters::video(CodecId::new("mjpeg"));
    v.width = Some(640);
    v.height = Some(480);
    v.frame_rate = Some(Rational::new(25, 1));

    let mut a = CodecParameters::audio(CodecId::new("pcm_s16le"));
    a.channels = Some(2);
    a.sample_rate = Some(48_000);
    a.sample_format = Some(SampleFormat::S16);

    let streams = [
        StreamInfo { index: 0, time_base: TimeBase::new(1, 25),
                     duration: None, start_time: Some(0), params: v },
        StreamInfo { index: 1, time_base: TimeBase::new(1, 48_000),
                     duration: None, start_time: Some(0), params: a },
    ];

    let out: Box<dyn WriteSeek> =
        Box::new(std::fs::File::create("out.avi")?);
    let mut mux = ctx.containers.open_muxer("avi", out, &streams)?;
    mux.write_header()?;
    // mux.write_packet(&pkt)? for each encoded packet, interleaved
    mux.write_trailer()?;
    Ok(())
}
```

The muxer always emits a legacy `idx1` index at the end of the file so
the resulting AVI is seekable. The 2 GiB ceiling is enforced strictly —
if `write_packet` would push the file past ~2 GiB, it returns
`Error::Unsupported` so the caller can roll a new segment.

### Container id

- Container: `"avi"`, matches `.avi` by extension and the
  `RIFF....AVI ` magic.
- Registered via `oxideav_avi::register(&mut ContainerRegistry)`.

## Dropped frames (zero-length chunks)

Capture and transcoding writers mark a dropped / repeated frame with a
zero-length `##dc` chunk. With `dwSampleSize` 0 every chunk is one
frame-time slot (AVI 1.0 §AVISTREAMHEADER), so the demuxer does not
return such a chunk as a packet — there is nothing to decode — but
advances the stream clock past it: the next real packet keeps its own
timestamp and the `pts` gap says the previous picture stays up. Seeks
never land on a placeholder, and `packet_is_keyframe` counts the same
packets `next_packet` returns. The muxer writes the placeholders back:
a video packet whose `dts` lies past the next frame slot gets one
zero-length chunk per skipped slot first (no filler for packets without
`dts`, or for a jump of more than 65 536 frames).

## License

MIT — see [LICENSE](LICENSE).

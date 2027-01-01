use anyhow::Result;
use player_audio::decoder::Decoder;
fn main() -> Result<()> {
    for path in std::env::args().skip(1) {
        let mut decoder = Decoder::open(std::path::Path::new(&path))?;
        let mut frames = 0;
        while let Some(block) = decoder.next_stereo()? {
            frames += block.len();
        }
        println!(
            "{path}: {} Hz / {} ch / {frames} frames",
            decoder.sample_rate, decoder.channels
        );
    }
    Ok(())
}

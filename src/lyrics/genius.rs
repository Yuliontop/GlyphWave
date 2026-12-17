use super::*;
// SPEC §6.3: Genius provides metadata, never scrape its lyric pages.
#[allow(dead_code)]
struct Genius;
impl LyricsProvider for Genius {
    async fn fetch(&mut self, _: &Query) -> Result<Option<Payload>> {
        Ok(None)
    }
}

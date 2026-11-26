//! Draws the boxes of [`crate::overlay`] onto the swap chain's buffer, after
//! the title's picture: painted on our side when they change, put in a
//! buffer in the card's memory, and copied from there every frame.

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

use super::{Host, HostList, transition};
use crate::overlay::{Board, COLUMNS, LINES, Place, glyph};

/// A character's dots, and with the space beside and below it.
const GLYPH: (u32, u32) = (5, 7);
const CELL: (u32, u32) = (6, 10);
/// The box's rim in dots.
const RIM: u32 = 4;
/// Uploads written in turn: the card has long copied one before its turn
/// comes again.
const UPLOADS: usize = 8;

/// The largest box in dots.
const fn dots(columns: u32, lines: u32) -> (u32, u32) {
    (columns * CELL.0 + 2 * RIM, lines * CELL.1 + 2 * RIM)
}

/// Pixels to a dot: big enough to read across a room (3 at 1080 lines).
fn scale(height: u32) -> u32 {
    (height / 360).max(1)
}

/// The bytes of a black and a white pixel of a swap chain's format.
fn colours(format: DXGI_FORMAT) -> Option<[&'static [u8]; 2]> {
    Some(match format {
        DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_B8G8R8A8_UNORM => [&[0, 0, 0, 0xFF], &[0xFF; 4]],
        DXGI_FORMAT_R10G10B10A2_UNORM => [&[0, 0, 0, 0xC0], &[0xFF; 4]],
        // Halves of 0 and 1.
        DXGI_FORMAT_R16G16B16A16_FLOAT => [
            &[0, 0, 0, 0, 0, 0, 0, 0x3C],
            &[0, 0x3C, 0, 0x3C, 0, 0x3C, 0, 0x3C],
        ],
        _ => return None,
    })
}

/// The size of `board` in dots.
fn measure(board: &Board) -> (u32, u32) {
    let columns = board.lines.iter().map(String::len).max().unwrap_or(0).min(COLUMNS);
    dots(columns as u32, board.lines.len().min(LINES) as u32)
}

/// Whether the dot at `x`, `y` of `board` is white (the chosen line is
/// white with black letters, as far as the box is wide).
fn lit(board: &Board, x: u32, y: u32) -> bool {
    let (Some(x), Some(y)) = (x.checked_sub(RIM), y.checked_sub(RIM)) else {
        return false;
    };
    let (row, column) = ((y / CELL.1) as usize, (x / CELL.0) as usize);
    let chosen = board.chosen == Some(row);
    let letter = (|| {
        let c = *board.lines.get(row)?.as_bytes().get(column)?;
        let (x, y) = (x % CELL.0, y % CELL.1);
        // A row of space above the letter, and the rest below.
        let y = y.checked_sub(1).filter(|&y| y < GLYPH.1)?;
        (x < GLYPH.0).then(|| (glyph(c.to_ascii_uppercase())[y as usize] >> (GLYPH.0 - 1 - x)) & 1 != 0)
    })()
    .unwrap_or(false);
    let measured = measure(board);
    let inside = column < COLUMNS && row < LINES && x + 2 * RIM < measured.0;
    letter != (chosen && inside)
}

/// `board` as rows of `pitch` bytes, `scale` pixels to a dot.
fn painted(board: &Board, scale: u32, colours: [&[u8]; 2], pitch: usize) -> Vec<u8> {
    let (width, height) = measure(board);
    let bytes = colours[0].len();
    let mut out = vec![0; pitch * (height * scale) as usize];
    for y in 0..height {
        let top = pitch * (y * scale) as usize;
        for x in 0..width {
            let colour = colours[usize::from(lit(board, x, y))];
            for i in 0..scale {
                let at = top + (x * scale + i) as usize * bytes;
                out[at..at + bytes].copy_from_slice(colour);
            }
        }
        for i in 1..scale as usize {
            out.copy_within(top..top + pitch, top + i * pitch);
        }
    }
    out
}

/// One place's buffers.
struct Buffers {
    format: DXGI_FORMAT,
    scale: u32,
    pitch: u32,
    uploads: Vec<(ID3D12Resource, *mut u8)>,
    card: ID3D12Resource,
    turn: usize,
    /// It is not in the card's buffer yet.
    fresh: bool,
    /// The box's size in pixels now.
    size: (u32, u32),
}

impl Buffers {
    fn new(host: &Host, format: DXGI_FORMAT, scale: u32) -> Option<Buffers> {
        let (width, height) = dots(COLUMNS as u32, LINES as u32);
        let pitch = (width * scale * colours(format)?[0].len() as u32).next_multiple_of(256);
        let bytes = u64::from(pitch) * u64::from(height * scale);
        let uploads = (0..UPLOADS).map(|_| host.upload_buffer(bytes)).collect::<Option<Vec<_>>>()?;
        let heap = D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_DEFAULT,
            ..Default::default()
        };
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Width: bytes,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            ..Default::default()
        };
        let mut card: Option<ID3D12Resource> = None;
        // SAFETY: plain creation of a buffer.
        unsafe {
            host.device
                .CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut card)
                .ok()?;
        }
        Some(Buffers { format, scale, pitch, uploads, card: card?, turn: 0, fresh: false, size: (0, 0) })
    }

    fn write(&mut self, board: &Board) {
        let Some(colours) = colours(self.format) else { return };
        let picture = painted(board, self.scale, colours, self.pitch as usize);
        let (w, h) = measure(board);
        self.size = (w * self.scale, h * self.scale);
        self.turn = (self.turn + 1) % UPLOADS;
        // SAFETY: a mapped upload buffer as large as the largest box, which
        // the card copied from frames ago.
        unsafe { std::ptr::copy_nonoverlapping(picture.as_ptr(), self.uploads[self.turn].1, picture.len()) };
        self.fresh = true;
    }
}

// SAFETY: free-threaded resources, and memory only written under the presenter's lock.
unsafe impl Send for Buffers {}

/// The boxes of a presenter.
pub(super) struct Boards {
    seen: u64,
    boards: [Option<Board>; 2],
    /// Painted again on the next draw.
    stale: [bool; 2],
    buffers: [Option<Buffers>; 2],
    failed: bool,
}

impl Boards {
    pub(super) fn new() -> Boards {
        Boards { seen: u64::MAX, boards: [None, None], stale: [false; 2], buffers: [None, None], failed: false }
    }

    /// Records copies of the boxes onto `back`, a buffer of the swap chain of
    /// that size and format in the state to be copied into.
    pub(super) fn draw(
        &mut self,
        host: &Host,
        list: &HostList,
        back: &ID3D12Resource,
        (width, height): (u32, u32),
        format: DXGI_FORMAT,
    ) {
        if let Some((seen, boards)) = crate::overlay::changed(self.seen) {
            self.seen = seen;
            for i in 0..2 {
                if self.boards[i] != boards[i] {
                    self.stale[i] = true;
                }
            }
            self.boards = boards;
        }
        if self.failed || self.boards.iter().all(Option::is_none) {
            return;
        }
        // Not the title's: the frame recorder leaves it out.
        #[cfg(feature = "diagnostics")]
        let _ours = crate::replay::record::unrecorded();
        let scale = scale(height);
        for i in 0..2 {
            let Some(board) = &self.boards[i] else { continue };
            if self.buffers[i].as_ref().is_none_or(|b| (b.format, b.scale) != (format, scale)) {
                // (What the card may still read stays: a picture's size
                // changes once or twice in a run.)
                std::mem::forget(self.buffers[i].take());
                self.buffers[i] = Buffers::new(host, format, scale);
                self.stale[i] = true;
                if self.buffers[i].is_none() {
                    tracing::warn!(?format, "the keyboard and mouse menu cannot be drawn");
                    self.failed = true;
                    return;
                }
            }
            let Some(buffers) = &mut self.buffers[i] else { continue };
            if std::mem::take(&mut self.stale[i]) {
                buffers.write(board);
            }
            let (w, h) = buffers.size;
            let (w, h) = (w.min(width), h.min(height));
            if w == 0 || h == 0 {
                continue;
            }
            let x = (width - w) / 2;
            let y = match board.place {
                Place::Middle => (height - h) / 2,
                Place::Top => (height / 12).min(height - h),
            };
            let list = &list.list;
            // SAFETY: an open list and live resources; the box lies within both.
            unsafe {
                if std::mem::take(&mut buffers.fresh) {
                    list.CopyBufferRegion(
                        &buffers.card,
                        0,
                        &buffers.uploads[buffers.turn].0,
                        0,
                        u64::from(buffers.pitch) * u64::from(h),
                    );
                    list.ResourceBarrier(&[transition(
                        &buffers.card,
                        D3D12_RESOURCE_STATE_COPY_DEST,
                        D3D12_RESOURCE_STATE_COPY_SOURCE,
                    )]);
                }
                let from = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: std::mem::transmute_copy(&buffers.card),
                    Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                        PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                            Offset: 0,
                            Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                                Format: format,
                                Width: w,
                                Height: h,
                                Depth: 1,
                                RowPitch: buffers.pitch,
                            },
                        },
                    },
                };
                let to = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: std::mem::transmute_copy(back),
                    Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
                };
                let part = D3D12_BOX { left: 0, top: 0, front: 0, right: w, bottom: h, back: 1 };
                list.CopyTextureRegion(&to, x, y, 0, &from, Some(&part));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chosen_line_is_inverted() {
        let board = Board {
            lines: vec!["AB".into(), "I".into()],
            chosen: Some(1),
            place: Place::Middle,
        };
        let scale = 2;
        let colours = colours(DXGI_FORMAT_B8G8R8A8_UNORM).unwrap();
        let (w, h) = measure(&board);
        assert_eq!((w, h), dots(2, 2));
        let pitch = (w * scale * 4).next_multiple_of(256) as usize;
        let picture = painted(&board, scale, colours, pitch);
        let at = |x: u32, y: u32| &picture[(y * scale) as usize * pitch + (x * scale) as usize * 4..][..4];
        // The rim is black; A's top dot is lit.
        assert_eq!(at(0, 0), colours[0]);
        assert_eq!(at(RIM + 2, RIM + 1), colours[1]);
        // The chosen line: white around the letter, its dots black.
        assert_eq!(at(RIM, RIM + CELL.1), colours[1]);
        assert_eq!(at(RIM + 2, RIM + CELL.1 + 1), colours[0]);
        assert_eq!(at(RIM + CELL.0 + 3, RIM + CELL.1 + 1), colours[1]);
    }
}

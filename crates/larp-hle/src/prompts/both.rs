//! Xbox buttons and key caps together (`Prompts = both`, swizz): each face
//! button, shoulder, trigger and stick click keeps the title's own picture,
//! and the key that bindings.ini binds to it is drawn beside it, on the left,
//! as a small key cap above it. For a player
//! who switches between a pad and the keyboard as they play: the prompt is
//! right for both, whatever was pressed last.
//!
//! The key cap sits centred above the button, a small pill. The hook can
//! redraw an icon's shapes, not add any: for A, B, X and Y the disc is drawn
//! again with the pill beside it in the disc's colour, and the letter with
//! the key in the letter's colour (white cap, black key). The shoulders,
//! triggers and stick clicks keep their back shapes, and the pill goes into
//! the letter's shape, the key cut out of it. The direction pad, the sticks' directions, View and Menu keep the
//! title's pictures alone (their keys are the arrows, WASD, the mouse, Esc).

use std::collections::HashMap;

use crate::prompts::gfx::{self, Contour, ShapeBody};
use crate::prompts::pad::PadControl;

use super::playstation::{Room, Twips, circle, look, lettering, middle, reversed, rounded, rounded_box, set};
use super::{Glyph, Icons, Refusal, controls, input_labels, read_icons};

/// The key cap's height, as a share of the button's frame (its back shape).
const CAP_HEIGHT: f64 = 0.5;
/// The gap between the key cap and the top of the button, as a share of the frame.
const CAP_GAP: f64 = 0.08;
/// The key cap's corners, as a share of its height: a pill.
const CAP_CORNER: f64 = 0.5;
/// The label's height (its characters' extent), as a share of the cap's.
const LABEL_HEIGHT: f64 = 0.56;
/// Room on each side of the label, as a share of the cap's height.
const LABEL_SIDE: f64 = 0.3;

/// The bumpers' corners, as a share of their half height.
const BUMPER_CORNER: f64 = 0.7;

/// What the front shape of an icon reads.
fn letters(control: PadControl) -> Option<&'static str> {
    use PadControl as C;
    Some(match control {
        C::A => "A",
        C::B => "B",
        C::X => "X",
        C::Y => "Y",
        C::LeftShoulder => "LB",
        C::RightShoulder => "RB",
        C::LeftTrigger => "LT",
        C::RightTrigger => "RT",
        C::LeftStick => "L",
        C::RightStick => "R",
        _ => return None,
    })
}

fn is_face(control: PadControl) -> bool {
    matches!(control, PadControl::A | PadControl::B | PadControl::X | PadControl::Y)
}

/// The key cap centred above `frame` and clear of `top` (the icon's highest
/// point: a stick click's letter tab stands above its frame): its pill, and
/// the room of its label.
fn cap(frame: Room, top: f64, label: &str, glyphs: &HashMap<char, Glyph>) -> Option<(Contour<Twips>, Room)> {
    let frame_height = frame[3] - frame[1];
    let height = frame_height * CAP_HEIGHT;
    let label_height = height * LABEL_HEIGHT;
    let (_, own) = set(label, glyphs)?;
    let label_width = label_height * (own[2] - own[0]) / (own[3] - own[1]);
    let width = (label_width + 2.0 * height * LABEL_SIDE).max(height * 1.2);
    let [x, _] = middle(frame);
    let bottom = top.min(frame[1]) - frame_height * CAP_GAP;
    let centre: Twips = [x, bottom - height / 2.0];
    let pill = rounded_box(centre, [width / 2.0, height / 2.0], height * CAP_CORNER);
    let room = [
        x - label_width / 2.0,
        centre[1] - label_height / 2.0,
        x + label_width / 2.0,
        centre[1] + label_height / 2.0,
    ];
    Some((pill, room))
}

/// The new shapes of one icon; empty when it keeps its picture.
fn redrawn(
    movie: &gfx::Movie,
    control: PadControl,
    shapes: &[u16],
    glyphs: &HashMap<char, Glyph>,
) -> Option<Vec<ShapeBody>> {
    let text = letters(control)?;
    let label = input_labels(&[control])?.into_iter().next()?;
    let [back, .., front] = *shapes else {
        return None;
    };
    let (frame, back_rgba) = look(movie, back)?;
    let (room, rgba) = look(movie, front)?;
    let (pill, label_room) = cap(frame, room[1], label, glyphs)?;
    let key = lettering(label, glyphs, label_room)?.concat();
    tracing::info!(?control, text, label, shapes = shapes.len(), ?frame, ?room, ?back_rgba, ?rgba, "prompts: both");
    if matches!(control, PadControl::LeftShoulder | PadControl::RightShoulder) {
        // The bumper again in its own colour (a rounded tag over its frame)
        // with the cap above it, and its letters with the cap's key: the
        // cap shows on a dark scene too, as the face buttons' does.
        let [x, y] = middle(frame);
        let half = [(frame[2] - frame[0]) / 2.0, (frame[3] - frame[1]) / 2.0];
        let tag = rounded_box([x, y], half, half[1] * BUMPER_CORNER);
        let back_body = gfx::shape(back, back_rgba, &rounded(&[tag, pill]))?;
        let mut front_contours = lettering(text, glyphs, room)?.concat();
        front_contours.extend(key);
        return Some(vec![back_body, gfx::shape(front, rgba, &rounded(&front_contours))?]);
    }
    if is_face(control) {
        // The disc again in its own colour with the cap beside it, and the
        // letter with the cap's key: a white cap, black key, as the buttons.
        let [x, y] = middle(frame);
        let radius = (frame[2] - frame[0]).min(frame[3] - frame[1]) / 2.0;
        let back_body = gfx::shape(back, back_rgba, &rounded(&[circle([x, y], radius, true), pill]))?;
        let mut front_contours = lettering(text, glyphs, room)?.concat();
        front_contours.extend(key);
        return Some(vec![back_body, gfx::shape(front, rgba, &rounded(&front_contours))?]);
    }
    // The others keep their back shapes as drawn: the cap is a pill in the
    // front's colour with its key cut out of it, beside the letter drawn again.
    let text = match shapes {
        [.., other, _] if text.len() == 2 && *other != back => {
            let (other_room, _) = look(movie, *other)?;
            let at = usize::from(room[0] >= other_room[0]);
            &text[at..=at]
        }
        _ => text,
    };
    let mut contours = lettering(text, glyphs, room)?.concat();
    contours.push(pill);
    contours.extend(key.iter().map(reversed));
    Some(vec![gfx::shape(front, rgba, &rounded(&contours))?])
}

/// `movie` with each button's key drawn beside the title's own picture.
pub(crate) fn both(movie: &[u8], glyph: &dyn Fn(char) -> Option<Glyph>) -> Result<Vec<u8>, Refusal> {
    let Icons { movie, icons } = read_icons(movie)?;
    let mut glyphs: HashMap<char, Glyph> = HashMap::new();
    let mut wanted: Vec<char> = "ABXYLRT".chars().collect();
    for (number, _) in &icons {
        if let Some(labels) = controls(*number).and_then(input_labels) {
            wanted.extend(labels.iter().flat_map(|label| label.chars()));
        }
    }
    for character in wanted {
        if !glyphs.contains_key(&character)
            && let Some(found) = glyph(character)
        {
            glyphs.insert(character, found);
        }
    }
    let bodies: Vec<ShapeBody> = icons
        .iter()
        .filter_map(|(number, shapes)| match controls(*number)? {
            [control] => redrawn(&movie, *control, shapes, &glyphs),
            _ => None,
        })
        .flatten()
        .collect();
    if bodies.is_empty() {
        return Err(Refusal::NothingDrawn);
    }
    movie.replace_shapes(&bodies).ok_or(Refusal::Unreadable)
}

//! Key names and interrupt recognition across terminal backends.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use super::keys::{key, Key};

#[test]
fn key_names_and_interrupts() {
    let plain = |code| KeyEvent::new(code, KeyModifiers::NONE);
    let arrow = plain(KeyCode::Up);
    assert_eq!(key(arrow), Some(Key::Text("up".into())));
    assert_eq!(key(plain(KeyCode::Enter)), Some(Key::Text("enter".into())));
    assert_eq!(key(plain(KeyCode::Char('é'))), Some(Key::Text("é".into())));

    let release = KeyEvent { kind: KeyEventKind::Release, ..arrow };
    assert_eq!(key(release), None);
    let interrupt = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
    assert_eq!(key(interrupt), Some(Key::Interrupt));
}

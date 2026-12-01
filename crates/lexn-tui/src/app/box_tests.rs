use super::*;

fn press(app: &mut App, modifiers: KeyModifiers, code: KeyCode) {
    app.handle_key(KeyEvent::new(code, modifiers));
}

fn app() -> App {
    let mut app = App::new(vec![Document::new()], Lang::En, "lexicon-blue");
    app.dispatch(Action::ToggleBoxDraw);
    app
}

#[test]
fn alt_arrows_draw_single_and_shifted_double() {
    let mut app = app();
    press(&mut app, KeyModifiers::ALT, KeyCode::Right);
    press(&mut app, KeyModifiers::ALT, KeyCode::Right);
    assert_eq!(app.doc().to_string_doc(), "───");
    let double = KeyModifiers::ALT | KeyModifiers::SHIFT;
    press(&mut app, double, KeyCode::Down);
    assert_eq!(app.doc().to_string_doc(), "──╖\n  ║");
}

#[test]
fn tab_picks_the_pen_for_plain_arrows() {
    let mut app = app();
    press(&mut app, KeyModifiers::NONE, KeyCode::Right);
    assert_eq!(app.doc().to_string_doc(), "", "pen up only moves");
    press(&mut app, KeyModifiers::NONE, KeyCode::Tab);
    press(&mut app, KeyModifiers::NONE, KeyCode::Right);
    assert_eq!(app.doc().to_string_doc(), "──");
    press(&mut app, KeyModifiers::NONE, KeyCode::Tab);
    press(&mut app, KeyModifiers::NONE, KeyCode::Tab);
    press(&mut app, KeyModifiers::NONE, KeyCode::Left);
    assert_eq!(app.doc().to_string_doc(), "─ ");
}

#[test]
fn alt_arrows_change_nothing_outside_box_mode() {
    let mut app = App::new(vec![Document::new()], Lang::En, "lexicon-blue");
    press(&mut app, KeyModifiers::ALT, KeyCode::Right);
    assert_eq!(app.doc().to_string_doc(), "");
    assert!(!app.doc().dirty);
}

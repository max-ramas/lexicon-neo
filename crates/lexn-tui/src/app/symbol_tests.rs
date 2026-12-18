use super::*;

fn press(app: &mut App, modifiers: KeyModifiers, code: KeyCode) {
    app.handle_key(KeyEvent::new(code, modifiers));
}

#[test]
fn ctrl_k_semicolon_searches_and_inserts_at_the_cursor() {
    let mut app = App::new(vec![Document::from_text("ab")], Lang::En, "lexicon-blue");
    app.doc_mut().set_line_char_col(0, 1);
    press(&mut app, KeyModifiers::CONTROL, KeyCode::Char('k'));
    press(&mut app, KeyModifiers::NONE, KeyCode::Char(';'));
    assert!(app.symbols.open);
    for c in "rocket".chars() {
        press(&mut app, KeyModifiers::NONE, KeyCode::Char(c));
    }
    press(&mut app, KeyModifiers::NONE, KeyCode::Enter);
    assert!(!app.symbols.open);
    assert_eq!(app.doc().to_string_doc(), "a🚀b");
    app.dispatch(Action::Undo);
    assert_eq!(app.doc().to_string_doc(), "ab");
}

#[test]
fn escape_leaves_the_text_alone() {
    let mut app = App::new(vec![Document::new()], Lang::En, "lexicon-blue");
    app.dispatch(Action::PickSymbol);
    press(&mut app, KeyModifiers::NONE, KeyCode::Down);
    press(&mut app, KeyModifiers::NONE, KeyCode::Esc);
    assert!(!app.symbols.open && !app.doc().dirty);
}

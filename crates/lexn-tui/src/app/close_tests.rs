use super::*;

/// An editor that keeps its session and recovery files out of the real home.
fn app(tag: &str, docs: Vec<Document>) -> (App, PathBuf) {
    let dir = std::env::temp_dir().join(format!("lexn-close-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut app = App::new(docs, Lang::En, "lexicon-blue");
    app.session_path = dir.join("session.json");
    app.recovery = Recovery::new(dir.join("recovery"));
    (app, dir)
}

fn ctrl_w(app: &mut App) {
    app.handle_key(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL));
}

fn press(app: &mut App, code: KeyCode) {
    app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
}

fn texts(app: &App) -> Vec<String> {
    app.docs.iter().map(Document::to_string_doc).collect()
}

fn three() -> Vec<Document> {
    Vec::from(["a", "b", "c"].map(Document::from_text))
}

#[test]
fn the_next_document_takes_the_closed_ones_place() {
    let (mut app, dir) = app("next", three());
    app.activate_window(1);
    ctrl_w(&mut app);
    assert_eq!(texts(&app), ["a", "c"]);
    assert_eq!(app.doc().to_string_doc(), "c");
    // After the last one comes the first.
    ctrl_w(&mut app);
    assert_eq!(app.doc().to_string_doc(), "a");
    assert!(!app.dialog.open);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn closing_the_only_document_opens_the_file_manager_not_the_exit() {
    let (mut app, dir) = app("only", vec![Document::from_text("a")]);
    let key = KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL);
    assert!(matches!(app.handle_key(key), LoopControl::Continue));
    assert_eq!(texts(&app), [""]);
    assert!(app.explorer.open);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn unsaved_changes_are_asked_about_and_cancel_keeps_them() {
    let (mut app, dir) = app("cancel", three());
    app.doc_mut().insert("x");
    ctrl_w(&mut app);
    assert!(app.dialog.open);
    press(&mut app, KeyCode::Esc);
    assert!(!app.dialog.open && app.pending.is_none());
    ctrl_w(&mut app);
    press(&mut app, KeyCode::End);
    press(&mut app, KeyCode::Enter);
    assert_eq!(texts(&app), ["xa", "b", "c"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn closing_without_saving_leaves_the_file_and_no_recovery_copy() {
    let (mut app, dir) = app("discard", three());
    let path = dir.join("note.txt");
    std::fs::write(&path, "original").unwrap();
    app.open_path(path.clone());
    app.doc_mut().insert("mine ");
    app.snapshot_recovery();
    let copies = || std::fs::read_dir(dir.join("recovery")).unwrap().count();
    assert_eq!(copies(), 1);
    ctrl_w(&mut app);
    press(&mut app, KeyCode::Down);
    press(&mut app, KeyCode::Enter);
    assert_eq!(texts(&app), ["a", "b", "c"]);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "original");
    assert_eq!(copies(), 0);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn save_and_close_writes_the_file_first() {
    let (mut app, dir) = app("save", three());
    let path = dir.join("note.txt");
    std::fs::write(&path, "original").unwrap();
    app.open_path(path.clone());
    app.doc_mut().insert("mine ");
    ctrl_w(&mut app);
    press(&mut app, KeyCode::Enter);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "mine original");
    assert_eq!(texts(&app), ["a", "b", "c"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_untitled_document_is_saved_under_a_name_then_closed() {
    let (mut app, dir) = app("untitled", three());
    app.doc_mut().insert("x");
    ctrl_w(&mut app);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.dialog.kind, Some(DialogKind::SaveAs));
    let path = dir.join("new.txt");
    app.dialog.input = path.display().to_string();
    press(&mut app, KeyCode::Enter);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "xa");
    assert_eq!(texts(&app), ["b", "c"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_cancelled_save_as_does_not_close_on_the_next_save() {
    let (mut app, dir) = app("later", three());
    app.doc_mut().insert("x");
    ctrl_w(&mut app);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Esc);
    app.dispatch(Action::SaveAs);
    app.dialog.input = dir.join("kept.txt").display().to_string();
    press(&mut app, KeyCode::Enter);
    assert_eq!(texts(&app), ["xa", "b", "c"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_menu_bar_button_closes_the_document() {
    let (mut app, dir) = app("button", three());
    app.layout_menu = Rect::new(0, 0, 80, 1);
    let (x0, _) = close_button_range(&app.catalog, 0, 80).unwrap();
    app.handle_mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: x0 + 1,
        row: 0,
        modifiers: KeyModifiers::NONE,
    });
    assert_eq!(texts(&app), ["b", "c"]);
    assert!(!app.menu.open);
    let _ = std::fs::remove_dir_all(dir);
}

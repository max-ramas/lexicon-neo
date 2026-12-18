//! Everything that can lose data: saving, `.lex` encodings, overwrite and replace
//! confirmations, crash recovery. A child module of [`super`] for field access.

use std::path::{Path, PathBuf};
use std::time::Instant;

use lexn_core::{Document, LexEncoding};
use lexn_io as lio;

use super::{App, LoopControl};
use crate::dialog::DialogKind;
use crate::{fs_ops, fs_perm, recovery};

/// A question on screen, with what to do once it is answered.
#[derive(Debug)]
pub(super) enum Pending {
    /// The save target exists or changed on disk.
    Overwrite(PathBuf),
    /// Pick the `.lex` encoding before writing to this path.
    SaveEncoding(PathBuf),
    /// Copy / move would replace existing files.
    Transfer { op: FmOp, typed: String },
    /// Project replace waiting for a go-ahead.
    Replace(Vec<PathBuf>),
    /// Recovery files left by a session that ended without saving.
    Recover(Vec<PathBuf>),
    /// The document being closed has unsaved changes.
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FmOp {
    Copy,
    Move,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Existing {
    Overwrite,
    Skip,
}

fn is_lex(path: &Path) -> bool {
    lio::detect_kind(path) == lio::FileKind::Lex
}

fn choice(value: &str, label: impl Into<String>) -> (String, String) {
    (value.to_string(), label.into())
}

impl App {
    fn ask(
        &mut self,
        pending: Pending,
        title_key: &'static str,
        items: Vec<(String, String)>,
        selected: usize,
    ) {
        self.menu.close();
        self.dialog
            .open_pick_list(title_key, "confirm", items, selected);
        self.pending = Some(pending);
    }

    pub(super) fn resolve_pending(&mut self, answer: &str) -> LoopControl {
        let Some(pending) = self.pending.take() else {
            return LoopControl::Continue;
        };
        match pending {
            Pending::Overwrite(path) => match answer {
                "yes" => return self.save_and_continue(path, true),
                "reload" => {
                    self.abort_after_save();
                    self.reload_active(None);
                }
                _ => self.abort_after_save(),
            },
            Pending::SaveEncoding(path) => match LexEncoding::parse(answer) {
                Some(encoding) => {
                    self.doc_mut().lex_encoding = encoding;
                    return self.save_and_continue(path, false);
                }
                None => self.abort_after_save(),
            },
            Pending::Transfer { op, typed } => match answer {
                "overwrite" => self.transfer(op, &typed, Some(Existing::Overwrite)),
                "skip" => self.transfer(op, &typed, Some(Existing::Skip)),
                _ => {}
            },
            Pending::Replace(paths) => {
                if answer == "yes" {
                    self.replace_in_project(&paths);
                }
            }
            Pending::Recover(files) => match answer {
                "restore" => self.restore_recovered(&files),
                "delete" => {
                    for file in files {
                        let _ = std::fs::remove_file(file);
                    }
                }
                _ => {}
            },
            Pending::Close => match answer {
                "save" => {
                    self.close_after_save = true;
                    match self.doc().path.clone() {
                        Some(path) => return self.save_and_continue(path, false),
                        None => {
                            self.dialog.open_kind(DialogKind::SaveAs);
                            self.status_message = self.catalog.t("status.no_path").into();
                        }
                    }
                }
                "discard" => self.close_active(),
                _ => {}
            },
        }
        LoopControl::Continue
    }

    // --- closing ---

    /// Close the active document, asking first when it has unsaved changes.
    pub(super) fn request_close(&mut self) {
        self.menu.close();
        self.abort_after_save();
        if !self.doc().dirty {
            self.close_active();
            return;
        }
        let items = vec![
            choice("save", self.catalog.t("confirm.close_save")),
            choice("discard", self.catalog.t("confirm.close_discard")),
            choice("cancel", self.catalog.t("confirm.cancel")),
        ];
        self.status_message = format!(
            "{}: {}",
            self.catalog.t("confirm.close"),
            self.doc_title(self.active)
        );
        self.ask(Pending::Close, "confirm.close", items, 0);
    }

    /// Drop the active buffer and show the next one (after the last: the first).
    /// Closing the only buffer leaves an empty one under the file manager.
    fn close_active(&mut self) {
        let title = self.doc_title(self.active);
        let root = self.project_root();
        self.docs.remove(self.active);
        let was_last = self.docs.is_empty();
        if was_last {
            self.docs.push(Document::new());
        }
        if self.active >= self.docs.len() {
            self.active = 0;
        }
        self.select_armed = false;
        self.scroll_x = 0;
        self.rebind_highlighter();
        if let Some(p) = self.doc().path.clone() {
            self.git.refresh(&p);
        }
        self.refresh_git_gutter();
        self.sync_view_from_doc();
        if was_last && !self.explorer.open {
            self.explorer.toggle(root);
        }
        self.status_message = format!("{}: {title}", self.catalog.t("status.closed"));
        // Discarded changes must not come back as a recovery offer.
        self.snapshot_recovery();
        self.save_session();
    }

    // --- saving ---

    /// Save the active buffer to `path`; when that was part of quitting, go on.
    pub(super) fn save_and_continue(&mut self, path: PathBuf, overwrite: bool) -> LoopControl {
        if self.save_active(path, overwrite) {
            if self.quit_after_save {
                return self.quit_save_all();
            }
            if std::mem::take(&mut self.close_after_save) {
                self.close_active();
            }
        } else if !self.dialog.open {
            self.abort_after_save();
        }
        LoopControl::Continue
    }

    /// Write the active buffer, asking first when something would be lost.
    /// Returns `true` once the file is written.
    fn save_active(&mut self, path: PathBuf, overwrite: bool) -> bool {
        let own = self
            .doc()
            .path
            .as_deref()
            .is_some_and(|p| fs_ops::same_file(p, &path));
        if !overwrite {
            let conflict = if own {
                lio::changed_on_disk(self.doc(), &path)
            } else {
                path.is_file()
            };
            if conflict {
                self.ask_overwrite(path, own);
                return false;
            }
        }
        match lio::save_path(self.doc(), &path) {
            Ok(()) => {
                let stamp = lio::file_stamp(&path);
                let renamed = self.doc().path.as_ref() != Some(&path);
                let doc = self.doc_mut();
                doc.path = Some(path.clone());
                doc.dirty = false;
                doc.disk_stamp = stamp;
                doc.unknown_commands = 0;
                if renamed {
                    // Extension is authoritative — no content guess on rename/save-as.
                    lio::apply_language_from_path(doc, &path);
                    doc.syntax_enabled = !doc.language.is_empty();
                    self.rebind_highlighter();
                }
                self.git.refresh(&path);
                self.refresh_git_gutter();
                self.status_message = if is_lex(&path) {
                    format!(
                        "saved {} [{}]",
                        path.display(),
                        self.doc().lex_encoding.label()
                    )
                } else {
                    format!("saved {}", path.display())
                };
                true
            }
            Err(e @ lio::IoError::Unrepresentable { .. }) => {
                self.ask_save_encoding(path, true);
                self.status_message = e.to_string();
                false
            }
            Err(e) => {
                self.status_message = fs_perm::describe_lio(&self.catalog, &e, Some(&path));
                false
            }
        }
    }

    fn ask_overwrite(&mut self, path: PathBuf, own: bool) {
        let mut items = vec![choice("no", self.catalog.t("confirm.cancel"))];
        items.push(choice("yes", self.catalog.t("confirm.overwrite_yes")));
        if own {
            items.push(choice("reload", self.catalog.t("confirm.reload")));
        }
        let title = if own {
            "confirm.changed"
        } else {
            "confirm.exists"
        };
        self.status_message = format!("{}: {}", self.catalog.t(title), path.display());
        self.ask(Pending::Overwrite(path), title, items, 0);
    }

    /// Offer the encodings that can hold this buffer.
    pub(super) fn ask_save_encoding(&mut self, path: PathBuf, refused: bool) {
        let usable: Vec<LexEncoding> = LexEncoding::ALL
            .into_iter()
            .filter(|enc| lio::encode_lex(self.doc(), *enc).is_ok())
            .collect();
        let current = self.doc().lex_encoding;
        let selected = usable.iter().position(|e| *e == current).unwrap_or(0);
        let items = usable.iter().map(|e| choice(e.id(), e.label())).collect();
        let title = if refused {
            "confirm.encoding"
        } else {
            "dialog.save_encoding"
        };
        self.ask(Pending::SaveEncoding(path), title, items, selected);
    }

    /// Reopen / save-in-another-encoding menu for the active `.lex` buffer.
    pub(super) fn open_encoding_picker(&mut self) {
        self.menu.close();
        let Some(path) = self.doc().path.clone().filter(|p| is_lex(p)) else {
            self.status_message = self.catalog.t("status.encoding_lex_only").into();
            return;
        };
        let mut items = Vec::new();
        for (verb, key) in [("reopen", "encoding.reopen"), ("save", "encoding.save")] {
            if verb == "reopen" && !path.is_file() {
                continue;
            }
            for enc in LexEncoding::ALL {
                items.push(choice(
                    &format!("{verb}:{}", enc.id()),
                    format!("{} {}", self.catalog.t(key), enc.label()),
                ));
            }
        }
        self.dialog
            .open_pick_list("dialog.encoding", "enc", items, 0);
        self.status_message = format!(
            "{}: {}",
            self.catalog.t("dialog.encoding"),
            self.doc().lex_encoding.label()
        );
    }

    pub(super) fn apply_encoding_choice(&mut self, value: &str) -> LoopControl {
        let Some((verb, id)) = value.split_once(':') else {
            return LoopControl::Continue;
        };
        let (Some(encoding), Some(path)) = (LexEncoding::parse(id), self.doc().path.clone()) else {
            return LoopControl::Continue;
        };
        if verb == "reopen" {
            if self.doc().dirty {
                self.status_message = self.catalog.t("status.encoding_dirty").into();
            } else {
                self.reload_active(Some(encoding));
            }
            return LoopControl::Continue;
        }
        self.doc_mut().lex_encoding = encoding;
        self.doc_mut().dirty = true;
        self.save_and_continue(path, false)
    }

    /// Re-read buffer `index` from disk, keeping how it is being viewed.
    pub(super) fn reload_buffer(
        &mut self,
        index: usize,
        encoding: Option<LexEncoding>,
    ) -> Result<(), lio::IoError> {
        let old = &self.docs[index];
        let Some(path) = old.path.clone() else {
            return Ok(());
        };
        let mut new = lio::load_path_as(&path, encoding.or(Some(old.lex_encoding)))?;
        new.gutter_visible = old.gutter_visible;
        new.syntax_enabled = old.syntax_enabled;
        new.view_md_render = old.view_md_render;
        new.view_hex = old.view_hex;
        new.view_scroll_y = old.view_scroll_y;
        new.cursor.byte = new.snap_byte(old.cursor.byte);
        self.docs[index] = new;
        Ok(())
    }

    fn reload_active(&mut self, encoding: Option<LexEncoding>) {
        match self.reload_buffer(self.active, encoding) {
            Ok(()) => {
                self.rebind_highlighter();
                self.refresh_git_gutter();
                if self.md_render_view {
                    self.refresh_md_rich_cache();
                }
                self.status_message = self.opened_message();
            }
            Err(e) => {
                let path = self.doc().path.clone();
                self.status_message = fs_perm::describe_lio(&self.catalog, &e, path.as_deref());
            }
        }
    }

    /// Status line after opening the active buffer; names the `.lex` encoding.
    pub(super) fn opened_message(&self) -> String {
        let doc = self.doc();
        let Some(path) = &doc.path else {
            return String::new();
        };
        let mut message = format!("opened {}", path.display());
        if is_lex(path) {
            message.push_str(&format!(" [{}]", doc.lex_encoding.label()));
            if doc.unknown_commands > 0 {
                message.push_str(&format!(
                    " · {} {}",
                    doc.unknown_commands,
                    self.catalog.t("status.lex_unknown")
                ));
            }
        }
        message
    }

    // --- file manager ---

    /// Copy or move the marked entries, asking before existing files are replaced.
    pub(super) fn apply_fm_transfer(&mut self, op: FmOp, typed: &str) {
        self.transfer(op, typed, None);
    }

    fn transfer(&mut self, op: FmOp, typed: &str, existing: Option<Existing>) {
        let targets = self.explorer.targets_for_op();
        if targets.is_empty() || typed.trim().is_empty() {
            self.status_message = self.catalog.t("dialog.empty").into();
            return;
        }
        let root = self.explorer.root().to_path_buf();
        let single = targets.len() == 1;
        let pairs: Vec<(PathBuf, PathBuf)> = targets
            .into_iter()
            .map(|src| {
                // A single rename is relative to the entry, everything else to the panel.
                let base = if op == FmOp::Move && single {
                    src.parent().unwrap_or(&root)
                } else {
                    &root
                };
                let typed_path = fs_ops::join_dest(base, typed);
                let into_dir =
                    !single || (typed_path.is_dir() && !fs_ops::same_file(&src, &typed_path));
                let dest = if into_dir {
                    typed_path.join(src.file_name().unwrap_or_default())
                } else {
                    typed_path
                };
                (src, dest)
            })
            .collect();
        let clashes = |(src, dest): &(PathBuf, PathBuf)| {
            dest.symlink_metadata().is_ok() && !fs_ops::same_file(src, dest)
        };
        if existing.is_none() {
            let count = pairs.iter().filter(|p| clashes(p)).count();
            if count > 0 {
                let items = vec![
                    choice("cancel", self.catalog.t("confirm.cancel")),
                    choice("skip", self.catalog.t("confirm.skip")),
                    choice(
                        "overwrite",
                        format!("{} ({count})", self.catalog.t("confirm.overwrite_yes")),
                    ),
                ];
                let typed = typed.to_string();
                self.ask(Pending::Transfer { op, typed }, "confirm.exists", items, 0);
                return;
            }
        }
        let mut ok = 0usize;
        let mut err = None;
        for pair in &pairs {
            if existing == Some(Existing::Skip) && clashes(pair) {
                continue;
            }
            let (src, dest) = pair;
            let done = match op {
                FmOp::Copy => fs_ops::copy_path(src, dest),
                FmOp::Move => fs_ops::move_path(src, dest),
            };
            match done {
                Ok(()) => ok += 1,
                Err(e) => {
                    err = Some((src.clone(), e));
                    break;
                }
            }
        }
        let key = match op {
            FmOp::Copy => "status.fm_copied",
            FmOp::Move => "status.fm_moved",
        };
        self.finish_fm_op(ok, err, key);
    }

    // --- project replace ---

    /// Count every affected file first, then ask.
    pub(super) fn run_grep_replace_all(&mut self) {
        let targets = self.grep.replace_targets();
        if self.grep.query.trim().len() < 2 || targets.is_empty() {
            self.status_message = self.catalog.t("dialog.not_found").into();
            return;
        }
        let matches: usize = targets.iter().map(|(_, n)| n).sum();
        let summary = format!(
            "{}: {} × / {} {}",
            self.catalog.t("confirm.replace_yes"),
            matches,
            targets.len(),
            self.catalog.t("confirm.files")
        );
        let items = vec![
            choice("no", self.catalog.t("confirm.cancel")),
            choice("yes", summary.clone()),
        ];
        let paths = targets.into_iter().map(|(path, _)| path).collect();
        self.ask(Pending::Replace(paths), "confirm.replace", items, 0);
        self.status_message = summary;
    }

    fn replace_in_project(&mut self, paths: &[PathBuf]) {
        let query = self.grep.query.trim().to_string();
        let replacement = self.grep.replace_with.clone();
        // Open buffers change in memory, so unsaved text is never overwritten.
        let mut open = Vec::new();
        let mut files = 0usize;
        let mut total = 0usize;
        for path in paths {
            let Some(index) = self.buffer_for(path) else {
                continue;
            };
            open.push(path.clone());
            let n = self.docs[index].replace_all_ci(&query, &replacement);
            if n > 0 {
                files += 1;
                total += n;
            }
        }
        let (disk_files, disk_total, failed) = self.grep.replace_all_on_disk(paths, &open);
        files += disk_files;
        total += disk_total;
        self.rebind_highlighter();
        let tail = if failed > 0 {
            format!("· {failed} {}", self.catalog.t("error.permission"))
        } else {
            format!("— {}", self.catalog.t("dialog.replaced"))
        };
        self.status_message = format!(
            "{}: {files} files, {total} × {tail}",
            self.catalog.t("status.replace_project")
        );
        self.grep.close();
    }

    // --- crash recovery ---

    /// Copy unsaved buffers aside now (also called before risky transitions).
    pub(super) fn snapshot_recovery(&mut self) {
        self.last_recovery = Instant::now();
        if let Err(e) = self.recovery.snapshot(&mut self.docs) {
            self.status_message = format!("{}: {e}", self.catalog.t("status.recovery_failed"));
        }
    }

    pub(super) fn tick_recovery(&mut self) {
        if self.last_recovery.elapsed() >= recovery::INTERVAL {
            self.snapshot_recovery();
        }
    }

    /// Ask about buffers left behind by a session that ended without saving.
    pub(super) fn offer_recovery(&mut self) {
        let files = self.recovery.orphans();
        if files.is_empty() {
            return;
        }
        let items = vec![
            choice(
                "restore",
                format!("{} ({})", self.catalog.t("recover.restore"), files.len()),
            ),
            choice("later", self.catalog.t("recover.later")),
            choice("delete", self.catalog.t("recover.delete")),
        ];
        self.ask(Pending::Recover(files), "confirm.recover", items, 0);
    }

    fn restore_recovered(&mut self, files: &[PathBuf]) {
        let mut restored = Vec::new();
        for file in files {
            let Some(doc) = recovery::restore(file) else {
                continue;
            };
            let open = doc.path.as_deref().and_then(|p| self.buffer_for(p));
            match open {
                Some(i) if !self.docs[i].dirty => {
                    self.docs[i] = doc;
                    self.active = i;
                }
                _ => {
                    if self.docs.len() >= lexn_core::MAX_OPEN_DOCS {
                        continue;
                    }
                    self.docs.push(doc);
                    self.active = self.docs.len() - 1;
                }
            }
            restored.push(file);
        }
        if restored.is_empty() {
            return;
        }
        // The blank buffer from start-up is no longer needed.
        let blank = |d: &Document| d.path.is_none() && !d.dirty && d.is_empty();
        if self.docs.len() > 1 && blank(&self.docs[0]) {
            self.docs.remove(0);
            self.active = self.active.saturating_sub(1);
        }
        self.explorer.close();
        self.rebind_highlighter();
        self.sync_view_from_doc();
        // Write our own copies before the old ones are removed.
        match self.recovery.snapshot(&mut self.docs) {
            Ok(()) => {
                for file in &restored {
                    let _ = std::fs::remove_file(file);
                }
                self.status_message = format!(
                    "{} ({})",
                    self.catalog.t("status.recovered"),
                    restored.len()
                );
            }
            Err(e) => {
                self.status_message = format!("{}: {e}", self.catalog.t("status.recovery_failed"));
            }
        }
    }

    // --- quit ---

    /// Leave the editor: nothing unsaved remains that the user wants to keep.
    pub(super) fn finish_quit(&mut self) -> LoopControl {
        self.save_session();
        self.recovery.clear();
        LoopControl::Quit
    }

    /// Save every dirty buffer, stopping for questions; quit once all are written.
    pub(super) fn quit_save_all(&mut self) -> LoopControl {
        self.quit_after_save = true;
        while let Some(i) = self.docs.iter().position(|d| d.dirty) {
            self.activate_window(i);
            let Some(path) = self.doc().path.clone() else {
                self.dialog.open_kind(DialogKind::SaveAs);
                self.status_message = self.catalog.t("status.no_path").into();
                return LoopControl::Continue;
            };
            if !self.save_active(path, false) {
                if !self.dialog.open {
                    self.quit_after_save = false;
                }
                return LoopControl::Continue;
            }
        }
        self.quit_after_save = false;
        self.finish_quit()
    }
}

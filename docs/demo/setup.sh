# Sourced by demo.tape: a throwaway project and home directory for the recording.
export HOME=/tmp/lexn-demo-home
export PS1='$ '
rm -rf "$HOME" /tmp/notes
mkdir -p "$HOME" /tmp/notes/src
cd /tmp/notes || return
git init -q
cat > README.md <<'MD'
# Field notes

A small project to show **lexn**.

## Today

- [x] Dual-pane file manager
- [ ] Try `Ctrl+K M` for this preview
- See [[ideas]] for what comes next

| Key | Action |
| --- | ------ |
| F10 | Menu   |
| Ctrl+O | Shell |
MD
cat > ideas.md <<'MD'
# Ideas

#inbox Write more, configure less.
MD
cat > src/main.rs <<'RS'
use std::collections::BTreeMap;

/// Count how often each word appears.
fn word_counts(text: &str) -> BTreeMap<&str, usize> {
    let mut counts = BTreeMap::new();
    for word in text.split_whitespace() {
        *counts.entry(word).or_insert(0) += 1;
    }
    counts
}

fn main() {
    let text = "to be or not to be";
    for (word, n) in word_counts(text) {
        println!("{word}: {n}");
    }
}
RS
git add -A
git -c user.name=demo -c user.email=demo@example.invalid commit -qm start
sed -i 's/to be or not to be/that is the question to ask/' src/main.rs
printf '\n// TODO: read the text from a file\n' >> src/main.rs
clear

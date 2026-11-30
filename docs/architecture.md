# Architecture

See plan and `docs/vision.md`.

## Highlighter

```text
on_edit(full document) → incremental AST
highlights(visible_byte_range) → Vec<HighlightSpan>   // per frame
```

Default feature: `tree-sitter`. Optional: `syntect`.

## Pocket / clipboard

Copies document text (+ optional markup). Never gutter pixels, never syntax spans.

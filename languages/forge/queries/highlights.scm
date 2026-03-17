; ─── ForgeScript Tree-sitter highlights ───────────────────────────────────
; Maps tree-sitter nodes → Zed theme tokens.
; See: https://zed.dev/docs/extensions/languages#syntax-highlighting

; ── Comments ─────────────────────────────────────────────────────────────
(line_comment) @comment
(block_comment) @comment

; ── Dollar sign (operator) ────────────────────────────────────────────────
"$" @operator

; ── Modifiers (!@#?&) ─────────────────────────────────────────────────────
(modifier) @keyword.operator

; ── Function name (both regular and djsEval) ─────────────────────────────
(function_call
  (function_name) @function)

(djseval_call
  (function_name) @function.special)

; ── Brackets ─────────────────────────────────────────────────────────────
(arguments "[" @punctuation.bracket)
(arguments "]" @punctuation.bracket)

(djseval_call "[" @punctuation.bracket)
(djseval_call "]" @punctuation.bracket)

; ── Argument separator ────────────────────────────────────────────────────
(argument_separator) @punctuation.delimiter

; ── Strings ───────────────────────────────────────────────────────────────
(double_quoted_string) @string
(single_quoted_string) @string
(escape_sequence) @string.escape

; ── Numbers ───────────────────────────────────────────────────────────────
(number) @number

; ── Embedded JS content inside $djsEval[...] ─────────────────────────────
; The injection handles the full highlighting; this marks the raw text
; as embedded source so the injection can apply.
(js_content) @embedded
